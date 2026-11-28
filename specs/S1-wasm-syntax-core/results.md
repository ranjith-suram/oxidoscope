# S1 Results: WASM Syntax Core

| | |
|---|---|
| **Status** | Done. JCEF confirmation deferred to S3 (see "Not measured") |
| **Date** | 2026-11-27 |
| **Decision** | **D3 = `ra_ap_syntax`**, pinned `=0.0.364`, built with `opt-level = 3` + `wasm-opt -O3` |

## Summary

`ra_ap_syntax` compiles to `wasm32-unknown-unknown` unchanged and beats every budget by a wide margin. On the 2,000-line file it takes **2–3 ms p50 / 3–4 ms p95** in Chrome and in a VS Code webview (budget: 30 ms p95). The module is **138 KB gzipped** (budget: 2 MB). It is also about **3× faster and smaller than the tree-sitter baseline**.

One blocker was found and worked around: `ra_ap_syntax::Parse`'s `Drop` spawns a thread, which panics on `wasm32` (details below).

## Environment

| | |
|---|---|
| Machine | Intel Core i7-1185G7 (4 cores / 8 threads), Linux 6.8 |
| Toolchain | rustc 1.100.0, `ra_ap_syntax` 0.0.364, wasm-bindgen 0.2.130, wasm-opt (Binaryen) 133 |
| Node.js | 26.13.1 (V8) |
| Chrome | 158.0.8127.88, headless |
| VS Code | 1.148.0, Electron 43.8.10, Chromium 150.0.7871.250 |
| JCEF (RustRover 2026.3) | Chromium 150.0.7871.129 (read from `libcef.so`; not run) |

Corpus (`fixtures/s1-corpus.toml`, fetched by `cargo xtask fetch-corpus`):

| Name | Source | Lines | Bytes |
|------|--------|-------|-------|
| `small` | tokio 1.54.1 `src/runtime/task/id.rs` | 91 | 3,048 |
| `medium` | tokio 1.54.1 `src/sync/mpsc/bounded.rs` | 1,967 | 67,057 |
| `large-code` | regex-syntax 0.8.12 `src/ast/parse.rs` | 6,398 | 221,748 |
| `large-tables` | regex-syntax 0.8.12 `src/unicode_tables/property_bool.rs` | 12,095 | 266,293 |
| `broken-truncated` | `medium` cut at 50% | 983 | 34,152 |
| `broken-unclosed` | `medium` minus the column-0 `}` nearest the middle | 1,966 | 67,054 |
| `broken-stray` | `medium` with `fn @@ => }} let ;;` inserted mid-file | 1,968 | 67,075 |

Timings are parse + file-map extraction + JSON serialization (`analyzeFile(text, "fileMap")`), 5 warm-up and 50 timed runs per file. Browser timers are coarsened to 0.1 ms.

## Exit criteria

| # | Criterion | Target | Result | |
|---|-----------|--------|--------|---|
| E1 | Module size, gzip | ≤ 2 MB | **138 KB** (378 KB raw) + 8 KB JS glue | ✅ |
| E2 | Init, p95 | ≤ 150 ms | Chrome **4 ms**, VS Code **21 ms**, Node 23 ms (from bytes) | ✅ (JCEF pending) |
| E3 | `medium`, p95 | ≤ 30 ms | Chrome **3.1 ms**, VS Code **4.3 ms**, Node 2.5 ms | ✅ (JCEF pending) |
| E4 | `large-*`, p95 | ≤ 150 ms (soft) | Worst: VS Code `large-tables` **22 ms** | ✅ |
| E5 | R3–R5 | All pass | R3 and R5 pass; R4 passes with one limitation (below) | ✅ |

## Measurements

Final configuration (`opt-level = 3`, `wasm-opt -O3`), quiet machine. Milliseconds, p50 / p95:

| File | Native | Node (WASM) | Chrome 158 | VS Code 1.148 | tree-sitter (Node) |
|------|--------|-------------|------------|---------------|--------------------|
| `small` | 0.12 / 0.21 | 0.16 / 0.18 | 0.4 / 0.6 | 0.4 / 0.6 | 0.41 / 0.52 |
| `medium` | 1.48 / 1.65 | 2.38 / 2.52 | 2.1 / 3.1 | 2.7 / 4.3 | 7.20 / 9.19 |
| `large-code` | 5.94 / 6.93 | 9.68 / 11.16 | 7.6 / 8.9 | 8.4 / 13.5 | 39.06 / 47.95 |
| `large-tables` | 10.24 / 11.67 | 13.68 / 15.02 | 11.5 / 13.6 | 11.7 / 22.0 | 62.24 / 65.84 |
| `broken-truncated` | 0.66 / 0.70 | 1.17 / 1.22 | 0.9 / 1.1 | 0.9 / 1.0 | 2.73 / 4.91 |
| `broken-unclosed` | 1.29 / 1.45 | 2.06 / 2.12 | 1.6 / 1.8 | 1.7 / 2.0 | 5.53 / 6.49 |
| `broken-stray` | 1.54 / 1.67 | 2.66 / 3.47 | 2.1 / 2.6 | 2.0 / 3.4 | 5.98 / 6.90 |

`JSON.parse` of the result in the UI is ≤ 0.3 ms for every file.

### Optimization levels

Same machine, Node, quiet. Size is gzip -9 of the shipped module.

