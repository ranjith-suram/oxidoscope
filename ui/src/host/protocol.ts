// Messages between the preview UI and an IDE shell. The VS Code (TypeScript) and JetBrains
// (Kotlin) shells mirror these shapes by hand until `cargo xtask gen-types` exists.
// Positions are zero-based line + UTF-16 column, matching oxidoscope-ir.

export interface Position {
  line: number;
  character: number;
}

export interface Range {
  start: Position;
  end: Position;
}

/** Shell → UI */
export type HostMessage =
  | { type: 'document'; uri: string; text: string; version: number }
  | { type: 'caret'; uri: string; position: Position }
  | { type: 'theme'; kind: 'light' | 'dark' | 'highContrast'; tokens: Record<string, string> };

/** UI → shell */
export type UiMessage =
  | { type: 'ready' }
  | { type: 'reveal'; uri: string; range: Range }
  | { type: 'log'; level: 'info' | 'warn' | 'error'; message: string };

export interface Host {
  readonly kind: 'vscode' | 'jetbrains' | 'mock';
  send(message: UiMessage): void;
  onMessage(handler: (message: HostMessage) => void): void;
}
