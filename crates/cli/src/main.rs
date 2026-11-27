//! `oxidoscope dump [--view <view>] <file.rs>` prints the graph IR as JSON.
//!
//! Mermaid and DOT output arrive with spike S2.

use std::process::ExitCode;

use oxidoscope_ir::ViewKind;

const USAGE: &str =
    "usage: oxidoscope dump [--view fileMap|typeGraph|flowchart|callGraph] <file.rs>";

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Result<(), String> {
    let mut args = args.into_iter();
    if args.next().as_deref() != Some("dump") {
        return Err(USAGE.into());
    }

    let mut view = ViewKind::FileMap;
    let mut path = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--view" => {
                let name = args.next().ok_or(USAGE)?;
                view = serde_json::from_value(serde_json::Value::String(name.clone()))
                    .map_err(|_| format!("unknown view: {name}\n{USAGE}"))?;
            }
            _ if path.is_none() => path = Some(arg),
            _ => return Err(USAGE.into()),
        }
    }

    let path = path.ok_or(USAGE)?;
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
    let graph = oxidoscope_syntax::analyze_file(&text, view);
    println!(
        "{}",
        serde_json::to_string_pretty(&graph).map_err(|e| e.to_string())?
    );
    Ok(())
}
