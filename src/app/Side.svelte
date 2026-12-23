<script lang="ts">
  import Preview from './Preview.svelte'
  import { api, coveringTheme, run, s, set, setMonitor } from './store.svelte'
  const cover = $derived(coveringTheme(s.monitor))
  function uncover() {
    if (cover?.by === 'monitor') setMonitor(s.monitor, { theme: null })
    else set('modes', s.config.modes.map((m) => (m.id === cover?.mode ? { ...$state.snapshot(m), theme: null } : $state.snapshot(m))))
  }
</script>

<aside class="stack">
  {#key s.monitor}<Preview monitor={s.monitor} />{/key}
  <div class="row wrap">
    {#if s.runtime.monitors.length > 1}
      {#each s.runtime.monitors as m (m.key)}<button class="chip" aria-pressed={m.key === s.monitor} onclick={() => (s.monitor = m.key)}>{m.name}</button>{/each}
    {/if}
    <span class="grow"></span>
    <button class="btn" onclick={() => run(api.step(s.monitor, false))}>Next picture</button>
  </div>
  {#if cover}
    <div class="note small stack" style:gap="8px">
      <span>This {cover.by === 'monitor' ? 'monitor' : 'mode'} uses the theme “{cover.theme.name}”, which covers some of the settings here.</span>
      <button class="btn" style:align-self="start" onclick={uncover}>Stop using it</button>
    </div>
  {/if}
</aside>

<style>
  aside { padding: 74px 26px 26px 10px; overflow: auto; }
  @media (max-width: 760px) { aside { padding: 14px 14px 0; overflow: visible; } }
</style>
