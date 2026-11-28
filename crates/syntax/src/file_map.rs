//! V1 file map: the items of one file, with inline modules, impls and traits as groups.
//! Containment is expressed only through `Group`s, not `Contains` edges.
//!
//! S1 scope: top-level items and their associated items. Struct fields and enum variants
//! arrive in Phase 1.

use std::collections::HashMap;

use oxidoscope_ir::{
    Badge, Graph, Group, GroupId, Node, NodeId, NodeKind, Note, Severity, ViewKind,
};
use ra_ap_syntax::{
    AstNode,
    ast::{self, HasAttrs, HasModuleItem, HasName, HasVisibility},
};

use crate::line_index::LineIndex;
use crate::parse::parse;

pub fn file_map(text: &str) -> Graph {
    let parsed = parse(text);
    let mut builder = Builder {
        graph: Graph::new(ViewKind::FileMap),
        index: LineIndex::new(text),
        seen: HashMap::new(),
    };

    for item in parsed.file.items() {
        builder.item(&item, None, "");
    }

    let errors = parsed.error_count;
    if errors > 0 {
        builder.graph.notes.push(Note {
            severity: Severity::Warning,
            message: format!("{errors} syntax error(s); items around them are shown best-effort"),
        });
    }
    builder.graph
}

struct Builder<'a> {
    graph: Graph,
    index: LineIndex<'a>,
    /// Disambiguates repeated IDs, e.g. two `impl Foo` blocks.
    seen: HashMap<String, usize>,
}

impl Builder<'_> {
    fn item(&mut self, item: &ast::Item, group: Option<&GroupId>, prefix: &str) {
        let (kind, label) = match item {
            ast::Item::Fn(it) => (NodeKind::Fn, name(it)),
            ast::Item::Struct(it) => (NodeKind::Struct, name(it)),
            ast::Item::Enum(it) => (NodeKind::Enum, name(it)),
            ast::Item::Union(it) => (NodeKind::Union, name(it)),
            ast::Item::Trait(it) => (NodeKind::Trait, name(it)),
            ast::Item::Const(it) => (NodeKind::Const, name(it)),
            ast::Item::Static(it) => (NodeKind::Static, name(it)),
            ast::Item::TypeAlias(it) => (NodeKind::TypeAlias, name(it)),
            ast::Item::MacroRules(it) => (NodeKind::Macro, format!("{}!", name(it))),
            ast::Item::MacroDef(it) => (NodeKind::Macro, name(it)),
            ast::Item::MacroCall(it) => (NodeKind::Macro, macro_call_label(it)),
            ast::Item::Module(it) => (NodeKind::Module, name(it)),
            ast::Item::Impl(it) => (NodeKind::Impl, impl_label(it)),
            // Not shown in the file map.
            ast::Item::Use(_)
            | ast::Item::ExternCrate(_)
            | ast::Item::ExternBlock(_)
            | ast::Item::AsmExpr(_) => return,
        };

        let id = self.push_node(
            item.syntax(),
            kind,
            label.clone(),
            group,
            prefix,
            badges(item),
        );

        match item {
            ast::Item::Module(module) => {
                if let Some(list) = module.item_list() {
                    let child_group = self.push_group(&id, NodeKind::Module, label, group);
                    for child in list.items() {
                        self.item(&child, Some(&child_group), &id.0);
                    }
                }
            }
            ast::Item::Impl(imp) => {
                self.assoc_items(&id, NodeKind::Impl, label, group, imp.assoc_item_list())
            }
            ast::Item::Trait(tr) => {
                self.assoc_items(&id, NodeKind::Trait, label, group, tr.assoc_item_list())
            }
            _ => {}
        }
    }

    fn assoc_items(
        &mut self,
        parent: &NodeId,
        kind: NodeKind,
        label: String,
        group: Option<&GroupId>,
        list: Option<ast::AssocItemList>,
    ) {
        let Some(list) = list else { return };
        let child_group = self.push_group(parent, kind, label, group);
        for assoc in list.assoc_items() {
            let (kind, label) = match &assoc {
                ast::AssocItem::Fn(it) => (NodeKind::Fn, name(it)),
                ast::AssocItem::Const(it) => (NodeKind::Const, name(it)),
                ast::AssocItem::TypeAlias(it) => (NodeKind::TypeAlias, name(it)),
                ast::AssocItem::MacroCall(it) => (NodeKind::Macro, macro_call_label(it)),
            };
            let badges = assoc_badges(&assoc);
            self.push_node(
                assoc.syntax(),
                kind,
                label,
                Some(&child_group),
                &parent.0,
                badges,
            );
        }
    }

    fn push_node(
        &mut self,
        syntax: &ra_ap_syntax::SyntaxNode,
        kind: NodeKind,
        label: String,
        group: Option<&GroupId>,
        prefix: &str,
        badges: Vec<Badge>,
    ) -> NodeId {
        let id = self.unique_id(prefix, kind, &label);
        let span = syntax.text_range();
        self.graph.nodes.push(Node {
            id: id.clone(),
            kind,
            label,
            detail: None,
            range: Some(self.index.range(span.start().into(), span.end().into())),
            group: group.cloned(),
            badges,
        });
        id
    }

    fn push_group(
        &mut self,
        owner: &NodeId,
        kind: NodeKind,
        label: String,
        parent: Option<&GroupId>,
    ) -> GroupId {
        let id = GroupId(owner.0.clone());
        self.graph.groups.push(Group {
            id: id.clone(),
            kind: Some(kind),
            label,
            parent: parent.cloned(),
        });
        id
    }

    fn unique_id(&mut self, prefix: &str, kind: NodeKind, label: &str) -> NodeId {
        let tag = format!("{kind:?}").to_lowercase();
        let base = if prefix.is_empty() {
            format!("{tag}:{label}")
        } else {
            format!("{prefix}/{tag}:{label}")
        };
        let count = self.seen.entry(base.clone()).or_insert(0);
        *count += 1;
        NodeId(if *count == 1 {
            base
        } else {
            format!("{base}#{count}")
        })
    }
}

