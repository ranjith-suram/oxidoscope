import type { Host, HostMessage, UiMessage } from './protocol';
import sample from '../../../fixtures/flowchart/load_config.rs?raw';

/** Lets the UI run in a plain browser (`pnpm dev:ui`) with no IDE attached. */
export function mockHost(): Host {
  const handlers: Array<(message: HostMessage) => void> = [];
  const emit = (message: HostMessage) => handlers.forEach((h) => h(message));
  return {
    kind: 'mock',
    dev: true,
    send: (message: UiMessage) => {
      if (message.type === 'log') console.info(`[mock host] log ${message.level}: ${message.message}`);
      if (message.type === 'ready') {
        emit({ type: 'document', uri: 'mock:///load_config.rs', text: sample, version: 1 });
        emit({ type: 'caret', uri: 'mock:///load_config.rs', position: { line: 4, character: 0 } });
      } else if (message.type === 'ping') {
        queueMicrotask(() => emit({ type: 'pong', id: message.id }));
      } else if (message.type === 'reveal') {
        console.info('[mock host] reveal', message.range);
      }
    },
    onMessage: (handler) => handlers.push(handler),
  };
}
