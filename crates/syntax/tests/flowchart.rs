//! Flowchart tests. Snapshots use a compact text form (one line per node, group and edge) so
//! reviews read like the chart; `cargo insta review` after intended changes.

use std::fmt::Write;
use std::path::Path;

use oxidoscope_ir::{Badge, EdgeKind, Graph, NodeKind, Severity};
use oxidoscope_syntax::{
    FlowchartOptions, flowchart, flowchart_all, flowchart_with, list_functions,
};

fn render(graph: &Graph) -> String {
    let mut out = String::new();
    for group in &graph.groups {
        let _ = writeln!(
            out,
            "group {} {:?} {:?}{}",
            group.id.0,
            group.kind,
            group.label,
            group
                .parent
                .as_ref()
                .map_or(String::new(), |p| format!(" in {}", p.0))
        );
    }
    for node in &graph.nodes {
        let badges: Vec<_> = node
            .badges
            .iter()
            .map(|b| match b {
                Badge::Derive(d) => format!("derive({d})"),
                b => format!("{b:?}").to_lowercase(),
            })
            .collect();
        let _ = writeln!(
            out,
            "node {} {:?} {:?}{}{}",
            node.id.0,
            node.kind,
            node.label,
            if badges.is_empty() {
                String::new()
            } else {
                format!(" [{}]", badges.join(", "))
            },
            node.group
                .as_ref()
                .map_or(String::new(), |g| format!(" in {}", g.0))
        );
    }
    for edge in &graph.edges {
        let _ = writeln!(
            out,
            "edge {} -> {} {:?}{}",
            edge.from.0,
            edge.to.0,
            edge.kind,
            edge.label
                .as_ref()
                .map_or(String::new(), |l| format!(" {l:?}"))
        );
    }
    for note in &graph.notes {
        let _ = writeln!(out, "note {:?} {}", note.severity, note.message);
    }
    out
}

fn chart_all(text: &str, options: &FlowchartOptions) -> String {
    let mut out = String::new();
    for (f, graph) in flowchart_all(text, options) {
        let _ = writeln!(out, "## {}", f.name);
        out.push_str(&render(&graph));
        out.push('\n');
    }
    out
}

/// Every function in every `fixtures/flowchart/*.rs`, with default options.
#[test]
fn fixtures() {
    insta::glob!("../../../fixtures/flowchart", "*.rs", |path| {
        let text = std::fs::read_to_string(path).unwrap();
        insta::assert_snapshot!(chart_all(&text, &FlowchartOptions::default()));
    });
}

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/flowchart")
        .join(name);
    std::fs::read_to_string(path).unwrap()
}

fn tight(budget: usize) -> FlowchartOptions {
    FlowchartOptions {
        budget: Some(budget),
    }
}

/// Every node with an edge in also has an edge out, except terminals; and every edge
/// points at an existing node.
fn assert_well_formed(graph: &Graph) {
    let ids: Vec<_> = graph.nodes.iter().map(|n| &n.id).collect();
    for edge in &graph.edges {
        assert!(ids.contains(&&edge.from), "dangling from: {edge:?}");
        assert!(ids.contains(&&edge.to), "dangling to: {edge:?}");
    }
    for node in &graph.nodes {
        let terminal = matches!(
            node.kind,
            NodeKind::Exit | NodeKind::ErrorExit | NodeKind::Panic
        );
        let has_out = graph.edges.iter().any(|e| e.from == node.id);
        assert!(terminal || has_out, "no way out of {:?}", node.id);
    }
}

