# S1: WASM Syntax Core

| | |
|---|---|
| **Status** | Done ([results](results.md)); JCEF confirmation folded into S3 |
| **Date** | 2026-11-27 |
| **Time box** | 3 days |
| **Feeds** | D3 (tier S parser), risk R2, Phase 1 |
| **Related** | [Architecture §1](../../docs/03-architecture.md#1-analysis-core-rust-workspace), [S3](../S3-shared-ui-both-ides/spec.md) |

## Question

Can rust-analyzer's parser, `ra_ap_syntax`, compiled to `wasm32-unknown-unknown`, power tier S analysis **inside the preview UI**, within our size and latency budgets, in both a VS Code webview and JetBrains JCEF?

## Why it matters

The architecture's key bet is that per-file views need no native binary: the shells send buffer text and the UI analyzes it with WASM. If `ra_ap_syntax` is too big, too slow or will not build for WASM, we either fall back to `web-tree-sitter` (losing the shared trees and offsets with the semantic tier) or ship a native binary from day one.

## Scope

**In scope**

- Building `oxidoscope-syntax` with `ra_ap_syntax` for both the host and `wasm32-unknown-unknown`, through `oxidoscope-wasm` and `cargo xtask build-wasm`.
- A minimal real extractor so the measurement is end to end: the **top-level items** of a file (fn, struct, enum, union, trait, impl, mod, const, static, type alias, `macro_rules!`) as V1 file-map nodes with LSP ranges, serialized to IR JSON.
- A byte-offset → (line, UTF-16 column) `LineIndex`, since every IR range depends on it.
- Measuring size, startup and parse+extract latency in three environments: desktop Chrome, a VS Code webview, and JCEF in IntelliJ IDEA 2025.3.
- A time-boxed baseline with `web-tree-sitter` + `tree-sitter-rust` (parse and item listing only) for comparison.
- Behaviour on syntactically broken code.

**Out of scope**

- Flowchart extraction (S2) and graph rendering (S3).
- Incremental re-parsing beyond what a full re-parse costs. Full re-parse per debounced edit is the baseline design; incrementality is only pursued if it fails the budget.
- The semantic tier (`ra_ap_ide`, `ra_ap_hir`).

## Requirements

1. **R1 Build:** `cargo xtask build-wasm` produces an `oxidoscope_wasm` module and JS glue with `wasm-bindgen --target web`, from a clean checkout, using stable Rust.
2. **R2 Pinning:** `ra_ap_syntax` is pinned to an exact version (`=0.0.N`). The spec's results record the version and the upgrade procedure.
3. **R3 Correct ranges:** item ranges are correct in UTF-16 for files containing non-ASCII identifiers, string literals with emoji, CRLF line endings and tabs. Covered by unit tests.
4. **R4 Robustness:** for broken input (unclosed braces, half-typed `fn`, stray tokens) the extractor never panics and still returns the items before and after the error.
5. **R5 Same code path:** the native CLI (`oxidoscope dump --view fileMap`) and the WASM export produce byte-identical JSON for the corpus.

## Measurement protocol

**Corpus** (fetched by `cargo xtask fetch-corpus` at pinned versions into `target/corpus`, not committed):

| Name | Size | Source idea |
|------|------|-------------|
| `small` | ~100 lines | A short module |
| `medium` | ~2,000 lines | A large hand-written file from ripgrep or tokio |
| `large` | ~10,000 lines | A big generated or table-heavy file |
| `broken-*` | Several | The medium file with injected syntax errors |

**Metrics**, each over 50 runs after 5 warm-up runs, reporting p50 and p95:

| Metric | Definition |
|--------|------------|
| Size | `.wasm` raw, after `wasm-opt -Oz`, gzip -9 and brotli; plus the JS glue |
| Init | Time from fetching the module to the export being callable (`WebAssembly.instantiateStreaming` or equivalent) |
| Parse+extract | `analyzeFile(text, "fileMap")` wall time, including JSON serialization |
| JSON.parse | Time for the UI to parse the returned JSON |
| Memory | Linear memory after the `large` run |

**Environments:** desktop Chrome (stable), VS Code (minimum supported 1.90 and current stable), IntelliJ IDEA 2025.3 JCEF. Record the Chromium version for each.

## Exit criteria

| # | Criterion | Target |
|---|-----------|--------|
| E1 | Compressed module size (gzip) | ≤ 2 MB |
| E2 | Init | ≤ 150 ms p95 in every environment |
| E3 | Parse+extract, `medium` | ≤ 30 ms p95 in every environment |
| E4 | Parse+extract, `large` | ≤ 150 ms p95 (soft target) |
| E5 | R3–R5 | All pass |

## Decision rule

- **All of E1–E5 pass:** D3 = `ra_ap_syntax`. Record the pinned version.
- **Only E1 fails:** try size reductions (`opt-level = "z"`, `wasm-opt -Oz`, dropping unused features, `panic = "abort"`). Accept up to 3 MB gzip if E2–E4 pass with margin, and record the trade-off.
- **E2–E4 fail by more than 2×, or the build is blocked:** D3 = tree-sitter-rust via `web-tree-sitter`, if the baseline meets the budgets. Note the cost: separate trees from the semantic tier, and range conversion on both sides.
- **Both fail:** escalate. The fallback is a native tier S binary from Phase 1, which changes the roadmap.

## Deliverables

- `oxidoscope-syntax` with `ra_ap_syntax`, `LineIndex` and the top-level item extractor, with tests. This is production code, not throwaway.
- A working `cargo xtask build-wasm`, plus `cargo xtask fetch-corpus` and `cargo xtask bench-syntax` (native numbers).
- A benchmark page in the UI (`ui/bench.html`) usable in Chrome and from both shells.
- `results.md` with the numbers, the decision and follow-ups. The roadmap's D3 row is updated.

## Open questions

- Does any transitive dependency of `ra_ap_syntax` (for example through `ra_ap_stdx`) fail to compile or misbehave on `wasm32-unknown-unknown`?
- How does JCEF load the `.wasm` file? Until S3 picks an asset-serving approach, the benchmark may inline the module as base64.
- Does the VS Code webview content security policy need anything beyond `'wasm-unsafe-eval'`?
