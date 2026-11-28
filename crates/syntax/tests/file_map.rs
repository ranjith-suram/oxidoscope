//! Snapshot tests: every `fixtures/file_map/*.rs` must extract without panicking, and its
//! file map must match the reviewed snapshot (`cargo insta review` after intended changes).

use oxidoscope_ir::{NodeKind, Severity, ViewKind};
use oxidoscope_syntax::analyze_file;

#[test]
fn fixtures() {
    insta::glob!("../../../fixtures/file_map", "*.rs", |path| {
        let text = std::fs::read_to_string(path).unwrap();
        let graph = analyze_file(&text, ViewKind::FileMap);
        insta::assert_snapshot!(serde_json::to_string_pretty(&graph).unwrap());
    });
}

/// R4: broken files still yield the items before and after the error, plus a warning.
#[test]
fn broken_code_keeps_items_around_the_error() {
    let text = include_str!("../../../fixtures/file_map/broken_unclosed_brace.rs");
    let graph = analyze_file(text, ViewKind::FileMap);
    let labels: Vec<_> = graph.nodes.iter().map(|n| n.label.as_str()).collect();
    assert!(labels.contains(&"Before"), "{labels:?}");
    assert!(labels.contains(&"unfinished"), "{labels:?}");
    assert!(graph.notes.iter().any(|n| n.severity == Severity::Warning));

    let text = include_str!("../../../fixtures/file_map/broken_stray_tokens.rs");
    let graph = analyze_file(text, ViewKind::FileMap);
    let labels: Vec<_> = graph.nodes.iter().map(|n| n.label.as_str()).collect();
    for expected in ["first", "SECOND", "Third"] {
        assert!(labels.contains(&expected), "missing {expected}: {labels:?}");
    }
}

/// R3: ranges are UTF-16 based and survive CRLF line endings.
#[test]
fn ranges_use_utf16_columns_and_handle_crlf() {
    let text = "const S: &str = \"🦀\"; fn after() {}\r\nstruct Next;\r\n";
    let graph = analyze_file(text, ViewKind::FileMap);

    let after = graph.nodes.iter().find(|n| n.label == "after").unwrap();
    let range = after.range.unwrap();
    // `const S: &str = "🦀"; ` is 21 chars but 22 UTF-16 units (the crab is a surrogate pair).
    assert_eq!((range.start.line, range.start.character), (0, 22));

    let next = graph
        .nodes
        .iter()
        .find(|n| n.kind == NodeKind::Struct)
        .unwrap();
    assert_eq!(next.range.unwrap().start.line, 1);
}

#[test]
fn repeated_impls_get_distinct_ids() {
    let graph = analyze_file("struct A; impl A {} impl A {}", ViewKind::FileMap);
    let ids: Vec<_> = graph.nodes.iter().map(|n| n.id.0.as_str()).collect();
    assert_eq!(ids, ["struct:A", "impl:impl A", "impl:impl A#2"]);
}
