<script lang="ts">
  import { FONTS } from '../../shared/fonts'
  import { dateText } from '../../player/clock'
  import type { Clock, Position } from '../../shared/types'
  import Pick from '../Pick.svelte'
  import Range from '../Range.svelte'
  import Switch from '../Switch.svelte'
  import { get, s, say, set } from '../store.svelte'

  const POS: Position[] = ['top-left', 'top', 'top-right', 'middle-left', 'middle', 'middle-right', 'bottom-left', 'bottom', 'bottom-right']
  const DATES: Clock['dateStyle'][] = ['long', 'medium', 'short', 'iso']
  const c = $derived(s.config.style.clock)
  const w = $derived(s.config.style.widgets)
  const zones = Intl.supportedValuesOf('timeZone')
  const round = $derived(c.face === 'analog' || c.face === 'ring')

  let place = $state('')
  let places = $state<{ name: string; admin1?: string; country: string; latitude: number; longitude: number }[]>([])
  async function search() {
    try {
      const r = await fetch(`https://geocoding-api.open-meteo.com/v1/search?count=6&name=${encodeURIComponent(place)}`)
      places = (await r.json()).results ?? []
      if (!places.length) say('No place found with that name.', true)
    } catch { say('The weather service could not be reached.', true) }
  }
</script>

