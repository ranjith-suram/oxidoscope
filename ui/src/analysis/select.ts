import type { Graph, Node, Position, Range } from '../ir';

/** Line of the function's entry node, the anchor for "which function is the caret in". */
function entryLine(graph: Graph): number | undefined {
  return graph.nodes.find((n) => n.kind === 'entry')?.range?.start.line;
}

/**
 * Index of the function the caret is in: the one whose entry node starts last at or before the
 * caret line. Falls back to the first function. -1 when there are none.
 */
export function pickFunction(graphs: readonly Graph[], caretLine: number): number {
  if (graphs.length === 0) return -1;
  let best = -1;
  let bestLine = -1;
  graphs.forEach((graph, index) => {
    const line = entryLine(graph);
    if (line !== undefined && line <= caretLine && line >= bestLine) {
      best = index;
      bestLine = line;
    }
  });
  return best === -1 ? 0 : best;
}

function before(a: Position, b: Position): boolean {
  return a.line < b.line || (a.line === b.line && a.character < b.character);
}

function containsPosition(range: Range, p: Position): boolean {
  return !before(p, range.start) && !before(range.end, p);
}

function containsLine(range: Range, line: number): boolean {
  return range.start.line <= line && line <= range.end.line;
}

function size(range: Range): [number, number] {
  return [
    range.end.line - range.start.line,
    range.start.line === range.end.line ? range.end.character - range.start.character : 0,
  ];
}

function smallest(nodes: Node[]): Node | undefined {
  let best: Node | undefined;
  let bestSize: [number, number] | undefined;
  for (const node of nodes) {
    const s = size(node.range!);
    if (!bestSize || s[0] < bestSize[0] || (s[0] === bestSize[0] && s[1] < bestSize[1])) {
      best = node;
      bestSize = s;
    }
  }
  return best;
}

/**
 * The node to highlight for a caret: the smallest range containing the caret, else the smallest
 * range containing the caret line. Nodes without a range are never highlighted.
 */
export function highlightedNode(graph: Graph, caret: Position): string | undefined {
  const ranged = graph.nodes.filter((n) => n.range);
  const exact = smallest(ranged.filter((n) => containsPosition(n.range!, caret)));
  if (exact) return exact.id;
  return smallest(ranged.filter((n) => containsLine(n.range!, caret.line)))?.id;
}
