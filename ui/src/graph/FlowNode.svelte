<script lang="ts">
  import { Handle, Position, type NodeProps } from '@xyflow/svelte';
  import type { NodeKind } from '../ir';
  import { useGraphUi } from './context';

  let { id, data }: NodeProps & { data: { kind: NodeKind; label: string; detail?: string } } = $props();

  const ui = useGraphUi();
  const highlighted = $derived(ui.highlightId === id);
</script>

<div class="node {data.kind}" class:highlighted title={data.detail ?? data.label}>
  <Handle type="target" position={Position.Top} />
  {#if data.kind === 'branch'}
    <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
      <polygon points="50,1 99,50 50,99 1,50" vector-effect="non-scaling-stroke" />
    </svg>
  {/if}
  <span class="label">{#if data.kind === 'loop'}<span class="marker">↻</span> {/if}{data.label}</span>
  <Handle type="source" position={Position.Bottom} />
</div>

<style>
  .node {
    box-sizing: border-box;
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0 10px;
    border: 1.5px solid var(--ox-border);
    border-radius: 5px;
    background: var(--ox-bg);
    color: var(--ox-fg);
    font: 12px/1.2 var(--ox-mono);
    text-align: center;
    white-space: nowrap;
  }
  .label {
    position: relative;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .marker {
    color: var(--ox-accent);
    font-weight: bold;
  }
  .entry,
  .exit {
    border-radius: 999px;
    border-color: var(--ox-accent);
  }
  .loop {
    border-color: var(--ox-accent);
    border-style: double;
    border-width: 3px;
  }
  .matchArm {
    font-size: 11px;
    border-style: dashed;
  }
  .await {
    border-color: var(--ox-accent);
    transform: skewX(-14deg);
  }
  .await .label {
    display: inline-block;
    transform: skewX(14deg);
  }
  .errorExit,
  .panic {
    border-color: var(--ox-error);
  }
  .branch {
    border: none;
    background: none;
  }
  svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    fill: var(--ox-bg);
    stroke: var(--ox-accent);
    stroke-width: 1.5px;
  }
  .highlighted {
    box-shadow: 0 0 0 3px var(--ox-accent);
  }
  .branch.highlighted {
    box-shadow: none;
  }
  .branch.highlighted svg {
    fill: color-mix(in srgb, var(--ox-accent) 25%, var(--ox-bg));
    stroke-width: 3px;
  }
  :global(.svelte-flow__handle) {
    opacity: 0;
    pointer-events: none;
  }
</style>
