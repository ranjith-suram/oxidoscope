# 1. Vision & Requirements

## Problem

Reading unfamiliar Rust is slow. Logic is split across `impl` blocks, trait impls and modules, and much of the control flow is hidden in `?`, `match` and `.await`. IDEs offer outlines and "go to definition", but nothing shows the shape of a file or a function at a glance.

## Goal

Open any `.rs` file and see, beside the editor, a live diagram of what the code does. Point at a module and see how it relates to the rest of the crate. The behaviour should be the same in VS Code and JetBrains IDEs.

## Core user experiences

### UX1: Preview beside the editor

- **VS Code:** an *Open Visual Preview to the Side* button in the editor title bar for `.rs` files, plus a command palette entry and a keybinding. The preview follows the active Rust editor, the same way Markdown preview does, and can be locked to one file.
- **JetBrains:** an Editor / Split / Preview toggle like the Markdown plugin's, or a docked tool window that follows the active editor. Which one is decided in spike S5 ([roadmap](04-roadmap.md)).
- The preview updates **as you type**, debounced, not only on save. It also works on code that does not compile yet.

### UX2: Point at a module and see its relationships

- Hovering a `mod foo;`, a `mod foo { … }` or a module path segment such as `crate::net::http` shows a compact relationship diagram and an *Open in preview* link.
- In the preview, the module view is interactive: expand and collapse, filters (public only, depth), and focus on one node.
- **Fallback**, if rich hovers turn out to be too limited in either IDE (spike S4): the preview pane follows the hovered or caret module instead.

### UX3: Navigate both ways

- When the caret is inside a function, the preview focuses that function's flowchart or highlights its card.
- Clicking a node in the preview reveals the matching code in the editor.

### UX4: Export

- Copy as **Mermaid** text to paste into READMEs or PRs, and save as **SVG**, **PNG** or **DOT**.

## Views

Each view needs one of three tiers of analysis data:

| Tier | Meaning | Cost | Limitations |
|------|---------|------|-------------|
| **S: Syntax** | Parse the single file only | Milliseconds; works on broken or unsaved code; no project loading | Cannot resolve names across files; cannot see macro-generated items |
| **P: Project** | Name resolution, types and trait impls across the workspace (rust-analyzer's engine) | Seconds to minutes to index; hundreds of MB of RAM on large workspaces | Needs `cargo metadata`; proc macros need a build |
| **C: Compiler** | MIR and borrow-checker facts | Requires code that compiles and a pinned nightly toolchain | Slow and fragile across rustc versions |

| # | View | What it shows | Tier | Phase |
|---|------|---------------|------|-------|
| V1 | **File map** | Every item in the file as cards: structs with fields, enums with variants, traits with methods, `impl` blocks attached to their type, free functions, consts and statics, and inline modules nested inside their parent | S | MVP |
| V2 | **Type relationships** | Class-diagram style: field-type composition, `impl Trait for Type`, derives, generic bounds. Tier S resolves names within the file only; tier P resolves them across the crate | S → P | MVP (S), v1 (P) |
| V3 | **Function flowchart** | Control flow of the function under the caret: branches, `match` arms, loops, early `return`s, `?` error exits, `.await` points, panic sites (`unwrap`, `expect`, `panic!`) and `unsafe` blocks | S (C for exact results) | MVP |
| V4 | **Call graph** | Which functions call which. Tier S matches calls by name within the file; tier P resolves them across the workspace | S → P | v1 |
| V5 | **Module relationships** | Parent and child modules, incoming and outgoing `use` edges, re-exports, the visibility of exported items, and orphan files | P (S for the `mod` tree only) | v1 |
| V6 | **Trait map** | Each trait and its implementors across the workspace, including blanket impls | P | v1.x |
| V7 | **Crate graph** | Workspace crates and their dependencies | `cargo metadata` | v1.x |
| V8 | **Deep mode** (opt-in) | Compiler-accurate control flow from MIR, drop points and borrow regions | C | Research |
| V9 | **Narrated summary** (opt-in) | A plain-language summary next to the flowchart, from a model the user configures | AI | Open question |

### Example: V3 function flowchart

Source:

```rust
fn load_config(path: &Path) -> Result<Config, Error> {
    let text = fs::read_to_string(path)?;
    let cfg: Config = toml::from_str(&text)?;
    if cfg.workers == 0 {
        return Err(Error::InvalidWorkers);
    }
    for plugin in &cfg.plugins {
        plugin.validate()?;
    }
    Ok(cfg)
}
```

The preview would render roughly the following. The real UI would use Rust-specific styling, for example red edges for `?` error exits.

```mermaid
flowchart TD
    A([load_config]) --> B["fs::read_to_string(path)"]
    B -- "? Err" --> X([return Err])
    B --> C["toml::from_str(text)"]
    C -- "? Err" --> X
    C --> D{"cfg.workers == 0"}
    D -- yes --> E([return Err InvalidWorkers])
    D -- no --> F[["for plugin in cfg.plugins"]]
    F --> G["plugin.validate()"]
    G -- "? Err" --> X
    G --> F
    F -- done --> H([return Ok cfg])
```

All of this can be derived from syntax alone (tier S). That is why V3 is in the MVP.

## Non-functional requirements

| Area | Requirement |
|------|-------------|
| Latency | Tier S preview refresh in **under 150 ms** after a keystroke, for files up to about 2,000 lines |
| Robustness | Works on unsaved and syntactically broken code, and degrades gracefully on very large files |
| Privacy | Fully local. Source code never leaves the machine, and any telemetry is opt-in |
| Look and feel | Follows the IDE theme (light, dark, high contrast) and uses IDE fonts |
| Accessibility | Keyboard navigation of the graph, readable labels, no meaning carried by colour alone |
| Remote development | Works in VS Code Remote (SSH, WSL, containers) and in JetBrains remote and split mode |
| Install footprint | The MVP needs no native binary. The later sidecar is bundled per platform or downloaded with checksum verification |

## Non-goals (v1)

- Editing code through diagrams.
- Runtime tracing or debugging (tokio-console and debuggers cover this).
- Ownership and borrow visualization, which RustOwl and Aquascope cover. Deep mode (V8) may revisit it.
- Languages other than Rust.
- Editors without a webview or custom-panel API, such as Zed and Neovim, at least for now.

## Target IDEs

| Family | Products | Notes |
|--------|----------|-------|
| VS Code | VS Code, VSCodium, Cursor, Windsurf, Eclipse Theia | Publish to both the VS Code Marketplace and Open VSX |
| JetBrains | RustRover, IntelliJ IDEA, CLion | Proposed minimum 2025.3, the first unified-distribution release. Should also work in IDEA without the Rust plugin, where `.rs` files are plain text |
