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
| [S1](S1-wasm-syntax-core/spec.md) | WASM syntax core | Done ([results](S1-wasm-syntax-core/results.md)) | D3 (parser choice), Phase 1 |
| [S2](S2-flowchart-extraction/spec.md) | Flowchart extraction | Done ([results](S2-flowchart-extraction/results.md), [report](S2-flowchart-extraction/report.md)) | V3 design, Phase 1 |
| [S3](S3-shared-ui-both-ides/spec.md) | One UI in both IDEs | In progress ([results](S3-shared-ui-both-ides/results.md)) | Phase 1 for both shells (D1) |

S1 picked `ra_ap_syntax`, so S2 builds directly on `oxidoscope-syntax`'s parser (`src/parse.rs`) and `LineIndex`.