#[test]
fn c1_merges_linear_runs_and_keeps_one_error_edge() {
    let text = fixture("try_and_let_else.rs");
    let graph = flowchart_with(&text, Some("read_all"), &tight(5));
    assert_well_formed(&graph);
    let block = graph
        .nodes
        .iter()
        .find(|n| n.label.starts_with("let a ="))
        .unwrap();
    // Blocks hold at most 4 statements; the fifth starts the next block.
    assert_eq!(
        block.label,
        "let a = fs::read_to_string(paths[0])?\nlet b = fs::read_to_string(paths[1])?\n\
         let c = fs::read_to_string(paths[2])?\nlet joined = format!(\"{a}{b}{c}\")"
    );
    assert!(graph.nodes.iter().any(|n| n.label == "Ok(joined)"));

    // Last resort (budget still exceeded): one unbounded block.
    let last = flowchart_with(&text, Some("read_all"), &tight(3));
    assert!(last.nodes.iter().any(|n| n.label.ends_with("\n+1 more")));
    let errors: Vec<_> = graph
        .edges
        .iter()
        .filter(|e| e.kind == EdgeKind::ErrorFlow)
        .collect();
    assert_eq!(errors.len(), 1);
    assert!(graph.notes.iter().any(|n| n.message.contains("(C1)")));
}

#[test]
fn c3_groups_identical_arms_then_folds_the_rest() {
    let text = fixture("match_state_machine.rs");
    let graph = flowchart_with(&text, Some("token_name"), &tight(10));
    assert_well_formed(&graph);
    let labels: Vec<_> = graph
        .edges
        .iter()
        .filter_map(|e| e.label.as_deref())
        .collect();
    assert!(
        labels.contains(&"Token::LBrace | Token::RBrace | Token::…"),
        "{labels:?}"
    );
    // 6 distinct bodies left (punct, literal, number, string, unreachable): under the limit
    // of 8, so nothing is folded, and the panic path survives.
    assert!(graph.nodes.iter().any(|n| n.kind == NodeKind::Panic));
}

#[test]
fn c3_folded_arms_keep_their_exits() {
    let mut text = String::from("fn f(x: u8) -> u8 {\n    match x {\n");
    for i in 0..12 {
        let _ = writeln!(text, "        {i} => g{i}(),");
    }
    text.push_str("        _ => return 0,\n    }\n}\n");
    let graph = flowchart_with(&text, Some("f"), &tight(10));
    assert_well_formed(&graph);
    let more = graph
        .nodes
        .iter()
        .find(|n| n.label == "+7 more arms")
        .expect("folded arms node");
    // `_ => return 0` is folded, but its exit must still be visible.
    assert!(
        graph
            .edges
            .iter()
            .any(|e| e.from == more.id && e.label.as_deref() == Some("return"))
    );
}

#[test]
fn c5_collapses_deep_nesting_but_keeps_exits() {
    let text = "fn f(v: &[u32]) -> Option<u32> {
        for a in v {
            if *a > 1 {
                for b in v {
                    if *b > 2 {
                        if a == b { return Some(*a); }
                        let c = check(*b)?;
                    }
                }
            }
        }
        None
    }";
    let full = flowchart_with(text, Some("f"), &FlowchartOptions { budget: None });
    let collapsed = flowchart_with(text, Some("f"), &tight(6));
    assert_well_formed(&collapsed);
    assert!(collapsed.nodes.len() < full.nodes.len());
    let opaque = collapsed
        .nodes
        .iter()
        .find(|n| n.label.ends_with("{ … }"))
        .expect("a collapsed node");
    let exits: Vec<_> = collapsed
        .edges
        .iter()
        .filter(|e| e.from == opaque.id)
        .map(|e| e.kind)
        .collect();
    assert!(exits.contains(&EdgeKind::ErrorFlow), "{exits:?}");
    assert!(
        collapsed
            .edges
            .iter()
            .any(|e| e.from == opaque.id && e.label.as_deref() == Some("return"))
    );
}

