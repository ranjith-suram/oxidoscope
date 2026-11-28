//! Finding functions by name: `name`, `Type::method`, `Trait::method`, `module::name`.

use std::collections::HashMap;

use ra_ap_syntax::{
    AstNode,
    ast::{self, HasModuleItem, HasName},
};

use super::label::normalize;

/// A function with a body, named the way `--fn` selects it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionInfo {
    /// Qualified within the file: `load_config`, `Point::new`, `geometry::area`. Repeated names
    /// get `#2`, `#3`, … in source order (e.g. `new` in `impl Foo<A>` and `impl Foo<B>`).
    pub name: String,
    /// Byte offset of the `fn` item.
    pub offset: u32,
}

pub(crate) fn functions(file: &ast::SourceFile) -> Vec<(FunctionInfo, ast::Fn)> {
    let mut out = Vec::new();
    let mut seen = HashMap::new();
    for item in file.items() {
        collect(&item, "", &mut out, &mut seen);
    }
    out
}

fn collect(
    item: &ast::Item,
    prefix: &str,
    out: &mut Vec<(FunctionInfo, ast::Fn)>,
    seen: &mut HashMap<String, usize>,
) {
    let mut push = |name: String, f: &ast::Fn| {
        if f.syntax()
            .children()
            .any(|c| ast::BlockExpr::can_cast(c.kind()))
        {
            let count = seen.entry(name.clone()).or_insert(0);
            *count += 1;
            let name = if *count == 1 {
                name
            } else {
                format!("{name}#{count}")
            };
            let offset = f.syntax().text_range().start().into();
            out.push((FunctionInfo { name, offset }, f.clone()));
        }
    };
    match item {
        ast::Item::Fn(f) => push(format!("{prefix}{}", name(f)), f),
        ast::Item::Impl(imp) => {
            let owner = imp
                .self_ty()
                .map_or_else(|| "<missing>".to_owned(), |t| type_name(&t));
            for assoc in imp
                .assoc_item_list()
                .into_iter()
                .flat_map(|l| l.assoc_items())
            {
                if let ast::AssocItem::Fn(f) = assoc {
                    push(format!("{prefix}{owner}::{}", name(&f)), &f);
                }
            }
        }
        ast::Item::Trait(tr) => {
            let owner = name(tr);
            for assoc in tr
                .assoc_item_list()
                .into_iter()
                .flat_map(|l| l.assoc_items())
            {
                if let ast::AssocItem::Fn(f) = assoc {
                    push(format!("{prefix}{owner}::{}", name(&f)), &f);
                }
            }
        }
        ast::Item::Module(m) => {
            if let Some(list) = m.item_list() {
                let prefix = format!("{prefix}{}::", name(m));
                for child in list.items() {
                    collect(&child, &prefix, out, seen);
                }
            }
        }
        _ => {}
    }
}

fn name(node: &impl HasName) -> String {
    node.name()
        .map_or_else(|| "<missing>".to_owned(), |n| n.text().to_string())
}

/// `Foo<T>` → `Foo`, `crate::a::Foo` → `Foo`; other types keep their (normalized) text.
fn type_name(ty: &ast::Type) -> String {
    if let ast::Type::PathType(p) = ty
        && let Some(segment) = p.path().and_then(|p| p.segment())
        && let Some(name) = segment.name_ref()
    {
        return name.text().to_string();
    }
    normalize(&ty.syntax().to_string())
}

pub(crate) enum Selection {
    Found(ast::Fn, String),
    NotFound(String),
}

/// `None` picks the first function. Otherwise an exact qualified name wins, then a unique
/// suffix match (`new` matches `Point::new` if no other `new` exists).
pub(crate) fn select(file: &ast::SourceFile, wanted: Option<&str>) -> Selection {
    let all = functions(file);
    let Some(wanted) = wanted else {
        return match all.into_iter().next() {
            Some((info, f)) => Selection::Found(f, info.name),
            None => Selection::NotFound("no function with a body in this file".into()),
        };
    };
    if let Some((info, f)) = all.iter().find(|(info, _)| info.name == wanted) {
        return Selection::Found(f.clone(), info.name.clone());
    }
    let suffix = format!("::{wanted}");
    let matches: Vec<_> = all
        .iter()
        .filter(|(info, _)| info.name.ends_with(&suffix))
        .collect();
    match matches.as_slice() {
        [(info, f)] => Selection::Found(f.clone(), info.name.clone()),
        [] => {
            let names: Vec<_> = all.iter().take(20).map(|(i, _)| i.name.as_str()).collect();
            let more = if all.len() > 20 { ", …" } else { "" };
            Selection::NotFound(format!(
                "function `{wanted}` not found; functions in this file: {}{more}",
                names.join(", ")
            ))
        }
        many => {
            let names: Vec<_> = many.iter().map(|(i, _)| i.name.as_str()).collect();
            Selection::NotFound(format!("`{wanted}` is ambiguous: {}", names.join(", ")))
        }
    }
}
