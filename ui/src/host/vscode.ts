import type { Host, HostMessage, ThemeKind, UiMessage } from './protocol';
import { devFromBody } from './protocol';

declare function acquireVsCodeApi(): { postMessage(message: unknown): void };

export function vscodeHost(): Host | null {
  if (typeof acquireVsCodeApi !== 'function') return null;
  const api = acquireVsCodeApi();
  applyVscodeTheme();
  const handlers: Array<(message: HostMessage) => void> = [];
  const emit = (message: HostMessage) => handlers.forEach((h) => h(message));
  window.addEventListener('message', (event: MessageEvent<HostMessage>) => emit(event.data));

  const emitKind = () => emit({ type: 'theme', kind: themeKind(), tokens: {} });
  new MutationObserver(emitKind).observe(document.body, {
    attributes: true,
    attributeFilter: ['class'],
  });

  return {
    kind: 'vscode',
    dev: devFromBody(),
    send: (message: UiMessage) => api.postMessage(message),
    onMessage: (handler) => {
      handlers.push(handler);
      if (handlers.length === 1) queueMicrotask(emitKind);
    },
  };
}

function themeKind(): ThemeKind {
  const classes = document.body.classList;
  if (classes.contains('vscode-high-contrast') || classes.contains('vscode-high-contrast-light')) {
    return 'highContrast';
  }
  return classes.contains('vscode-light') ? 'light' : 'dark';
}

/** VS Code injects --vscode-* CSS variables into webviews and updates them on theme change. */
function applyVscodeTheme() {
  const map: Record<string, string> = {
    '--ox-bg': 'var(--vscode-editor-background)',
    '--ox-fg': 'var(--vscode-editor-foreground)',
    '--ox-muted': 'var(--vscode-descriptionForeground)',
    '--ox-accent': 'var(--vscode-textLink-foreground)',
    '--ox-error': 'var(--vscode-errorForeground)',
    '--ox-border': 'var(--vscode-panel-border)',
    '--ox-font': 'var(--vscode-font-family)',
    '--ox-font-size': 'var(--vscode-font-size)',
    '--ox-mono': 'var(--vscode-editor-font-family)',
    '--ox-mono-size': 'var(--vscode-editor-font-size)',
  };
  for (const [name, value] of Object.entries(map)) {
    document.documentElement.style.setProperty(name, value);
  }
}
