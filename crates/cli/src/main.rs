//! `oxidoscope dump [--view <view>] [--fn <name>] [--format json|mermaid] <file.rs>`
//!
//! Prints a view of one file as graph IR (JSON) or Mermaid. For the flowchart view, `--fn`
//! picks the function (`name`, `Type::method`, `module::name`); `--fn '*'` charts every
//! function and prints a JSON array (or one Mermaid block per function). `--list-fns` prints
//! the selectable names.

use std::process::ExitCode;

use oxidoscope::mermaid;
use oxidoscope_ir::{Graph, Severity, ViewKind};
use oxidoscope_syntax::FlowchartOptions;

const USAGE: &str = "\
usage: oxidoscope dump [--view fileMap|flowchart|…] [--fn <name>|'*'] [--format json|mermaid] <file.rs>
       oxidoscope dump --list-fns <file.rs>";

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

#[derive(PartialEq)]
enum Format {
    Json,
    Mermaid,
}

fn run(args: Vec<String>) -> Result<(), String> {
    let mut args = args.into_iter();
    if args.next().as_deref() != Some("dump") {
        return Err(USAGE.into());
    }

    let mut view = None;
    let mut function = None;
    let mut format = Format::Json;
    let mut list = false;
    let mut path = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--view" => {
                let name = args.next().ok_or(USAGE)?;
                view = Some(
                    serde_json::from_value(serde_json::Value::String(name.clone()))
                        .map_err(|_| format!("unknown view: {name}\n{USAGE}"))?,
                );
            }
            "--fn" => function = Some(args.next().ok_or(USAGE)?),
            "--format" => {
                format = match args.next().as_deref() {
                    Some("json") => Format::Json,
                    Some("mermaid") => Format::Mermaid,
                    _ => return Err(USAGE.into()),
                }
            }
            "--list-fns" => list = true,
            _ if path.is_none() && !arg.starts_with("--") => path = Some(arg),
            _ => return Err(USAGE.into()),
        }
    }

    let path = path.ok_or(USAGE)?;
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;

    if list {
        for f in oxidoscope_syntax::list_functions(&text) {
            println!("{}", f.name);
        }
        return Ok(());
    }

    // `--fn` implies the flowchart view.
    let view = view.unwrap_or(if function.is_some() {
        ViewKind::Flowchart
    } else {
        ViewKind::FileMap
    });
    if function.is_some() && view != ViewKind::Flowchart {
        return Err("--fn only applies to --view flowchart".into());
    }

    if function.as_deref() == Some("*") {
        let graphs: Vec<Graph> =
            oxidoscope_syntax::flowchart_all(&text, &FlowchartOptions::default())
                .into_iter()
                .map(|(_, graph)| graph)
                .collect();
        return match format {
            Format::Json => print_json(&graphs),
            Format::Mermaid => {
                for graph in &graphs {
                    println!("{}", mermaid::render(graph));
                }
                Ok(())
            }
        };
    }

    let graph = match view {
        ViewKind::Flowchart => oxidoscope_syntax::flowchart(&text, function.as_deref()),
        view => oxidoscope_syntax::analyze_file(&text, view),
    };
    // A flowchart that could not select a function is an error for the CLI.
    if view == ViewKind::Flowchart && graph.nodes.is_empty() {
        let reason = graph
            .notes
            .iter()
            .find(|n| n.severity == Severity::Warning)
            .map_or("no function selected", |n| n.message.as_str());
        return Err(format!("{path}: {reason}"));
    }
    match format {
        Format::Json => print_json(&graph),
        Format::Mermaid => {
            print!("{}", mermaid::render(&graph));
            Ok(())
        }
    }
}

fn print_json(value: &impl serde::Serialize) -> Result<(), String> {
    println!(
        "{}",
        serde_json::to_string_pretty(value).map_err(|e| e.to_string())?
    );
    Ok(())
}
