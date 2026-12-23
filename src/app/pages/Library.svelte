<script lang="ts">
  import type { Item } from '../../shared/types'
  import Paste from '../Paste.svelte'
  import { allModes, api, inMode, run, s, say, set } from '../store.svelte'

  let filter = $state('all')
  let find = $state('')
  let kind = $state('')
  let sort = $state(localStorage.getItem('sort') ?? 'new')
  let wide = $state(+(localStorage.getItem('wide') ?? 158))
  $effect(() => { localStorage.setItem('sort', sort); localStorage.setItem('wide', String(wide)) })
  let picked = $state<string[]>([])
  let limit = $state(120)
  let last = -1
  const ORDER: Record<string, (a: Item, b: Item) => number> = {
    old: (a, b) => a.added - b.added, title: (a, b) => (a.title || '\uffff').localeCompare(b.title || '\uffff'),
    size: (a, b) => b.width * b.height - a.width * a.height,
  }
  const words = $derived(find.toLowerCase().trim())
  const items = $derived(
    (filter === 'broken' ? s.config.library.filter((i) => i.error) : filter === 'hidden' ? s.config.library.filter((i) => i.hidden) : inMode(filter))
      .filter((i) => (!kind || i.kind === kind) && (!words || `${i.title} ${i.credit} ${i.src}`.toLowerCase().includes(words))).toReversed()
      .sort(ORDER[sort] ?? (() => 0)),
  )
  const kinds = $derived([...new Set(s.config.library.map((i) => i.kind))])
  const broken = $derived(s.config.library.filter((i) => i.error).length)
  const hidden = $derived(s.config.library.filter((i) => i.hidden).length)
  const chosen = $derived(s.config.library.filter((i) => picked.includes(i.id)))
  const one = $derived(chosen.length === 1 ? chosen[0] : null)
  const KIND: Record<string, string> = { video: 'Video', youtube: 'YouTube', scene: 'Scene' }
  const SCENES = ['aurora', 'silk', 'starfield', 'contours', 'dusk', 'lava']

  function pick(e: MouseEvent, i: Item, at: number) {
    if (e.shiftKey && last >= 0) picked = [...new Set([...picked, ...items.slice(Math.min(last, at), Math.max(last, at) + 1).map((x) => x.id)])]
    else if (e.ctrlKey || e.metaKey || picked.length > 1) picked = picked.includes(i.id) ? picked.filter((x) => x !== i.id) : [...picked, i.id]
    else picked = picked[0] === i.id ? [] : [i.id]
    last = at
  }
  const upd = (patch: object) => run(api.updateItems($state.snapshot(picked), patch))
  function mode(id: string) {
    const all = chosen.every((i) => i.modes.includes(id))
    for (const i of chosen) void run(api.updateItems([i.id], { modes: all ? i.modes.filter((m) => m !== id) : [...new Set([...i.modes, id])] }))
  }
  async function remove() {
    const n = picked.length
    await run(api.removeItems($state.snapshot(picked)))
    picked = []
    say(`Removed ${n} ${n === 1 ? 'item' : 'items'}.`, false, undo)
  }
  const undo = () => void run(api.undoRemoval())
  async function leave(id: string, name: string, withItems: boolean) {
    await run(api.removeFeed(id, withItems))
    say(withItems ? `Removed “${name}” and its items.` : `Stopped following “${name}”.`, false, undo)
  }
  async function sync(id: string) {
    const n = await run(api.syncFeeds(id))
    if (n !== undefined) say(n ? `Found ${n} new.` : 'Nothing new.')
  }
  const ago = (t: number) => { const h = Math.floor((Date.now() / 1000 - t) / 3600); return h < 1 ? 'just now' : h < 24 ? `${h} h ago` : `${Math.floor(h / 24)} d ago` }
  function more(node: HTMLElement) {
    const o = new IntersectionObserver((e) => { if (e[0].isIntersecting) limit += 120 }, { rootMargin: '600px' })
    o.observe(node)
    return () => o.disconnect()
  }
  function focus(e: MouseEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect()
    void upd({ focus: [+((e.clientX - r.left) / r.width).toFixed(2), +((e.clientY - r.top) / r.height).toFixed(2)] })
  }
</script>

<svelte:window onkeydown={(e) => {
  if ((e.target as HTMLElement).closest('input, textarea, select')) return
  if (e.key === 'Escape') picked = []
  if (e.key === 'Delete' && picked.length) void remove()
  if (e.key === 'a' && (e.ctrlKey || e.metaKey)) { e.preventDefault(); picked = items.map((i) => i.id) }
}} />

