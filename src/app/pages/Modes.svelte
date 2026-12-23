<script lang="ts">
  import type { Mode, Rule } from '../../shared/types'
  import Switch from '../Switch.svelte'
  import { drop, allModes, allThemes, api, every, inMode, INTERVALS, run, s, set, uid } from '../store.svelte'

  const COLORS = ['#4f8f5b', '#c8503c', '#4a6fa5', '#7a5aa6', '#c58b2a', '#b8325a', '#3a8f94', '#6b6470']
  const DAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']
  let name = $state('')
  const snap = () => $state.snapshot(s.config.modes) as Mode[]
  const edit = (id: string, patch: Partial<Mode>) => set('modes', snap().map((m) => (m.id === id ? { ...m, ...patch } : m)))
  function create() {
    if (!name.trim()) return
    set('modes', [...snap(), { id: uid(), name: name.trim(), color: COLORS[s.config.modes.length % COLORS.length], interval: null, theme: null }])
    name = ''
  }
  const rules = () => $state.snapshot(s.config.schedule.rules) as Rule[]
  const rule = (id: string, patch: Partial<Rule>) => set('schedule.rules', rules().map((r) => (r.id === id ? { ...r, ...patch } : r)))
  const addRule = () => set('schedule', { enabled: true, rules: [...rules(), { id: uid(), days: [0, 1, 2, 3, 4], start: '08:00', mode: s.config.modes[0]?.id ?? 'all' }] })
</script>

<section class="sheet stack">
  <p class="soft">A mode is a group of pictures with its own pace and look. Switch with one click, a hotkey or the clock.</p>
  {#each s.config.modes as m (m.id)}
    <div class="row wrap mode">
      <input type="color" aria-label="Colour of {m.name}" value={m.color} onchange={(e) => edit(m.id, { color: e.currentTarget.value })} />
      <input class="name" type="text" aria-label="Name" value={m.name} onchange={(e) => edit(m.id, { name: e.currentTarget.value || m.name })} />
      <span class="soft small count">{inMode(m.id).length} items</span>
      <select aria-label="Pace of {m.name}" value={m.interval ?? ''} onchange={(e) => edit(m.id, { interval: +e.currentTarget.value || null })}>
        <option value="">Usual pace</option>{#each INTERVALS as n (n)}<option value={n}>Every {every(n)}</option>{/each}
      </select>
      <select aria-label="Theme of {m.name}" value={m.theme ?? ''} onchange={(e) => edit(m.id, { theme: e.currentTarget.value || null })}>
        <option value="">Usual look</option>{#each allThemes() as t (t.id)}<option value={t.id}>{t.name}</option>{/each}
      </select>
      <span class="grow"></span>
      <button class="btn" disabled={s.config.activeMode === m.id} onclick={() => run(api.setMode(m.id))}>{s.config.activeMode === m.id ? 'Showing' : 'Show'}</button>
      <button class="btn quiet bad" title="Its pictures stay in your library" onclick={() => drop('modes', snap().filter((x) => x.id !== m.id), `Deleted the mode “${m.name}”.`)}>Delete</button>
    </div>
  {/each}
  <form class="row" onsubmit={(e) => { e.preventDefault(); create() }}>
    <input type="text" placeholder="New mode, for example Rainy days" aria-label="Name of the new mode" bind:value={name} style:width="260px" />
    <button class="btn main" disabled={!name.trim()}>Create mode</button>
  </form>
</section>

<section class="sheet stack">
  <h2>Schedule</h2>
  <Switch path="schedule.enabled" label="Switch modes by the clock" hint="Each entry holds until the next one starts. Picking a mode by hand lasts until then." />
  {#each s.config.schedule.rules as r (r.id)}
    <div class={['row wrap', { off: !s.config.schedule.enabled }]}>
      <input type="time" aria-label="Start" value={r.start} onchange={(e) => rule(r.id, { start: e.currentTarget.value || r.start })} />
      <div class="row" style:gap="3px">
        {#each DAYS as d, i (d)}
          <button class="day" aria-pressed={r.days.includes(i)} onclick={() => rule(r.id, { days: r.days.includes(i) ? r.days.filter((x) => x !== i) : [...r.days, i].sort() })}>{d}</button>
        {/each}
      </div>
      <select aria-label="Mode" value={r.mode} onchange={(e) => rule(r.id, { mode: e.currentTarget.value })}>{#each allModes() as m (m.id)}<option value={m.id}>{m.name}</option>{/each}</select>
      <button class="btn quiet bad" onclick={() => set('schedule.rules', rules().filter((x) => x.id !== r.id))}>Delete</button>
    </div>
  {/each}
  <button class="btn" style:align-self="start" onclick={addRule}>Add a time</button>
</section>

<style>
  .name { width: 150px; font-weight: 600; } .count { width: 62px; } .off { opacity: .5; }
  .day { border: 1px solid var(--line); background: none; border-radius: 6px; padding: 4px 7px; cursor: pointer; font-size: 12.5px; }
  .day[aria-pressed=true] { background: var(--ink); color: var(--ground); border-color: var(--ink); }
</style>
