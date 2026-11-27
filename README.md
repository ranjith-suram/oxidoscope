# Oxidoscope

An IDE extension for **VS Code** and **JetBrains IDEs** that opens a live visual preview of a Rust file beside the editor, the way Markdown previews work, and shows a relationship graph when you point at a module.

> **Status:** research and design (2026-11-26). There is no code yet.

## Documents

| # | Document | Contents |
|---|----------|----------|
| 1 | [Vision & requirements](docs/01-vision.md) | What the extension does, the set of views, UX, non-goals |
| 2 | [Landscape research](docs/02-landscape.md) | What exists today, licenses, what to reuse and what to learn from |
| 3 | [Architecture & tech stack](docs/03-architecture.md) | Architecture options compared, the recommended stack, risks |
| 4 | [Roadmap & open decisions](docs/04-roadmap.md) | Spikes, phases, decisions that need an owner |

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
  - One **shared web UI**: TypeScript, React, xyflow and ELK.js.
  - Two **thin IDE shells**: a VS Code webview and a JetBrains JCEF browser.
- **First milestone:** a VS Code preview of one file (file map and function flowchart). It uses syntax analysis only and needs no native binary.

## Proposed repository layout

```
oxidoscope/
├── crates/        # Rust: IR, syntax + semantic analyzers, sidecar server, wasm wrapper, CLI
├── ui/            # Shared preview web app (one bundle, used by both IDEs)
├── editors/
│   ├── vscode/    # TypeScript extension
│   └── jetbrains/ # Kotlin plugin
└── docs/
```

## License

[MIT](LICENSE)
