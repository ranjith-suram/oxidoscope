//! Tier S analysis: works on one file's text, including unsaved and broken code.

mod file_map;
pub mod line_index;
mod parse;

use oxidoscope_ir::{Graph, Note, Severity, ViewKind};

/// Analyze one Rust source file and build the requested view.
pub fn analyze_file(text: &str, view: ViewKind) -> Graph {
    match view {
        ViewKind::FileMap => file_map::file_map(text),
        _ => {
            let mut graph = Graph::new(view);
            graph.notes.push(Note {
                severity: Severity::Info,
                message: format!("{view:?} extraction is not implemented yet"),
            });
            graph
        }
    }
}
