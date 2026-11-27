# 2. Landscape Research

*Researched 2026-11-26.* Facts about third-party projects (versions, licenses, activity) come from their repositories, docs and registries on that date. Re-check before depending on them. Items marked † come from prior knowledge and were not re-verified in this pass.

**Reuse verdicts**

| Verdict | Meaning |
|---------|---------|
| **Reuse** | Can be a dependency or embedded |
| **Learn** | Study the design but do not copy code, usually for license or architecture reasons |
| **Adjacent** | Overlapping problem space; useful for positioning |

## Summary: where the gap is

| Capability | Who does it today |
|------------|-------------------|
| Per-file "what does this code do" preview beside the editor | **Nobody** |
| Function-level control-flow diagram for Rust inside an IDE | **Nobody** (Charon's LLBC is the closest data source) |
| Module relationship graph | `cargo-modules` (CLI, DOT output) and rust-analyzer's crate graph (crates only, not modules) |
| Call graphs in an IDE | Crabviz and CodeGraph, both VS Code only |
| Ownership and lifetimes in an IDE | RustOwl, Flowistry, Aquascope, and RustRover's built-in lifetime view |
| The same views in VS Code **and** JetBrains | **Nobody**. RustOwl comes closest through a third-party JetBrains plugin, for lifetimes only |

The gap combines three things:

1. A Markdown-style live preview.
2. Rust-specific views (flowcharts, file maps, module relationships).
3. Parity across both IDE families.

## A. Rust-specific visualization in IDEs

| Project | What it does | IDEs | How it works | License | Verdict |
|---------|-------------|------|--------------|---------|---------|
| **rust-analyzer built-in views** | *View Crate Graph* renders workspace crates as an SVG. Also *View Memory Layout*, *View Syntax Tree*, *View HIR / MIR* and *View Item Tree* | VS Code (client-side commands) | The server computes the data (for example DOT for the crate graph) and the client renders it in a webview | MIT / Apache-2.0 | **Learn**: shows that "server computes, webview renders" works, and the `view_*` modules in `ra_ap_ide` are good references |
| **RustOwl** | Highlights ownership moves and lifetimes when you hover a variable, after save | VS Code and Open VSX, Neovim, Emacs; a JetBrains plugin exists as a third-party project | Its own LSP server plus rustc internals. The extension downloads the binary on activation | Check repo | **Adjacent**. Its binary auto-download is a useful pattern |
| **Flowistry** | "Focus mode": fades out code that does not affect the selection (information flow) | VS Code and Open VSX | `rustc_plugin`, nightly only. Alpha; last repo push Dec 2024 | MIT† | **Learn**: an IDE + rustc_plugin architecture |
| **Argus** | Interactive trait-inference tree debugger (PLDI 2025) | VS Code and Open VSX | `rustc_plugin` plus a panel UI. Research software that depends on the new trait solver | MIT† | **Learn**: shows rich panel UIs for Rust semantics |
| **Aquascope** | Diagrams of ownership permissions and runtime state | Mainly the web and mdBook (Brown's Rust Book experiment). IDE status not verified | `rustc_plugin` | MIT† | **Adjacent** |
| **RustViz**† | Ownership timeline SVGs from annotated code | Standalone, for teaching | Manual annotations | – | **Adjacent** |
| **RustRover built-ins** | Structure tool window, variable lifetime visualization for borrow errors, memory and disassembly views. Its diagram features are database-focused; **no Rust module or type diagrams were found** | RustRover | Closed-source Rust plugin | Proprietary | **Adjacent**: confirms there is room even inside RustRover |

## B. Language-agnostic graph extensions that cover Rust

| Project | What it does | How it works | License and activity | Verdict |
|---------|-------------|--------------|----------------------|---------|
| **Crabviz** | Interactive call graphs for files, folders or a single function. Exports to HTML or SVG | TypeScript VS Code extension. A Rust core compiled to **WASM** (`wasm-bindgen`) builds the graph. Data comes from VS Code's LSP proxies: `executeDocumentSymbolProvider`, `prepareCallHierarchy`, `provideIncoming/OutgoingCalls` and `executeImplementationProvider` | **AGPL-3.0**. About 1.4k stars; vscode v0.5.0 released Aug 2025. VS Code only, and "PRs for other editors are welcome" | **Learn only.** AGPL is incompatible with a permissive license, so **do not copy code**. Its approach, a Rust core in WASM fed by LSP data, matches our plan |
| **CodeGraph** (`codegraph-vscode`) | Dependency graph, call graph, impact analysis, plus AI chat and Language Model tools | TypeScript extension talking to a **Rust `tower-lsp` server** through custom requests (`codegraph/getCallGraph`, …). Parses Rust with `syn` and tree-sitter. Draws hand-rolled SVG with its own simple force layout | Apache-2.0. Small (around 5 stars); last changelog entry Dec 2024. VS Code only | **Learn**: a close analogue of our sidecar design, including custom LSP methods |
| Call-hierarchy graph extensions (various) | Graph from the generic LSP call hierarchy | VS Code `vscode.prepareCallHierarchy` and related commands ([freeCodeCamp walkthrough](https://www.freecodecamp.org/news/how-to-build-a-code-graph-in-typescript-using-vs-code-language-apis/)) | – | **Learn**: cheapest route to call graphs in VS Code |
| Nogic | Codebase map plus AI walkthroughs (Jan 2026) | Local indexing | JS, TS and Python only, **no Rust** | **Adjacent**: shows demand for this kind of tool |
| Sourcetrail and successors† | Interactive code explorer | C++ and Java indexers | Discontinued, then community forks | **Adjacent** |

## C. Rust analysis CLIs and small libraries

| Project | What it does | Notes | License | Verdict |
|---------|-------------|-------|---------|---------|
| **cargo-modules** | `structure` prints the module tree. `dependencies` prints a graph of internal "owns" and "uses" edges as DOT, with `--focus-on`, `--max-depth`, visibility filters and `--acyclic`. `orphans` finds unlinked files | Built on the `ra_ap_*` crates (rust-analyzer as a library). Mature; v0.26 on docs.rs | **MPL-2.0**, file-level copyleft | **Learn and maybe reuse.** The best reference for V5 (module relationships). Copied files would stay under MPL, so prefer re-implementing |
| `cargo tree` / cargo-depgraph† | Crate dependency trees and graphs | `cargo metadata` based | Various | **Reuse the idea** for V7: `cargo metadata` is enough |
| rudg | UML in DOT from Rust source | Uses rust-analyzer's syntax crate. Tiny (0.1.1) | Check | **Learn**: a proof that ra syntax works for diagram extraction |
| erd_rs, structiagram | Mermaid `classDiagram` of structs | Small; erd_rs needs `cargo expand` | Check | **Adjacent**: shows demand for Mermaid export |
| rust_code_visualizer, ruml, rust2uml/mml | Struct and enum relationships as PlantUML or DOT | Small or stale (ruml is from 2019) | Check | **Adjacent** |
| coviz | Call-graph CLI for Go and Rust | New and early (0.1.0) | Check | **Adjacent** |
| cargo-callgraph | Call graph from MIR | Status unknown, probably unmaintained | Check | **Adjacent** |
| rust-code-analysis† (Mozilla) | Code metrics: complexity, LOC | tree-sitter based | MPL-2.0 | **Adjacent**: complexity badges later |

## D. Analysis engines we can build on

This choice matters most technically.

| Engine | Level | Tolerates broken code | Cross-file | Macro expansion | API stability | Runs in WASM | License |
|--------|-------|----------------------|------------|-----------------|---------------|--------------|---------|
| **`ra_ap_syntax`** (rust-analyzer's parser)† | Lossless CST plus typed AST | ✅ | ❌ | ❌ | Version `0.0.x` with weekly releases, but the syntax layer changes slowly | ✅ expected (verify in spike S1) | MIT / Apache-2.0 |
| **tree-sitter-rust**† | CST plus query language | ✅ | ❌ | ❌ | Very stable | ✅ (`web-tree-sitter`) | MIT |
| **syn**† | Full AST (proc-macro standard) | ❌ needs valid code | ❌ | ❌ | Stable 2.x | ✅ | MIT / Apache-2.0 |
| **`ra_ap_ide` / `ra_ap_hir`** (+ `ra_ap_load-cargo`) | Full semantics: names, types, traits, call hierarchy | ✅ | ✅ | ✅ (proc macros need a build) | **Unstable**: `ra_ap_ide` is past 0.0.330, with breaking changes common | ❌ needs a filesystem and processes | MIT / Apache-2.0 |
| **The user's rust-analyzer via LSP** | Standard LSP (symbols, call hierarchy, references, implementations) plus RA extensions | ✅ | ✅ | ✅ | Stable protocol | n/a | n/a |
| rustdoc JSON† | Public API items and impls | ❌ | ✅ (per crate) | ✅ | Versioned format (`rustdoc-types`); nightly | ❌ | – |
| SCIP from `rust-analyzer scip`† | Offline symbol and reference index | ✅ | ✅ | ✅ | Stable format | ❌ | – |
| `rustc_plugin` / rustc driver | MIR, borrow facts | ❌ must compile | ✅ | ✅ | Pinned nightly; v0.13 pins `nightly-2025-03-03` | ❌ | MIT† |
| **Charon** (AeneasVerif) | MIR exported as JSON in **ULLBC/LLBC**, where LLBC restores structured `if`/`loop` control flow | ❌ must compile | ✅ | ✅ | Pinned rustc toolchain | ❌ | Apache-2.0† |

What this means for us:

- **Tier S (per file):** `ra_ap_syntax`. It tolerates broken code and offers typed AST nodes (`ast::Fn`, `ast::MatchExpr`, …), which make flowchart extraction straightforward. It can compile to WASM. Its trees and offsets are the same ones the semantic tier uses later. tree-sitter is the fallback if version churn becomes a burden.
- **Tier P (project):** `ra_ap_ide` and `ra_ap_hir` in our own sidecar, the way `cargo-modules` does it. The API is unstable, so isolate it behind one adapter crate.
- **Tier C (compiler):** later and opt-in. Charon's LLBC is the most attractive input for exact flowcharts because it is already structured control flow.

## E. UI and IDE building blocks

### Graph layout and rendering (web)

| Library | Strengths | Weaknesses | License |
|---------|-----------|------------|---------|
| **ELK.js**† | Layered (Sugiyama) layout, **compound and nested nodes** (modules inside modules), ports, orthogonal edges | Layout only, no rendering; best run in a Web Worker | EPL-2.0 |
| **xyflow** (React Flow / Svelte Flow)† | Custom HTML nodes (struct cards with fields), pan and zoom, minimap, good interaction | No layout, so pair it with ELK | MIT |
| Cytoscape.js† | Handles very large graphs; many layouts, including ELK and fcose adapters | Canvas rendering makes rich node content harder | MIT |
| Graphviz WASM (`@hpcc-js/wasm-graphviz`, `d3-graphviz`)† | Excellent static layouts; speaks DOT, which rust-analyzer and cargo-modules output | Little interactivity; node styling is limited | Apache-2.0 / BSD |
| Mermaid† | Text diagrams that render on GitHub. Ideal as an **export format** | Weak interactivity; layout control is limited | MIT |
| **Sprotty** + `sprotty-vscode` | Eclipse diagram framework with ELK integration and VS Code glue (webview panel manager, LSP relay) | Heavy abstractions; has no JetBrains glue | EPL-2.0 |

### IDE integration

| Piece | Notes |
|-------|-------|
| VS Code **Webview API**† | Markdown preview is a webview panel opened in `ViewColumn.Beside` from an `editor/title` button. Messaging uses `postMessage`, and the page needs a content security policy with a nonce |
| VS Code **hover** (`MarkdownString`) | Supports `supportHtml` (a safe HTML subset). Image hovers using data URIs exist in practice (gutter-preview). Whether **SVG** renders there is unverified (spike S4) |
| JetBrains **JCEF** (`JBCefBrowser`, `JBCefJSQuery`) | An embedded Chromium. From 2026.2 it is provided by the bundled *Web Browser (JCEF)* plugin. In split or remote mode **the browser runs on the client**, so serve assets from plugin resources, not a localhost server |
| JetBrains **`TextEditorWithPreview`**† | The class behind the Markdown plugin's Editor / Split / Preview toggle |
| JetBrains **LSP API** | Free in unified IntelliJ IDEA since **2025.2** ("limited feature set" without a subscription), and available in RustRover, CLion and others. The **client was open-sourced in the 2026.2 cycle**, with renamed public APIs |
| **LSP4IJ** (Red Hat) | Free LSP and DAP client for every IntelliJ-based IDE. Supports custom servers and requests and has an LSP console for debugging | 
| Type generation† | `typeshare` turns Rust types into TypeScript **and Kotlin**. Alternatives are `ts-rs` and `specta` (TypeScript only) or `schemars` (JSON Schema) |

## What this means for our design

1. **Don't build on another IDE's language engine.** RustRover has no rust-analyzer, and its Rust plugin is closed source with no stable public API. Relying on each IDE's engine would mean two backends that give different results. Own the analysis.
2. **Split by tier.** Syntax views must be instant and need no project load; semantic views can be lazy. Crabviz and CodeGraph both confirm that a Rust core behind a TypeScript extension works.
3. **One web UI for both IDEs.** VS Code webviews and JetBrains JCEF are both Chromium. Only the bridge (`postMessage` versus `JBCefJSQuery`) and theme mapping differ.
4. **LSP is the right pipe to the sidecar.** Both IDEs now have free LSP clients (vscode-languageclient; the JetBrains LSP API or LSP4IJ) that handle process lifecycle and unsaved-buffer sync, and a standard `hover` gives cross-IDE module hovers from one implementation.
5. **Watch licenses.** Crabviz is AGPL: learn from it, never copy. `cargo-modules` is MPL-2.0: re-implement rather than copy files. ELK.js and Sprotty are EPL-2.0, which is fine as unmodified dependencies.
6. **Mermaid export is cheap and wanted**, judging by the several small crates that do only that.

## Sources

- Crabviz: <https://github.com/chanhx/crabviz>; Thoughtworks Radar: <https://www.thoughtworks.com/radar/languages-and-frameworks/crabviz>
- CodeGraph: <https://github.com/anvanster/codegraph-vscode>
- cargo-modules: <https://github.com/regexident/cargo-modules>, <https://docs.rs/crate/cargo-modules/>
- rust-analyzer: crate graph <https://rust-lang.github.io/rust-analyzer/src/ide/view_crate_graph.rs.html>, memory layout <https://rust-lang.github.io/rust-analyzer/src/ide/view_memory_layout.rs.html>, manual <https://rust-analyzer.github.io/manual.html>
- RustOwl: <https://github.com/cordx56/rustowl>
- Flowistry: <https://github.com/willcrichton/flowistry>; rustc_plugin: <https://github.com/cognitive-engineering-lab/rustc_plugin>
- Argus: <https://cel.cs.brown.edu/blog/an-interactive-debugger-for-rust-trait-errors/>, <https://arxiv.org/abs/2504.18704>
- Charon: <https://github.com/AeneasVerif/charon>, <https://arxiv.org/abs/2410.18042>
- RustRover: diagrams <https://www.jetbrains.com/help/rust/diagrams.html>, lifetime visualization <https://www.jetbrains.com/help/rust/variable-lifetime-visualization.html>, licensing <https://blog.jetbrains.com/rust/2024/05/21/rustrover-is-released-and-includes-a-free-non-commercial-option/>
- JetBrains LSP: <https://blog.jetbrains.com/platform/2025/09/the-lsp-api-is-now-available-to-all-intellij-idea-users-and-plugin-developers/>, <https://blog.jetbrains.com/platform/2026/06/open-sourcing-the-lsp-client-api-in-intellij-idea-2026-2/>, <https://plugins.jetbrains.com/docs/intellij/language-server-protocol.html>
- LSP4IJ: <https://github.com/redhat-developer/lsp4ij>
- JCEF and split mode: <https://plugins.jetbrains.com/docs/intellij/embedded-browser-jcef.html>, <https://plugins.jetbrains.com/docs/intellij/split-mode-and-remote-development.html>
- Sprotty VS Code: <https://github.com/eclipse-sprotty/sprotty-vscode>
- Small UML and Mermaid crates: <https://docs.rs/crate/rudg/0.1.1>, <https://docs.rs/crate/erd_rs/latest>, <https://docs.rs/crate/rust_code_visualizer/latest>, <https://docs.rs/crate/coviz/0.1.0>
- cargo-callgraph: <https://github.com/robinmoussu/cargo-callgraph>
- Nogic: <https://marketplace.visualstudio.com/items?itemName=Nogic.nogic>
- gutter-preview (data-URI hovers): <https://github.com/kisstkondoros/gutter-preview>
