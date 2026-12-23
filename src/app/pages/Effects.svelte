<script lang="ts">
  import type { Effect, EffectKind } from '../../shared/types'
  import Range from '../Range.svelte'
  import { s, set } from '../store.svelte'

  interface Def { name: string; note: string; color?: string; wind?: boolean; group: string }
  const DEFS: Record<EffectKind, Def> = {
    ripples: { name: 'Ripples', note: 'Raindrops on a pond. Follows the mouse.', group: 'Water' },
    lake: { name: 'Lake', note: 'The lower part becomes a reflection.', group: 'Water' },
    glass: { name: 'Wet window', note: 'Drops run down in front of the picture.', group: 'Water' },
    rain: { name: 'Rain', note: 'Falling streaks.', color: '#cfdcff', wind: true, group: 'Water' },
    bubbles: { name: 'Bubbles', note: 'Rising slowly.', color: '#d8f3ff', wind: true, group: 'Water' },
    snow: { name: 'Snow', note: 'Flakes at different depths.', color: '#ffffff', wind: true, group: 'Weather and season' },
    fog: { name: 'Fog', note: 'Banks of mist drifting through.', color: '#dfe6ee', wind: true, group: 'Weather and season' },
    petals: { name: 'Petals', note: 'Blossom on the wind.', color: '#ffc4d6', wind: true, group: 'Weather and season' },
    leaves: { name: 'Leaves', note: 'Autumn coming down.', color: '#c8702a', wind: true, group: 'Weather and season' },
    heat: { name: 'Heat haze', note: 'The air shimmers.', group: 'Weather and season' },
    fireflies: { name: 'Fireflies', note: 'Wandering, blinking lights.', color: '#e9ff8a', group: 'Light' },
    embers: { name: 'Embers', note: 'Sparks off a fire.', color: '#ffb056', wind: true, group: 'Light' },
    stars: { name: 'Stars', note: 'Twinkle in the upper half.', color: '#ffffff', group: 'Light' },
    meteors: { name: 'Shooting stars', note: 'One every now and then.', color: '#e8f1ff', group: 'Light' },
    dust: { name: 'Floating lights', note: 'Soft, out of focus.', color: '#ffe2b0', wind: true, group: 'Light' },
    scanlines: { name: 'Scanlines', note: 'An old television.', color: '#000000', group: 'Light' },
  }
  const groups = ['Water', 'Weather and season', 'Light']
  const list = $derived(s.config.style.effects)
  const snap = () => $state.snapshot(list) as Effect[]
  function toggle(kind: EffectKind) {
    set('style.effects', list.some((e) => e.kind === kind) ? snap().filter((e) => e.kind !== kind) : [...snap(), { kind, amount: 0.5, speed: 0.4, size: 0.4, wind: DEFS[kind].wind ? 0.2 : 0, color: DEFS[kind].color ?? '#ffffff' }])
  }
</script>

{#each list as e, i (e.kind)}
  <section class="sheet stack">
    <div class="row">
      <h2 class="grow">{DEFS[e.kind].name}</h2>
      {#if DEFS[e.kind].color}<input type="color" aria-label="Colour" value={e.color} oninput={(v) => set(`style.effects.${i}.color`, v.currentTarget.value)} />{/if}
      <button class="btn quiet bad" onclick={() => toggle(e.kind)}>Remove</button>
    </div>
    <Range path="style.effects.{i}.amount" label="Amount" min={0.02} />
    <Range path="style.effects.{i}.speed" label="Speed" />
    <Range path="style.effects.{i}.size" label={e.kind === 'lake' ? 'Water height' : 'Size'} />
    {#if DEFS[e.kind].wind}<Range path="style.effects.{i}.wind" label="Wind" min={-1} show={(v) => (Math.abs(v) < 0.02 ? 'Calm' : v < 0 ? `← ${Math.round(-v * 100)}` : `${Math.round(v * 100)} →`)} />{/if}
  </section>
{/each}

<section class="sheet stack">
  <p class="soft">Combine as many as you like. The graphics card draws them, and they stop while a window covers the wallpaper.</p>
  {#each groups as g (g)}
    <h3>{g}</h3>
    <div class="grid">
      {#each Object.entries(DEFS).filter(([, d]) => d.group === g) as [k, d] (k)}
        <button aria-pressed={list.some((e) => e.kind === k)} onclick={() => toggle(k as EffectKind)}><b>{d.name}</b><span class="soft small">{d.note}</span></button>
      {/each}
    </div>
  {/each}
  <p class="soft small">Ripples, Lake, Wet window and Heat haze bend the picture itself, so they cannot act on YouTube videos.</p>
</section>

<style>
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(160px, 1fr)); gap: 8px; }
  .grid button { display: flex; flex-direction: column; text-align: left; border: 1px solid var(--line); background: none; border-radius: 9px; padding: 9px 12px; cursor: pointer; }
  .grid button:hover { border-color: var(--soft); }
  .grid [aria-pressed=true] { border-color: var(--accent); box-shadow: inset 0 0 0 1px var(--accent); background: color-mix(in srgb, var(--accent) 10%, transparent); }
</style>
