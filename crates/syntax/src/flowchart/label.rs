//! Node and edge labels: whitespace-normalized source text, closures elided, iterator chains
//! shortened (rule C2), truncated to [`MAX_LABEL`] characters with the full text kept aside.

use ra_ap_syntax::{AstNode, SyntaxKind, SyntaxNode, TextRange, ast};

pub(crate) const MAX_LABEL: usize = 40;

/// Collapse runs of whitespace (including newlines) to single spaces, and drop what line
/// breaks leave behind in method chains and argument lists: `self\n    .lock()` →
/// `self.lock()`, `f(\n    a,\n)` → `f(a)`. A trailing comma on the same line, as in the
/// tuple `(a,)`, is kept.
pub(crate) fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (i, c) in text.char_indices() {
        if c == ',' {
            let rest = &text[i + 1..];
            let trimmed = rest.trim_start();
            let gap = &rest[..rest.len() - trimmed.len()];
            if gap.contains('\n') && trimmed.starts_with([')', ']', '}']) {
                continue;
            }
        }
        out.push(c);
    }
    out.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" .", ".")
        .replace(" ?", "?")
        .replace("( ", "(")
        .replace(" )", ")")
        .replace("[ ", "[")
        .replace(" ]", "]")
}

/// `(label, detail)`: the label is cut to [`MAX_LABEL`] characters with `…`; the detail holds
/// the full text when anything was cut.
pub(crate) fn truncate(full: &str) -> (String, Option<String>) {
    if full.chars().count() <= MAX_LABEL {
        return (full.to_owned(), None);
    }
    let cut: String = full.chars().take(MAX_LABEL - 1).collect();
    (format!("{}…", cut.trim_end()), Some(full.to_owned()))
}

/// Source text of `node` with every closure's block body replaced by `{ … }` and
/// attributes (`#[cfg(…)]`) and comments removed.
pub(crate) fn source(node: &SyntaxNode) -> String {
    let base = node.text_range().start();
    let text = node.to_string();
    // (range, replacement), outermost first, in source order.
    let mut elided: Vec<(TextRange, &str)> = Vec::new();
    for element in node.descendants_with_tokens() {
        let (range, replacement) =
            if let Some(closure) = element.as_node().cloned().and_then(ast::ClosureExpr::cast) {
                let Some(ast::Expr::BlockExpr(body)) = closure.body() else {
                    continue;
                };
                (body.syntax().text_range(), "{ … }")
            } else if element.kind() == SyntaxKind::ATTR || element.kind() == SyntaxKind::COMMENT {
                (element.text_range(), "")
            } else {
                continue;
            };
        if !elided.iter().any(|(r, _)| r.contains_range(range)) {
            elided.push((range, replacement));
        }
    }
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for (range, replacement) in elided {
        let start = usize::from(range.start() - base);
        let end = usize::from(range.end() - base);
        out.push_str(&text[at..start]);
        out.push_str(replacement);
        at = end;
    }
    out.push_str(&text[at..]);
    normalize(&out)
}

/// Label text for an expression. C2: a chain of three or more method calls that does not
/// fit in a label is shortened to its method names:
/// `items.iter().map(f).filter(g).collect()` → `items.iter() → map → filter → collect`.
pub(crate) fn expr(e: &ast::Expr) -> String {
    let text = source(e.syntax());
    if text.chars().count() <= MAX_LABEL {
        return text;
    }
    chain(e).unwrap_or(text)
}

fn chain(e: &ast::Expr) -> Option<String> {
    let mut methods: Vec<String> = Vec::new();
    let mut suffix = String::new();
    let mut outer_suffix = String::new();
    let mut cur = e.clone();
    loop {
        match cur {
            ast::Expr::MethodCallExpr(m) => {
                let name = m.name_ref()?.text().to_string();
                methods.push(format!("{name}{suffix}"));
                suffix.clear();
                cur = m.receiver()?;
            }
            ast::Expr::TryExpr(t) => {
                if methods.is_empty() {
                    outer_suffix.insert(0, '?');
                } else {
                    suffix.insert(0, '?');
                }
                cur = t.expr()?;
            }
            ast::Expr::AwaitExpr(a) => {
                if methods.is_empty() {
                    outer_suffix.insert_str(0, ".await");
                } else {
                    suffix.insert_str(0, ".await");
                }
                cur = a.expr()?;
            }
            _ => break,
        }
    }
    if methods.len() < 3 {
        return None;
    }
    methods.reverse();
    // A `?`/`.await` seen before the next method belongs to the innermost method found so far.
    if !suffix.is_empty() {
        let base = source(cur.syntax());
        return Some(format!("{base}{suffix}.{}{outer_suffix}", arrows(&methods)));
    }
    let base = source(cur.syntax());
    Some(format!("{base}.{}{outer_suffix}", arrows(&methods)))
}

fn arrows(methods: &[String]) -> String {
    let (first, rest) = methods.split_first().expect("at least three methods");
    let mut out = format!("{first}()");
    for m in rest {
        out.push_str(" → ");
        out.push_str(m);
    }
    out
}

/// `let PAT = <expr label>` (type annotation dropped; it stays in the detail).
pub(crate) fn let_stmt(l: &ast::LetStmt) -> String {
    let pat = l
        .pat()
        .map_or_else(|| "_".to_owned(), |p| source(p.syntax()));
    match l.initializer() {
        Some(init) => format!("let {pat} = {}", expr(&init)),
        None => format!("let {pat}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_joins_broken_lines() {
        assert_eq!(
            normalize("self\n    .decoder\n    .build(\n        rdr,\n    )?"),
            "self.decoder.build(rdr)?"
        );
        assert_eq!(normalize("a  +\n b"), "a + b");
        assert_eq!(normalize("let t = (a,);"), "let t = (a,);");
    }

    #[test]
    fn source_drops_attributes_and_comments_and_elides_closures() {
        let file =
            crate::parse::parse("fn f() { #[cfg(x)] // why\n trace!(a); v.map(|x| { x + 1 }); }")
                .file;
        let stmts: Vec<_> = file
            .syntax()
            .descendants()
            .filter_map(ast::ExprStmt::cast)
            .map(|s| source(s.syntax()))
            .collect();
        assert_eq!(stmts, ["trace!(a);", "v.map(|x| { … });"]);
    }
}
