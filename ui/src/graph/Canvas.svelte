<script lang="ts">
  import { tick } from 'svelte';
  import {
    MarkerType,
    SvelteFlow,
    useSvelteFlow,
    type Edge as FlowEdge,
    type Node as FlowNode_,
  } from '@xyflow/svelte';
  import type { EdgeKind, Graph, Range } from '../ir';
  import FlowNode from './FlowNode.svelte';
  import { provideGraphUi, type GraphUi } from './context';
  import { layout } from './layout';
  import { displayLabel, nodeSize } from './sizing';

  let {
    graph,
    highlightId,
    dark,
    onreveal,
    onrendered,
  }: {
    graph: Graph | null;
    highlightId?: string;
    dark: boolean;
    onreveal?: (range: Range) => void;
    onrendered?: (graph: Graph) => void;
  } = $props();

  const ui = $state<GraphUi>({ highlightId: undefined });
  provideGraphUi(ui);
  $effect(() => {
    ui.highlightId = highlightId;
  });

  const nodeTypes = { flow: FlowNode };
  const { fitView } = useSvelteFlow();

  let nodes = $state.raw<FlowNode_[]>([]);
  let edges = $state.raw<FlowEdge[]>([]);
  let ranges = new Map<string, Range>();

  const EDGE_STYLE: Partial<Record<EdgeKind, { stroke: string; dash?: string }>> = {
    controlFlow: { stroke: 'var(--ox-muted)' },
    errorFlow: { stroke: 'var(--ox-error)', dash: '6 4' },
    loopBack: { stroke: 'var(--ox-accent)', dash: '2 4' },
  };

  $effect(() => {
    const g = graph;
    if (!g) {
      nodes = [];
      edges = [];
      return;
    }
    const sized = g.nodes.map((n) => ({ node: n, ...nodeSize(n.kind, n.label) }));
    const shown = g.edges.filter((e) => e.kind in EDGE_STYLE);
    const flowEdges = shown.map((e, i): FlowEdge => {
      const style = EDGE_STYLE[e.kind]!;
      return {
        id: `e${i}:${e.from}->${e.to}`,
        source: e.from,
        target: e.to,
        label: e.label,
        style: `stroke: ${style.stroke};${style.dash ? ` stroke-dasharray: ${style.dash};` : ''}`,
        markerEnd: { type: MarkerType.ArrowClosed, color: style.stroke },
      };
    });
    layout(
      sized.map(({ node, width, height }) => ({ id: node.id, width, height })),
      // Loop-back edges are drawn but left out of the layout so the layering stays acyclic.
      flowEdges
        .filter((_, i) => shown[i].kind !== 'loopBack')
        .map((e) => ({ id: e.id, from: e.source, to: e.target })),
    ).then(async (positions) => {
      if (!positions) return;
      ranges = new Map(g.nodes.flatMap((n) => (n.range ? [[n.id, n.range] as const] : [])));
      nodes = sized.map(({ node, width, height }) => ({
        id: node.id,
        type: 'flow',
        position: positions[node.id] ?? { x: 0, y: 0 },
        width,
        height,
        data: { kind: node.kind, label: displayLabel(node.label), detail: node.detail ?? node.label },
      }));
      edges = flowEdges;
      await tick();
      await fitView({ duration: 0 });
      onrendered?.(g);
    });
  });
</script>

<SvelteFlow
  bind:nodes
  bind:edges
  {nodeTypes}
  forceColorMode={dark ? 'dark' : 'light'}
  nodesDraggable={false}
  nodesConnectable={false}
  proOptions={{ hideAttribution: true }}
  minZoom={0.1}
  onnodeclick={({ node }) => {
    const range = ranges.get(node.id);
    if (range) onreveal?.(range);
  }}
/>

<style>
  :global(.svelte-flow) {
    --xy-background-color: var(--ox-bg);
    --xy-edge-label-color: var(--ox-fg);
    --xy-edge-label-background-color: var(--ox-bg);
    --xy-node-color: var(--ox-fg);
  }
</style>
