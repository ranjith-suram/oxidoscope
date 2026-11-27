# Specs

Each spike or feature gets a folder with:

| File | Purpose |
|------|---------|
| `spec.md` | **What and why**: the question, scope, requirements, measurable exit criteria, and the decision it feeds |
| `plan.md` | **How**: approach, ordered tasks, files touched, time box |
| `results.md` | Written at the end: measurements, findings, the decision taken and follow-ups |

Status values: `Draft` → `Approved` → `In progress` → `Done` (or `Abandoned`, with the reason in `results.md`).

## Index

| ID | Title | Status | Blocks |
|----|-------|--------|--------|
| [S1](S1-wasm-syntax-core/spec.md) | WASM syntax core | Draft | D3 (parser choice), Phase 1 |
| [S2](S2-flowchart-extraction/spec.md) | Flowchart extraction | Draft | V3 design, Phase 1 |
| [S3](S3-shared-ui-both-ides/spec.md) | One UI in both IDEs | Draft | Phase 1 for both shells (D1) |

S1 and S3 can run in parallel. S2 builds on S1's parser; if S1 picks tree-sitter instead of `ra_ap_syntax`, S2's extractor is ported but its flowchart model and collapse rules carry over unchanged.