| rustc `opt-level` / `wasm-opt` | gzip | Init | `medium` p50 / p95 | `large-tables` p50 / p95 |
|---|---|---|---|---|
| `z` / `-Oz` | 102 KB | 21 ms | 3.32 / 3.47 | 23.61 / 25.27 |
| `s` / `-Os` | 107 KB | 25 ms | 2.69 / 3.17 | 17.63 / 19.52 |
| **`3` / `-O3`** (chosen) | 138 KB | 25 ms | **2.22 / 2.61** | **13.04 / 14.79** |

With size two orders of magnitude under budget, speed wins. The profile and `xtask` default are set accordingly.

### Tree-sitter baseline

web-tree-sitter 0.27.2 + tree-sitter-rust 0.24.0: runtime 83 KB + grammar 119 KB gzipped (202 KB total), init 10 ms. It is 3–5× slower than `ra_ap_syntax` on every non-trivial file. Its one advantage: on `broken-unclosed` it still finds all 89 items, where `ra_ap_syntax` finds 28 (see R4).

## Findings

### 1. `Parse` drop thread panics on `wasm32` (blocker, worked around)

`impl<T> Drop for Parse<T>` in `ra_ap_syntax` 0.0.364 sends the green tree to a lazily spawned `ParseNodeDropper` thread, which keeps tree deallocation off rust-analyzer's latency path. On `wasm32-unknown-unknown`, `std::thread::Builder::spawn` fails, the `.unwrap()` panics and the module aborts (`RuntimeError: unreachable`) on the **first** parse.

**Workaround:** `crates/syntax/src/parse.rs` rebuilds the tree from public APIs (`ra_ap_parser::LexedStr` + `TopEntryPoint::SourceFile` + `rowan::GreenNodeBuilder`), mirroring the crate-private `parsing::parse_text`. No `Parse` value ever exists, so trees are dropped synchronously on every target. Costs:

- Two more exact pins (`ra_ap_parser`, `rowan`) that must move in lockstep with `ra_ap_syntax`.
- The error count excludes rust-analyzer's post-parse validation errors (lexer and parser errors only), which is fine for a "N syntax errors" note.
- Native builds also drop trees synchronously. The native timings above already include this.

`mem::forget(parse)` was rejected because it leaks a full tree per keystroke.

### 2. Tooling choices that mattered

- rustc's `opt-level` matters most (table above). `wasm-opt -O3` on top of `opt-level = 3` is a modest gain: `medium` p95 2.25 → 1.95 ms and `large-tables` p95 13.75 → 10.74 ms in Node, and 4.5 KB less gzipped. Worth keeping in release builds, but not essential.
- An early round of numbers (`medium` around 24 ms in Node) was taken while a C++ build loaded the machine (load average about 11). Those numbers were discarded. Benchmarks need a quiet machine; record `uptime` with results.

### 3. Error recovery (R4)

All broken files extract without panicking and report a syntax-error note. Items **before** the error are always kept. Items **after** an unclosed brace are not top-level any more: the parser (correctly, for Rust's grammar) treats them as local items inside the unclosed function body. Tree-sitter's recovery happens to keep them.

## Not measured

- **JCEF:** needs the JetBrains plugin, which S3 builds. RustRover 2026.3's JCEF is Chromium 150.0.7871.129, the same engine as VS Code 1.148, so similar numbers are expected. S3 task 3.1 runs the S1 bench in JCEF to confirm.
- **VS Code 1.90** (the minimum `engines.vscode`, Chromium 122): not installed. Either test it in S3 or raise the minimum version.

## Follow-ups

1. **Upstream:** propose `#[cfg(not(target_family = "wasm"))]` (or a fallback to synchronous drop when spawning fails) for the `ParseNodeDropper` thread in rust-analyzer. If accepted, `parse.rs` can go back to `SourceFile::parse`.
2. **Phase 1 file map:** show local items inside function bodies, which also surfaces items "after" an unclosed brace under the function they were swallowed into.
3. **Phase 1:** distinguish `pub(crate)` / `pub(super)` from `pub` in badges.
4. ✅ **CI** (done in S2): the `wasm` job installs `wasm-bindgen-cli` 0.2.130, builds the module and runs the Node check against the native CLI with the limits in `ui/bench/budgets.json`. `wasm-opt` is still not installed in CI.
5. **Upgrade procedure for `ra_ap_*`:** bump `ra_ap_syntax`, `ra_ap_parser` and `rowan` together (check `ra_ap_syntax`'s own `Cargo.toml` for the latter two), raise `rust-version` if theirs moved, run `cargo test` and `cargo insta review`, then re-run `cargo xtask build-wasm` and `bench-browser`.

## How to reproduce

```bash
cargo xtask fetch-corpus
```

```bash
cargo xtask bench-syntax
```

```bash
cargo xtask build-wasm
```

```bash
cargo xtask bench-browser
```

```bash
cargo xtask bench-vscode
```

```bash
node ui/bench/node-check.mjs target/release/oxidoscope target/corpus
```

```bash
node ui/bench/tree-sitter-baseline.mjs <dir with web-tree-sitter and tree-sitter-rust installed> target/corpus
```

`bench-browser` writes `target/s1/browser.json`; `bench-vscode` opens a VS Code window with a throwaway profile, writes `target/s1/vscode.json` and closes it. `node-check.mjs` needs a release build of the CLI (`cargo build --release -p oxidoscope`).
