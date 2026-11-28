//! Mermaid `flowchart` output for any graph IR, used for review on GitHub (S2) and for
//! exporting. Groups become nested subgraphs; shapes and styles follow node and edge kinds.

use std::collections::HashMap;
use std::fmt::Write;

use oxidoscope_ir::{EdgeKind, Graph, GroupId, NodeKind};

pub fn render(graph: &Graph) -> String {
    let mut out = String::from("flowchart TD\n");
    let ids: HashMap<&str, String> = graph
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.0.as_str(), format!("n{i}")))
        .collect();
    let group_ids: HashMap<&GroupId, String> = graph
        .groups
        .iter()
        .enumerate()
        .map(|(i, g)| (&g.id, format!("g{i}")))
        .collect();

    // Groups whose parent is `parent`, and nodes directly in `parent`, recursively.
    fn emit(
        out: &mut String,
        graph: &Graph,
        parent: Option<&GroupId>,
        indent: usize,
        ids: &HashMap<&str, String>,
        group_ids: &HashMap<&GroupId, String>,
    ) {
        let pad = "    ".repeat(indent);
        for node in graph.nodes.iter().filter(|n| n.group.as_ref() == parent) {
            let (open, close) = shape(node.kind);
            let mut text = escape(&node.label);
            if node.badges.contains(&oxidoscope_ir::Badge::Panic) {
                text.push_str(" ⚠");
            }
            let _ = writeln!(
                out,
                "{pad}{}{open}\"{text}\"{close}",
                ids[node.id.0.as_str()]
            );
        }
        for group in graph.groups.iter().filter(|g| g.parent.as_ref() == parent) {
            let _ = writeln!(
                out,
                "{pad}subgraph {}[\"{}\"]",
                group_ids[&group.id],
                escape(&group.label)
            );
            emit(out, graph, Some(&group.id), indent + 1, ids, group_ids);
            let _ = writeln!(out, "{pad}end");
        }
    }
    emit(&mut out, graph, None, 1, &ids, &group_ids);

    let mut error_links = Vec::new();
    let mut back_links = Vec::new();
    // `linkStyle` indices count emitted links only.
    let mut i = 0;
    for edge in &graph.edges {
        let (Some(from), Some(to)) = (ids.get(edge.from.0.as_str()), ids.get(edge.to.0.as_str()))
        else {
            continue;
        };
        let arrow = match edge.kind {
            EdgeKind::ErrorFlow => {
                error_links.push(i);
                "-.->"
            }
            EdgeKind::LoopBack => {
                back_links.push(i);
                "-.->"
            }
            _ => "-->",
        };
        match &edge.label {
            Some(label) => {
                let _ = writeln!(out, "    {from} {arrow}|\"{}\"| {to}", escape(label));
            }
            None => {
                let _ = writeln!(out, "    {from} {arrow} {to}");
            }
        }
        i += 1;
    }

    let classes = [
        (
            "terminal",
            "fill:#e8f0fe,stroke:#4a6fa5",
            &[NodeKind::Entry, NodeKind::Exit][..],
        ),
        (
            "error",
            "fill:#fde8e8,stroke:#c0392b,color:#7b1d1d",
            &[NodeKind::ErrorExit, NodeKind::Panic][..],
        ),
        (
            "await",
            "fill:#eef7ee,stroke:#3c8d40",
            &[NodeKind::Await][..],
        ),
    ];
    for (name, style, kinds) in classes {
        let members: Vec<&str> = graph
            .nodes
            .iter()
            .filter(|n| kinds.contains(&n.kind))
            .map(|n| ids[n.id.0.as_str()].as_str())
            .collect();
        if !members.is_empty() {
            let _ = writeln!(out, "    classDef {name} {style}");
            let _ = writeln!(out, "    class {} {name}", members.join(","));
        }
    }
    let unsafe_groups: Vec<&str> = graph
        .groups
        .iter()
        .filter(|g| g.kind == Some(NodeKind::UnsafeBlock))
        .map(|g| group_ids[&g.id].as_str())
        .collect();
    if !unsafe_groups.is_empty() {
        let _ = writeln!(out, "    classDef unsafe fill:#fff4e5,stroke:#d68910");
        let _ = writeln!(out, "    class {} unsafe", unsafe_groups.join(","));
    }
    if !error_links.is_empty() {
        let _ = writeln!(
            out,
            "    linkStyle {} stroke:#c0392b,color:#c0392b",
            join(&error_links)
        );
    }
    if !back_links.is_empty() {
        let _ = writeln!(out, "    linkStyle {} stroke:#7f8c8d", join(&back_links));
    }
    out
}

fn join(indices: &[usize]) -> String {
    indices
        .iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

fn shape(kind: NodeKind) -> (&'static str, &'static str) {
    match kind {
        NodeKind::Entry | NodeKind::Exit | NodeKind::ErrorExit | NodeKind::Panic => ("([", "])"),
        NodeKind::Branch => ("{", "}"),
        NodeKind::Loop => ("[[", "]]"),
        NodeKind::Await => ("[/", "/]"),
        _ => ("[", "]"),
    }
}

/// Mermaid quoted-label escaping: entity codes for characters that break the syntax, and
/// `<br/>` for line breaks.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '"' => out.push_str("#quot;"),
            '<' => out.push_str("#lt;"),
            '>' => out.push_str("#gt;"),
            '#' => out.push_str("#35;"),
            '|' => out.push_str("#124;"),
            '`' => out.push_str("#96;"),
            '\n' => out.push_str("<br/>"),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_characters_that_break_mermaid() {
        assert_eq!(
            escape("a \"b\" <T> | #x\nnext"),
            "a #quot;b#quot; #lt;T#gt; #124; #35;x<br/>next"
        );
    }
}
