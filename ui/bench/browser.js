// S1 benchmark page logic (plain JS so it runs without a build step).
// Logs one `S1RESULT {...json}` console line at the end so headless runs can collect it.
import init, { analyzeFile } from '../src/wasm/pkg/oxidoscope_wasm.js';

const FILES = ['small', 'medium', 'large-code', 'large-tables', 'broken-truncated', 'broken-unclosed', 'broken-stray'];
const WARMUP = 5;
const RUNS = 50;

const out = document.getElementById('out');
const params = new URLSearchParams(location.search);
// Shells inject window.S1_CORPUS (e.g. a vscode-webview:// URI); browsers use ?corpus= or the default.
const corpus = window.S1_CORPUS ?? params.get('corpus') ?? '../target/corpus/';
const pct = (sorted, p) => sorted[Math.round((sorted.length - 1) * p)];
const lines = [];
const log = (line) => {
  lines.push(line);
  out.textContent = lines.join('\n');
};

const result = { userAgent: navigator.userAgent, files: {} };
try {
  const t0 = performance.now();
  await init({ module_or_path: new URL('../src/wasm/pkg/oxidoscope_wasm_bg.wasm', import.meta.url) });
  result.initMs = performance.now() - t0;
  log(`init (fetch + streaming compile + instantiate): ${result.initMs.toFixed(2)} ms`);
  log('file                  lines   analyze p50     p95   JSON.parse p50     p95');

  for (const name of FILES) {
    const text = await (await fetch(new URL(`${name}.rs`, new URL(corpus, location.href)))).text();
    const analyze = [];
    const parse = [];
    for (let i = 0; i < WARMUP + RUNS; i++) {
      const a = performance.now();
      const json = analyzeFile(text, 'fileMap');
      const b = performance.now();
      JSON.parse(json);
      const c = performance.now();
      if (i >= WARMUP) {
        analyze.push(b - a);
        parse.push(c - b);
      }
    }
    analyze.sort((x, y) => x - y);
    parse.sort((x, y) => x - y);
    const row = {
      lines: text.split('\n').length,
      analyzeP50: pct(analyze, 0.5),
      analyzeP95: pct(analyze, 0.95),
      jsonParseP50: pct(parse, 0.5),
      jsonParseP95: pct(parse, 0.95),
    };
    result.files[name] = row;
    log(
      `${name.padEnd(20)} ${String(row.lines).padStart(6)}   ${row.analyzeP50.toFixed(2).padStart(11)} ${row.analyzeP95.toFixed(2).padStart(7)}` +
        `   ${row.jsonParseP50.toFixed(3).padStart(14)} ${row.jsonParseP95.toFixed(3).padStart(7)}`,
    );
  }
  result.memoryBytes = performance.memory?.usedJSHeapSize;
} catch (error) {
  result.error = String(error?.stack ?? error);
  log(`ERROR: ${result.error}`);
}
console.log(`S1RESULT ${JSON.stringify(result)}`);
// Lets shells (VS Code / JetBrains bench commands) collect the result too.
window.dispatchEvent(new CustomEvent('oxidoscope-s1-result', { detail: result }));
