<script lang="ts">
  import { ClockView } from '../player/clock'
  import '../player/stage.css'
  import type { Style, Theme } from '../shared/types'
  import { api, DEFAULT_STYLE, merge, s } from './store.svelte'
  let { theme }: { theme: Theme } = $props()

  const style = $derived(merge(DEFAULT_STYLE, theme.style) as Style)
  const l = $derived(style.look)
  // The picture that is up right now, wearing the theme.
  const now = $derived(s.runtime.monitors.find((m) => m.key === s.monitor)?.current)
  const pic = $derived(s.config.library.find((i) => i.id === now && i.kind !== 'scene') ?? s.config.library.find((i) => i.kind === 'image' && !i.error && !i.hidden))
  const clock = (node: HTMLElement) => {
    const v = new ClockView()
    node.append(v.el)
    // Too small to read a date, and nobody needs twelve ticking second hands.
    $effect(() => v.update({ ...style.clock, date: false, seconds: false }))
    return () => { v.stop(); v.el.remove() }
  }
</script>

<div class="stage swatch" aria-hidden="true">
  <div class="media" style:filter="brightness({l.brightness}) contrast({l.contrast}) saturate({l.saturate}) hue-rotate({l.hue}deg)">
    {#if pic}<img src={api.thumb(pic.id)} alt="" loading="lazy" />{/if}
  </div>
  <div class="tint" style:background={l.tint} style:opacity={l.tintAmount}></div>
  <div class="vignette" style:opacity={l.vignette}></div>
  {#if l.grain}<div class="grain" style:opacity={l.grain * 0.5}></div>{/if}
  <div class="front"><div class="anchor {style.clock.position}" style:--mx={style.clock.x} style:--my={style.clock.y} {@attach clock}></div></div>
</div>

<style>
  .swatch { --u: 1.12px; height: 112px; width: calc(100% + 24px); margin: 0 -12px; }
  .media { background: linear-gradient(160deg, #3a4f63, #b98a78); }
  img { width: 100%; height: 100%; object-fit: cover; display: block; }
</style>
