//! What a piece of code does to control flow *without* being drawn as control flow: `?`,
//! `.await`, panics, and `return`/`break`/`continue` buried inside an expression or inside
//! a region collapsed by C3/C5. Closures, nested items and async/const blocks are skipped:
//! their `?` and `return` belong to them, not to the function being charted.

use std::collections::BTreeSet;

use ra_ap_syntax::{AstNode, SyntaxNode, WalkEvent, ast};

#[derive(Debug, Default)]
pub(crate) struct Effects {
    pub tries: bool,
    pub awaits: bool,
    /// `unwrap`, `expect`, `assert!`, `panic!`, … somewhere inside (conditional or not).
    pub panics: bool,
    pub returns: bool,
    /// Loop labels targeted by `break`; `None` is the innermost enclosing loop.
    pub breaks: BTreeSet<Option<String>>,
    pub continues: BTreeSet<Option<String>>,
    /// Macros whose bodies were not analyzed (their `?`, `return` and `.await` are invisible).
    pub unknown_macros: BTreeSet<String>,
}

/// Macros that diverge by panicking.
pub(crate) const PANIC_MACROS: &[&str] = &["panic", "unreachable", "todo", "unimplemented"];

/// Macros known to panic conditionally.
const ASSERT_MACROS: &[&str] = &[
    "assert",
    "assert_eq",
    "assert_ne",
    "debug_assert",
    "debug_assert_eq",
    "debug_assert_ne",
];

/// Macros that behave like a plain expression: nothing hidden inside worth flagging.
const PLAIN_MACROS: &[&str] = &[
    "println",
    "print",
    "eprintln",
    "eprint",
    "write",
    "writeln",
    "format",
    "format_args",
    "vec",
    "dbg",
    "matches",
    "trace",
    "debug",
    "info",
    "warn",
    "error",
    "log",
    "concat",
    "stringify",
    "include_str",
    "include_bytes",
    "env",
    "option_env",
    "cfg",
    "line",
    "column",
    "file",
    "module_path",
    "compile_error",
    "thread_local",
    "addr_of",
    "addr_of_mut",
    "ready",
    "pin",
];

/// Last path segment of a macro call: `tokio::select!` → `select`.
pub(crate) fn macro_name(call: &ast::MacroCall) -> Option<String> {
    let path = call.path()?;
    Some(path.segment()?.name_ref()?.text().to_string())
}

pub(crate) fn scan<'a>(nodes: impl IntoIterator<Item = &'a SyntaxNode>) -> Effects {
    let mut fx = Effects::default();
    for node in nodes {
        scan_one(node, &mut fx);
    }
    fx
}

fn scan_one(root: &SyntaxNode, fx: &mut Effects) {
    // Loops and labeled blocks opened inside `root`: breaks that target them stay inside.
    let mut inner_loops = 0usize;
    let mut inner_labels: Vec<Option<String>> = Vec::new();
    let mut walk = root.preorder();
    while let Some(event) = walk.next() {
        match event {
            WalkEvent::Enter(node) => {
                if is_opaque(&node) {
                    walk.skip_subtree();
                    continue;
                }
                if let Some(label) = loop_label(&node) {
                    inner_labels.push(label);
                    if !ast::BlockExpr::can_cast(node.kind()) {
                        inner_loops += 1;
                    }
                }
                visit(&node, fx, inner_loops, &inner_labels);
            }
            WalkEvent::Leave(node) => {
                if !is_opaque(&node) && loop_label(&node).is_some() {
                    inner_labels.pop();
                    if !ast::BlockExpr::can_cast(node.kind()) {
                        inner_loops -= 1;
                    }
                }
            }
        }
    }
}

/// `Some(label)` for loops (label optional) and labeled blocks.
fn loop_label(node: &SyntaxNode) -> Option<Option<String>> {
    use ra_ap_syntax::ast::HasLoopBody;
    let label = |l: Option<ast::Label>| l.and_then(|l| l.lifetime()).map(|l| l.text().to_owned());
    if let Some(it) = ast::LoopExpr::cast(node.clone()) {
        return Some(label(it.label()));
    }
    if let Some(it) = ast::WhileExpr::cast(node.clone()) {
        return Some(label(it.label()));
    }
    if let Some(it) = ast::ForExpr::cast(node.clone()) {
        return Some(label(it.label()));
    }
    let block = ast::BlockExpr::cast(node.clone())?;
    let l = label(block.label())?;
    Some(Some(l))
}

fn is_opaque(node: &SyntaxNode) -> bool {
    // Macro calls are `Item`s too, but in a body they are expressions to look into.
    if ast::ClosureExpr::can_cast(node.kind())
        || ast::Item::can_cast(node.kind()) && !ast::MacroCall::can_cast(node.kind())
    {
        return true;
    }
    ast::BlockExpr::cast(node.clone()).is_some_and(|b| {
        b.async_token().is_some() || b.const_token().is_some() || b.gen_token().is_some()
    })
}

fn visit(node: &SyntaxNode, fx: &mut Effects, inner_loops: usize, inner: &[Option<String>]) {
    let lifetime = |l: Option<ast::Lifetime>| l.map(|l| l.text().to_owned());
    if ast::TryExpr::can_cast(node.kind()) {
        fx.tries = true;
    } else if ast::AwaitExpr::can_cast(node.kind()) {
        fx.awaits = true;
    } else if ast::ReturnExpr::can_cast(node.kind()) {
        fx.returns = true;
    } else if let Some(b) = ast::BreakExpr::cast(node.clone()) {
        let target = lifetime(b.lifetime());
        let internal = match &target {
            Some(_) => inner.contains(&target),
            None => inner_loops > 0,
        };
        if !internal {
            fx.breaks.insert(target);
        }
    } else if let Some(c) = ast::ContinueExpr::cast(node.clone()) {
        let target = lifetime(c.lifetime());
        let internal = match &target {
            Some(_) => inner.contains(&target),
            None => inner_loops > 0,
        };
        if !internal {
            fx.continues.insert(target);
        }
    } else if let Some(m) = ast::MethodCallExpr::cast(node.clone()) {
        if m.name_ref()
            .is_some_and(|n| matches!(n.text(), "unwrap" | "expect"))
        {
            fx.panics = true;
        }
    } else if let Some(call) = ast::MacroCall::cast(node.clone())
        && let Some(name) = macro_name(&call)
    {
        let name = name.as_str();
        if PANIC_MACROS.contains(&name) || ASSERT_MACROS.contains(&name) {
            fx.panics = true;
        } else if !PLAIN_MACROS.contains(&name) {
            fx.unknown_macros.insert(format!("{name}!"));
        }
    }
}
