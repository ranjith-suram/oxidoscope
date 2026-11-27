import type { Host, HostMessage, UiMessage } from './protocol';

declare function acquireVsCodeApi(): { postMessage(message: unknown): void };

export function vscodeHost(): Host | null {
  if (typeof acquireVsCodeApi !== 'function') return null;
  const api = acquireVsCodeApi();
  applyVscodeTheme();
  return {
    kind: 'vscode',
    send: (message: UiMessage) => api.postMessage(message),
    onMessage: (handler) =>
      window.addEventListener('message', (event: MessageEvent<HostMessage>) => handler(event.data)),
  };
}

/** VS Code injects --vscode-* CSS variables into webviews and updates them on theme change. */
function applyVscodeTheme() {
  const map: Record<string, string> = {
    '--ox-bg': 'var(--vscode-editor-background)',
    '--ox-fg': 'var(--vscode-editor-foreground)',
    '--ox-muted': 'var(--vscode-descriptionForeground)',
    '--ox-border': 'var(--vscode-panel-border)',
    '--ox-font': 'var(--vscode-font-family)',
    '--ox-mono': 'var(--vscode-editor-font-family)',
  };
  for (const [name, value] of Object.entries(map)) {
    document.documentElement.style.setProperty(name, value);
  }
}
