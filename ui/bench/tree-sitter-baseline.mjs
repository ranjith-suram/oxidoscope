// S1 task 3.5: web-tree-sitter + tree-sitter-rust baseline, in Node (V8), for comparison.
//   node ui/bench/tree-sitter-baseline.mjs <node_modules dir with web-tree-sitter and tree-sitter-rust> <corpus-dir>
// Parses each file and lists the same items as the file map (top level, inline mods, impl and
// trait members), serializing a comparable JSON payload so the work is like-for-like.
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { gzipSync } from 'node:zlib';
import { performance } from 'node:perf_hooks';
import { pathToFileURL } from 'node:url';

const [modules, corpusDir] = process.argv.slice(2);
const { Parser, Language } = await import(pathToFileURL(join(modules, 'web-tree-sitter/web-tree-sitter.js')).href);

const runtimeWasm = join(modules, 'web-tree-sitter/web-tree-sitter.wasm');
const grammarWasm = join(modules, 'tree-sitter-rust/tree-sitter-rust.wasm');
for (const f of [runtimeWasm, grammarWasm]) {
  const bytes = readFileSync(f);
  console.log(`${f.split('/').slice(-1)[0]}: ${statSync(f).size} bytes, gzip -9 ${gzipSync(bytes, { level: 9 }).length}`);
}

const t0 = performance.now();
await Parser.init();
const rust = await Language.load(grammarWasm);
const parser = new Parser();
parser.setLanguage(rust);
console.log(`init: ${(performance.now() - t0).toFixed(2)} ms (runtime + grammar)`);

const ITEMS = new Set([
  'function_item', 'function_signature_item', 'struct_item', 'enum_item', 'union_item', 'trait_item',
  'impl_item', 'mod_item', 'const_item', 'static_item', 'type_item', 'macro_definition', 'macro_invocation',
]);
const CONTAINERS = new Set(['mod_item', 'impl_item', 'trait_item']);

function collect(node, out) {
  for (const child of node.namedChildren) {
    if (!ITEMS.has(child.type)) continue;
    const name = child.childForFieldName('name') ?? child.childForFieldName('type') ?? child.childForFieldName('macro');
    out.push({
      kind: child.type,
      label: name ? name.text : '',
      range: { start: child.startPosition, end: child.endPosition },
    });
    if (CONTAINERS.has(child.type)) {
      const body = child.childForFieldName('body');
      if (body) collect(body, out);
    }
  }
  return out;
}

const pct = (sorted, p) => sorted[Math.round((sorted.length - 1) * p)];
console.log('file                   lines   items   p50 ms    p95 ms');
for (const name of readdirSync(corpusDir).filter((f) => f.endsWith('.rs')).sort()) {
  const text = readFileSync(join(corpusDir, name), 'utf8');
  const samples = [];
  let items = 0;
  for (let i = 0; i < 55; i++) {
    const a = performance.now();
    const tree = parser.parse(text);
    const found = collect(tree.rootNode, []);
    JSON.stringify(found);
    tree.delete();
    const b = performance.now();
    items = found.length;
    if (i >= 5) samples.push(b - a);
  }
  samples.sort((x, y) => x - y);
  console.log(
    `${name.padEnd(22)} ${String(text.split('\n').length).padStart(6)} ${String(items).padStart(7)}` +
      ` ${pct(samples, 0.5).toFixed(2).padStart(8)} ${pct(samples, 0.95).toFixed(2).padStart(9)}`,
  );
}