{#snippet where(path: string)}
  <div class="setting"><span class="label">Place</span>
    <div class="where" role="radiogroup" aria-label="Place on screen">
      {#each POS as p (p)}<button role="radio" aria-checked={get(path) === p} aria-label={p.replace('-', ' ')} onclick={() => set(path, p)}></button>{/each}
    </div>
  </div>
{/snippet}

<section class="sheet stack">
  <Switch path="style.clock.on" label="Show a clock" />
  {#if c.on}
    <Pick path="style.clock.face" label="Face" options={[['digital', 'Digital'], ['stacked', 'Stacked'], ['flip', 'Split-flap'], ['analog', 'Hands'], ['ring', 'Ring'], ['words', 'In words']]} />
    {#if c.face !== 'analog'}
      <div class="setting"><span class="label">Font</span>
        <div class="fonts">{#each FONTS as [f, n] (f)}<button style:font-family="'{f}'" aria-pressed={c.font === f} onclick={() => set('style.clock.font', f)}>{n}</button>{/each}</div>
      </div>
      <Range path="style.clock.weight" label="Weight" min={200} max={800} step={50} show={String} />
      <Range path="style.clock.spacing" label="Letter spacing" min={-0.05} max={0.3} step={0.01} show={(v) => String(Math.round(v * 100))} />
    {/if}
    {@render where('style.clock.position')}
    <Range path="style.clock.size" label="Size" min={3} max={round ? 70 : 45} step={0.5} show={(v) => String(v)} />
    <Range path="style.clock.x" label="From the side" max={40} step={0.5} show={(v) => String(v)} />
    <Range path="style.clock.y" label="From the edge" max={40} step={0.5} show={(v) => String(v)} />
    <div class="setting"><span class="label">Colours</span><div class="row">
      <input type="color" aria-label="Main colour" value={c.color} oninput={(e) => set('style.clock.color', e.currentTarget.value)} />
      <input type="color" aria-label="Second colour" value={c.accent} oninput={(e) => set('style.clock.accent', e.currentTarget.value)} /></div></div>
    <Range path="style.clock.opacity" label="Opacity" min={0.1} show={(v) => `${Math.round(v * 100)}%`} />
    <Range path="style.clock.shadow" label="Shadow" />
    <Switch path="style.clock.hour24" label="24-hour time" />
    {#if c.face !== 'words'}<Switch path="style.clock.seconds" label="Show seconds" />{/if}
    <Switch path="style.clock.date" label="Show the date" />
    {#if c.date}
      <Pick path="style.clock.dateStyle" label="Date" options={DATES.map((d) => [d, dateText(d, new Date())])} />
      <Range path="style.clock.dateSize" label="Date size" min={0.6} max={2.5} step={0.05} show={(v) => `${Math.round(v * 100)}%`} />
    {/if}
  {/if}
</section>

{#if c.on}
  <section class="sheet stack">
    <h2>Behind the clock</h2>
    <Pick path="style.clock.plate" options={[['none', 'Nothing'], ['glass', 'Frosted glass'], ['solid', 'Solid'], ['outline', 'Outline']]} />
    {#if c.plate !== 'none'}
      {#if c.plate !== 'outline'}
        <div class="setting"><label for="pc">Colour</label><input id="pc" type="color" value={c.plateColor} oninput={(e) => set('style.clock.plateColor', e.currentTarget.value)} /></div>
        <Range path="style.clock.plateOpacity" label="Strength" />
      {/if}
      <Range path="style.clock.plateRadius" label="Round corners" max={16} step={0.5} />
    {/if}
  </section>
  <section class="sheet stack">
    <h2>Another time zone</h2>
    <div class="setting"><label for="tz">Zone</label>
      <select id="tz" value={c.zone} onchange={(e) => set('style.clock.zone', e.currentTarget.value)}><option value="">Here</option>{#each zones as z (z)}<option>{z}</option>{/each}</select></div>
    <div class="setting"><label for="lb">Label</label><input id="lb" type="text" placeholder="Optional, for example Tokyo" value={c.label} oninput={(e) => set('style.clock.label', e.currentTarget.value)} /></div>
  </section>
{/if}

<section class="sheet stack">
  <h2>Beside the clock</h2>
  <Switch path="style.widgets.greeting.on" label="Greeting" />
  {#if w.greeting.on}
    <div class="setting"><label for="gn">Your name</label><input id="gn" type="text" value={w.greeting.name} oninput={(e) => set('style.widgets.greeting.name', e.currentTarget.value)} /></div>
    {@render where('style.widgets.greeting.position')}<Range path="style.widgets.greeting.size" label="Size" min={1.5} max={10} step={0.1} show={String} />
  {/if}
  <Switch path="style.widgets.weather.on" label="Weather" hint="Asks open-meteo.com for the place you choose." />
  {#if w.weather.on}
    <form class="row" onsubmit={(e) => { e.preventDefault(); void search() }}>
      <input class="grow" type="text" placeholder={w.weather.place || 'Town or city'} aria-label="Town or city" bind:value={place} /><button class="btn" disabled={place.trim().length < 2}>Find</button></form>
    {#each places as p (`${p.latitude},${p.longitude}`)}
      <button class="btn quiet" style:text-align="left" onclick={() => { set('style.widgets.weather', { ...$state.snapshot(w.weather), place: p.name, lat: p.latitude, lon: p.longitude }); places = []; place = '' }}>{p.name} <span class="soft">{[p.admin1, p.country].filter(Boolean).join(', ')}</span></button>
    {/each}
    <Pick path="style.widgets.weather.units" label="Units" options={[['celsius', '°C'], ['fahrenheit', '°F']]} />
    {@render where('style.widgets.weather.position')}<Range path="style.widgets.weather.size" label="Size" min={1.5} max={10} step={0.1} show={String} />
  {/if}
  <Switch path="style.widgets.countdown.on" label="Countdown" />
  {#if w.countdown.on}
    <div class="setting"><label for="cd">Until</label><input id="cd" type="date" value={w.countdown.date} onchange={(e) => set('style.widgets.countdown.date', e.currentTarget.value)} /></div>
    <div class="setting"><label for="cl">Label</label><input id="cl" type="text" value={w.countdown.label} oninput={(e) => set('style.widgets.countdown.label', e.currentTarget.value)} /></div>
    {@render where('style.widgets.countdown.position')}<Range path="style.widgets.countdown.size" label="Size" min={1.5} max={10} step={0.1} show={String} />
  {/if}
  <Switch path="style.widgets.note.on" label="Note" />
  {#if w.note.on}
    <textarea rows="3" aria-label="Note text" placeholder="Something to remember" value={w.note.text} oninput={(e) => set('style.widgets.note.text', e.currentTarget.value)}></textarea>
    {@render where('style.widgets.note.position')}<Range path="style.widgets.note.size" label="Size" min={1.5} max={10} step={0.1} show={String} />
  {/if}
  <Switch path="style.widgets.caption.on" label="Name of the picture" hint="With whoever made it, when that is known." />
  {#if w.caption.on}{@render where('style.widgets.caption.position')}<Range path="style.widgets.caption.size" label="Size" min={1.5} max={10} step={0.1} show={String} />{/if}
  <Switch path="style.widgets.stats.on" label="Processor and memory use" />
  {#if w.stats.on}{@render where('style.widgets.stats.position')}<Range path="style.widgets.stats.size" label="Size" min={1.5} max={10} step={0.1} show={String} />{/if}
</section>

<style>
  .where { display: grid; grid-template-columns: repeat(3, 26px); gap: 3px; background: var(--well); padding: 4px; border-radius: 7px; width: fit-content; }
  .where button { height: 16px; border: 0; border-radius: 3px; background: var(--line); cursor: pointer; padding: 0; }
  .where button:hover { background: var(--soft); }
  .where [aria-checked=true] { background: var(--accent); }
  .fonts { display: flex; flex-wrap: wrap; gap: 5px; }
  .fonts button { border: 1px solid var(--line); border-radius: 7px; background: none; padding: 3px 10px; font-size: 15px; cursor: pointer; }
  .fonts [aria-pressed=true] { border-color: var(--accent); box-shadow: inset 0 0 0 1px var(--accent); }
</style>
