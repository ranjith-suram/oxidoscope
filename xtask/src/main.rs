//! `cargo xtask <command>`: build steps that span Rust, the UI and the IDE shells.

mod bench_browser;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

const USAGE: &str = "\
usage: cargo xtask <command>

commands:
  build-wasm     build oxidoscope-wasm for wasm32, run wasm-bindgen (and wasm-opt if installed)
                 into ui/src/wasm/pkg, and print module sizes
  fetch-corpus   download the S1 benchmark corpus (fixtures/s1-corpus.toml) into target/corpus
  bench-syntax   native parse+extract timings over target/corpus (release build)
  bench-browser  run ui/bench.html in headless Chrome (CHROME=... to choose a binary)
  bench-vscode   run ui/bench.html in a VS Code webview (VSCODE=... to choose a binary)
  gen-types      generate TypeScript and Kotlin IR types (not implemented yet)";

fn main() -> ExitCode {
    let result = match std::env::args().nth(1).as_deref() {
        Some("build-wasm") => build_wasm(),
        Some("fetch-corpus") => fetch_corpus(),
        Some("bench-syntax") => bench_syntax(),
        Some("bench-browser") => bench_browser::run(&repo_root()),
        Some("bench-vscode") => bench_browser::run_vscode(&repo_root()),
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

fn has_tool(name: &str) -> bool {
    Command::new(name)
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

// ---------------------------------------------------------------------------------------------
// build-wasm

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

    let raw = root.join("target/wasm32-unknown-unknown/release-wasm/oxidoscope_wasm.wasm");
    let out = root.join("ui/src/wasm/pkg");
    run(Command::new("wasm-bindgen")
        .arg(&raw)
        .args(["--target", "web", "--out-dir"])
        .arg(&out))
    .map_err(|e| {
        format!(
            "{e}\nhint: cargo install wasm-bindgen-cli (version must match the wasm-bindgen crate)"
        )
    })?;

    let module = out.join("oxidoscope_wasm_bg.wasm");
    let bindgen_size = file_size(&module)?;
    if has_tool("wasm-opt") {
        let level = std::env::var("WASM_OPT_LEVEL").unwrap_or_else(|_| "-O3".to_owned());
        run(Command::new("wasm-opt")
            .arg(&level)
            // Features rustc enables by default for wasm32-unknown-unknown.
            .args([
                "--enable-bulk-memory",
                "--enable-nontrapping-float-to-int",
                "--enable-sign-ext",
                "--enable-mutable-globals",
                "--enable-reference-types",
                "--enable-multivalue",
            ])
            .arg(&module)
            .arg("-o")
            .arg(&module))?;
    } else {
        println!("note: wasm-opt not found, skipping (cargo install wasm-opt)");
    }

    println!("wrote {}", out.display());
    println!("sizes (bytes):");
    println!("  rustc output       {:>9}", file_size(&raw)?);
    println!("  after wasm-bindgen {:>9}", bindgen_size);
    println!("  shipped module     {:>9}", file_size(&module)?);
    if let Some(gz) = compressed_size("gzip", &["-9", "-c"], &module) {
        println!("  shipped, gzip -9   {gz:>9}");
    }
    if let Some(br) = compressed_size("brotli", &["-q", "11", "-c"], &module) {
        println!("  shipped, brotli    {br:>9}");
    }
    println!(
        "  JS glue            {:>9}",
        file_size(&out.join("oxidoscope_wasm.js"))?
    );
    Ok(())
}

fn file_size(path: &Path) -> Result<u64, String> {
    fs::metadata(path)
        .map(|m| m.len())
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn compressed_size(tool: &str, args: &[&str], path: &Path) -> Option<usize> {
    let output = Command::new(tool).args(args).arg(path).output().ok()?;
    output.status.success().then_some(output.stdout.len())
}

// ---------------------------------------------------------------------------------------------
// fetch-corpus

struct CorpusFile {
    name: String,
    krate: String,
    version: String,
    path: String,
}

fn fetch_corpus() -> Result<(), String> {
    let root = repo_root();
    let manifest = root.join("fixtures/s1-corpus.toml");
    let files = parse_corpus(&fs::read_to_string(&manifest).map_err(|e| format!("{e}"))?)?;
    let corpus = root.join("target/corpus");
    let crates = corpus.join("crates");
    fs::create_dir_all(&crates).map_err(|e| e.to_string())?;

    let wanted: BTreeSet<_> = files
        .iter()
        .map(|f| (f.krate.clone(), f.version.clone()))
        .collect();
    for (krate, version) in wanted {
        let dir = crates.join(format!("{krate}-{version}"));
        if dir.exists() {
            continue;
        }
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let url = format!("https://static.crates.io/crates/{krate}/{krate}-{version}.crate");
        println!("downloading {url}");
        let archive = dir.with_extension("crate");
        run(Command::new("curl")
            .args(["--fail", "--silent", "--show-error", "--location", "-o"])
            .arg(&archive)
            .arg(&url))?;
        run(Command::new("tar")
            .arg("-xzf")
            .arg(&archive)
            .arg("-C")
            .arg(&dir)
            .arg("--strip-components=1"))?;
        fs::remove_file(&archive).map_err(|e| e.to_string())?;
    }

    for file in &files {
        let source = crates
            .join(format!("{}-{}", file.krate, file.version))
            .join(&file.path);
        let target = corpus.join(format!("{}.rs", file.name));
        fs::copy(&source, &target).map_err(|e| format!("{}: {e}", source.display()))?;
        println!("  {:<14} {}", file.name, describe(&target)?);
    }

    let medium = fs::read_to_string(corpus.join("medium.rs")).map_err(|e| e.to_string())?;
    for (name, text) in broken_variants(&medium) {
        let target = corpus.join(format!("{name}.rs"));
        fs::write(&target, text).map_err(|e| e.to_string())?;
        println!("  {:<14} {}", name, describe(&target)?);
    }
    Ok(())
}

fn describe(path: &Path) -> Result<String, String> {
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    Ok(format!(
        "{} lines, {} bytes",
        text.lines().count(),
        text.len()
    ))
}

/// Restricted TOML: `[[file]]` tables of `key = "value"` lines; `#` comments.
fn parse_corpus(text: &str) -> Result<Vec<CorpusFile>, String> {
    let mut tables: Vec<Vec<(String, String)>> = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line == "[[file]]" {
            tables.push(Vec::new());
            continue;
        }
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| format!("s1-corpus.toml:{}: expected key = \"value\"", number + 1))?;
        let value = value.trim().trim_matches('"').to_owned();
        tables
            .last_mut()
            .ok_or_else(|| format!("s1-corpus.toml:{}: key outside [[file]]", number + 1))?
            .push((key.trim().to_owned(), value));
    }
    tables
        .into_iter()
        .map(|table| {
            let get = |key: &str| {
                table
                    .iter()
                    .find(|(k, _)| k == key)
                    .map(|(_, v)| v.clone())
                    .ok_or_else(|| format!("s1-corpus.toml: [[file]] missing `{key}`"))
            };
            Ok(CorpusFile {
                name: get("name")?,
                krate: get("crate")?,
                version: get("version")?,
                path: get("path")?,
            })
        })
        .collect()
}

/// Deterministic broken versions of a valid file (R4 in the S1 spec).
fn broken_variants(text: &str) -> Vec<(&'static str, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let middle = lines.len() / 2;

    // Cut mid-file: everything after the cut is gone, leaving open blocks.
    let truncated = lines[..middle].join("\n");

    // Remove the column-0 `}` closest to the middle: an item is left unclosed.
    let close = (0..lines.len())
        .filter(|&i| lines[i] == "}")
        .min_by_key(|&i| i.abs_diff(middle));
    let unclosed = lines
        .iter()
        .enumerate()
        .filter(|&(i, _)| Some(i) != close)
        .map(|(_, l)| *l)
        .collect::<Vec<_>>()
        .join("\n");

    // Insert garbage tokens in the middle.
    let mut stray = lines.clone();
    stray.insert(middle, "fn @@ => }} let ;;");
    let stray = stray.join("\n");

    vec![
        ("broken-truncated", truncated),
        ("broken-unclosed", unclosed),
        ("broken-stray", stray),
    ]
}

// ---------------------------------------------------------------------------------------------
// bench-syntax

fn bench_syntax() -> Result<(), String> {
    let root = repo_root();
    let corpus = root.join("target/corpus");
    let mut files: Vec<PathBuf> = fs::read_dir(&corpus)
        .map_err(|e| format!("{}: {e}\nhint: cargo xtask fetch-corpus", corpus.display()))?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|ext| ext == "rs"))
        .collect();
    files.sort();
    run(Command::new(env!("CARGO"))
        .current_dir(&root)
        .args([
            "run",
            "--quiet",
            "--release",
            "-p",
            "oxidoscope-syntax",
            "--example",
            "bench",
            "--",
        ])
        .args(&files))
}
