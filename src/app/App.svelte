<script lang="ts">
  import { tick } from 'svelte'
  import { reveal, search, type Hit } from './find'
  import { add, api, run, s, say } from './store.svelte'
  import Clock from './pages/Clock.svelte'
  import Desktop from './pages/Desktop.svelte'
  import Effects from './pages/Effects.svelte'
  import Library from './pages/Library.svelte'
  import Look from './pages/Look.svelte'
  import Modes from './pages/Modes.svelte'
  import Settings from './pages/Settings.svelte'
  import Themes from './pages/Themes.svelte'
  import Wall from './pages/Wall.svelte'
  import Side from './Side.svelte'

  const pages = {
    wall: ['Wall', Wall, false], library: ['Library', Library, false], modes: ['Modes', Modes, false],
    themes: ['Themes', Themes, true], look: ['Picture', Look, true], effects: ['Effects', Effects, true], clock: ['Clock', Clock, true],
    desktop: ['Desktop', Desktop, false], settings: ['Settings', Settings, false],
  } as const
  type Page = keyof typeof pages
  const groups: Page[][] = [['wall', 'library', 'modes'], ['themes', 'look', 'effects', 'clock'], ['desktop', 'settings']]
  let page = $state<Page>((location.hash.slice(1) as Page) in pages ? (location.hash.slice(1) as Page) : 'wall')
  const [title, Body, side] = $derived(pages[page])
  $effect(() => { history.replaceState(null, '', `#${page}`) })

  let query = $state('')
  let box: HTMLInputElement
  const hits = $derived(search(query))
  async function go(h: Hit | undefined) {
    if (!h) return
    page = h.page as Page
    query = ''
    await tick()
    reveal(h.label)
  }

  const dark = matchMedia('(prefers-color-scheme: dark)')
  let sysDark = $state(dark.matches)
  dark.addEventListener('change', (e) => (sysDark = e.matches))
  $effect(() => {
    const { appearance, accent } = s.config.app
    const isDark = appearance === 'dark' || (appearance === 'system' && sysDark)
    document.documentElement.dataset.look = isDark ? 'dark' : 'light'
    document.documentElement.style.setProperty('--accent', isDark ? `color-mix(in oklab, ${accent} 55%, white)` : accent)
  })

  /** Pasting anywhere outside a text box adds links. */
  function paste(e: ClipboardEvent) {
    if ((e.target as HTMLElement).closest('input, textarea')) return
    const text = e.clipboardData?.getData('text') ?? ''
    if (!/https?:\/\/|pin\.it|youtu/.test(text)) return
    say('Reading what you pasted')
    void add(text, []).then((r) => { if (r?.errors.length) say(r.errors[0].reason, true) })
  }
</script>

<svelte:window onpaste={paste} onkeydown={(e) => { if (e.key.toLowerCase() === 'k' && (e.ctrlKey || e.metaKey)) { e.preventDefault(); box.focus() } }} onhashchange={() => { const p = location.hash.slice(1); if (p in pages) page = p as Page }} />

<div class="app">
  <nav aria-label="Sections">
    <strong class="brand">Pasteup</strong>
    <input class="find" type="search" placeholder="Find a setting" title="Ctrl + K" aria-label="Find a setting" bind:this={box} bind:value={query}
      onkeydown={(e) => { if (e.key === 'Enter') void go(hits[0]); if (e.key === 'Escape') query = '' }} />
    {#if query.trim()}
      <div class="group">
        {#each hits as h (h.page + h.label)}<button onclick={() => go(h)}>{h.label}<span class="soft small in">{pages[h.page as Page][0]}</span></button>{:else}<p class="soft small none">No setting by that name.</p>{/each}
      </div>
    {:else}
      {#each groups as g, i (i)}
        <div class="group">
          {#each g as p (p)}<button aria-current={page === p ? 'page' : undefined} onclick={() => (page = p)}>{pages[p][0]}</button>{/each}
        </div>
      {/each}
    {/if}
    <span class="grow"></span>
    <button class="btn" onclick={() => run(api.setPaused(!s.runtime.paused))}>{s.runtime.paused ? 'Resume' : 'Pause'}</button>
  </nav>
  <main class={{ side }}>
    <div class="body">
      <h1>{title}</h1>
      {#key page}<Body />{/key}
    </div>
    {#if side}<Side />{/if}
  </main>
</div>

{#if s.toast}<div class={['toast', { bad: s.toast.bad }]} role="status">{s.toast.text}{#if s.toast.undo}<button onclick={s.toast.undo}>Undo</button>{/if}</div>{/if}

<style>
  .app { display: grid; grid-template-columns: 176px minmax(0, 1fr); height: 100%; }
  nav { display: flex; flex-direction: column; gap: 18px; padding: 22px 14px 16px; }
  .brand { font: 800 21px/1 var(--display); letter-spacing: -.04em; padding: 0 10px 4px; }
  .find { width: 100%; padding: 5px 10px; margin-bottom: -4px; background: transparent; }
  .find:focus { background: var(--sheet); }
  .in { display: block; font-weight: 400; } .none { padding: 6px 10px; }
  .toast button { border: 0; background: none; color: inherit; font-weight: 700; text-decoration: underline; text-underline-offset: 3px; cursor: pointer; margin-left: 14px; padding: 0; }
  .group { display: flex; flex-direction: column; gap: 1px; }
  .group button { border: 0; background: none; text-align: left; padding: 6px 10px; border-radius: 7px; font-weight: 550; cursor: pointer; color: var(--soft); }
  .group button:hover { color: var(--ink); background: color-mix(in srgb, var(--well) 60%, transparent); }
  .group [aria-current] { background: var(--sheet); color: var(--ink); }
  main { overflow: hidden auto; }
  main.side { display: grid; grid-template-columns: minmax(340px, 1fr) minmax(300px, 1.05fr); overflow: hidden; }
  .body { padding: 22px 26px 40px 12px; display: flex; flex-direction: column; gap: 18px; }
  .side .body { overflow: hidden auto; padding-right: 16px; }
  .toast { position: fixed; left: 50%; bottom: 22px; transform: translateX(-50%); background: var(--ink); color: var(--ground); padding: 10px 18px; border-radius: 9px; max-width: 560px; font-weight: 500; box-shadow: 0 6px 24px #0004; z-index: 9; }
  .toast.bad { background: var(--madder); color: var(--sheet); }
  @media (max-width: 760px) {
    .app { grid-template-columns: 1fr; grid-template-rows: auto 1fr; }
    nav { flex-direction: row; align-items: center; overflow-x: auto; padding: 10px; gap: 8px; }
    .group { flex-direction: row; }
    .find { width: 130px; flex: none; margin: 0; }
    main.side { display: flex; flex-direction: column-reverse; overflow: auto; }
    .side .body { overflow: visible; }
    .body { padding: 14px; }
  }
</style>
