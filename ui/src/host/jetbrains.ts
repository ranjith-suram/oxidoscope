import type { Host, HostMessage, UiMessage } from './protocol';
import { devFromBody } from './protocol';

declare global {
  interface Window {
    /** Injected by the JetBrains shell from a JBCefJSQuery (see PreviewPanel.kt). */
    __oxidoscopeHost?: { postMessage(json: string): void };
    /** Called by the JetBrains shell via executeJavaScript. */
    __oxidoscopeReceive?: (message: HostMessage) => void;
  }
}

export function jetbrainsHost(): Host | null {
  const bridge = window.__oxidoscopeHost;
  if (!bridge) return null;
  const handlers: Array<(message: HostMessage) => void> = [];
  window.__oxidoscopeReceive = (message) => handlers.forEach((h) => h(message));
  return {
    kind: 'jetbrains',
    dev: devFromBody(),
    send: (message: UiMessage) => bridge.postMessage(JSON.stringify(message)),
    onMessage: (handler) => handlers.push(handler),
  };
}
