<script lang="ts">
  import { onMount, type Snippet } from 'svelte';
  import {
    getTitlebarControlsCenterY,
    getWindowPresentationCapabilities,
  } from '$lib/window-presentation';
  import Wordmark from '$lib/components/Wordmark.svelte';
  import WindowControls from '$lib/components/WindowControls.svelte';

  let {
    navigation,
    trailing,
    sounds = false,
  }: {
    navigation?: Snippet;
    trailing?: Snippet;
    sounds?: boolean;
  } = $props();
  // `overlay`: native macOS controls inset over the header.
  // `custom`: no native title bar, so the header draws the window controls.
  let titlebar = $state<'native' | 'overlay' | 'custom'>('native');
  let dragRegion = $derived(titlebar === 'native' ? undefined : '');
  let brandInset = $derived(titlebar === 'overlay' ? 'pl-20' : '');
  let brand: HTMLDivElement;
  let brandOffset = $state(0);
  onMount(() => {
    let mounted = true;
    let revision = 0;

    async function alignWordmark() {
      if (titlebar !== 'overlay') return;
      const current = ++revision;
      try {
        const centerY = await getTitlebarControlsCenterY();
        if (!mounted || current !== revision) return;
        const rect = brand.getBoundingClientRect();
        const unshiftedCenter = rect.top + rect.height / 2 - brandOffset;
        brandOffset = centerY === null ? 0 : centerY - unshiftedCenter;
      } catch {
        if (mounted && current === revision) brandOffset = 0;
      }
    }

    const observer = new ResizeObserver(() => void alignWordmark());
    void getWindowPresentationCapabilities()
      .then(async (capabilities) => {
        if (!mounted) return;
        if (capabilities.customWindowControls) titlebar = 'custom';
        else if (capabilities.shortcutPresentationPlatform === 'macos') titlebar = 'overlay';
        if (titlebar !== 'overlay') return;
        observer.observe(brand);
        observer.observe(brand.closest('header')!);
        await alignWordmark();
      })
      .catch(() => {
        if (mounted) titlebar = 'native';
      });

    window.addEventListener('resize', alignWordmark);
    window.addEventListener('focus', alignWordmark);
    return () => {
      mounted = false;
      observer.disconnect();
      window.removeEventListener('resize', alignWordmark);
      window.removeEventListener('focus', alignWordmark);
    };
  });
</script>

{#snippet brandMark()}
  <div
    bind:this={brand}
    data-tauri-drag-region={dragRegion}
    class={`header-brand relative shrink-0 select-none ${brandInset}`}
    style:top={`${brandOffset}px`}
  >
    <Wordmark sound={sounds} />
  </div>
{/snippet}

<!--
  With custom window controls the header mirrors the macOS layout: the trailing
  actions start the row and the wordmark ends it. The right column stacks the
  controls, flush in the corner, over the wordmark.
-->
<header
  data-tauri-drag-region={dragRegion}
  data-titlebar={titlebar}
  class="settings-header app-chrome relative z-10 grid min-h-[3.25rem] shrink-0 grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] items-center gap-x-3 border-b border-border px-2 py-2 text-xs"
  aria-label="Settings navigation"
>
  {#if titlebar === 'custom'}
    {#if trailing}
      <div class="col-start-1 row-start-1 min-w-0 max-w-full justify-self-start">
        {@render trailing()}
      </div>
    {/if}
    <div
      data-tauri-drag-region={dragRegion}
      class="col-start-3 row-start-1 -my-2 -mr-2 flex flex-col items-end self-stretch justify-self-end"
    >
      <!--
        The wordmark area starts under the controls' lower edge so the wordmark
        keeps its place; the controls stay above it for clicks.
      -->
      <div class="relative z-10 flex h-7">
        <WindowControls />
      </div>
      <div data-tauri-drag-region={dragRegion} class="-mt-2 flex flex-1 items-center pr-2">
        {@render brandMark()}
      </div>
    </div>
  {:else}
    <div data-tauri-drag-region={dragRegion} class="col-start-1 row-start-1 min-w-0">
      {@render brandMark()}
    </div>
    {#if trailing}
      <div class="col-start-3 row-start-1 min-w-0 max-w-full justify-self-end">
        {@render trailing()}
      </div>
    {/if}
  {/if}
  {#if navigation}
    <div class="col-start-2 row-start-1 min-w-0 max-w-full justify-self-center">
      {@render navigation()}
    </div>
  {/if}
</header>
