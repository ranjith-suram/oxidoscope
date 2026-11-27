# 4. Roadmap & Open Decisions

## Phase 0: Spikes

Small throwaway prototypes that remove the risks listed in [03-architecture.md](03-architecture.md#risks). Run S1–S3 first, because they block the MVP.

| Spike | Question | Exit criteria |
|-------|----------|---------------|
| **S1** WASM syntax core | Does `ra_ap_syntax` build for `wasm32-unknown-unknown`, and how big and fast is it? | Bundle under ~2 MB gzipped; parses a 2,000-line file in under 30 ms inside a webview. Otherwise switch to `web-tree-sitter` |
| **S2** Flowchart extraction | Can V3 flowcharts stay readable for real code? | Prototype runs on about 20 functions from tokio, serde and ripgrep; at least 15 are judged readable at a glance; collapse rules written down |
| **S3** One UI in both IDEs | Does the same bundle run in a VS Code webview **and** JetBrains JCEF, with two-way messaging and theme sync? | A "hello graph" renders in both. Clicking a node moves the editor caret, and theme changes apply live |
| **S4** Rich hovers | Can a hover show an SVG diagram? | Tested in VS Code (`MarkdownString` with a data-URI image or `supportHtml`) and in JetBrains (LSP hover or documentation popup). Results recorded, with the fallback chosen if needed |
| **S5** JetBrains preview location | `TextEditorWithPreview` around `.rs` files, or a tool window? | Tested in RustRover with the Rust plugin: completion, inspections and navigation unaffected. Decision recorded |
| **S6** Semantic sidecar | How much do time and memory cost to load a real workspace with `ra_ap_load-cargo` and extract a module graph? | Numbers for one small and one medium workspace (for example ripgrep). V5 graph extracted, re-implementing the approach of `cargo-modules dependencies` |
| **S7** LSP coexistence | Does a minimal-capability LSP server run cleanly next to rust-analyzer and RustRover? | No duplicate diagnostics or completions; hovers merge sensibly in both IDEs |

## Phase 1: MVP (VS Code, tier S, no native binary)

- Cargo workspace with `oxidoscope-ir`, `oxidoscope-syntax`, `oxidoscope-wasm` and the `oxidoscope` CLI, plus the `ui/` app and `editors/vscode`.
- **V1 file map** and **V3 function flowchart**, with **V2 type relationships within the file**.
- Preview to the side, live updates on edit, caret sync, click to reveal, theme support.
- Export to Mermaid and SVG.
- Snapshot tests on fixtures, and UI tests against the mock host.
- **Release:** preview builds on the VS Code Marketplace and Open VSX, including the web build for vscode.dev.

**Done when:** opening any `.rs` file in a real crate gives a useful preview within 150 ms of each edit, with no native binary.

## Phase 2: JetBrains parity for Phase 1

- `editors/jetbrains` hosts the same UI bundle in JCEF, in the location chosen in S5.
- Document and caret sync, reveal, and theme mapping from IntelliJ look-and-feel colours.
- **Release:** JetBrains Marketplace preview channel.

**Done when:** feature parity with Phase 1 in RustRover and IntelliJ IDEA, with and without the Rust plugin.

## Phase 3: Project tier (sidecar)

- `oxidoscope-semantic` and `oxidoscope-server`; LSP clients in both shells; lazy start; progress reporting.
- **V5 module relationships**, from both the preview and the **hover** (UX2).
- **V2** with types resolved across the crate, and **V4 call graph** across the workspace.
- Per-platform binary packaging (platform-specific VSIX files; bundled or downloaded binaries for JetBrains).

**Done when:** hovering a `mod` in a medium workspace shows its relationships, and memory overhead is measured and documented.

## Phase 4: Breadth and polish

- **V6 trait map** and **V7 crate graph**.
- Large-graph UX (focus, depth, search, collapse), performance budgets enforced in CI.
- Remote development testing: VS Code Remote and WSL, JetBrains split mode.
- Accessibility pass. A decision on opt-in telemetry.

## Phase 5: Optional and research

- **V8 deep mode:** compiler-accurate flowcharts from Charon's LLBC or `rustc_plugin`, as a separate opt-in backend emitting the same IR.
- **V9 narrated summaries:** only if wanted, and only with a model the user configures and nothing sent anywhere by default.
- Other hosts: Eclipse Theia already works through the VS Code extension. Revisit Zed and Neovim if they gain webview or custom-panel APIs.

## Decisions needed

| # | Decision | Options | Recommendation |
|---|----------|---------|----------------|
| D1 | Which IDE first? | VS Code first, or both from day one | **VS Code first.** Faster iteration, and the shared UI means JetBrains reuses about 80% of the work. S3 still proves JCEF early |
| D2 | MVP views | File map + flowchart, file map + call graph, or module graph first | **File map + flowchart.** Most "what does this code do" value, and syntax-only |
| D3 | Tier S parser | `ra_ap_syntax` or tree-sitter-rust | **`ra_ap_syntax`**, subject to S1 |
| D4 | UI framework | React or Svelte | **React** for ecosystem and contributor pool. Svelte is a fine alternative |
| D5 | License | `MIT OR Apache-2.0`, MIT, MPL-2.0, or other | ✅ **Decided: MIT** |
| D6 | Minimum JetBrains version | 2025.2, 2025.3 or 2026.1 | **2025.3**: unified distribution, LSP API without a subscription |
| D7 | Project name | "Visual Rust", or another name | ✅ **Decided: Oxidoscope.** Free on crates.io, npm, the VS Code Marketplace, Open VSX, JetBrains Marketplace and GitHub (checked 2026-11-27) |
| D8 | AI narration (V9) in scope? | Yes, later, or never | **Later and opt-in.** Keep the core deterministic and local |

## Immediate next steps

1. Settle the remaining decisions (D1–D4, D6, D8), or accept the recommendations.
2. Scaffold the monorepo skeleton: cargo workspace, Vite UI, VS Code extension stub.
3. Run spikes **S1** (WASM parser), **S2** (flowchart readability) and **S3** (one UI in both IDEs).
