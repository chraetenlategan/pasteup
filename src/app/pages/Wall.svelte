<script lang="ts">
  import Paste from '../Paste.svelte'
  import Pick from '../Pick.svelte'
  import Preview from '../Preview.svelte'
  import Switch from '../Switch.svelte'
  import { allModes, allThemes, api, every, inMode, INTERVALS, modeName, monitorCfg, run, s, set, setMonitor } from '../store.svelte'

  const mons = $derived(s.runtime.monitors)
  const box = $derived.by(() => {
    const x0 = Math.min(...mons.map((m) => m.x)), y0 = Math.min(...mons.map((m) => m.y))
    const w = Math.max(...mons.map((m) => m.x + m.width)) - x0, h = Math.max(...mons.map((m) => m.y + m.height)) - y0
    return { x0, y0, w, h }
  })
  const sel = $derived(mons.find((m) => m.key === s.monitor))
  const cfg = $derived(monitorCfg(s.monitor))
  const own = $derived(s.config.layout === 'independent' && mons.length > 1)
  const current = $derived(s.config.library.find((i) => i.id === (cfg.pinned && own ? cfg.pinned : sel?.current)))
  const why: Record<string, string> = { paused: 'Paused', locked: 'Resting: screen locked', battery: 'Resting: on battery', covered: 'Resting: covered by a window' }
  const target = $derived(own ? s.monitor : null)
</script>

{#if mons.length}
  <!-- The user's real desk, to scale, with the real wallpaper running in it. -->
  <div class="desk" style:aspect-ratio="{box.w} / {box.h}" style:max-width="min(100%, {(330 * box.w) / box.h}px)">
    {#each mons as m (m.key)}
      <button
        class={['mon', { sel: m.key === s.monitor && mons.length > 1, off: !monitorCfg(m.key).enabled }]}
        style:left="{((m.x - box.x0) / box.w) * 100}%" style:top="{((m.y - box.y0) / box.h) * 100}%"
        style:width="{(m.width / box.w) * 100}%" style:height="{(m.height / box.h) * 100}%"
        aria-label="Select {m.name}" aria-pressed={m.key === s.monitor} onclick={() => (s.monitor = m.key)}>
        <Preview monitor={m.key} />
        <span class="tag">{m.name}{m.paused && !api.demo ? ` · ${why[m.paused] ?? m.paused}` : ''}</span>
      </button>
    {/each}
  </div>
{/if}

<div class="row wrap">
  <button class="btn" onclick={() => run(api.step(target, true))}>Previous</button>
  <button class="btn main" onclick={() => run(api.step(target, false))}>Next picture</button>
  <span class="grow soft now">
    {#if current}<b>{current.title || 'Untitled'}</b>{#if current.credit}&ensp;{current.credit}{/if}{:else if !s.config.library.length}Nothing pasted yet, so a drawn scene is showing.{:else}No pictures in {modeName(s.config.activeMode)} yet.{/if}
  </span>
  {#if current}
    <button class="btn" aria-pressed={current.favourite} onclick={() => run(api.updateItems([current.id], { favourite: !current.favourite }))}>{current.favourite ? 'Remove favourite' : 'Favourite'}</button>
    {#if own}<button class="btn" onclick={() => setMonitor(s.monitor, { pinned: cfg.pinned ? null : current.id })}>{cfg.pinned ? 'Let it change' : 'Keep this one'}</button>{/if}
  {/if}
</div>

<div class="sheet"><Paste tall={!s.config.library.length} /></div>

<div class="cols">
  <section class="sheet stack">
    <h2>What to show</h2>
    <div class="row wrap" style:gap="7px">
      {#each allModes() as m (m.id)}
        <button class="chip" aria-pressed={s.config.activeMode === m.id} onclick={() => run(api.setMode(m.id))}>
          {#if m.color}<span class="dot" style:background={m.color}></span>{/if}{m.name}<span class="n">{inMode(m.id).length}</span>
        </button>
      {/each}
    </div>
    <div class="setting">
      <label for="secs">Change every</label>
      <select id="secs" value={s.config.rotation.seconds} onchange={(e) => set('rotation.seconds', +e.currentTarget.value)}>
        {#each [...new Set([...INTERVALS, s.config.rotation.seconds])].sort((a, b) => a - b) as n (n)}<option value={n}>{every(n)}</option>{/each}
      </select>
    </div>
    <Pick path="rotation.order" label="Order" options={[['shuffle', 'Shuffle'], ['sequence', 'In order'], ['newest', 'Newest first']]} />
    <Switch path="rotation.favouritesOften" label="Show favourites twice as often" />
    <Switch path="rotation.changeOnStart" label="New picture when Pasteup starts" />
  </section>

  {#if mons.length > 1 && sel}
    <section class="sheet stack">
      <h2>Monitors</h2>
      <Pick path="layout" options={[['independent', 'One each'], ['same', 'Same on all'], ['span', 'Stretch across']]} />
      <div class="line"></div>
      <h3>{sel.name} <span class="soft">{sel.width} × {sel.height}</span></h3>
      <Switch label="Wallpaper on this monitor" on={cfg.enabled} onchange={(v) => setMonitor(sel.key, { enabled: v })} />
      {#if own}
        <div class="setting"><label for="mm">Mode</label>
          <select id="mm" value={cfg.mode ?? ''} onchange={(e) => setMonitor(sel.key, { mode: e.currentTarget.value || null })}>
            <option value="">Same as everywhere ({modeName(s.config.activeMode)})</option>
            {#each allModes() as m (m.id)}<option value={m.id}>{m.name}</option>{/each}
          </select></div>
        <div class="setting"><label for="ms">Change every</label>
          <select id="ms" value={cfg.seconds ?? ''} onchange={(e) => setMonitor(sel.key, { seconds: +e.currentTarget.value || null })}>
            <option value="">Same as everywhere</option>
            {#each INTERVALS as n (n)}<option value={n}>{every(n)}</option>{/each}
          </select></div>
      {/if}
      <div class="setting"><label for="mt">Theme</label>
        <select id="mt" value={cfg.theme ?? ''} onchange={(e) => setMonitor(sel.key, { theme: e.currentTarget.value || null })}>
          <option value="">Same as everywhere</option>
          {#each allThemes() as t (t.id)}<option value={t.id}>{t.name}</option>{/each}
        </select></div>
    </section>
  {/if}
</div>

<style>
  .desk { position: relative; width: 100%; }
  .mon { position: absolute; padding: 3px; border: 0; background: none; cursor: pointer; border-radius: 9px; }
  .mon :global(.screen) { height: 100%; aspect-ratio: auto !important; box-shadow: 0 2px 10px #0003; }
  .mon.sel { background: var(--accent); }
  .mon.off :global(.screen) { opacity: .35; filter: grayscale(1); }
  .tag { position: absolute; left: 10px; top: 10px; background: #1e1724c9; color: #fff; font-size: 12px; font-weight: 550; padding: 2px 9px; border-radius: 6px; }
  .now { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .now b { color: var(--ink); font-weight: 600; }
  .cols { display: grid; grid-template-columns: repeat(auto-fit, minmax(330px, 1fr)); gap: 16px; align-items: start; }
  .line { height: 1px; background: var(--line); }
</style>