<div class="sheet"><Paste /></div>

{#if s.config.feeds.length}
  <section class="sheet stack" style:gap="8px">
    <div class="row"><h2 class="grow">Boards you follow</h2><button class="btn quiet" onclick={() => sync('all')}>Check all now</button></div>
    {#each s.config.feeds as f, i (f.id)}
      <div class="row feed">
        <span class="grow"><b>{f.name}</b> <span class="soft small">{s.config.library.filter((x) => x.feed === f.id).length} items · checked {ago(f.synced)}</span>
          {#if f.error}<span class="err small">{f.error}</span>{/if}</span>
        <select aria-label="How often to check {f.name}" value={f.hours} onchange={(e) => set(`feeds.${i}.hours`, +e.currentTarget.value)}>
          {#each [[1, 'Every hour'], [6, 'Every 6 hours'], [24, 'Every day'], [168, 'Every week']] as [h, n] (h)}<option value={h}>{n}</option>{/each}
        </select>
        <button class="btn quiet" onclick={() => leave(f.id, f.name, false)}>Unfollow</button>
        <button class="btn quiet bad" onclick={() => leave(f.id, f.name, true)}>Remove with items</button>
      </div>
    {/each}
  </section>
{/if}

<div class="row wrap" style:gap="7px">
  {#each allModes() as m (m.id)}
    <button class="chip" aria-pressed={filter === m.id} onclick={() => { filter = m.id; picked = [] }}>{#if m.color}<span class="dot" style:background={m.color}></span>{/if}{m.name}<span class="n">{inMode(m.id).length}</span></button>
  {/each}
  {#if hidden}<button class="chip" aria-pressed={filter === 'hidden'} onclick={() => (filter = 'hidden')}>Hidden<span class="n">{hidden}</span></button>{/if}
  {#if broken}<button class="chip" aria-pressed={filter === 'broken'} onclick={() => (filter = 'broken')}>Not working<span class="n">{broken}</span></button>{/if}
</div>
{#if s.config.library.length}
  <div class="row wrap tools">
    <span class="soft small grow">{items.length} {items.length === 1 ? 'item' : 'items'}. Double-click shows one now.</span>
    <input type="search" placeholder="Search titles" aria-label="Search titles" bind:value={find} />
    {#if kinds.length > 1}
      <select aria-label="Kind" bind:value={kind}><option value="">Every kind</option>{#each kinds as k (k)}<option value={k}>{{ image: 'Pictures', video: 'Videos', youtube: 'YouTube', scene: 'Drawn scenes' }[k]}</option>{/each}</select>
    {/if}
    <select aria-label="Sort by" bind:value={sort}><option value="new">Newest first</option><option value="old">Oldest first</option><option value="title">By title</option><option value="size">Largest first</option></select>
    <select aria-label="Picture size" bind:value={wide}><option value={110}>Small</option><option value={158}>Medium</option><option value={250}>Large</option></select>
  </div>
{/if}

{#if items.length}
  <div class="grid" style:columns="{wide}px">
    {#each items.slice(0, limit) as i, at (i.id)}
      <button class={['card', { dim: i.hidden || i.error }]} aria-pressed={picked.includes(i.id)} title={i.error ?? i.title} onclick={(e) => pick(e, i, at)} ondblclick={() => run(api.show(i.id, null))}>
        {#if i.kind === 'scene'}<span class="scene {i.media}"></span>{:else}<img src={api.thumb(i.id)} alt={i.title} loading="lazy" onerror={(e) => ((e.currentTarget as HTMLElement).style.visibility = 'hidden')} />{/if}
        {#if KIND[i.kind] || i.error}<span class="tag">{i.error ? 'Not working' : KIND[i.kind]}</span>{/if}
        {#if i.favourite}<span class="tag fav">Favourite</span>{/if}
      </button>
    {/each}
  </div>
  {#if items.length > limit}<div {@attach more} style:height="1px"></div>{/if}
{:else}
  <div class="sheet stack empty">
    <h2>{words || kind ? 'Nothing matches' : s.config.library.length ? 'Nothing filed here yet' : 'Your library is empty'}</h2>
    {#if !s.config.library.length}
      <p class="soft">Paste a link above, or start with scenes that your graphics card draws itself.</p>
      <button class="btn main" onclick={() => run(api.add(SCENES.map((x) => `scene:${x}`).join('\n'), []))}>Add the six built-in scenes</button>
    {:else if !words}<p class="soft">Select items under Everything, then choose this mode in the bar below them.</p>{/if}
  </div>
{/if}

{#if picked.length}
  <div class="bar">
    {#if one && one.kind !== 'scene'}
      <button class="focus" title="Click the part that must stay visible when the picture is cropped" onclick={focus}>
        <img src={api.thumb(one.id)} alt="Choose the focal point" /><i style:left="{one.focus[0] * 100}%" style:top="{one.focus[1] * 100}%"></i>
      </button>
    {/if}
    <div class="grow stack" style:gap="9px">
      <div class="row">
        {#if one}<input class="grow" type="text" aria-label="Title" value={one.title} onchange={(e) => upd({ title: e.currentTarget.value })} />{:else}<b class="grow">{picked.length} selected</b>{/if}
        <button class="btn quiet" onclick={() => (picked = [])}>Done</button>
      </div>
      <div class="row wrap" style:gap="6px">
        {#each s.config.modes as m (m.id)}<button class="chip" aria-pressed={chosen.every((i) => i.modes.includes(m.id))} onclick={() => mode(m.id)}><span class="dot" style:background={m.color}></span>{m.name}</button>{/each}
        <span class="grow"></span>
        {#if one}
          <button class="btn main" onclick={() => run(api.show(one.id, null))}>Show now</button>
          {#if one.src.startsWith('http')}<button class="btn" onclick={() => api.openLink(one.src)}>Open source</button>{/if}
        {/if}
        <button class="btn" onclick={() => upd({ favourite: !chosen.every((i) => i.favourite) })}>{chosen.every((i) => i.favourite) ? 'Remove favourite' : 'Favourite'}</button>
        <button class="btn" onclick={() => upd({ hidden: !chosen.every((i) => i.hidden) })}>{chosen.every((i) => i.hidden) ? 'Unhide' : 'Hide'}</button>
        {#if chosen.some((i) => i.error)}<button class="btn" onclick={() => run(api.retryItems($state.snapshot(picked)))}>Try again</button>{/if}
        <button class="btn bad" onclick={remove}>Remove</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .tools { margin: -6px 0 -4px; } .tools select, .tools input { padding-block: 4px; font-size: 13px; }
  .grid { column-gap: 10px; padding-bottom: 130px; }
  .card { display: block; width: 100%; margin: 0 0 10px; padding: 0; border: 0; border-radius: 8px; overflow: hidden; position: relative; background: var(--well); cursor: pointer; break-inside: avoid; min-height: 60px; }
  .card img { display: block; width: 100%; }
  .card[aria-pressed=true] { outline: 3px solid var(--accent); outline-offset: 2px; }
  .dim img { opacity: .4; }
  .tag { position: absolute; left: 7px; bottom: 7px; background: #1e1724c9; color: #fff; font-size: 11.5px; font-weight: 550; padding: 1px 8px; border-radius: 5px; }
  .tag.fav { left: auto; right: 7px; background: #b8325ae0; }
  .scene { display: block; aspect-ratio: 16 / 10; }
  .aurora { background: linear-gradient(#0b1f33, #1e9c75 45%, #0a1420); } .silk { background: linear-gradient(120deg, #3d1535, #c9505c, #f6b98f); }
  .starfield { background: radial-gradient(#3a1f5a, #06060f 70%); } .contours { background: linear-gradient(#1f4a47, #7db89d); }
  .dusk { background: linear-gradient(#2a1c40, #a03d5c, #f7bf88); } .lava { background: radial-gradient(#ffb74d, #d1382c 40%, #2b0a28 75%); }
  .feed { padding: 4px 0; } .err { color: var(--madder); display: block; }
  .empty { align-items: start; }
  .bar { position: fixed; bottom: 16px; left: 188px; right: 26px; background: var(--sheet); border-radius: 12px; padding: 12px 14px; display: flex; gap: 14px; box-shadow: 0 8px 34px #0005; z-index: 3; }
  .focus { position: relative; padding: 0; border: 0; border-radius: 6px; overflow: hidden; cursor: crosshair; flex: none; align-self: center; line-height: 0; background: none; }
  .focus img { max-height: 92px; max-width: 150px; }
  .focus i { position: absolute; width: 14px; height: 14px; border-radius: 50%; border: 2.5px solid #fff; box-shadow: 0 0 0 1.5px #000a; transform: translate(-50%, -50%); }
  @media (max-width: 760px) { .bar { left: 14px; right: 14px; } }
</style>
