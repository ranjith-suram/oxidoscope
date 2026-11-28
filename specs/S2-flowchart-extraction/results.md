# S2 Results: Flowchart Extraction

| | |
|---|---|
| **Status** | In progress: implementation, corpus, report and automated checks done; **human scoring (E1) pending** |
| **Date** | 2026-11-28 |
| **Report** | [report.md](report.md): all 20 corpus charts (regenerate with `cargo xtask s2-report`) |

## Summary

The flowchart builder is in `oxidoscope-syntax` (`src/flowchart/`). It is exposed through the CLI (`oxidoscope dump --fn <name> --format mermaid`), the WASM module (`flowchart`, `flowchartAll`, `listFunctions`) and a parse-once API (`ParsedFile`) for the preview.

| # | Criterion | Target | Result | |
|---|-----------|--------|--------|---|
| E1 | Readable flowcharts | ≥ 15 of 20, two reviewers | **Not scored yet.** A provisional self-review is below; it does not replace the rubric | ⏳ |
| E2 | Robustness | No panics; broken code gives a partial chart with a note | No panics charting every function of the S1 and S2 corpora natively (`corpus_never_panics`) and 298 functions in WASM (Node check). Three broken variants of every fixture still chart every function and carry a syntax-error note | ✅ |
| E3 | Speed | ≤ 5 ms per function, native p95 | **3.0–3.2 ms** p95 over all corpus samples (three runs); worst function (`ignore_value`, which goes through all seven rebuilds) 3.6–3.7 ms. Chart building only; parsing the file is S1's cost and is listed separately in the report. Measured with Chrome and VS Code running, so these numbers are pessimistic | ✅ |
| E4 | Rules written down | Collapse rules documented with before/after | Below (C1–C7) | ✅ |

## The model as built

It follows the spec's table, with these deviations, each made so a chart cannot mislead (rubric 4):

| Spec | Built | Why |
|------|-------|-----|
| `Exit` labeled with the tail expression | `Exit` labeled `return` (or `end` for functions without a return type). Tail values and `return X` are their own nodes | With several exits, a tail label on the shared `Exit` would contradict the other paths |
| Edge to `Exit` for `return` | `return X` is a node, then an edge to `Exit`. A bare `return`, `break` or `continue` is an edge whose label says so (`yes, break`) | Every way out stays visible (rubric 2) |
| `.await` as an `Await` node or badge | A statement that awaits becomes an `Await` node (parallelogram) and gets the `Await` badge | One rule, no special case |
| — | `let x = <match/if/loop>` draws the branch and then a `let x = (result)` join node | The branch is control flow; the binding is the statement after it |
| — | `?`, `return`, `break` and `continue` buried inside an expression or a collapsed region become edges from that node | Collapsing never hides an exit |
| — | Closures, `async` blocks and nested items are opaque: their `?`/`return`/`.await` are not the function's | Correctness |

IR changes (all additive): `Group.kind` (`Loop`, `UnsafeBlock`, and now `Module`/`Impl`/`Trait` in the file map); `Badge::Panic` and `Badge::Await`; `Ord`/`Hash` derives on `NodeKind` and `EdgeKind`.

## Collapse rules

C6 is the driver. It builds with no collapsing first; while the chart has more than 25 nodes, it rebuilds with the next rule set:

`none` → `C1` → `C1 C7` → `C1 C7 C3` → `C1 C7 C3 C5(depth 4)` → `C1 C7 C3 C5(depth 2)` → `C1(unbounded) C7 C3 C5(depth 2)`

A note on the graph records what was applied (`collapsed 60 → 30 nodes (…)`), and another note appears if the chart is still over budget. Rebuilding is simpler than rewriting a finished graph. It costs up to seven builds for the largest functions, which is why their chart time is about 2–4 ms against about 0.2 ms for the rest.

| Rule | What it does | Before → after (from tests and the report) |
|------|--------------|---------------------------------------------|
| **C1** linear runs | Consecutive plain statements, joined only by an unlabeled edge, merge into one block of up to 4 lines. Their `?` edges merge into one. The last rung of the ladder lifts the cap and adds "+N more" | `read_all`: 5 statements with 3 `?` → one 4-line block and `Ok(joined)`, with 1 error edge (test `c1_…`). `LockedImpl::run_worker` 36 → 22 |
| **C2** iterator chains (always on) | A chain of ≥ 3 method calls that does not fit in 40 characters becomes `base.first() → m2 → m3`, keeping `?`/`.await` | `let names = items.iter() → filter → map…` (fixture `closures_and_macros.rs`). Short chains such as `names.first().cloned().unwrap()` stay verbatim, so the `unwrap` is not cut off |
| **C3** large `match` | With more than 8 arms, arms with identical simple bodies share one edge (`A \| B \| C`). If still more than 8, the first 6 are kept and the rest fold into "+N more arms", which keeps those arms' exits | `token_name`: 12 arms → 5 edges (test `c3_groups_…`). A 13-arm match → 6 arms and "+7 more arms" with its `return` edge (test `c3_folded_…`) |
| **C4** shared exits (always on) | One `Exit`, one `ErrorExit` ("early return (?)") and one `Panic` per function, each created only if used | All charts |
| **C5** nesting depth | `if`/`match`/loops nested at the depth limit or deeper become one node `header { … }`, keeping their exits as edges. Plain and `unsafe` blocks don't count as nesting | Test `c5_…`. `Ignore::matched_ignore` 36 → 21 |
| **C7** value branches (new, from self-review) | `let x = match/if …` whose arms only compute a value (no `?`, `return`, `break`, `continue`, panic, `.await` or loop) becomes one statement `let x = match form { … }` | serde_derive `deserialize` 54 → 7, `deserialize_identifier` 46 → 5 |

