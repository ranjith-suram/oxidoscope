# Oxidoscope

An IDE extension for **VS Code** and **JetBrains IDEs** that opens a live visual preview of a Rust file beside the editor, the way Markdown previews work, and shows a relationship graph when you point at a module.

> **Status:** S1 done (WASM syntax core); S2 done (flowchart extraction); S3 in progress (shared UI builds and renders flowcharts from WASM in the browser and in IntelliJ IDEA; interactive IDE checks pending).

## Documents

| # | Document | Contents |
|---|----------|----------|
| 1 | [Vision & requirements](docs/01-vision.md) | What the extension does, the set of views, UX, non-goals |
| 2 | [Landscape research](docs/02-landscape.md) | What exists today, licenses, what to reuse and what to learn from |
| 3 | [Architecture & tech stack](docs/03-architecture.md) | Architecture options compared, the recommended stack, risks |
| 4 | [Roadmap & open decisions](docs/04-roadmap.md) | Spikes, phases, decisions that need an owner |
| – | [Specs](specs/README.md) | Spike specs and plans: S1 WASM syntax core, S2 flowchart extraction, S3 one UI in both IDEs |

## Research summary

- **Nothing does this today.** What exists falls into four groups:
  - CLIs such as `cargo-modules`.
  - VS Code-only call-graph extensions such as Crabviz and CodeGraph.
  - Compiler research tools for ownership and traits, such as RustOwl, Flowistry, Argus and Aquascope.
  - Single-purpose rust-analyzer commands such as View Crate Graph.

  None of them gives a per-file "what does this code do" preview, and none ships the same views in both VS Code and JetBrains.
- **Recommended architecture:**
  - One **Rust analysis core**, compiled two ways:
    - **WASM**, for instant per-file syntax views that run inside the preview.
    - A **native sidecar**, for project-wide semantics built on rust-analyzer's `ra_ap_*` crates.
  - One **shared web UI**: TypeScript, Svelte, Svelte Flow (xyflow) and ELK.js.
  - Two **thin IDE shells**: a VS Code webview and a JetBrains JCEF browser.
- **First milestone:** a preview of one file (file map and function flowchart) in **both VS Code and JetBrains**. It uses syntax analysis only and needs no native binary.

## Repository layout

```
oxidoscope/
├── crates/
│   ├── ir/          # oxidoscope-ir: graph IR shared by every backend and the UI
│   ├── syntax/      # oxidoscope-syntax: tier S parser, line index, file map, flowchart
│   ├── semantic/    # oxidoscope-semantic: tier P, Phase 2 (empty)
│   ├── server/      # oxidoscope-server: LSP sidecar, Phase 2 (stub)
│   ├── wasm/        # oxidoscope-wasm: wasm-bindgen wrapper used by the UI
│   └── cli/         # oxidoscope: `oxidoscope dump`, JSON or Mermaid output
├── xtask/           # `cargo xtask build-wasm | fetch-corpus | bench-* | s2-report`
├── ui/              # Shared preview app: Svelte 5 + Vite, one bundle for both IDEs
├── editors/
│   ├── vscode/      # TypeScript extension: webview beside the editor
│   └── jetbrains/   # Kotlin plugin: JCEF tool window
├── fixtures/        # Sample .rs files for tests and spikes
├── specs/           # Spike specs and plans (S1–S3)
└── docs/
```

## Development

Prerequisites: Rust (stable) with the `wasm32-unknown-unknown` target, Node.js 22+ with pnpm, and JDK 21.

```bash
cargo test --workspace
```

```bash
cargo run -p oxidoscope -- dump --fn load_config --format mermaid fixtures/flowchart/load_config.rs
```

`--list-fns` lists the function names `--fn` accepts (`name`, `Type::method`, `module::name`).

```bash
pnpm install && pnpm build
```

```bash
pnpm dev:ui
```

`pnpm dev:ui` runs the preview in a plain browser against a mock host, with no IDE needed.

- **VS Code:** after `pnpm build`, run the "Oxidoscope: VS Code extension" launch configuration (F5) from the repo root.
- **JetBrains:** in `editors/jetbrains`, run `./gradlew runIde` after building the UI (`-PrunIdeProject=<dir>` opens a project right away; `oxidoscope.dev=true` is set, which shows the timing footer).

> The UI also needs the WASM module: run `cargo xtask build-wasm` (needs the `wasm32-unknown-unknown` target and `wasm-bindgen-cli` 0.2.130) before `pnpm build`.

## License

[MIT](LICENSE)
