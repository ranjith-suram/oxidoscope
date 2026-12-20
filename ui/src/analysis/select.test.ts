import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { Graph, Node } from '../ir.ts';
import { percentile } from '../stats.ts';
import { highlightedNode, pickFunction } from './select.ts';

const pos = (line: number, character: number) => ({ line, character });
const range = (l1: number, c1: number, l2: number, c2: number) => ({ start: pos(l1, c1), end: pos(l2, c2) });

function graph(entryLine: number | undefined, nodes: Node[] = []): Graph {
  const entry: Node = {
    id: `entry@${entryLine}`,
    kind: 'entry',
    label: 'f',
    ...(entryLine === undefined ? {} : { range: range(entryLine, 0, entryLine, 10) }),
  };
  return { schemaVersion: 1, view: 'flowchart', nodes: [entry, ...nodes], edges: [], groups: [], notes: [] };
}

test('pickFunction: no functions', () => {
  assert.equal(pickFunction([], 3), -1);
});

test('pickFunction: last entry at or before the caret line', () => {
  const graphs = [graph(2), graph(10), graph(20)];
  assert.equal(pickFunction(graphs, 2), 0);
  assert.equal(pickFunction(graphs, 9), 0);
  assert.equal(pickFunction(graphs, 10), 1);
  assert.equal(pickFunction(graphs, 99), 2);
});

test('pickFunction: caret above every function falls back to the first', () => {
  assert.equal(pickFunction([graph(5), graph(9)], 0), 0);
});

test('pickFunction: entries without a range are skipped', () => {
  assert.equal(pickFunction([graph(undefined), graph(4)], 6), 1);
});

test('highlightedNode: smallest containing range wins', () => {
  const g = graph(0, [
    { id: 'if', kind: 'branch', label: 'if', range: range(2, 4, 6, 5) },
    { id: 'inner', kind: 'stmt', label: 's', range: range(3, 8, 3, 20) },
  ]);
  assert.equal(highlightedNode(g, pos(3, 10)), 'inner');
  assert.equal(highlightedNode(g, pos(4, 0)), 'if');
});

test('highlightedNode: falls back to a node on the caret line', () => {
  const g = graph(0, [{ id: 's', kind: 'stmt', label: 's', range: range(3, 8, 3, 20) }]);
  assert.equal(highlightedNode(g, pos(3, 2)), 's');
  assert.equal(highlightedNode(g, pos(7, 0)), undefined);
});

test('highlightedNode: nodes without a range are never highlighted', () => {
  const g = graph(undefined, [{ id: 'x', kind: 'stmt', label: 'x' }]);
  assert.equal(highlightedNode(g, pos(0, 0)), undefined);
});

test('percentile: nearest rank', () => {
  const samples = Array.from({ length: 100 }, (_, i) => i + 1);
  assert.equal(percentile(samples, 50), 50);
  assert.equal(percentile(samples, 95), 95);
  assert.ok(Number.isNaN(percentile([], 50)));
});
