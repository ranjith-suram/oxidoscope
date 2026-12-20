import LayoutWorker from './layout.worker?worker&inline';

export interface LayoutRequest {
  id: number;
  nodes: Array<{ id: string; width: number; height: number }>;
  edges: Array<{ id: string; from: string; to: string }>;
}

export type LayoutResponse =
  | { id: number; positions: Record<string, { x: number; y: number }> }
  | { id: number; error: string };

export type Positions = Record<string, { x: number; y: number }>;

let worker: Worker | undefined;
let latest = 0;
const pending = new Map<number, { resolve: (p: Positions | null) => void; reject: (e: Error) => void }>();

function getWorker(): Worker {
  if (worker) return worker;
  worker = new LayoutWorker();
  worker.onmessage = (event: MessageEvent<LayoutResponse>) => {
    const response = event.data;
    const entry = pending.get(response.id);
    pending.delete(response.id);
    if (!entry) return;
    if (response.id !== latest) entry.resolve(null);
    else if ('error' in response) entry.reject(new Error(response.error));
    else entry.resolve(response.positions);
  };
  return worker;
}

/** Lays out the graph in the worker. Resolves `null` when a newer request superseded this one. */
export function layout(nodes: LayoutRequest['nodes'], edges: LayoutRequest['edges']): Promise<Positions | null> {
  const id = ++latest;
  return new Promise((resolve, reject) => {
    pending.set(id, { resolve, reject });
    getWorker().postMessage({ id, nodes, edges } satisfies LayoutRequest);
  });
}
