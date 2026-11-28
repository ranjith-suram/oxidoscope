//! `cargo xtask bench-browser`: run ui/bench.html in headless Chrome and collect its result.
//!
//! Serves the repository root on 127.0.0.1 with a minimal static file server (std only), so
//! the page can fetch the WASM module and target/corpus files.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use std::{fs, thread};

const TIMEOUT: Duration = Duration::from_secs(180);
const CANDIDATES: &[&str] = &[
    "google-chrome",
    "google-chrome-stable",
    "chromium",
    "chromium-browser",
];

pub fn run(root: &Path) -> Result<(), String> {
    let chrome = std::env::var("CHROME")
        .ok()
        .or_else(find_chrome)
        .ok_or("no Chrome found: set CHROME=/path/to/chrome (tried google-chrome, chromium)")?;

    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let served = root.to_path_buf();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let root = served.clone();
            thread::spawn(move || serve(stream, &root));
        }
    });

    let out_dir = root.join("target/s1");
    let profile = out_dir.join("chrome-profile");
    let _ = fs::remove_dir_all(&profile);
    fs::create_dir_all(&profile).map_err(|e| e.to_string())?;

    let url = format!("http://127.0.0.1:{port}/ui/bench.html");
    println!("running {url} in {chrome} (headless)");
    let mut child = Command::new(&chrome)
        .args([
            "--headless=new",
            "--disable-gpu",
            "--no-first-run",
            "--enable-logging=stderr",
            "--v=0",
        ])
        .arg(format!("--user-data-dir={}", profile.display()))
        .arg(&url)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{chrome}: {e}"))?;

    let started = Instant::now();
    let mut result = None;
    for line in BufReader::new(child.stderr.take().unwrap())
        .lines()
        .map_while(Result::ok)
    {
        if let Some((_, payload)) = line.split_once("S1RESULT ") {
            let end = payload.rfind('}').map_or(payload.len(), |i| i + 1);
            result = Some(payload[..end].to_owned());
            break;
        }
        if started.elapsed() > TIMEOUT {
            break;
        }
    }
    let _ = child.kill();
    let _ = child.wait();

    let json = result.ok_or("no S1RESULT line from Chrome (timed out or crashed)")?;
    let value: serde_json::Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    let saved = out_dir.join("browser.json");
    fs::write(&saved, serde_json::to_string_pretty(&value).unwrap()).map_err(|e| e.to_string())?;
    print_result(&value)?;
    println!("saved {}", saved.display());
    Ok(())
}

/// `cargo xtask bench-vscode`: the same page inside a real VS Code webview, via the
/// development-only extension in ui/bench/vscode, with a throwaway profile.
pub fn run_vscode(root: &Path) -> Result<(), String> {
    let out_dir = root.join("target/s1");
    let out = out_dir.join("vscode.json");
    let _ = fs::remove_file(&out);
    for dir in ["vscode-profile", "vscode-extensions"] {
        let _ = fs::remove_dir_all(out_dir.join(dir));
    }
    fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;

    let code = std::env::var("VSCODE").unwrap_or_else(|_| "code".to_owned());
    println!("launching {code} with the S1 bench extension (a window opens and closes itself)");
    Command::new(&code)
        .arg(format!(
            "--extensionDevelopmentPath={}",
            root.join("ui/bench/vscode").display()
        ))
        .arg(format!(
            "--user-data-dir={}",
            out_dir.join("vscode-profile").display()
        ))
        .arg(format!(
            "--extensions-dir={}",
            out_dir.join("vscode-extensions").display()
        ))
        .args([
            "--new-window",
            "--skip-welcome",
            "--skip-release-notes",
            "--disable-workspace-trust",
        ])
        .env("OXIDOSCOPE_S1_OUT", &out)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("{code}: {e}"))?;

    let started = Instant::now();
    while !out.exists() {
        if started.elapsed() > TIMEOUT {
            return Err(format!("no result at {} (timed out)", out.display()));
        }
        thread::sleep(Duration::from_millis(250));
    }
    thread::sleep(Duration::from_millis(250));
    let value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&out).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    println!(
        "VS Code {} (Electron {})",
        value["vscodeVersion"].as_str().unwrap_or("?"),
        value["electron"].as_str().unwrap_or("?")
    );
    print_result(&value)?;
    println!("saved {}", out.display());
    Ok(())
}

fn print_result(value: &serde_json::Value) -> Result<(), String> {
    println!("{}", value["userAgent"].as_str().unwrap_or("?"));
    if let Some(error) = value["error"].as_str() {
        return Err(error.to_owned());
    }
    println!(
        "init {:.2} ms",
        value["initMs"].as_f64().unwrap_or(f64::NAN)
    );
    println!(
        "{:<20} {:>7} {:>9} {:>9} {:>10}",
        "file", "lines", "p50 ms", "p95 ms", "JSON p50"
    );
    if let Some(files) = value["files"].as_object() {
        for (name, row) in files {
            let f = |key: &str| row[key].as_f64().unwrap_or(f64::NAN);
            println!(
                "{name:<20} {:>7} {:>9.2} {:>9.2} {:>10.3}",
                row["lines"].as_u64().unwrap_or(0),
                f("analyzeP50"),
                f("analyzeP95"),
                f("jsonParseP50")
            );
        }
    }
    Ok(())
}

fn find_chrome() -> Option<String> {
    CANDIDATES
        .iter()
        .find(|name| {
            Command::new(name)
                .arg("--version")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
        })
        .map(|name| (*name).to_owned())
}

fn serve(mut stream: TcpStream, root: &Path) {
    let mut request = [0u8; 4096];
    let Ok(n) = stream.read(&mut request) else {
        return;
    };
    let request = String::from_utf8_lossy(&request[..n]);
    let path = request
        .lines()
        .next()
        .and_then(|line| line.strip_prefix("GET "))
        .and_then(|rest| rest.split_whitespace().next())
        .map(|p| p.split('?').next().unwrap_or(p).trim_start_matches('/'))
        .unwrap_or("");

    let response = match resolve(root, path)
        .and_then(|file| fs::read(&file).ok().map(|body| (file, body)))
    {
        Some((file, body)) => {
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                content_type(&file),
                body.len()
            );
            [header.into_bytes(), body].concat()
        }
        None => {
            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec()
        }
    };
    let _ = stream.write_all(&response);
}

/// Map a URL path to a file under `root`, refusing anything that escapes it.
fn resolve(root: &Path, path: &str) -> Option<PathBuf> {
    let relative = Path::new(path);
    if relative
        .components()
        .any(|c| !matches!(c, Component::Normal(_)))
    {
        return None;
    }
    let file = root.join(relative);
    file.is_file().then_some(file)
}

fn content_type(file: &Path) -> &'static str {
    match file.extension().and_then(|e| e.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("wasm") => "application/wasm",
        Some("json") => "application/json",
        Some("css") => "text/css",
        _ => "text/plain; charset=utf-8",
    }
}
