<script lang="ts">
  import { chartFile } from './analysis/wasm';
  import { highlightedNode, pickFunction } from './analysis/select';
  import Graph from './graph/Graph.svelte';
  import type { Host, HostMessage, Position, Range, ThemeKind } from './host/protocol';
  import type { Graph as IrGraph } from './ir';
  import { percentile } from './stats';

  let { host }: { host: Host } = $props();

  const PING_COUNT = 100;

  let doc = $state<{ uri: string; version: number } | null>(null);
  let graphs = $state.raw<IrGraph[]>([]);
  let caret = $state<Position | null>(null);
  let themeKind = $state<ThemeKind>('light');
  let failure = $state<string | null>(null);
  let chartRequest = 0;

  const index = $derived(pickFunction(graphs, caret?.line ?? 0));
  const current = $derived(index >= 0 ? graphs[index] : null);
  const highlightId = $derived(current && caret ? highlightedNode(current, caret) : undefined);

  let firstRenderMs = $state<number | null>(null);
  let firstDocumentAt: number | null = null;
  let roundTrip = $state<string | null>(null);
  let measuring = $state(false);
  const waiting = new Map<number, () => void>();

  function log(level: 'info' | 'warn' | 'error', message: string) {
    host.send({ type: 'log', level, message });
  }

  async function chart(text: string) {
    const request = ++chartRequest;
    try {
      const result = await chartFile(text);
      if (request !== chartRequest) return;
      graphs = result;
      failure = null;
    } catch (error) {
      if (request !== chartRequest) return;
      failure = String(error);
      log('error', `chart failed: ${error}`);
    }
  }

  // svelte-ignore state_referenced_locally
  host.onMessage((msg: HostMessage) => {
    switch (msg.type) {
      case 'document':
        firstDocumentAt ??= performance.now();
        doc = { uri: msg.uri, version: msg.version };
        void chart(msg.text);
        break;
      case 'caret':
        caret = msg.position;
        break;
      case 'theme':
        themeKind = msg.kind;
        for (const [name, value] of Object.entries(msg.tokens)) {
          document.documentElement.style.setProperty(name, value);
        }
        break;
      case 'pong':
        waiting.get(msg.id)?.();
        waiting.delete(msg.id);
        break;
    }
  });

  function reveal(range: Range) {
    if (doc) host.send({ type: 'reveal', uri: doc.uri, range });
  }

  function rendered() {
    if (firstRenderMs !== null) return;
    const now = performance.now();
    firstRenderMs = Math.round(now);
    const sinceDocument = Math.round(now - (firstDocumentAt ?? now));
    log('info', `[S3] first-render-ms=${firstRenderMs} since-document-ms=${sinceDocument}`);
  }

  async function measureRoundTrip() {
    measuring = true;
    const samples: number[] = [];
    for (let id = 1; id <= PING_COUNT; id++) {
      const start = performance.now();
      await new Promise<void>((resolve) => {
        waiting.set(id, resolve);
        host.send({ type: 'ping', id });
      });
      samples.push(performance.now() - start);
    }
    const p50 = percentile(samples, 50).toFixed(2);
    const p95 = percentile(samples, 95).toFixed(2);
    roundTrip = `p50=${p50} ms, p95=${p95} ms (n=${PING_COUNT})`;
    log('info', `[S3] roundtrip p50=${p50} p95=${p95} n=${PING_COUNT}`);
    measuring = false;
  }
</script>

<main>
  <header>
    <strong>Oxidoscope</strong>
    {#if current}
      <span class="muted">{current.nodes.find((n) => n.kind === 'entry')?.label}</span>
    {/if}
    {#if doc}<span class="muted right">{doc.uri} · v{doc.version}</span>{/if}
  </header>

  {#if failure}
    <p class="message error">Could not analyze this file: {failure}</p>
  {:else if !doc}
    <p class="message">Waiting for a Rust file…</p>
  {:else if graphs.length === 0}
    <p class="message">No functions in this file</p>
  {:else}
    <Graph
      graph={current}
      {highlightId}
      dark={themeKind !== 'light'}
      onreveal={reveal}
      onrendered={rendered}
    />
  {/if}

  {#if host.dev}
    <footer>
      <span>first render: {firstRenderMs === null ? '…' : `${firstRenderMs} ms`}</span>
      <button onclick={measureRoundTrip} disabled={measuring}>Measure round trip</button>
      {#if roundTrip}<span>{roundTrip}</span>{/if}
    </footer>
  {/if}
</main>

<style>
  main {
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  header {
    display: flex;
    gap: 0.75rem;
    align-items: baseline;
    padding: 6px 12px;
    border-bottom: 1px solid var(--ox-border);
  }
  header strong {
    color: var(--ox-accent);
  }
  .right {
    margin-left: auto;
  }
  .muted {
    color: var(--ox-muted);
    font-family: var(--ox-mono);
    font-size: 0.85rem;
  }
  .message {
    margin: 1rem;
    color: var(--ox-muted);
  }
  .message.error {
    color: var(--ox-error);
  }
  footer {
    display: flex;
    gap: 1rem;
    align-items: center;
    padding: 4px 12px;
    border-top: 1px solid var(--ox-border);
    font: 12px var(--ox-mono);
    color: var(--ox-muted);
  }
</style>
