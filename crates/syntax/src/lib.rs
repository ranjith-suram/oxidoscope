//! Tier S analysis: works on one file's text, including unsaved and broken code.

mod file_map;
mod flowchart;
pub mod line_index;
mod parse;

use oxidoscope_ir::{Graph, Note, Severity, ViewKind};

pub use flowchart::{
    FlowchartOptions, FunctionInfo, ParsedFile, flowchart, flowchart_all, flowchart_with,
    list_functions,
};

/// Analyze one Rust source file and build the requested view. For `Flowchart` this charts
/// the first function; use [`flowchart`] to pick one.
pub fn analyze_file(text: &str, view: ViewKind) -> Graph {
    match view {
        ViewKind::FileMap => file_map::file_map(text),
        ViewKind::Flowchart => flowchart(text, None),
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
