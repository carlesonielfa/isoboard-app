<script lang="ts">
  import { onMount } from 'svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { watchMaximized } from '$lib/window-presentation';

  const appWindow = getCurrentWindow();
  let maximized = $state(false);

  onMount(() => watchMaximized((value) => (maximized = value)));

  const button =
    'flex w-10 items-center justify-center font-window-controls text-[10px] leading-none text-ink transition-colors outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-focus';
</script>

<!-- The glyphs are the system's Segoe Fluent Icons caption symbols. -->
<div class="flex shrink-0 self-stretch" role="group" aria-label="Window">
  <button
    type="button"
    class={`${button} hover:bg-ink/10 active:bg-ink/5`}
    aria-label="Minimize"
    title="Minimize"
    onclick={() => void appWindow.minimize()}>&#xE921;</button
  >
  <button
    type="button"
    class={`${button} hover:bg-ink/10 active:bg-ink/5`}
    aria-label={maximized ? 'Restore' : 'Maximize'}
    title={maximized ? 'Restore' : 'Maximize'}
    onclick={() => void appWindow.toggleMaximize()}
    >{#if maximized}&#xE923;{:else}&#xE922;{/if}</button
  >
  <button
    type="button"
    class={`${button} hover:bg-window-close active:bg-window-close/90`}
    aria-label="Close"
    title="Close"
    onclick={() => void appWindow.close()}>&#xE8BB;</button
  >
</div>