Labels are whitespace-normalized source with closure bodies shown as `{ … }` and attributes and comments removed, truncated to 40 characters. The full text is in `detail`, which the UI will show on hover.

## Provisional self-review (not the rubric)

This is my own reading of each chart, made to drive one iteration before human review. It is not a substitute for the two-reviewer rubric. The changes it already led to are C7, the 4-line cap on C1, not counting plain blocks for C5, and the label clean-ups.

| Category | Charts | Observation |
|----------|--------|-------------|
| linear-try | 1–3 | The `?` exits and branches are clear. `log::trace!` statements take up a third of the nodes in #1 |
| large-match | 4–7 | Arms and their exits are clear (#7 `Op::poll` shows both `return Poll::Ready` and the three panics). #5 `ignore_value` is still **30 nodes** after every rule, and serde_json's `tri!` macro (its own `?`) hides every error exit |
| loops | 8–10 | Labeled loops, `break`/`continue` targets and loop-backs read correctly (`'main: loop` in #8) |
| async | 11–13 | Awaiting statements stand out. `#[cfg]`-gated tracing statements in #12 are shown with no hint that they are conditional |
| iterators | 14–16 | C2 keeps chains to one line. Closure bodies are hidden by design |
| macros | 17–18 | After C7 the charts are an honest linear chain of blocks, because these functions are mostly `let … = quote!{…}`. The flowchart says little about what they do |
| unsafe | 19–20 | `unsafe` regions show as groups; the content inside them is clear |

Problems to take into review, with candidate fixes (C8+ if adopted):

1. **Logging noise:** hide statement-level `log::*!`/`tracing::*!` calls, or merge them regardless of position.
2. **Try-like macros:** treat `tri!`/`try!`-style macros as `?` (a configurable list), so serde_json's exits appear.
3. **Trivial arm bodies:** arms that only yield a value (`Some(b) => b`, `=> None`) could put the value on the edge instead of a node.
4. **`#[cfg]` statements:** add a badge so conditional statements are marked.
5. **Codegen-style functions:** a flowchart may be the wrong view for them, which supports a "summary first" V3 interaction for low-branching functions.

## Scoring (to be filled in by two reviewers)

For each chart in [report.md](report.md), mark the four rubric criteria Y/N without reading the source first: 1 = gist in 30 s, 2 = exits obvious, 3 = fits a 600 px panel, 4 = nothing misleading. A chart is **readable** when all four are Y for both reviewers.

| # | Function | R1: 1 2 3 4 | R2: 1 2 3 4 | Readable |
|---|----------|-------------|-------------|----------|
| 1 | `Searcher::search_reader_impl` | | | |
| 2 | `MultiLine::run` | | | |
| 3 | `Core::sink_matched` | | | |
| 4 | `parse_escape` | | | |
| 5 | `Deserializer::ignore_value` | | | |
| 6 | `Parser::parse` | | | |
| 7 | `Op::poll` | | | |
| 8 | `LockedImpl::run_worker` | | | |
| 9 | `Semaphore::add_permits_locked` | | | |
| 10 | `Worker::get_work` | | | |
| 11 | `read_uring` | | | |
| 12 | `Barrier::wait_internal` | | | |
| 13 | `write_uring` | | | |
| 14 | `Ignore::matched_ignore` | | | |
| 15 | `TypesBuilder::build` | | | |
| 16 | `DecompressionMatcherBuilder::build` | | | |
| 17 | `deserialize` | | | |
| 18 | `deserialize_identifier` | | | |
| 19 | `Tx::find_block` | | | |
| 20 | `AtomicWaker::do_register` | | | |

## Not done yet

- **Human scoring** (plan tasks 4.1 and 5.1) and the iteration after it. The V3 section of `docs/01-vision.md` will be updated once the rules are settled.
- **Mermaid rendering check:** the report's charts have not been run through a Mermaid renderer. Label escaping is unit-tested, but the first look at `report.md` on GitHub is also the first real render.

## Follow-ups

1. Cache per-statement work (effects, labels) across C6 rebuilds; the largest functions currently pay for up to seven builds.
2. The preview should keep a `ParsedFile` per document and re-chart on caret moves without re-parsing.
3. C3 groups arms only when they are over the limit. Grouping identical arms might help below the limit too; decide after review.

## How to reproduce

```bash
cargo xtask fetch-corpus
```

```bash
cargo xtask s2-report
```

```bash
cargo run -p oxidoscope -- dump --fn load_config --format mermaid fixtures/flowchart/load_config.rs
```

```bash
cargo test -p oxidoscope-syntax --test flowchart
```
