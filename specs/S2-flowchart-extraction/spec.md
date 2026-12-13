# S2: Flowchart Extraction

| | |
|---|---|
| **Status** | Done: all 20 corpus charts readable; E1–E4 passed ([results](results.md)) |
| **Date** | 2026-11-27 |
| **Time box** | 5 days |
| **Feeds** | V3 design, risk R3, Phase 1 |
| **Depends on** | [S1](../S1-wasm-syntax-core/spec.md) for the parser (can start in parallel on `ra_ap_syntax` natively) |

## Question

Can a flowchart built from **syntax alone** show what a real-world Rust function does, readably, at a glance? And which collapse rules make long or idiom-heavy functions readable?

## Why it matters

The function flowchart (V3) is the headline view: "what does this code do". Toy examples look great, but real Rust has long `match`es, iterator chains, closures, macros and `?` everywhere. If flowcharts of real code are unreadable, V3 needs a different design before Phase 1 builds UI around it.

## Flowchart model

How Rust constructs map to IR nodes (`oxidoscope_ir::NodeKind`) and edges (`EdgeKind`):

| Construct | Representation |
|-----------|----------------|
| Function start / normal return | `Entry` / `Exit` (one shared `Exit` per function, labeled with the tail expression) |
| Straight-line statements | `Stmt`; consecutive simple statements merge into one block node (rule C1) |
| `if` / `if let` / `let … else` | `Branch` with labeled `ControlFlow` edges (`yes` / `no`, or the pattern) |
| `match` | `Branch` with one edge per arm, labeled with the pattern; arm bodies as sub-flows |
| `loop` / `while` / `while let` / `for` | `Loop` group around the body; `LoopBack` edge; `break`/`continue` (with labels) edges |
| `return` | Edge to `Exit` |
| `?` | `ErrorFlow` edge from the statement to a shared `ErrorExit` node |
| `.await` | `Await` node (or badge on the statement when it is the only effect) |
| `panic!`, `unreachable!`, `todo!`, `unimplemented!`, `.unwrap()`, `.expect()` | `Panic` badge on the statement; explicit panics also get an edge to a `Panic` terminal |
| `unsafe { … }` | `UnsafeBlock` group |
| Closures, async blocks | Opaque `Stmt` node labeled with the closure signature; expandable later (out of scope here) |
| Macro calls | Known statement macros (`println!`, `write!`, `assert!`, …) as `Stmt`; unknown macros as opaque `Stmt` with a note |

Labels are the source text of the condition, pattern or call, whitespace-normalized and truncated to 40 characters with the full text in `detail`.

## Collapse rules (initial set, refined during the spike)

| Rule | Description |
|------|-------------|
| **C1** Linear runs | Merge consecutive statements with no control flow into one block node listing up to 4 lines, then "+N more" |
| **C2** Iterator chains | `a.iter().map(..).filter(..).collect()` becomes one node: `iter → map → filter → collect` |
| **C3** Large `match` | Over 8 arms: show the first 6, then one "+N arms" node; arms with identical simple bodies are grouped |
| **C4** Shared exits | All `?` go to one `ErrorExit`; all `return`s go to one `Exit` |
| **C5** Nesting depth | Beyond depth 4, nested control flow collapses into an expandable node |
| **C6** Node budget | Default view targets ≤ 25 visible nodes; apply C1 → C5 progressively until under budget |

## Corpus

20 functions, chosen to cover the hard cases, from pinned crate versions (MIT or Apache-2.0 licensed):

| Category | Count | Example sources |
|----------|-------|-----------------|
| Linear with `?` early exits | 3 | ripgrep config and CLI parsing |
| Large `match` (state machines, parsers) | 4 | serde_json, tokio |
| Nested loops with `break`/`continue` and labels | 3 | ripgrep search |
| `async` with several `.await`s | 3 | tokio |
| Iterator and closure heavy | 3 | serde, ripgrep |
| Macro heavy | 2 | serde derive internals, tokio `select!` |
| `unsafe` blocks | 2 | tokio internals |

The manifest lives in `fixtures/s2-corpus.toml` (crate, version, file, function name, category). Sources are fetched by `cargo xtask fetch-corpus`, not committed.

## Readability rubric

Each flowchart is scored by at least two reviewers, independently, on each criterion (yes/no):

1. **Gist in 30 seconds:** without reading the source, the reviewer can describe what the function does in one or two sentences, and the description is correct.
2. **Exits are obvious:** every way out (return, `?`, panic, `break` out of a labeled loop) is visible.
3. **Fits the view:** readable at the default zoom of a ~600 px wide side panel, without horizontal scrolling for more than half the chart.
4. **No misleading flow:** nothing in the chart contradicts the source.

A flowchart is **readable** if it passes all four for both reviewers.

Rendering for review uses Mermaid as a stand-in for the real UI (ELK + Svelte Flow in S3). Mermaid's layout is generally worse, so passing with Mermaid is a conservative signal.

## Exit criteria

| # | Criterion | Target |
|---|-----------|--------|
| E1 | Readable flowcharts | ≥ 15 of 20 |
| E2 | Robustness | No panics on the corpus or on broken variants; broken code yields a partial chart with a note |
| E3 | Speed | Extraction ≤ 5 ms per function natively (p95 over the corpus) |
| E4 | Rules written down | The collapse rules that survive are documented in `results.md` with before/after examples |

If E1 fails, the results must say which categories fail and propose a design change for V3 (for example a "summary first, drill down" interaction instead of one full chart).

## Deliverables

- A flowchart builder in `oxidoscope-syntax` (`flowchart.rs` plus collapse passes) with snapshot tests. This is production code.
- `oxidoscope dump --view flowchart --fn <name> --format json|mermaid` in the CLI.
- `cargo xtask s2-report` generating `specs/S2-flowchart-extraction/report.md`: for each corpus function, a source link and the rendered Mermaid chart, reviewable directly on GitHub.
- `results.md` with rubric scores, the final collapse rules and V3 design changes. `docs/01-vision.md` V3 is updated to match.

## Out of scope

- Rendering in the real preview UI, layout tuning and interaction (expand/collapse in the UI). Covered by S3 and Phase 1.
- Semantic information (which `?` error type, which method is called). Tier P is Phase 2.
- Compiler-accurate control flow (V8 deep mode).
