# 3. Architecture & Tech Stack Options

## Constraints that shape the architecture

1. **Two IDE families with very different extension runtimes**: Node.js and TypeScript for VS Code, the JVM and Kotlin for JetBrains.
2. **Instant per-file views** that work on unsaved, broken code.
3. **Project-wide semantics** for module relationships, which needs a real Rust semantic engine.
4. **No dependence on the IDE's own Rust engine.** VS Code users run rust-analyzer; RustRover runs JetBrains' closed-source engine.
5. **Local only**, small install, works over remote development.

## Options considered

### Option A: UI-only extension on top of each IDE's Rust engine

- **VS Code:** query the user's rust-analyzer through the `vscode.execute*Provider` and `vscode.prepareCallHierarchy` commands, as Crabviz does, plus RA's custom requests.
- **JetBrains:** query the Rust plugin's PSI (its program structure tree).
- ✅ Fastest start in VS Code. No second indexer.
- ❌ Generic LSP cannot express module "uses" edges, field-type composition or flowcharts.
- ❌ The JetBrains half builds on a closed-source plugin with no stable API, and does not work in IDEA without the Rust plugin.
- ❌ Two backends that give different results.

### Option B: Standalone Rust analysis sidecar plus a shared web UI

- One native Rust binary, built on the `ra_ap_*` crates, serves graph data to both IDEs over LSP.
- ✅ The same results everywhere, and views tailored to Rust.
- ❌ Even per-file views need a native binary per platform, and the full semantic engine costs memory.

### Option C: Everything in WASM inside the web UI

- The analysis core is compiled to `wasm32` and runs inside the preview. The IDE shell only sends buffer text.
- ✅ No native binaries, identical behaviour in both IDEs, and it works in vscode.dev.
- ❌ Syntax only. No cross-file semantics, because `ra_ap_ide` needs a filesystem and `cargo`.

### Option D: Compiler-backed (`rustc_plugin` or Charon)

- ✅ Exact control flow and borrow facts.
- ❌ The code must compile, the project needs a pinned nightly, it is slow, and it breaks with rustc updates.
- Only suitable as an opt-in "deep mode".

### Option E (recommended): hybrid of C and B from one core, with D later

- **The syntax tier runs as WASM in the UI** (Option C), so the MVP ships without native binaries.
- **The project tier runs as a native sidecar** (Option B), started lazily when a semantic view is opened.
- Both are built from the **same Rust crates and the same graph IR**.
- Deep mode (Option D) can be added later as a separate optional backend that emits the same IR.

### Comparison

| Criterion | A | B | C | D | **E** |
|-----------|---|---|---|---|-------|
| Same behaviour in VS Code and JetBrains | ❌ | ✅ | ✅ | ✅ | ✅ |
| Per-file latency | ⚠️ waits on the LSP | ✅ | ✅✅ | ❌ | ✅✅ |
| Project semantics (modules, traits) | ⚠️ partial | ✅ | ❌ | ✅ | ✅ |
| Works on broken code | ✅ | ✅ | ✅ | ❌ | ✅ |
| MVP ships without native binaries | ✅ | ❌ | ✅ | ❌ | ✅ |
| Memory overhead | ✅ none | ⚠️ second indexer | ✅ | ⚠️ | ✅ until semantic views are used |
| Maintenance burden | ⚠️ two backends | ⚠️ `ra_ap` churn | ✅ | ❌ nightly churn | ⚠️ `ra_ap` churn, isolated |
| Works in vscode.dev (browser) | ⚠️ | ❌ | ✅ | ❌ | ✅ (syntax views) |

## Recommended architecture

```mermaid
flowchart LR
  subgraph Shells["IDE shells (thin)"]
    VS["VS Code extension<br/>TypeScript"]
    JB["JetBrains plugin<br/>Kotlin"]
  end
  subgraph UI["Shared preview UI (one bundle)"]
    APP["Svelte app<br/>Svelte Flow + ELK.js"]
    WASM["oxidoscope-syntax (WASM)<br/>tier S analysis"]
  end
  SRV["oxidoscope-server (native sidecar)<br/>tier P: ra_ap_* crates"]
  VS -- "webview postMessage" --> APP
  JB -- "JCEF JBCefJSQuery" --> APP
  APP --> WASM
  VS -- "LSP + oxidoscope/* requests" --> SRV
  JB -- "LSP + oxidoscope/* requests" --> SRV
```

**Data flow for the per-file preview (tier S):**

1. The shell sends `{uri, text, caret}` to the UI on open, on edit (debounced to about 80–100 ms) and on caret move.
2. The UI calls the WASM `analyze_file(text)`, which returns the graph IR.
3. ELK lays out the graph in a Web Worker and xyflow renders it.
4. A click on a node sends `reveal(span)` back to the shell, which moves the editor.

