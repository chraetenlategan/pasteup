<script lang="ts">
  import Pick from '../Pick.svelte'
  import Range from '../Range.svelte'
  import Switch from '../Switch.svelte'
  import { api, resetSettings, run, s, say, set } from '../store.svelte'
  let used = $state<number | null>(null)
  void api.cacheSize().then((n) => (used = n))
  const mb = (n: number) => (n > 1e9 ? `${(n / 1e9).toFixed(1)} GB` : `${Math.round(n / 1e6)} MB`)
  const KEYS = [['next', 'Next picture'], ['previous', 'Previous picture'], ['pause', 'Pause or resume'], ['mode', 'Next mode'], ['favourite', 'Favourite this picture'], ['hide', 'Never show this picture again']] as const
  let listening = $state('')
  let program = $state('')
  let running = $state<string[]>([])
  const look = () => { if (!running.length) void api.runningPrograms().then((p) => (running = p)) }
  const apps = $derived(s.config.performance.restApps)
  function addApp() {
    const n = program.trim().replace(/^.*[\\/]/, '').replace(/\.exe$/i, '').toLowerCase()
    if (n && !apps.includes(n)) set('performance.restApps', [...apps, n])
    program = ''
  }

  function capture(e: KeyboardEvent, which: string) {
    e.preventDefault()
    if (e.key === 'Escape') { listening = ''; return }
    if (e.key === 'Backspace') { set(`hotkeys.${which}`, ''); listening = ''; return }
    if (['Control', 'Shift', 'Alt', 'Meta'].includes(e.key)) return
    const mods = [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', e.metaKey && 'Super'].filter(Boolean)
    if (!mods.length && !/^F\d+$/.test(e.key)) { say('Hold Ctrl, Alt or Shift as well, so normal typing still works.', true); return }
    set(`hotkeys.${which}`, [...mods, e.code.replace(/^(Key|Digit|Arrow)/, '')].join('+'))
    listening = ''
  }
  const backup = () => run(api.save('pasteup-backup.json', JSON.stringify($state.snapshot(s.config), null, 2)).then((ok) => { if (ok) say('Backup saved.') }))
</script>

<section class="sheet stack">
  <h2>Resources</h2>
  <Pick path="performance.renderer" label="Wallpaper" options={[['live', 'Live'], ['still', 'Plain pictures']]} />
  <p class="soft small">Plain pictures sets each one as the ordinary wallpaper: no effects, clock or video, and almost no memory.</p>
  {#if s.config.performance.renderer === 'live'}
    {#if s.caps.coverDetection}<Pick path="performance.pauseWhenCovered" label="Rest when" options={[['maximized', 'A window is maximised'], ['fullscreen', 'Something is full screen'], ['never', 'Never']]} />{/if}
    <Switch path="performance.pauseOnBattery" label="Rest on battery" />
    <Switch path="performance.pauseWhenLocked" label="Rest while the screen is locked" />
    {#if !api.demo}
      <div class="setting"><span class="label">Rest for programs</span>
        <form class="row wrap" onsubmit={(e) => { e.preventDefault(); addApp() }}>
          {#each apps as a (a)}<span class="chip">{a}<button type="button" class="x" aria-label="Stop resting for {a}" onclick={() => set('performance.restApps', apps.filter((x) => x !== a))}>×</button></span>{/each}
          <input type="text" list="programs" aria-label="Program name" placeholder="Game or editor" bind:value={program} onfocus={look} style:width="150px" />
          <datalist id="programs">{#each running as p (p)}<option value={p}></option>{/each}</datalist>
          <button class="btn" disabled={!program.trim()}>Add</button>
        </form></div>
      <p class="soft small">The wallpaper stands still while any of these is open, even in a small window.</p>
      <Pick path="performance.releaseAfter" label="Free its memory" options={[[1, 'After 1 min'], [5, 'After 5 min'], [30, 'After 30 min'], [0, 'Never']]} />
      <p class="soft small">Once nobody has been able to see it for that long. Coming back takes a few seconds, with the ordinary system wallpaper showing until then.</p>
    {/if}
    <Pick path="performance.fps" label="Smoothness" options={[[15, '15'], [24, '24'], [30, '30'], [60, '60 fps']]} />
    <Pick path="performance.quality" label="Effect detail" options={[[0.5, 'Low'], [0.75, 'Medium'], [1, 'Full']]} />
    <Pick path="performance.videoHeight" label="YouTube size" options={[[480, '480p'], [720, '720p'], [1080, '1080p'], [2160, '4K']]} />
    <Range path="performance.volume" label="Video sound" show={(v) => (v ? `${Math.round(v * 100)}%` : 'Muted')} />
  {/if}
</section>
{#if !api.demo}
  <section class="sheet stack">
    <h2>Keys</h2>
    <Switch path="hotkeys.enabled" label="Work everywhere, even in other programs" />
    {#if s.config.hotkeys.enabled}
      {#if s.runtime.keyProblems?.length}<div class="note small">{#each s.runtime.keyProblems as p (p)}<p>{p}</p>{/each}<p>Choose other keys below.</p></div>{/if}
      {#each KEYS as [k, n] (k)}
        <div class="setting"><span class="label">{n}</span>
          <button class="btn keys" onclick={() => (listening = k)} onblur={() => (listening = '')} onkeydown={(e) => { if (listening === k) capture(e, k) }}>
            {listening === k ? 'Press keys, or Backspace to clear' : s.config.hotkeys[k].replaceAll('+', ' + ') || 'None'}</button></div>
      {/each}
    {/if}
  </section>
{/if}
<section class="sheet stack">
  <h2>This app</h2>
  <Pick path="app.appearance" label="Appearance" options={[['system', 'Like the system'], ['light', 'Light'], ['dark', 'Dark']]} />
  <div class="setting"><label for="acc">Accent</label><input id="acc" type="color" value={s.config.app.accent} oninput={(e) => set('app.accent', e.currentTarget.value)} /></div>
  {#if !api.demo}
    <Switch path="app.autostart" label="Start when I sign in" />
    <Switch path="app.startHidden" label="Start without opening this window" hint="Pasteup stays in the tray." />
  {/if}
</section>
<section class="sheet stack">
  <h2>Storage and backup</h2>
  {#if !api.demo}
    <div class="setting"><span class="label">Downloaded</span><div class="row"><span>{used === null ? '' : mb(used)}</span>
      <button class="btn" onclick={async () => { used = (await run(api.clearCache())) ?? used; say('Downloads cleared. Pictures are fetched again when needed.') }}>Clear</button></div></div>
    <Pick path="performance.cacheMb" label="Keep at most" options={[[512, '500 MB'], [2048, '2 GB'], [8192, '8 GB']]} />
  {/if}
  <div class="row"><button class="btn" onclick={backup}>Save a backup</button><button class="btn" onclick={() => run(api.open().then((m) => { if (m) say(m) }))}>Restore from a file</button></div>
  <div class="row"><button class="btn" onclick={resetSettings}>Reset all settings</button><span class="soft small">Your pictures, boards, modes and saved themes stay.</span></div>
  <div class="row"><span class="soft small grow">Version {s.version}</span><button class="btn quiet" onclick={() => api.openLink('https://github.com/chraetenlategan/pasteup/releases')}>See what is new</button></div>
</section>

<style>
  .keys { min-width: 190px; justify-self: start; }
  .chip { cursor: default; padding-right: 6px; }
  .x { border: 0; background: none; padding: 0 5px; cursor: pointer; color: var(--soft); border-radius: 99px; }
  .x:hover { color: var(--madder); }
</style>
