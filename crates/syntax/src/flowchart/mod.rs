//! V3 function flowchart (spike S2): control flow of one function from syntax alone.
//!
//! The builder lowers the body to IR nodes and edges (see `build.rs` for the model). Collapse
//! rules are builder options; the C6 driver below rebuilds with progressively more rules
//! until the chart fits the node budget. Extraction is cheap (well under a millisecond for
//! typical functions), so rebuilding is simpler than rewriting a finished graph.
//!
//! | Rule | Where |
//! |------|-------|
//! | C1 linear runs merge into blocks of up to 4 (unbounded as a last resort) | `Builder::simple` (`Rules::merge_linear`) |
//! | C2 iterator chains as `a.iter() → map → collect` | labels, always on (`label::expr`) |
//! | C3 large `match`: shared bodies, then "+N more arms" | `Builder::match_expr` (`Rules::max_arms`) |
//! | C4 one shared `Exit`, `ErrorExit` and `Panic` | always on |
//! | C5 nesting beyond a depth collapses | `Builder::expr` (`Rules::max_depth`) |
//! | C6 node budget driver | [`ParsedFile::flowchart`] |
//! | C7 `let x = match/if` that only picks a value folds to one node | `Builder::let_stmt` (`Rules::fold_values`) |

mod build;
mod effects;
mod label;
mod select;

use oxidoscope_ir::{Graph, Note, Severity, ViewKind};

pub use select::FunctionInfo;

use crate::line_index::LineIndex;
use crate::parse::parse;

/// Collapse rules applied by one build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Rules {
    /// C1: most statements per merged block (`None`: no merging).
    pub merge_linear: Option<usize>,
    /// C7.
    pub fold_values: bool,
    /// C3: matches with more arms than this get collapsed.
    pub max_arms: Option<usize>,
    /// C5: control flow nested this deep or deeper becomes one node.
    pub max_depth: Option<usize>,
}

/// C6: rule sets tried in order until the chart fits the budget.
const LEVELS: [(Rules, &str); 7] = [
    (Rules::NONE, ""),
    (
        Rules {
            merge_linear: Some(4),
            ..Rules::NONE
        },
        "C1",
    ),
    (
        Rules {
            merge_linear: Some(4),
            fold_values: true,
            ..Rules::NONE
        },
        "C1, C7",
    ),
    (
        Rules {
            merge_linear: Some(4),
            fold_values: true,
            max_arms: Some(8),
            max_depth: None,
        },
        "C1, C7, C3",
    ),
    (
        Rules {
            merge_linear: Some(4),
            fold_values: true,
            max_arms: Some(8),
            max_depth: Some(4),
        },
        "C1, C7, C3, C5 (depth 4)",
    ),
    (
        Rules {
            merge_linear: Some(4),
            fold_values: true,
            max_arms: Some(8),
            max_depth: Some(2),
        },
        "C1, C7, C3, C5 (depth 2)",
    ),
    (
        Rules {
            merge_linear: Some(usize::MAX),
            fold_values: true,
            max_arms: Some(8),
            max_depth: Some(2),
        },
        "C1 (unbounded), C7, C3, C5 (depth 2)",
    ),
];

