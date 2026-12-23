<script lang="ts" generics="T extends string | number">
  import { get, set } from './store.svelte'
  let { path, label = '', options, value, onpick }:
    { path?: string; label?: string; options: [T, string][]; value?: T; onpick?: (v: T) => void } = $props()
  const now = $derived(value ?? (get(path!) as T))
  const choose = (v: T) => (onpick ? onpick(v) : set(path!, v))
</script>

{#snippet group()}
  <div class="pick" role="radiogroup" aria-label={label}>
    {#each options as [v, name] (v)}<button role="radio" aria-checked={v === now} onclick={() => choose(v)}>{name}</button>{/each}
  </div>
{/snippet}
{#if label}<div class="setting"><span class="label">{label}</span>{@render group()}</div>{:else}{@render group()}{/if}

<style>
  .pick { display: inline-flex; flex-wrap: wrap; background: var(--well); border-radius: 8px; padding: 3px; gap: 2px; width: fit-content; max-width: 100%; }
  button { border: 0; background: none; border-radius: 6px; padding: 4px 11px; cursor: pointer; font-weight: 500; color: var(--soft); }
  button:hover { color: var(--ink); }
  [aria-checked=true] { background: var(--sheet); color: var(--ink); box-shadow: 0 1px 2px #0002; }
</style>