fn name(node: &impl HasName) -> String {
    node.name()
        .map_or_else(|| "<missing>".to_owned(), |n| n.text().to_string())
}

fn macro_call_label(call: &ast::MacroCall) -> String {
    let path = call
        .path()
        .map_or_else(|| "<missing>".to_owned(), |p| p.syntax().to_string());
    format!("{}!", normalize(&path))
}

fn impl_label(imp: &ast::Impl) -> String {
    let ty = imp.self_ty().map_or_else(
        || "<missing>".to_owned(),
        |t| normalize(&t.syntax().to_string()),
    );
    match imp.trait_() {
        Some(tr) => {
            let neg = if imp.excl_token().is_some() { "!" } else { "" };
            format!("impl {neg}{} for {ty}", normalize(&tr.syntax().to_string()))
        }
        None => format!("impl {ty}"),
    }
}

/// Collapse runs of whitespace (including newlines) to single spaces.
fn normalize(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn badges(item: &ast::Item) -> Vec<Badge> {
    let mut badges = Vec::new();
    let visibility = match item {
        ast::Item::Fn(it) => it.visibility(),
        ast::Item::Struct(it) => it.visibility(),
        ast::Item::Enum(it) => it.visibility(),
        ast::Item::Union(it) => it.visibility(),
        ast::Item::Trait(it) => it.visibility(),
        ast::Item::Const(it) => it.visibility(),
        ast::Item::Static(it) => it.visibility(),
        ast::Item::TypeAlias(it) => it.visibility(),
        ast::Item::Module(it) => it.visibility(),
        ast::Item::MacroDef(it) => it.visibility(),
        _ => None,
    };
    if visibility.is_some() {
        badges.push(Badge::Pub);
    }
    match item {
        ast::Item::Fn(it) => fn_badges(it, &mut badges),
        ast::Item::Trait(it) if it.unsafe_token().is_some() => badges.push(Badge::Unsafe),
        ast::Item::Impl(it) if it.unsafe_token().is_some() => badges.push(Badge::Unsafe),
        _ => {}
    }
    attr_badges(item.attrs(), &mut badges);
    badges
}

fn assoc_badges(item: &ast::AssocItem) -> Vec<Badge> {
    let mut badges = Vec::new();
    let visibility = match item {
        ast::AssocItem::Fn(it) => it.visibility(),
        ast::AssocItem::Const(it) => it.visibility(),
        ast::AssocItem::TypeAlias(it) => it.visibility(),
        ast::AssocItem::MacroCall(_) => None,
    };
    if visibility.is_some() {
        badges.push(Badge::Pub);
    }
    if let ast::AssocItem::Fn(it) = item {
        fn_badges(it, &mut badges);
    }
    attr_badges(item.attrs(), &mut badges);
    badges
}

fn fn_badges(f: &ast::Fn, badges: &mut Vec<Badge>) {
    if f.async_token().is_some() {
        badges.push(Badge::Async);
    }
    if f.unsafe_token().is_some() {
        badges.push(Badge::Unsafe);
    }
    if f.const_token().is_some() {
        badges.push(Badge::Const);
    }
}

/// `#[test]`, `#[tokio::test]` → Test; `#[derive(A, B)]` → Derive("A"), Derive("B").
fn attr_badges(attrs: impl Iterator<Item = ast::Attr>, badges: &mut Vec<Badge>) {
    for attr in attrs {
        let (path, token_tree) = match attr.meta() {
            Some(ast::Meta::PathMeta(m)) => (m.path(), None),
            Some(ast::Meta::TokenTreeMeta(m)) => (m.path(), m.token_tree()),
            _ => continue,
        };
        let Some(path) = path else { continue };
        let path = path.syntax().to_string();
        if path == "test" || path.ends_with("::test") {
            badges.push(Badge::Test);
        } else if path == "derive"
            && let Some(tt) = token_tree
        {
            let inner = tt.syntax().to_string();
            let inner = inner.trim_start_matches('(').trim_end_matches(')');
            badges.extend(
                inner
                    .split(',')
                    .map(normalize)
                    .filter(|d| !d.is_empty())
                    .map(Badge::Derive),
            );
        }
    }
}