impl Rules {
    const NONE: Self = Self {
        merge_linear: None,
        fold_values: false,
        max_arms: None,
        max_depth: None,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlowchartOptions {
    /// C6: target number of visible nodes. `None` disables collapsing altogether.
    pub budget: Option<usize>,
}

impl Default for FlowchartOptions {
    fn default() -> Self {
        Self { budget: Some(25) }
    }
}

/// One parsed file, ready to chart any of its functions without parsing again (the preview
/// re-charts on every caret move, but re-parses only on edits).
pub struct ParsedFile<'a> {
    text: &'a str,
    parsed: crate::parse::Parsed,
    index: LineIndex<'a>,
}

impl<'a> ParsedFile<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            parsed: parse(text),
            index: LineIndex::new(text),
        }
    }

    /// Every function with a body, in source order, named for [`ParsedFile::flowchart`].
    pub fn functions(&self) -> Vec<FunctionInfo> {
        select::functions(&self.parsed.file)
            .into_iter()
            .map(|(info, _)| info)
            .collect()
    }

    /// See [`flowchart`] for how `function` is matched.
    pub fn flowchart(&self, function: Option<&str>, options: &FlowchartOptions) -> Graph {
        match select::select(&self.parsed.file, function) {
            select::Selection::Found(f, name) => self.chart(&f, &name, options),
            select::Selection::NotFound(message) => {
                let mut graph = Graph::new(ViewKind::Flowchart);
                graph.notes.push(Note {
                    severity: Severity::Warning,
                    message,
                });
                graph
            }
        }
    }

    /// Every function's flowchart, in the order of [`ParsedFile::functions`].
    pub fn flowchart_all(&self, options: &FlowchartOptions) -> Vec<(FunctionInfo, Graph)> {
        select::functions(&self.parsed.file)
            .into_iter()
            .map(|(info, f)| {
                let graph = self.chart(&f, &info.name, options);
                (info, graph)
            })
            .collect()
    }

    fn chart(&self, f: &ra_ap_syntax::ast::Fn, name: &str, options: &FlowchartOptions) -> Graph {
        chart(
            self.text,
            &self.index,
            f,
            name,
            self.parsed.error_count,
            options,
        )
    }
}

/// Every function with a body in the file, in source order, named for [`flowchart`].
pub fn list_functions(text: &str) -> Vec<FunctionInfo> {
    ParsedFile::new(text).functions()
}

/// Flowchart of one function with default options. `function` is a name from
/// [`list_functions`], or a unique suffix of one (`new` for `Point::new`); `None` charts the
/// first function. A missing or ambiguous name yields an empty graph with a warning note.
pub fn flowchart(text: &str, function: Option<&str>) -> Graph {
    flowchart_with(text, function, &FlowchartOptions::default())
}

pub fn flowchart_with(text: &str, function: Option<&str>, options: &FlowchartOptions) -> Graph {
    ParsedFile::new(text).flowchart(function, options)
}

/// Flowcharts of every function in the file, parsing it once. Same order and names as
/// [`list_functions`].
pub fn flowchart_all(text: &str, options: &FlowchartOptions) -> Vec<(FunctionInfo, Graph)> {
    ParsedFile::new(text).flowchart_all(options)
}

fn chart(
    text: &str,
    index: &LineIndex<'_>,
    f: &ra_ap_syntax::ast::Fn,
    name: &str,
    error_count: usize,
    options: &FlowchartOptions,
) -> Graph {
    let levels: &[(Rules, &str)] = if options.budget.is_some() {
        &LEVELS
    } else {
        &LEVELS[..1]
    };
    let budget = options.budget.unwrap_or(usize::MAX);
    let mut graph = Graph::new(ViewKind::Flowchart);
    let mut applied = "";
    let mut raw_nodes = 0;
    for (i, (rules, names)) in levels.iter().enumerate() {
        graph = build::Builder::new(text, index, *rules, name).function(f);
        if i == 0 {
            raw_nodes = graph.nodes.len();
        }
        applied = names;
        if graph.nodes.len() <= budget {
            break;
        }
    }

    if !applied.is_empty() {
        graph.notes.push(Note {
            severity: Severity::Info,
            message: format!(
                "collapsed {raw_nodes} → {} nodes ({applied})",
                graph.nodes.len()
            ),
        });
    }
    if graph.nodes.len() > budget {
        graph.notes.push(Note {
            severity: Severity::Info,
            message: format!(
                "{} nodes after every collapse rule (budget {budget})",
                graph.nodes.len()
            ),
        });
    }
    if error_count > 0 {
        graph.notes.push(Note {
            severity: Severity::Warning,
            message: format!(
                "{error_count} syntax error(s) in this file; the chart is best-effort"
            ),
        });
    }
    graph
}
