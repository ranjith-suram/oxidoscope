//! `cargo xtask <command>`: build steps that span Rust, the UI and the IDE shells.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const USAGE: &str = "\
usage: cargo xtask <command>

commands:
  build-wasm   build oxidoscope-wasm for wasm32 and run wasm-bindgen into ui/src/wasm/pkg
  gen-types    generate TypeScript and Kotlin IR types (not implemented yet)";

fn main() -> ExitCode {
    let result = match std::env::args().nth(1).as_deref() {
        Some("build-wasm") => build_wasm(),
        Some("gen-types") => {
            Err("gen-types: not implemented yet (typeshare, see docs/03-architecture.md)".into())
        }
        _ => Err(USAGE.into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn run(cmd: &mut Command) -> Result<(), String> {
    let status = cmd.status().map_err(|e| format!("{cmd:?}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{cmd:?} failed: {status}"))
    }
}

fn build_wasm() -> Result<(), String> {
    let root = repo_root();
    run(Command::new(env!("CARGO")).current_dir(&root).args([
        "build",
        "-p",
        "oxidoscope-wasm",
        "--target",
        "wasm32-unknown-unknown",
        "--profile",
        "release-wasm",
    ]))
    .map_err(|e| format!("{e}\nhint: rustup target add wasm32-unknown-unknown"))?;

    let wasm = root.join("target/wasm32-unknown-unknown/release-wasm/oxidoscope_wasm.wasm");
    let out = root.join("ui/src/wasm/pkg");
    run(Command::new("wasm-bindgen")
        .arg(&wasm)
        .args(["--target", "web", "--out-dir"])
        .arg(&out))
    .map_err(|e| {
        format!(
            "{e}\nhint: cargo install wasm-bindgen-cli (version must match the wasm-bindgen crate)"
        )
    })?;

    println!("wrote {}", out.display());
    Ok(())
}
