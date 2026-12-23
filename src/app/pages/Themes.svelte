<script lang="ts">
  import type { EffectKind, Style, Theme } from '../../shared/types'
  import { FONTS } from '../../shared/fonts'
  import Swatch from '../Swatch.svelte'
  import { api, applyTheme, drop, run, s, say, set, THEMES, uid } from '../store.svelte'
  let name = $state('')
  const mine = () => $state.snapshot(s.config.themes) as Theme[]
  function keep() {
    const style = $state.snapshot(s.config.style) as Partial<Style>
    // Names, places and notes are personal; a theme only carries looks.
    delete style.widgets
    set('themes', [...mine(), { id: uid(), name: name.trim(), note: '', style }])
    say(`Saved “${name.trim()}”.`)
    name = ''
  }
  const share = (t: Theme) => run(api.save(`${t.name.replace(/[^\w -]/g, '')}.json`, JSON.stringify({ pasteup: 'theme', ...$state.snapshot(t) }, null, 2)).then((ok) => { if (ok) say('Theme saved to a file.') }))
  const load = () => run(api.open().then((m) => { if (m) say(m) }))
  const any = <T,>(a: readonly T[]) => a[Math.floor(Math.random() * a.length)]
  function surprise() {
    const kinds: EffectKind[] = ['snow', 'rain', 'petals', 'leaves', 'fireflies', 'embers', 'bubbles', 'stars', 'meteors', 'dust', 'fog', 'ripples', 'lake', 'glass']
    const kind = any(kinds), hue = `hsl(${Math.random() * 360} 80% 78%)`
    const c = document.createElement('canvas').getContext('2d')!
    c.fillStyle = hue
    const color = c.fillStyle as string
    applyTheme({ id: '', name: '', note: '', style: {
      look: { saturate: 0.7 + Math.random() * 0.6, brightness: 0.75 + Math.random() * 0.3, vignette: Math.random() * 0.5, tint: color, tintAmount: Math.random() * 0.15 },
      effects: [{ kind, amount: 0.3 + Math.random() * 0.4, speed: 0.2 + Math.random() * 0.4, size: 0.2 + Math.random() * 0.5, wind: Math.random() * 0.6 - 0.3, color: kind === 'leaves' ? '#c8702a' : kind === 'embers' ? '#ffb056' : '#ffffff' }],
      transition: { kind: any(['fade', 'slide', 'unroll', 'zoom', 'iris', 'blur', 'wipe', 'doors', 'push'] as const), seconds: 1.5 },
      clock: { on: true, face: any(['digital', 'stacked', 'flip', 'words', 'ring'] as const), font: any(FONTS)[0], color: '#ffffff', accent: color, position: any(['top-left', 'top-right', 'middle', 'bottom-left', 'bottom-right'] as const), size: 14 },
    } })
  }
</script>

{#snippet card(t: Theme, own: boolean)}
  <div class="card">
    <button class="apply" onclick={() => applyTheme(t)}><Swatch theme={t} /><b>{t.name}</b><span class="soft small">{t.note || 'Your theme'}</span></button>
    {#if own}<div class="row"><button class="btn quiet" onclick={() => share(t)}>Share</button><button class="btn quiet bad" onclick={() => drop('themes', mine().filter((x) => x.id !== t.id), `Deleted “${t.name}”.`)}>Delete</button></div>{/if}
  </div>
{/snippet}

<section class="sheet stack">
  <p class="soft">A theme sets the picture, effects and clock together. Applying one replaces your current look; your pictures stay.</p>
  <div class="grid">{#each THEMES as t (t.id)}{@render card(t, false)}{/each}</div>
  <div class="row"><button class="btn" onclick={surprise}>Surprise me</button></div>
</section>
<section class="sheet stack">
  <h2>Yours</h2>
  {#if s.config.themes.length}<div class="grid">{#each s.config.themes as t (t.id)}{@render card(t, true)}{/each}</div>{/if}
  <form class="row" onsubmit={(e) => { e.preventDefault(); keep() }}>
    <input class="grow" type="text" placeholder="Name your current look" aria-label="Theme name" bind:value={name} /><button class="btn main" disabled={!name.trim()}>Save theme</button>
  </form>
  <button class="btn" style:align-self="start" onclick={load}>Open a theme file</button>
</section>

<style>
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(156px, 1fr)); gap: 12px; }
  .card { border-radius: 9px; background: var(--ground); overflow: hidden; }
  .card:hover { box-shadow: 0 0 0 2px var(--accent); }
  .card .row { padding: 0 6px 6px; }
  .apply { display: flex; flex-direction: column; width: 100%; text-align: left; background: none; border: 0; padding: 0 12px 10px; cursor: pointer; }
  .apply b { margin-top: 9px; }
</style>