**Data flow for module relationships (tier P):**

1. The shell starts the sidecar on first use. The LSP client syncs open buffers to it.
2. A module view or hover sends `oxidoscope/moduleGraph {uri, position}`.
3. The sidecar queries its live `AnalysisHost` (rust-analyzer's incremental salsa database) and returns the IR.
4. For hovers, the sidecar answers standard `textDocument/hover` with a compact static diagram and an *Open in preview* command link.

## Component stack

### 1. Analysis core (Rust workspace)

| Crate | Responsibility | Key dependencies |
|-------|----------------|------------------|
| `oxidoscope-ir` | Graph IR types; serde; TypeScript and Kotlin type generation | `serde`, `typeshare` |
| `oxidoscope-syntax` | Tier S extractors: file map (V1), local type edges (V2-S), flowchart (V3), local call graph (V4-S) | `ra_ap_syntax` |
| `oxidoscope-semantic` | Tier P: module graph (V5), resolved type edges, call hierarchy, trait map (V6). The **only** crate that touches `ra_ap_ide` and `ra_ap_hir` | `ra_ap_ide`, `ra_ap_hir`, `ra_ap_load-cargo` |
| `oxidoscope-server` | LSP sidecar: document sync, `oxidoscope/*` requests, hover | `lsp-server` (rust-analyzer's own) or `tower-lsp-server` |
| `oxidoscope-wasm` | `wasm-bindgen` wrapper around `oxidoscope-syntax` | `wasm-bindgen`, `serde-wasm-bindgen` |
| `oxidoscope` (CLI) | `oxidoscope dump --view flowchart --format json\|mermaid\|dot\|svg file.rs`, used for tests, CI, docs and power users | `clap` |

**Why `ra_ap_syntax` rather than tree-sitter for tier S:**

- It tolerates errors and is lossless.
- Its typed AST (`ast::IfExpr`, `ast::MatchArm`, `ast::TryExpr`, …) maps directly onto flowchart nodes.
- It produces the same trees and offsets that the semantic tier works from, so node IDs and ranges line up across tiers.

The cost is `0.0.x` versioning. Pin a version and upgrade on a schedule. tree-sitter-rust is the fallback.

**Why our own semantic engine rather than reusing the IDE's:** see Option A above. To keep memory down, the sidecar starts only when a tier P view or module hover is first requested, and it can be turned off in settings. A later optimisation, *prefer the running rust-analyzer when available* in VS Code, stays possible because the UI consumes IR, not engine-specific data.

### 2. Graph IR (the central contract)

Every backend (syntax, semantic, and later compiler) emits the IR. The UI and the exporters consume only the IR.

```rust
pub struct Graph {
    pub schema_version: u32,
    pub view: ViewKind,               // FileMap | TypeGraph | Flowchart | CallGraph | ModuleGraph | ...
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub groups: Vec<Group>,           // nesting: module ⊃ items, impl ⊃ methods, loop ⊃ body
    pub diagnostics: Vec<Note>,       // e.g. "macro-generated items not shown (syntax tier)"
}

pub struct Node {
    pub id: NodeId,                   // stable across edits where possible (path-based, not index-based)
    pub kind: NodeKind,
    pub label: String,
    pub detail: Option<String>,       // signature, field type, condition text
    pub range: Option<Range>,         // LSP-style line + UTF-16 column (what both IDEs use)
    pub group: Option<GroupId>,
    pub badges: Vec<Badge>,           // pub, async, unsafe, const, #[test], derive(...)
}

pub enum NodeKind {
    // items
    Module, Struct, Enum, Union, Trait, Impl, Fn, Const, Static, TypeAlias, Macro, Field, Variant,
    // flowchart
    Entry, Exit, Stmt, Branch, Loop, MatchArm, Await, ErrorExit, Panic, UnsafeBlock,
}

pub enum EdgeKind {
    Contains, Implements, FieldType, Derives, Bound, Uses, ReExports, Calls,
    ControlFlow, ErrorFlow, LoopBack,
}
```

Design rules:

- **No coordinates in the IR.** The UI does layout. Static hover SVGs are the one exception, and the sidecar renders those itself.
- **Ranges use LSP line and UTF-16 column**, because VS Code positions and JetBrains document offsets are both UTF-16. Convert once, in the core.
- **Versioned schema**, with generated TypeScript and Kotlin types so the UI and shells never drift from the core.

### 3. Protocol: shells to sidecar

The sidecar is a **minimal LSP server** with LSP framing over stdio.

| Method | Kind | Purpose |
|--------|------|---------|
| `initialize` | standard | Advertise **only** `textDocumentSync` and, optionally, `hoverProvider`. No diagnostics or completion, so nothing competes with rust-analyzer or RustRover |
| `textDocument/didOpen`, `didChange` | standard | Unsaved buffer content, handled for us by the LSP client libraries |
| `textDocument/hover` | standard | Module-relationship hover card for UX2, one implementation for both IDEs |
| `oxidoscope/moduleGraph`, `typeGraph`, `callGraph`, `traitMap` | custom request | Return graph IR for a URI and position, with options such as depth, visibility and focus |
| `$/progress` | standard | Indexing progress |

**Why LSP rather than a bespoke JSON-RPC protocol:** both IDE families have free, maintained LSP clients that handle process lifecycle, restarts, buffer sync and logging:

- VS Code: `vscode-languageclient`.
- JetBrains: the platform LSP API, or LSP4IJ.

Using LSP means we write none of that ourselves.

### 4. Shared preview UI

| Concern | Choice | Alternatives |
|---------|--------|--------------|
| Language and build | TypeScript, **Vite** building one self-contained bundle (HTML, JS, CSS and the `.wasm` file) | – |
| Framework | **Svelte 5** (decided, D4): small bundles and simple reactivity, a good fit for a webview | React with React Flow (larger ecosystem, same xyflow core) |
| Graph rendering | **`@xyflow/svelte`** (Svelte Flow), with custom node components such as struct cards with field lists and flowchart shapes | Cytoscape.js for very large graphs |
| Layout | **ELK.js** in a Web Worker: layered layout for flowcharts and call graphs, compound nodes for nested modules | Graphviz WASM for DOT-quality static layout |
| Export | Mermaid (generated from the IR), SVG and PNG (DOM to image), DOT | – |
| Host abstraction | A `HostBridge` interface with three implementations: VS Code (`acquireVsCodeApi().postMessage`), JetBrains (an injected `JBCefJSQuery` function plus `executeJavaScript`), and a **mock host for browser development** | – |
| Theming | The UI's own CSS tokens, mapped from `--vscode-*` variables, or from IntelliJ `UIManager`/`JBColor` values pushed through the bridge | – |

The mock host lets the whole UI be developed and tested in a normal browser with Vite hot reload and Playwright, without launching an IDE.

### 5. VS Code shell (`editors/vscode`)

- TypeScript, **esbuild**, `vscode-languageclient` (connected only when the sidecar is enabled).
- **Preview:**
  - A `createWebviewPanel` opened in `ViewColumn.Beside`.
  - An `editor/title` button with `when: resourceLangId == rust`.
  - A `WebviewPanelSerializer` to restore the preview across reloads.
  - A strict content security policy with a nonce, and `localResourceRoots` limited to the UI bundle.
- **Sync:** `onDidChangeTextDocument` (debounced), `onDidChangeTextEditorSelection` and `onDidChangeActiveTextEditor` feed the bridge; `reveal` messages move the editor.
- **Hover:** served by the sidecar through LSP, falling back to a local `HoverProvider` with a summary only.
- **Packaging:**
  - Platform-specific VSIX files via `vsce package --target`, for linux-x64/arm64, darwin-x64/arm64, win32-x64/arm64 and alpine-x64, each with its sidecar binary.
  - A **web (universal) build** with tier S only, for vscode.dev.
  - Publish to the **VS Code Marketplace and Open VSX**, which reaches Cursor, VSCodium, Windsurf and Theia.

### 6. JetBrains shell (`editors/jetbrains`)

- Kotlin, **IntelliJ Platform Gradle Plugin 2.x**, with a proposed minimum platform of **2025.3** (the first unified-distribution release).
- **Plugin dependencies:**
  - `com.intellij.modules.platform`.
  - The bundled *Web Browser (JCEF)* plugin, which provides JCEF from 2026.2.
  - An *optional* dependency on the Rust plugin for PSI-aware caret mapping. Everything else works without it, including in IDEA where `.rs` files are plain text.
- **Where the preview lives** (decided in spike S5):
  - **(a)** A `FileEditorProvider` that wraps the default text editor in a **`TextEditorWithPreview`**, giving the Markdown-style Editor / Split / Preview toggle. It must not disturb RustRover's editor features.
  - **(b)** A tool window anchored on the right that follows the active editor, like the Structure view. This is the safest option.
- **Web view:**
  - `JBCefBrowser` serving the UI bundle from plugin resources through a JCEF resource request handler. There is **no localhost server**, because in split or remote mode JCEF runs on the client.
  - `JBCefJSQuery` handles JS → Kotlin calls; `executeJavaScript` handles Kotlin → JS calls.
- **Sync:** `DocumentListener`, `CaretListener` and `FileEditorManagerListener` feed the bridge; `reveal` uses `OpenFileDescriptor`.
- **LSP client:** the **platform LSP API** (free since 2025.2, client open-sourced in the 2026.2 cycle; adopt the renamed APIs). LSP4IJ is the fallback if the platform API's free tier limits custom requests.
- **Binary distribution:** bundle all platform binaries in the plugin zip, or download on first run with SHA-256 verification, the way RustOwl does. Decide based on plugin size.

### 7. Repository, build and CI

```
oxidoscope/
├── Cargo.toml                 # cargo workspace
├── crates/
│   ├── ir/                    # oxidoscope-ir
│   ├── syntax/                # oxidoscope-syntax
│   ├── semantic/              # oxidoscope-semantic
│   ├── server/                # oxidoscope-server
│   ├── wasm/                  # oxidoscope-wasm
│   └── cli/                   # oxidoscope (binary; `cargo install oxidoscope`)
├── ui/                        # Vite + Svelte app (pnpm workspace member)
├── editors/vscode/            # pnpm workspace member
├── editors/jetbrains/         # Gradle project
├── fixtures/                  # sample crates and .rs files for snapshot tests
├── xtask/                     # `cargo xtask build-all | package | gen-types`
└── docs/
```

- **Orchestration:** `cargo xtask` with Rust-only tooling, or `just`. Both are reasonable.
- **CI (GitHub Actions):**
  - `cargo test`, then build the WASM with `wasm-bindgen` and `wasm-opt`.
  - A build matrix for the sidecar (`cargo-zigbuild` or `cross`).
  - Build the UI, then package the VSIX files and the JetBrains zip.
- **Tests:**
  - `insta` snapshot tests of the IR for every fixture.
  - Vitest and Playwright for the UI against the mock host.
  - `@vscode/test-cli` for VS Code integration tests.
  - IntelliJ Starter/Driver UI tests, used lightly.
- **Type generation:** `cargo xtask gen-types` runs typeshare to produce `ui/src/ir.gen.ts` and `editors/jetbrains/.../Ir.kt`, and CI fails if the outputs drift.

### 8. Licensing

- **Chosen:** MIT (see `LICENSE`).
- **Compatible as dependencies:** `ra_ap_*` (MIT/Apache), xyflow (MIT), ELK.js (EPL-2.0, used unmodified), LSP4IJ (EPL-2.0).
- **Do not copy code from** Crabviz (AGPL-3.0). For `cargo-modules` (MPL-2.0), re-implement instead of copying files.

## Performance and scaling strategy

| Concern | Approach |
|---------|----------|
| Keystroke latency | Tier S runs in WASM on a debounced timer. Only the changed view is re-extracted; ELK runs off the main thread and earlier layouts are cached by node-ID set |
| Semantic memory | The sidecar is lazy, idle-timeout shutdown is configurable, and an *off* switch exists |
| Incremental semantics | Keep one live `AnalysisHost` and apply `didChange` edits to it (rust-analyzer's salsa incrementality) |
| Large graphs | Progressive disclosure: modules start collapsed, and `--focus-on`/`--max-depth`-style controls (borrowed from cargo-modules), search and highlighting help. Hard caps produce a "too large, narrow the focus" state |
| Macro-heavy code | The syntax tier shows macro invocations as distinct nodes. The semantic tier can expand them; badges mark macro-generated items |

## Risks

| # | Risk | Impact | Mitigation | Spike |
|---|------|--------|------------|-------|
| R1 | `ra_ap_*` API churn | Ongoing maintenance | Confine it to `oxidoscope-semantic`; pin versions and bump monthly; keep tree-sitter as the tier S fallback | S6 |
| R2 | `ra_ap_syntax` cannot be built or is too large for `wasm32` | MVP architecture | ✅ Retired by S1: builds, 138 KB gzipped, fast. Its `Parse` drop thread panics on `wasm32`; trees are built via public APIs instead (`crates/syntax/src/parse.rs`) | S1 |
| R3 | Flowcharts are unreadable for real functions (long `match`es, closures, iterator chains) | Core value | ✅ Retired by S2: 20 of 20 corpus functions scored readable with collapse rules C1–C7; p95 build time ~3 ms | S2 |
| R4 | JCEF quirks: remote and split mode, DevTools access, rendering glitches | JetBrains UX | Self-contained bundle; a static SVG fallback; test in a real split-mode setup | S3 |
| R5 | Rich hovers (SVG) not supported in one IDE | UX2 | The preview pane follows the hover or caret instead | S4 |
| R6 | `TextEditorWithPreview` around `.rs` files conflicts with the Rust plugin | JetBrains UX | Use the tool-window option instead | S5 |
| R7 | The sidecar LSP clashes with rust-analyzer or RustRover (duplicate features, focus stealing) | Both IDEs | Advertise minimal capabilities; integration tests | S7 |
| R8 | A second semantic engine doubles memory on large workspaces | Adoption | Lazy start, an off switch, and later an option to reuse rust-analyzer in VS Code | S6 |
