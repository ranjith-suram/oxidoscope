# S3: One UI in Both IDEs

| | |
|---|---|
| **Status** | Draft |
| **Date** | 2026-11-27 |
| **Time box** | 4 days |
| **Feeds** | D1 (both IDEs from day one), risk R4, Phase 1 |
| **Related** | [Architecture §4–6](../../docs/03-architecture.md#4-shared-preview-ui), [S1](../S1-wasm-syntax-core/spec.md) (WASM loading) |

## Question

Does **one** Svelte UI bundle run in both a VS Code webview and a JetBrains JCEF browser, with two-way messaging, live theme sync, a rendered graph (Svelte Flow with ELK layout in a Web Worker) and a loaded WASM module, without per-IDE forks of the UI?

## Why it matters

D1 commits to shipping both IDEs from day one. That is only affordable if the shells stay thin and the UI is genuinely shared. This spike is also the first real build of the skeleton's UI, VS Code and JetBrains code, which has not been compiled yet.

## Scope

**In scope**

- First builds: `pnpm install` (commit the lockfile), the Gradle wrapper (commit it), `pnpm build`, the VS Code extension host, `./gradlew runIde`.
- A "hello graph": a fixed IR graph (a fixture JSON, for example the hand-drawn `load_config` flowchart) rendered with `@xyflow/svelte`, laid out by ELK.js running in a Web Worker.
- The full message protocol round trip in both shells: `ready`, `document`, `caret`, `theme`, `reveal`, `log`, plus a new `highlight` for caret → node.
- Caret sync (caret line highlights the matching node) and reveal (clicking a node moves the editor selection).
- Theme sync: switching light/dark in the IDE restyles the preview without reload.
- Asset loading in JCEF: choose between inline HTML (the skeleton's approach), a JCEF resource request handler serving `/ui` from the plugin jar under a fixed origin, and files extracted to a temp directory loaded via `file://`.
- Loading a `.wasm` module and starting a Web Worker under each shell's security model (VS Code CSP; JCEF origin rules).
- Targets: VS Code 1.90 and current stable; IntelliJ IDEA 2025.3; RustRover 2025.3.

**Out of scope**

- Real analysis (S1, S2): the graph is a fixture.
- Where the JetBrains preview finally lives (S5): the tool window is used here.
- Remote and split mode, beyond an optional smoke test if a setup is at hand.
- Visual design of nodes beyond basic shapes.

## Requirements

1. **R1 Single bundle:** both shells load the same `ui/dist` output. Shell-specific code lives only in `ui/src/host/*`.
2. **R2 Fixed file names:** the build emits `index.html`, `oxidoscope.js`, `oxidoscope.css` (plus worker and `.wasm` assets with predictable names), verified under Vite 8.
3. **R3 Protocol v1:** `ui/src/host/protocol.ts` is final for Phase 1 and mirrored in the VS Code shell (TypeScript) and the JetBrains shell (Kotlin). Positions are zero-based line + UTF-16 column in both shells; JetBrains converts from document offsets, not logical columns.
4. **R4 Security:** no CSP violations in the VS Code webview console; the VS Code CSP stays nonce-based (no `'unsafe-eval'`). JCEF pages cannot reach the network.
5. **R5 Disposal:** closing the preview or the project releases the browser, listeners and the JS query in JetBrains, and the panel and listeners in VS Code (no leaks after 20 open/close cycles).

## Exit criteria

| # | Criterion | Target |
|---|-----------|--------|
| E1 | Hello graph renders | In all four target IDE builds |
| E2 | Reveal and caret sync | Work both ways in both shells |
| E3 | Message round trip (UI → shell → UI) | ≤ 50 ms p95 |
| E4 | Theme switch | Applies live in both shells |
| E5 | ELK in a Web Worker and WASM load | Work in both shells |
| E6 | Time to first render after opening the preview | ≤ 500 ms on a typical dev laptop |
| E7 | R1–R5 | All pass |

## Decisions this spike makes

- **JCEF asset serving:** inline, resource handler, or `file://`. The expected winner is the resource handler, since workers and `.wasm` need real URLs and it works in split mode, where JCEF runs on the client.
- **Theme mapping:** which IntelliJ colors (editor scheme vs. UI look-and-feel) map to the UI tokens.
- **Protocol v1** contents.

## Deliverables

- Updated `ui/`, `editors/vscode/` and `editors/jetbrains/`, all building and running. This is the Phase 1 base, not throwaway.
- `pnpm-lock.yaml` and the Gradle wrapper committed; CI extended with UI, VS Code and JetBrains build jobs.
- `.vscode/launch.json` for the extension host.
- `results.md` with screenshots from each IDE, the measurements, the decisions above and a list of shell-specific quirks found.
