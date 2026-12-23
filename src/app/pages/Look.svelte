<script lang="ts">
  import { DEFAULT_STYLE, get, s, set } from '../store.svelte'
  import Pick from '../Pick.svelte'
  import Range from '../Range.svelte'
  import Switch from '../Switch.svelte'
  $effect(() => () => { s.peek = false })
  const times = (v: number) => `${Math.round(v * 100)}%`
</script>

<section class="sheet stack">
  <h2>Fit</h2>
  <Pick path="style.look.fit" options={[['smart', 'Smart'], ['fill', 'Fill'], ['collage', 'Side by side'], ['backdrop', 'Blurred edges'], ['contain', 'Whole picture'], ['stretch', 'Stretch']]} />
  <p class="soft small">
    {{ smart: 'Fills the screen when the shape is close. Tall pins hang side by side, or on a blurred copy of themselves when alone.', fill: 'Crops whatever does not fit.', collage: 'Tall pictures share a wide screen.', backdrop: 'Shows everything, with a blurred copy behind.', contain: 'Shows everything, with plain bars.', stretch: 'Ignores the shape of the picture.' }[get('style.look.fit') as string]}
  </p>
  <Range path="style.look.gap" label="Gap between" max={3} step={0.1} />
</section>
<section class="sheet stack">
  <h2>Changing pictures</h2>
  <Pick path="style.transition.kind" options={[['fade', 'Fade'], ['slide', 'Slide'], ['unroll', 'Unroll'], ['zoom', 'Zoom'], ['iris', 'Iris'], ['blur', 'Blur'], ['wipe', 'Wipe'], ['doors', 'Doors'], ['push', 'Push'], ['random', 'Surprise me'], ['none', 'Cut']]} />
  <Range path="style.transition.seconds" label="Takes" min={0.2} max={6} step={0.1} show={(v) => `${v.toFixed(1)} s`} />
</section>
<section class="sheet stack">
  <h2>Movement</h2>
  <Pick path="style.look.motion" options={[['none', 'Still'], ['drift', 'Slow drift'], ['parallax', 'Follow the mouse']]} />
  {#if get('style.look.motion') !== 'none'}<Range path="style.look.motionAmount" label="Amount" />{/if}
</section>
<section class="sheet stack">
  <div class="row"><h2 class="grow">Colour</h2><button class="btn quiet" onclick={() => set('style.look', { ...DEFAULT_STYLE.look, fit: get('style.look.fit'), motion: get('style.look.motion'), motionAmount: get('style.look.motionAmount'), gap: get('style.look.gap') })}>Reset</button></div>
  <Range path="style.look.brightness" label="Brightness" min={0.2} max={1.5} show={times} />
  <Range path="style.look.contrast" label="Contrast" min={0.5} max={1.6} show={times} />
  <Range path="style.look.saturate" label="Colour strength" max={2} show={times} />
  <Range path="style.look.hue" label="Hue shift" min={-180} max={180} step={1} show={(v) => `${v}°`} />
  <Range path="style.look.blur" label="Blur" max={30} step={0.5} />
  <Range path="style.look.vignette" label="Dark edges" />
  <Range path="style.look.grain" label="Film grain" />
  <Range path="style.look.tintAmount" label="Tint" max={0.8} />
  {#if get('style.look.tintAmount') > 0}
    <div class="setting"><label for="tint">Tint colour</label><input id="tint" type="color" value={get('style.look.tint')} oninput={(e) => set('style.look.tint', e.currentTarget.value)} /></div>
  {/if}
</section>
<section class="sheet stack">
  <h2>Evening light</h2>
  <Switch path="night.on" label="Dim and warm the wallpaper at night" hint="Works on every monitor, on top of any theme." />
  {#if s.config.night.on}
    <div class="setting"><span class="label">Between</span><div class="row wrap">
      <input type="time" aria-label="Starts" value={s.config.night.from} onchange={(e) => set('night.from', e.currentTarget.value || s.config.night.from)} />
      <span class="soft">and</span>
      <input type="time" aria-label="Ends" value={s.config.night.to} onchange={(e) => set('night.to', e.currentTarget.value || s.config.night.to)} /></div></div>
    <!-- Seen in the preview while a slider is in use, whatever the time is. -->
    <div class="stack" role="group" aria-label="Strength" onpointerenter={() => (s.peek = true)} onpointerleave={() => (s.peek = false)} onfocusin={() => (s.peek = true)} onfocusout={() => (s.peek = false)}>
      <Range path="night.dim" label="Dim" max={0.9} />
      <Range path="night.warmth" label="Warmth" />
    </div>
  {/if}
</section>
