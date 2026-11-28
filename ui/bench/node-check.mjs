// Checks the shipped WASM module outside any browser (run in CI):
//   node ui/bench/node-check.mjs <oxidoscope-cli> <corpus-dir> [--budgets ui/bench/budgets.json]
// 1. R5: for every corpus file, the WASM module's JSON must equal the native CLI's, for the
//    file map and for the flowchart of every function (this also proves nothing panics in WASM,
//    where a panic aborts the module).
// 2. Timings: init, then 5 warm-up + 50 runs of analyzeFile + JSON.parse per file.
// 3. With --budgets: fail if module size, init or file-map p95 exceed the limits.
import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync } from 'node:fs';
import { basename, join } from 'node:path';
import { performance } from 'node:perf_hooks';
import { gzipSync } from 'node:zlib';
import init, { analyzeFile, flowchartAll } from '../src/wasm/pkg/oxidoscope_wasm.js';

const args = process.argv.slice(2);
const budgetsAt = args.indexOf('--budgets');
const budgets = budgetsAt >= 0 ? JSON.parse(readFileSync(args[budgetsAt + 1], 'utf8')) : null;
const [cli, corpusDir] = budgetsAt >= 0 ? args.filter((_, i) => i !== budgetsAt && i !== budgetsAt + 1) : args;
if (!cli || !corpusDir) {
  console.error('usage: node ui/bench/node-check.mjs <oxidoscope-cli> <corpus-dir> [--budgets <file>]');
  process.exit(2);
}

const failures = [];
const wasmBytes = readFileSync(new URL('../src/wasm/pkg/oxidoscope_wasm_bg.wasm', import.meta.url));
const gzipBytes = gzipSync(wasmBytes, { level: 9 }).length;
console.log(`module: ${wasmBytes.length} bytes, ${gzipBytes} gzipped`);
if (budgets && gzipBytes > budgets.moduleGzipBytes) {
  failures.push(`module ${gzipBytes} B gzipped > budget ${budgets.moduleGzipBytes} B`);
}
const t0 = performance.now();
await init({ module_or_path: wasmBytes });
const initMs = performance.now() - t0;
console.log(`init: ${initMs.toFixed(2)} ms (compile + instantiate from bytes)`);
if (budgets && initMs > budgets.initMs) {
  failures.push(`init ${initMs.toFixed(1)} ms > budget ${budgets.initMs} ms`);
}
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
let functions = 0;

const pct = (sorted, p) => sorted[Math.round((sorted.length - 1) * p)];
let mismatches = 0;
console.log('file                   lines   analyze p50   p95   JSON.parse p50   p95');
for (const name of readdirSync(corpusDir).filter((f) => f.endsWith('.rs')).sort()) {
  const path = join(corpusDir, name);
  const text = readFileSync(path, 'utf8');

  const fromWasm = JSON.parse(analyzeFile(text, 'fileMap'));
  const fromCli = JSON.parse(execFileSync(cli, ['dump', '--view', 'fileMap', path], { encoding: 'utf8' }));
  if (!same(fromWasm, fromCli)) {
    mismatches++;
    console.error(`R5 MISMATCH (fileMap): ${name}`);
  }
  const chartsWasm = JSON.parse(flowchartAll(text));
  const chartsCli = JSON.parse(
    execFileSync(cli, ['dump', '--fn', '*', path], { encoding: 'utf8', maxBuffer: 1 << 30 }),
  );
  functions += chartsWasm.length;
  if (!same(chartsWasm, chartsCli)) {
    mismatches++;
    console.error(`R5 MISMATCH (flowcharts): ${name}`);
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
  if (budgets) {
    const stem = basename(name, '.rs');
    const limit = budgets.fileMapP95Ms[stem] ?? budgets.fileMapP95Ms.default;
    const p95 = pct(analyze, 0.95);
    if (p95 > limit) failures.push(`${name}: file map p95 ${p95.toFixed(1)} ms > budget ${limit} ms`);
  }
}
console.log(
  mismatches === 0
    ? `R5: WASM output identical to the CLI for every file map and ${functions} flowcharts`
    : `R5: ${mismatches} mismatch(es)`,
);
if (mismatches > 0) failures.push(`${mismatches} WASM/CLI mismatch(es)`);
if (budgets) console.log(failures.length === 0 ? 'budgets: all within limits' : 'budgets or checks FAILED:');
for (const f of failures) console.error(`  ${f}`);
process.exit(failures.length === 0 ? 0 : 1);
