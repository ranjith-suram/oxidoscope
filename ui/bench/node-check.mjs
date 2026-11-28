// S1 tasks 2.6 and a V8 proxy measurement, outside any browser:
//   node ui/bench/node-check.mjs <oxidoscope-cli> <corpus-dir>
// 1. R5: the WASM module's JSON must be byte-identical to `oxidoscope dump --view fileMap`.
// 2. Timings: init, then 5 warm-up + 50 runs of analyzeFile + JSON.parse per file.
import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { performance } from 'node:perf_hooks';
import init, { analyzeFile } from '../src/wasm/pkg/oxidoscope_wasm.js';

const [cli, corpusDir] = process.argv.slice(2);
if (!cli || !corpusDir) {
  console.error('usage: node ui/bench/node-check.mjs <oxidoscope-cli> <corpus-dir>');
  process.exit(2);
}

const wasmBytes = readFileSync(new URL('../src/wasm/pkg/oxidoscope_wasm_bg.wasm', import.meta.url));
const t0 = performance.now();
await init({ module_or_path: wasmBytes });
const initMs = performance.now() - t0;
console.log(`init: ${initMs.toFixed(2)} ms (compile + instantiate from bytes)`);

const pct = (sorted, p) => sorted[Math.round((sorted.length - 1) * p)];
let mismatches = 0;
console.log('file                   lines   analyze p50   p95   JSON.parse p50   p95');
for (const name of readdirSync(corpusDir).filter((f) => f.endsWith('.rs')).sort()) {
  const path = join(corpusDir, name);
  const text = readFileSync(path, 'utf8');

  const fromWasm = JSON.parse(analyzeFile(text, 'fileMap'));
  const fromCli = JSON.parse(execFileSync(cli, ['dump', '--view', 'fileMap', path], { encoding: 'utf8' }));
  if (JSON.stringify(fromWasm) !== JSON.stringify(fromCli)) {
    mismatches++;
    console.error(`R5 MISMATCH: ${name}`);
  }

  const analyze = [];
  const parse = [];
  for (let i = 0; i < 55; i++) {
    const a = performance.now();
    const json = analyzeFile(text, 'fileMap');
    const b = performance.now();
    JSON.parse(json);
    const c = performance.now();
    if (i >= 5) {
      analyze.push(b - a);
      parse.push(c - b);
    }
  }
  analyze.sort((x, y) => x - y);
  parse.sort((x, y) => x - y);
  console.log(
    `${name.padEnd(22)} ${String(text.split('\n').length).padStart(6)}` +
      `   ${pct(analyze, 0.5).toFixed(2).padStart(9)} ${pct(analyze, 0.95).toFixed(2).padStart(6)}` +
      `   ${pct(parse, 0.5).toFixed(3).padStart(14)} ${pct(parse, 0.95).toFixed(3).padStart(6)}`,
  );
}
console.log(mismatches === 0 ? 'R5: all files byte-identical between WASM and CLI' : `R5: ${mismatches} mismatch(es)`);
process.exit(mismatches === 0 ? 0 : 1);
