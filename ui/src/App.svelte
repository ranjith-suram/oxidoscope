<script lang="ts">
  import type { Host, HostMessage } from './host/protocol';

  let { host }: { host: Host } = $props();

  let doc = $state<{ uri: string; text: string; version: number } | null>(null);
  let caretLine = $state<number | null>(null);

  host.onMessage((msg: HostMessage) => {
    switch (msg.type) {
      case 'document':
        doc = { uri: msg.uri, text: msg.text, version: msg.version };
        break;
      case 'caret':
        caretLine = msg.position.line;
        break;
      case 'theme':
        for (const [name, value] of Object.entries(msg.tokens)) {
          document.documentElement.style.setProperty(name, value);
        }
        break;
    }
  });

  function reveal(line: number) {
    if (!doc) return;
    const position = { line, character: 0 };
    host.send({ type: 'reveal', uri: doc.uri, range: { start: position, end: position } });
  }
</script>

<main>
  <h1>Oxidoscope</h1>
  {#if doc}
    <p class="muted">{doc.uri} · v{doc.version} · {doc.text.split('\n').length} lines</p>
    {#if caretLine !== null}<p class="muted">caret on line {caretLine + 1}</p>{/if}
    <button onclick={() => reveal(0)}>Reveal line 1</button>
  {:else}
    <p class="muted">Waiting for a Rust file…</p>
  {/if}
</main>

<style>
  main {
    padding: 1rem;
  }
  h1 {
    color: var(--ox-accent);
    font-size: 1.1rem;
  }
  .muted {
    color: var(--ox-muted);
    font-family: var(--ox-mono);
    font-size: 0.85rem;
  }
</style>
