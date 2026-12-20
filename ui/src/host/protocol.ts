// Messages between the preview UI and an IDE shell (protocol v1). The VS Code (TypeScript) and
// JetBrains (Kotlin) shells mirror these shapes by hand until `cargo xtask gen-types` exists.
// Positions are zero-based line + UTF-16 column, matching oxidoscope-ir.
//
// There is deliberately no `highlight` message: the UI owns the IR ranges, so it derives the
// highlighted node from `caret` itself (see analysis/select.ts).

import type { Position, Range } from '../ir';

export type { Position, Range };

/** Shell → UI */
export type HostMessage =
  | { type: 'document'; uri: string; text: string; version: number }
  | { type: 'caret'; uri: string; position: Position }
  | { type: 'theme'; kind: ThemeKind; tokens: Record<string, string> }
  | { type: 'pong'; id: number };

export type ThemeKind = 'light' | 'dark' | 'highContrast';

/** UI → shell */
export type UiMessage =
  | { type: 'ready' }
  | { type: 'reveal'; uri: string; range: Range }
  | { type: 'log'; level: 'info' | 'warn' | 'error'; message: string }
  | { type: 'ping'; id: number };

export interface Host {
  readonly kind: 'vscode' | 'jetbrains' | 'mock';
  /** Dev builds of a shell show timing diagnostics in the UI. */
  readonly dev: boolean;
  send(message: UiMessage): void;
  onMessage(handler: (message: HostMessage) => void): void;
}

/** Shells mark dev mode with `data-oxidoscope-dev="true"` on `<body>`. */
export function devFromBody(): boolean {
  return document.body.dataset.oxidoscopeDev === 'true';
}
