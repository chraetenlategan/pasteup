<script lang="ts">
  import { api, s } from './store.svelte'
  let { monitor }: { monitor: string } = $props()
  const m = $derived(s.runtime.monitors.find((x) => x.key === monitor))
  const name = $derived(m ? m.name : 'Monitor')
  const dusk = $derived.by(() => { const { dim, warmth: w } = s.config.night; return `rgb(${[1, 1 - w * 0.28, 1 - w * 0.62].map((c) => Math.round(255 * (1 - dim) * c)).join(' ')})` })

  /** In the browser demo there is no engine to load a page from. */
  const direct = (key: string) => (node: HTMLElement) => {
    let off = () => {}, gone = false
    void import('./demo').then((d) => { if (!gone) off = d.attach(node, key) })
    return () => { gone = true; off() }
  }
</script>

<div class="screen" style:aspect-ratio={m ? `${m.width} / ${m.height}` : '16 / 9'}>
  {#if api.demo}
    <div class="fill" {@attach direct(monitor)}></div>
  {:else}
    <iframe title="Preview of {name}" src="{s.base}/app/player/index.html?preview&monitor={encodeURIComponent(monitor)}" tabindex="-1"></iframe>
  {/if}
  {#if s.peek}<div class="dusk" style:background={dusk}></div>{/if}
</div>

<style>
  .dusk { position: absolute; inset: 0; mix-blend-mode: multiply; pointer-events: none; }
  .screen { width: 100%; overflow: hidden; border-radius: 6px; background: #1e1724; position: relative; }
  iframe, .fill { border: 0; width: 100%; height: 100%; display: block; pointer-events: none; }
</style>
