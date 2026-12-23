<script lang="ts">
  import type { AddResult } from './backend'
  import { add, api, s } from './store.svelte'
  let { tall = false }: { tall?: boolean } = $props()
  let text = $state('')
  let modes = $state<string[]>([])
  let result = $state<AddResult | undefined>()

  async function go() {
    result = await add(text, modes)
    // Keep only the links that failed, ready to be fixed.
    if (result) text = result.errors.map((e) => e.link).join('\n')
  }
  async function files() {
    const paths = await api.pickFiles()
    if (paths.length) result = await add(paths.join('\n'), modes)
  }
  // Lists of links to openly licensed photos, kept in the project's repository.
  const STARTERS = 'https://chraetenlategan.github.io/pasteup/collections/'
  const start = async (ids: string[]) => { for (const m of ids) { result = await add(`${STARTERS}${m}.json`, []); if (!result || result.errors.length) break } }
  const flip = (id: string) => (modes = modes.includes(id) ? modes.filter((m) => m !== id) : [...modes, id])
</script>

<div class="stack" style:gap="10px">
  <textarea
    rows={tall ? 4 : 2} bind:value={text} spellcheck="false" aria-label="Links to add"
    placeholder="Paste links here: Pinterest boards or pins, YouTube, pictures, videos, folders"
    onkeydown={(e) => { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) void go() }}></textarea>
  <div class="row wrap">
    <span class="soft">File under</span>
    {#each s.config.modes as m (m.id)}
      <button class="chip" aria-pressed={modes.includes(m.id)} onclick={() => flip(m.id)}><span class="dot" style:background={m.color}></span>{m.name}</button>
    {/each}
    <span class="grow"></span>
    {#if !api.demo}<button class="btn" onclick={files} disabled={!!s.adding}>Choose files</button>{/if}
    <button class="btn main" onclick={go} disabled={!text.trim() || !!s.adding}>
      {s.adding ? (s.adding.total > 1 ? `Reading ${s.adding.done + 1} of ${s.adding.total}` : 'Reading link') : 'Add links'}
    </button>
  </div>
  {#if tall && !api.demo}
    <div class="row wrap start">
      <span class="soft">Nothing to paste yet? Start with</span>
      {#each [['nature', 'Nature'], ['cars', 'Cars'], ['city', 'City'], ['space', 'Space']] as [id, name] (id)}
        <button class="btn" disabled={!!s.adding} onclick={() => start([id])}>{name}</button>
      {/each}
      <button class="btn" disabled={!!s.adding} onclick={() => start(['nature', 'cars', 'city', 'space'])}>All four</button>
    </div>
  {/if}
  {#if result?.errors.length}
    <div class="note small" role="alert">
      {#each result.errors as e (e.link)}<p><b>{e.link.length > 70 ? e.link.slice(0, 70) + '…' : e.link}</b> {e.reason}</p>{/each}
    </div>
  {/if}
</div>

<style>
  textarea { width: 100%; resize: vertical; }
  .start { padding-top: 12px; border-top: 1px solid var(--line); }
</style>
