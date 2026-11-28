# S2 Plan: Flowchart Extraction

Spec: [spec.md](spec.md). Time box: 5 days, including two review rounds.

## Approach

Classic structured control-flow construction over the typed AST: each expression or statement lowers to a *fragment* (an entry node plus a set of dangling exits), and fragments are stitched together. Collapse rules then run as separate passes over the finished graph, so they can be tuned without touching the builder. Output goes to IR, and a Mermaid emitter makes every result reviewable on GitHub.

This can start before S1 finishes: it uses `ra_ap_syntax` natively. If S1 switches the parser, only the AST-walking layer changes.

## Tasks

### Day 1: Corpus and scaffolding

- [x] **1.1** Write `fixtures/s2-corpus.toml`: 20 functions per the spec's category table, with crate, exact version, file path and function name. *20 functions picked by scanning each crate's functions for the category's features (tokio has no internal `select!`, so both macro picks are serde_derive).*
- [x] **1.2** Extend `cargo xtask fetch-corpus` (shared with S1) to fetch the S2 crates. *`fetch-corpus` reads both manifests.*
- [x] **1.3** Hand-write 6 small fixtures in `fixtures/flowchart/` (one per construct family: `?`, `match`, labeled loops, `async`, closures, `unsafe`) with expected charts sketched in comments. `load_config.rs` already exists. *`try_and_let_else`, `match_state_machine`, `labeled_loops`, `async_await`, `closures_and_macros`, `unsafe_blocks`.*
- [x] **1.4** CLI: add `--fn <name>` (select a function, including methods as `Type::method`) and `--format json|mermaid`. *Plus `--fn '*'` (all functions) and `--list-fns`.*

### Day 2: Builder

- [x] **2.1** `crates/syntax/src/flowchart/mod.rs`: `Fragment { entry, exits }`, a `Builder` holding the graph, ID generation from the syntax path (`fn:load_config/for:0/stmt:1`). *`src/flowchart/build.rs`. It threads pending edges instead of fragments (same idea, less bookkeeping); IDs like `fn:find_pair/loop0.body/if1`.*
- [x] **2.2** Lower: block and statements, `let` (including `let … else`), `if`/`if let`, `match`, `loop`/`while`/`while let`/`for`, labeled `break`/`continue`, `return`, tail expressions.
- [x] **2.3** Rust specifics: `?` → `ErrorFlow` to the shared `ErrorExit`; `.await` → `Await`; panic macros and `unwrap`/`expect` → `Panic` badge and terminal; `unsafe` blocks → `UnsafeBlock` group; closures and async blocks → opaque nodes; macros per the spec table.
- [x] **2.4** Labels: whitespace-normalized source text, 40-character truncation, full text in `detail`, ranges via S1's `LineIndex`.
- [x] **2.5** Snapshot tests (`insta`) for the hand-written fixtures and broken variants. *Compact text snapshots plus targeted tests, broken variants of every fixture, and every corpus function when present.*

### Day 3: Collapse passes and Mermaid

- [x] **3.1** `flowchart/collapse.rs`: C1 linear runs, C2 iterator chains, C3 large `match`, C4 shared exits (built in), C5 nesting depth, C6 node budget driver. *Rules are builder options; the C6 driver rebuilds with more rules until the chart fits. C7 was added during self-review.*
- [x] **3.2** Mermaid emitter in the CLI: node shapes per kind (stadium for entry/exit, rhombus for branches, subroutine for loops, red styling for `ErrorFlow` and panics via `classDef`), and label escaping. *`crates/cli/src/mermaid.rs` (library side of the CLI crate, shared with the report).*
- [x] **3.3** `cargo xtask s2-report` → `specs/S2-flowchart-extraction/report.md`: per function, category, source link (crate/version/file#line), node count before and after collapse, and the chart. *Runs as a release-mode example (`crates/cli/examples/s2_report.rs`) so timings are of optimized code.*
- [x] **3.4** Native timing in the report (E3). *Chart building timed apart from parsing (`ParsedFile`).*

### Day 4: Review round 1 and iteration

- [ ] **4.1** Two reviewers score the report against the rubric, independently, in a scoring table (copied into `results.md`).
- [ ] **4.2** Group failures by cause; adjust collapse rules or the model (new rules get an ID, C7+). *A provisional self-review already led to C7 and other fixes; see results.md.*
- [ ] **4.3** Regenerate the report.

### Day 5: Review round 2 and write-up

- [ ] **5.1** Second scoring pass on the regenerated report.
- [ ] **5.2** Write `results.md`: scores per round, final collapse rules with before/after examples, failing categories and proposed V3 design changes, timings, follow-ups.
- [ ] **5.3** Update V3 in `docs/01-vision.md` and the specs index status.

## Files touched

| Path | Change |
|------|--------|
| `crates/syntax/src/flowchart/` | Builder, collapse passes, tests |
| `crates/cli/src/main.rs` | `--fn`, `--format`, Mermaid emitter (or `crates/cli/src/mermaid.rs`) |
| `xtask/src/main.rs` | S2 corpus in `fetch-corpus`, `s2-report` |
| `fixtures/flowchart/`, `fixtures/s2-corpus.toml` | Fixtures and corpus manifest |
| `specs/S2-flowchart-extraction/` | `report.md`, `results.md` |
| `docs/01-vision.md` | V3 design updates |

## Notes

- Keep the builder free of rendering concerns: no layout hints, no Mermaid in `oxidoscope-syntax`. The Mermaid emitter belongs to the CLI so the UI and exporters share only the IR.
- If a corpus function is not readable even after collapse, record whether a human-drawn chart of it would be readable. Some functions are simply too complex to chart, and that is a finding too.
