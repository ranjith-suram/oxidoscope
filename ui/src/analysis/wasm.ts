import init, { flowchartAll } from '../wasm/pkg/oxidoscope_wasm.js';
import type { Graph } from '../ir';

let ready: Promise<unknown> | undefined;

/** Flowcharts of every function in `text`, in source order. Loads the WASM module on first use. */
export async function chartFile(text: string): Promise<Graph[]> {
  ready ??= init({
    module_or_path: new URL('../wasm/pkg/oxidoscope_wasm_bg.wasm', import.meta.url),
  });
  await ready;
  return JSON.parse(flowchartAll(text)) as Graph[];
}
