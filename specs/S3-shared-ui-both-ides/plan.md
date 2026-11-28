# S3 Plan: One UI in Both IDEs

Spec: [spec.md](spec.md). Time box: 4 days.

## Approach

Get the untested skeleton building first, then grow it in thin vertical slices that run in **both** shells before moving on: render a graph → messaging → caret and reveal → theme → workers and WASM. Never let one shell get ahead by more than one slice; that is the discipline D1 needs.

## Tasks

### Day 1: First builds

- [ ] **1.1** Install Node.js 22+ and pnpm (the version in the root `package.json`). `pnpm install`; commit `pnpm-lock.yaml`.
- [ ] **1.2** `pnpm --filter @oxidoscope/ui build`. Check R2: output names under Vite 8 (Rolldown). If `build.rollupOptions` is ignored, switch to `build.rolldownOptions`.
- [ ] **1.3** `pnpm --filter @oxidoscope/ui check` and `pnpm --filter oxidoscope check`; fix type errors in the skeleton.
- [ ] **1.4** VS Code: add `.vscode/launch.json` (extension host with `editors/vscode` as the extension path). Open a `.rs` file, run *Oxidoscope: Open Visual Preview to the Side*, confirm the placeholder shows the document and caret line, and that *Reveal line 1* works.
- [ ] **1.5** JetBrains: `gradle wrapper --gradle-version 9.9.3` in `editors/jetbrains` and commit the wrapper. `./gradlew runIde`; fix compile errors; confirm the tool window shows the same placeholder behaviour.

### Day 2: Graph rendering and messaging

- [ ] **2.1** Add `fixtures/ir/load_config.flowchart.json`: a hand-written IR graph matching the `load_config` chart in `docs/01-vision.md`.
- [ ] **2.2** UI: `src/graph/Graph.svelte` rendering IR nodes and edges with `@xyflow/svelte`, basic shapes per `NodeKind`, and `src/graph/layout.ts` calling ELK (layered, top-down).
- [ ] **2.3** Move ELK into a Web Worker (Vite `?worker` import). Adjust the VS Code CSP (`worker-src`) as needed.
- [ ] **2.4** Protocol v1: add `highlight` (shell → UI: node IDs or a range) and confirm `reveal` carries a full range. Mirror in `extension.ts` and Kotlin.
- [ ] **2.5** Measure message round trip (E3): a dev-only `ping`/`pong` pair, timed in the UI, 100 samples per shell.

### Day 3: JetBrains asset serving, caret/reveal, theme

- [ ] **3.1** JCEF asset serving: implement the resource-handler approach (serve `/ui/*` from the plugin jar under a fixed origin such as `http://oxidoscope.localhost/`). Keep the inline approach behind a flag for comparison. Try the worker and S1's `.wasm` module under each; record which work. Then run the S1 benchmark page (`ui/bench.html`) in JCEF and add the numbers to S1's results (S1 E2/E3 for JCEF).
- [ ] **3.2** UTF-16 positions in Kotlin: convert from document offsets (`document.getLineStartOffset`, then count UTF-16 units, which Kotlin `String` already uses) instead of logical columns. Unit test with tabs and emoji.
- [ ] **3.3** Caret → `highlight`; node click → `reveal` with the node's range, in both shells.
- [ ] **3.4** Theme, JetBrains: on look-and-feel and editor-scheme changes (`LafManagerListener`, `EditorColorsManager` topic), send a `theme` message with background, foreground, muted, accent, border, UI font and editor font. VS Code: confirm the `--vscode-*` mapping updates live.

### Day 4: Hardening, measurements, write-up

- [ ] **4.1** Disposal (R5): open and close the preview 20 times in each shell; check for leaked listeners and browser instances (JetBrains: `Disposer` debug mode; VS Code: listener counts in the extension host).
- [ ] **4.2** Run on all four targets: VS Code 1.90 and stable, IntelliJ IDEA 2025.3, RustRover 2025.3. Record E1–E6 per target.
- [ ] **4.3** CI: add jobs for `pnpm build` + checks, VS Code packaging (`vsce package`), and `./gradlew buildPlugin verifyPlugin`.
- [ ] **4.4** Optional, if a setup is available: smoke test in JetBrains split mode (JCEF on the client) and VS Code Remote SSH.
- [ ] **4.5** Write `results.md`: screenshots per IDE, measurements, the three decisions (asset serving, theme mapping, protocol v1), and shell quirks. Update the specs index status and the architecture doc where decisions differ from it.

## Files touched

| Path | Change |
|------|--------|
| `ui/src/graph/` | `Graph.svelte`, `layout.ts`, ELK worker |
| `ui/src/host/` | Protocol v1 (`highlight`, ping/pong for dev) |
| `ui/vite.config.ts` | Output naming under Vite 8, worker naming |
| `editors/vscode/src/extension.ts` | Protocol v1, CSP for workers |
| `editors/jetbrains/src/main/kotlin/…` | Resource handler, UTF-16 positions, theme listener, protocol v1 |
| `editors/jetbrains/gradle/`, `gradlew*` | Wrapper |
| `fixtures/ir/` | Hand-written IR fixture |
| `.vscode/launch.json`, `.github/workflows/ci.yml`, `pnpm-lock.yaml` | Tooling |

## Risks during the spike

| Risk | Response |
|------|----------|
| Skeleton versions incompatible (Vite 8, `@xyflow/svelte` 2, IntelliJ Platform Gradle Plugin 2.20) | Fix forward; record the working set in `results.md` |
| Workers or WASM blocked under inline HTML in JCEF | This is expected; it is why the resource handler is task 3.1 |
| Hand-rolled JSON in the Kotlin bridge proves fragile | Add `kotlinx.serialization` now rather than waiting for generated types |
