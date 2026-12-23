<script lang="ts">
  import { get, set } from './store.svelte'
  let { path, label, min = 0, max = 1, step = 0.01, show = (v: number) => `${Math.round(((v - min) / (max - min)) * 100)}%` }:
    { path: string; label: string; min?: number; max?: number; step?: number; show?: (v: number) => string } = $props()
  const id = $props.id()
  const value = $derived(get(path) as number)
</script>

<div class="setting">
  <label for={id}>{label}</label>
  <div class="row">
    <input {id} type="range" {min} {max} {step} {value} style:--at="{((value - min) / (max - min)) * 100}%" oninput={(e) => set(path, +e.currentTarget.value)} />
    <output for={id}>{show(value)}</output>
  </div>
</div>

<style>
  input { flex: 1; min-width: 0; appearance: none; height: 20px; background: none; margin: 0; cursor: pointer; }
  input::-webkit-slider-runnable-track { height: 4px; border-radius: 4px; background: linear-gradient(to right, var(--accent) var(--at), var(--well) var(--at)); }
  input::-webkit-slider-thumb { appearance: none; width: 16px; height: 16px; margin-top: -6px; border-radius: 50%; background: var(--sheet); border: 2px solid var(--accent); }
  output { width: 52px; text-align: right; font-variant-numeric: tabular-nums; color: var(--soft); font-size: 13px; }
</style>
