<script lang="ts">
  import { SvelteFlowProvider } from '@xyflow/svelte';
  import type { Graph, Range } from '../ir';
  import Canvas from './Canvas.svelte';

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

  const notes = $derived(graph?.notes ?? []);
</script>

{#if notes.length}
  <ul class="notes">
    {#each notes as note}
      <li class={note.severity}>{note.message}</li>
    {/each}
  </ul>
{/if}
<div class="canvas">
  <SvelteFlowProvider>
    <Canvas {graph} {highlightId} {dark} {onreveal} {onrendered} />
  </SvelteFlowProvider>
</div>

<style>
  .notes {
    margin: 0;
    padding: 4px 12px;
    list-style: none;
    font-size: 12px;
    color: var(--ox-muted);
  }
  .notes .warning {
    color: var(--ox-error);
  }
  .canvas {
    flex: 1;
    min-height: 0;
  }
</style>
