<script lang="ts">
  import { get, set } from './store.svelte'
  let { path, label, hint = '', on, onchange }: { path?: string; label: string; hint?: string; on?: boolean; onchange?: (v: boolean) => void } = $props()
  const value = $derived(on ?? !!get(path!))
  const flip = () => (onchange ? onchange(!value) : set(path!, !value))
</script>

<button class="switch" role="switch" aria-checked={value} onclick={flip}>
  <span class="grow"><span class="name">{label}</span>{#if hint}<span class="soft small">{hint}</span>{/if}</span>
  <i></i>
</button>

<style>
  .switch { display: flex; align-items: center; gap: 14px; width: 100%; text-align: left; background: none; border: 0; padding: 4px 0; cursor: pointer; border-radius: 6px; }
  .name { display: block; font-weight: 500; }
  i { flex: none; width: 38px; height: 22px; border-radius: 99px; background: var(--line); position: relative; transition: background .15s; }
  i::after { content: ''; position: absolute; inset: 3px auto 3px 3px; width: 16px; border-radius: 50%; background: var(--sheet); transition: transform .15s; }
  [aria-checked=true] i { background: var(--accent); }
  [aria-checked=true] i::after { transform: translateX(16px); }
</style>
