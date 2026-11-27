//! Tier S analysis: works on one file's text, including unsaved and broken code.
//!
//! The extractors are placeholders until spikes S1 (parser) and S2 (flowchart) land.

use oxidoscope_ir::{Graph, Note, Severity, ViewKind};

/// Analyze one Rust source file and build the requested view.
pub fn analyze_file(text: &str, view: ViewKind) -> Graph {
    let mut graph = Graph::new(view);
    graph.notes.push(Note {
        severity: Severity::Info,
        message: format!(
            "{view:?} extraction is not implemented yet ({} bytes received)",
            text.len()
        ),
    });
    graph
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_returns_requested_view() {
        let graph = analyze_file("fn main() {}", ViewKind::FileMap);
        assert_eq!(graph.view, ViewKind::FileMap);
        assert_eq!(graph.notes.len(), 1);
    }
}
