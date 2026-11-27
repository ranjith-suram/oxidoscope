import type { Host, HostMessage, UiMessage } from './protocol';

const SAMPLE = `fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: demo <name>");
        return;
    }
    println!("hello, {}", args[1]);
}
`;

/** Lets the UI run in a plain browser (`pnpm dev:ui`) with no IDE attached. */
export function mockHost(): Host {
  const handlers: Array<(message: HostMessage) => void> = [];
  const emit = (message: HostMessage) => handlers.forEach((h) => h(message));
  return {
    kind: 'mock',
    send: (message: UiMessage) => {
      console.info('[mock host] ←', message);
      if (message.type === 'ready') {
        emit({ type: 'document', uri: 'mock:///main.rs', text: SAMPLE, version: 1 });
      }
    },
    onMessage: (handler) => handlers.push(handler),
  };
}