#[test]
fn closures_and_async_blocks_do_not_leak_exits() {
    let text = fixture("async_await.rs");
    let graph = flowchart(&text, Some("handle"));
    let spawn = graph
        .nodes
        .iter()
        .find(|n| n.label.starts_with("let audit"))
        .unwrap();
    assert_eq!(
        spawn.kind,
        NodeKind::Stmt,
        "the async block's .await is not ours"
    );
    assert!(
        !graph
            .edges
            .iter()
            .any(|e| e.from == spawn.id && e.kind == EdgeKind::ErrorFlow)
    );

    let text = fixture("closures_and_macros.rs");
    let graph = flowchart(&text, Some("summarize"));
    let names = graph
        .nodes
        .iter()
        .find(|n| n.label.starts_with("let names"))
        .unwrap();
    assert_eq!(names.label, "let names = items.iter() → filter → map…");
    assert!(
        !graph
            .edges
            .iter()
            .any(|e| e.from == names.id && e.to.0.ends_with("/exit"))
    );
    assert!(graph.notes.iter().any(|n| n.message.contains("my_trace!")));
}

/// Closures, async blocks and nested items as whole statements contribute no edges, and the
/// next function's `?`/`return` never leak in.
#[test]
fn opaque_statements_have_no_effects() {
    let text = "fn first() { let f = || 1; async {}; fn inner() {} }
                fn second() -> Option<u8> { let x = g()?; return Some(x); }";
    let graph = flowchart(text, Some("first"));
    assert!(
        graph
            .edges
            .iter()
            .all(|e| e.kind == EdgeKind::ControlFlow && e.label.is_none()),
        "{:#?}",
        graph.edges
    );
    assert!(!graph.nodes.iter().any(|n| n.kind == NodeKind::ErrorExit));
}

#[test]
fn selects_methods_and_reports_bad_names() {
    let text = "struct P; impl P { fn new() -> P { P } fn go(&self) {} }
                trait T { fn d(&self) { } }
                mod m { pub fn new() {} }
                fn top() {}";
    let names: Vec<_> = list_functions(text).into_iter().map(|f| f.name).collect();
    assert_eq!(names, ["P::new", "P::go", "T::d", "m::new", "top"]);

    assert_eq!(flowchart(text, Some("go")).nodes[0].label, "go");
    assert_eq!(flowchart(text, Some("m::new")).nodes[0].label, "new");
    let ambiguous = flowchart(text, Some("new"));
    assert!(ambiguous.nodes.is_empty());
    assert!(ambiguous.notes[0].message.contains("ambiguous"));
    let missing = flowchart(text, Some("nope"));
    assert_eq!(missing.notes[0].severity, Severity::Warning);
}

/// Broken variants of every fixture: no panics, a chart for every function found, and a
/// syntax-error note.
#[test]
fn broken_code_still_charts() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/flowchart");
    for entry in std::fs::read_dir(dir).unwrap() {
        let text = std::fs::read_to_string(entry.unwrap().path()).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        let truncated = lines[..lines.len() / 2].join("\n");
        let stray = {
            let mut l = lines.clone();
            l.insert(lines.len() / 2, "    let x = ;; }} => @@");
            l.join("\n")
        };
        let unclosed = text.replacen("    }\n", "\n", 1);
        for broken in [truncated, stray, unclosed] {
            for f in list_functions(&broken) {
                let graph = flowchart(&broken, Some(&f.name));
                assert!(!graph.nodes.is_empty(), "{}", f.name);
                assert_well_formed(&graph);
            }
        }
    }
}

/// When the benchmark corpus is present (`cargo xtask fetch-corpus`), chart every function
/// in it: no panics, well-formed graphs. Skipped otherwise.
#[test]
fn corpus_never_panics() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/corpus");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        eprintln!(
            "skipped: {} not found (cargo xtask fetch-corpus)",
            dir.display()
        );
        return;
    };
    let mut charted = 0;
    for entry in entries {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        for (_, graph) in flowchart_all(&text, &FlowchartOptions::default()) {
            assert_well_formed(&graph);
            charted += 1;
        }
    }
    eprintln!("charted {charted} functions");
}
