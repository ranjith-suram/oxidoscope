# S1 Plan: WASM Syntax Core

Spec: [spec.md](spec.md). Time box: 3 days. Stop and write up at the end of day 3 even if some measurements are missing.

## Approach

Build the real tier S foundation (parser, line index, item extractor) in `oxidoscope-syntax`, then measure the same code natively, in Chrome, in a VS Code webview and in JCEF. Run a small tree-sitter baseline in parallel so a fallback decision has data behind it.

## Tasks

### Day 1: Native foundation

- [ ] **1.1** Add `ra_ap_syntax = "=0.0.N"` (latest at start) to `crates/syntax/Cargo.toml`. Run `cargo test` on the host.
- [ ] **1.2** Add `crates/syntax/src/line_index.rs`: line starts plus byte offset → `oxidoscope_ir::Position` (UTF-16 column). Unit tests for ASCII, multi-byte UTF-8, emoji (surrogate pairs), CRLF and tabs (R3).
- [ ] **1.3** Add `crates/syntax/src/file_map.rs`: parse with `SourceFile::parse(text, Edition::CURRENT)`, walk top-level `ast::Item`s, emit one `Node` per item with kind, label, `pub`/`async`/`unsafe`/`const` badges and range. Inline `mod { … }` bodies become `Group`s with their items nested.
- [ ] **1.4** Route `analyze_file(text, ViewKind::FileMap)` to it. Other views keep the placeholder note.
- [ ] **1.5** Add `insta` snapshot tests over `fixtures/` (add `fixtures/file_map/*.rs`), including broken files (R4).

### Day 2: WASM build and native numbers

- [ ] **2.1** `rustup target add wasm32-unknown-unknown`, `cargo install wasm-bindgen-cli --version <matching>`, install `binaryen` for `wasm-opt`.
- [ ] **2.2** `cargo xtask build-wasm`. Fix or document any dependency that fails on `wasm32` (open question 1). Extend `build-wasm` to run `wasm-opt -Oz` when available.
- [ ] **2.3** Record sizes: raw, after `wasm-opt`, gzip -9, brotli, plus the JS glue size.
- [ ] **2.4** Add `cargo xtask fetch-corpus`: download pinned crate archives from crates.io into `target/corpus/`, extract the chosen files, and generate the `broken-*` variants by deterministic edits. Add the corpus manifest as `fixtures/s1-corpus.toml`.
- [ ] **2.5** Add `cargo xtask bench-syntax`: native p50/p95 for parse+extract per corpus file, using `std::time::Instant`.
- [ ] **2.6** Check R5: run the WASM module under Node with a small loader script in `ui/bench/` and compare its JSON with the CLI's for every corpus file.

### Day 3: In-host measurements, baseline, write-up

- [ ] **3.1** Add `ui/bench.html` + `ui/src/bench/main.ts` (a second Vite entry): load the module, time init, run each corpus file 5 + 50 times, show and `console.log` a results table, and send it to the host as a `log` message.
- [ ] **3.2** Run in desktop Chrome via `pnpm dev:ui`.
- [ ] **3.3** VS Code: a development-only command `oxidoscope.dev.runSyntaxBench` that opens the bench page in a webview. Run on VS Code 1.90 and current stable.
- [ ] **3.4** JetBrains: a development-only action that opens the bench page in a JCEF dialog. If the S3 asset-serving decision is not ready, inline the `.wasm` as base64 and note that init numbers include decoding.
- [ ] **3.5** Tree-sitter baseline (time-boxed to half a day): `web-tree-sitter` + `tree-sitter-rust` WASM, parse plus a query listing top-level items, in the same bench page. Sizes and p50/p95 only.
- [ ] **3.6** Write `results.md`: environment versions, tables, decision per the spec's decision rule, follow-ups. Update D3 in `docs/04-roadmap.md` and the specs index status.

## Files touched

| Path | Change |
|------|--------|
| `crates/syntax/` | `ra_ap_syntax` dependency, `line_index.rs`, `file_map.rs`, snapshot tests |
| `crates/wasm/` | No API change expected; possibly feature flags for size |
| `xtask/src/main.rs` | `fetch-corpus`, `bench-syntax`, `wasm-opt` step |
| `fixtures/` | `file_map/*.rs`, `s1-corpus.toml` |
| `ui/` | `bench.html`, `src/bench/`, second Vite entry |
| `editors/vscode/`, `editors/jetbrains/` | Development-only bench commands |
| `Cargo.toml` | `insta` in workspace dev-dependencies |

## Risks during the spike

| Risk | Response |
|------|----------|
| A dependency will not build for `wasm32` | Check whether `ra_ap_parser` + `rowan` alone are usable; otherwise record and move to the baseline |
| `wasm-bindgen-cli` version mismatch | Pin the `wasm-bindgen` crate with `=` and install the matching CLI in CI |
| JCEF cannot load `.wasm` from inline HTML | Base64-inline for the spike; S3 delivers the proper asset handler |
