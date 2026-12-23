<script lang="ts">
  import Pick from '../Pick.svelte'
  import Range from '../Range.svelte'
  import Switch from '../Switch.svelte'
  import { s } from '../store.svelte'
  const c = $derived(s.caps)
  const win = $derived(c.os === 'windows')
  const bar = $derived(win ? 'Taskbar' : 'Panel or dock')
  const VIS: Record<string, string> = { show: 'Always there', autohide: 'Slides away', hidden: 'Gone' }
  const any = $derived(c.taskbarVisibility.length || c.colorMode || c.hideIcons)
</script>

<p class="soft">You are on {c.desktop}. Only what this desktop supports is listed, and everything goes back to how it was when you choose “Leave alone” or quit Pasteup.</p>
{#if c.note}<div class="note">{c.note}</div>{/if}

{#if c.taskbarVisibility.length}
  <section class="sheet stack">
    <h2>{bar}</h2>
    <Pick path="desktop.taskbarVisibility" label="Visible" options={[['leave', 'Leave alone'], ...c.taskbarVisibility.map((v) => [v, VIS[v]] as [string, string])]} />
    {#if s.config.desktop.taskbarVisibility === 'hidden'}<div class="note small">The taskbar is hidden completely. The Windows key still opens Start.</div>{/if}
    {#if c.taskbarOpacity}<Range path="desktop.taskbarOpacity" label="Opacity" min={20} max={100} step={1} show={(v) => `${v}%`} />{/if}
    {#if c.taskbarAlign}<Pick path="desktop.taskbarAlign" label="Buttons" options={[['leave', 'Leave alone'], ['left', 'Left'], ['center', 'Centre']]} />{/if}
    {#if c.taskbarSearch}<Pick path="desktop.taskbarSearch" label="Search" options={[['leave', 'Leave alone'], ['hide', 'Hidden'], ['icon', 'Icon'], ['box', 'Box']]} />{/if}
    {#if c.taskView}<Pick path="desktop.taskView" label="Task view" options={[['leave', 'Leave alone'], ['show', 'Shown'], ['hide', 'Hidden']]} />{/if}
  </section>
{/if}
{#if any}
  <section class="sheet stack">
    <h2>Desktop</h2>
    {#if c.colorMode}<Pick path="desktop.colorMode" label="System colours" options={[['leave', 'Leave alone'], ['light', 'Light'], ['dark', 'Dark']]} />{/if}
    {#if c.hideIcons}<Switch path="desktop.hideIcons" label="Hide desktop icons" />{/if}
  </section>
{/if}
<section class="sheet stack">
  <h2>System wallpaper</h2>
  <Switch path="desktop.mirrorToSystem" label="Set each picture as the system wallpaper too" hint="It then stays when Pasteup is closed. Your previous system wallpaper is not restored." />
</section>
