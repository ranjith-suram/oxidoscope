//! Graph IR: the contract between analysis backends and everything that renders.
//!
//! Every backend (syntax, semantic, compiler) emits a [`Graph`]; the preview UI and the
//! exporters consume only this. See `docs/03-architecture.md`, section "Graph IR".

use serde::{Deserialize, Serialize};

/// Bumped on any breaking change to the serialized form.
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Graph {
    pub schema_version: u32,
    pub view: ViewKind,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    /// Nesting: module ⊃ items, impl ⊃ methods, loop ⊃ body.
    pub groups: Vec<Group>,
    /// Notes for the user, e.g. "macro-generated items not shown (syntax tier)".
    pub notes: Vec<Note>,
}

impl Graph {
    pub fn new(view: ViewKind) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            view,
            nodes: Vec::new(),
            edges: Vec::new(),
            groups: Vec::new(),
            notes: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ViewKind {
    FileMap,
    TypeGraph,
    Flowchart,
    CallGraph,
    ModuleGraph,
}

/// Stable across edits where possible: path-based (`fn:load_config/if:0`), not index-based.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NodeId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GroupId(pub String);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    pub id: NodeId,
    pub kind: NodeKind,
    pub label: String,
    /// Signature, field type, condition text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<Range>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<GroupId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub badges: Vec<Badge>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NodeKind {
    // Items
    Module,
    Struct,
    Enum,
    Union,
    Trait,
    Impl,
    Fn,
    Const,
    Static,
    TypeAlias,
    Macro,
    Field,
    Variant,
    // Flowchart
    Entry,
    Exit,
    Stmt,
    Branch,
    Loop,
    MatchArm,
    Await,
    ErrorExit,
    Panic,
    UnsafeBlock,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind", content = "value")]
pub enum Badge {
    Pub,
    Async,
    Unsafe,
    Const,
    Test,
    Derive(String),
    /// Flowchart: the statement may panic (`unwrap`, `expect`, `assert!`, `panic!`, …).
    Panic,
    /// Flowchart: the statement awaits.
    Await,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Edge {
    pub from: NodeId,
    pub to: NodeId,
    pub kind: EdgeKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EdgeKind {
    Contains,
    Implements,
    FieldType,
    Derives,
    Bound,
    Uses,
    ReExports,
    Calls,
    ControlFlow,
    ErrorFlow,
    LoopBack,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub id: GroupId,
    /// What the group stands for: `Module`, `Impl`, `Trait` (file map), `Loop`,
    /// `UnsafeBlock` (flowchart).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<NodeKind>,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<GroupId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub severity: Severity,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    Info,
    Warning,
}

/// LSP-style position: zero-based line and UTF-16 column, which is what both VS Code and
/// JetBrains documents use. The core converts from byte offsets once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    pub line: u32,
    pub character: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Range {
    pub start: Position,
    pub end: Position,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graph_round_trips_through_json() {
        let mut graph = Graph::new(ViewKind::Flowchart);
        graph.nodes.push(Node {
            id: NodeId("fn:main/entry".into()),
            kind: NodeKind::Entry,
            label: "main".into(),
            detail: None,
            range: Some(Range {
                start: Position {
                    line: 0,
                    character: 0,
                },
                end: Position {
                    line: 0,
                    character: 9,
                },
            }),
            group: None,
            badges: vec![Badge::Pub, Badge::Derive("Debug".into())],
        });

        let json = serde_json::to_string(&graph).unwrap();
        assert!(json.contains(r#""schemaVersion":1"#));
        assert!(json.contains(r#""kind":"entry""#));
        assert_eq!(serde_json::from_str::<Graph>(&json).unwrap(), graph);
    }
}
