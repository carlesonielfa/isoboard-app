<script lang="ts">
  import { onMount } from 'svelte';
  import { presentShortcut, type ShortcutPresentationPlatform } from '$lib/shortcut-presentation';
  import { loadPlatformTerms, platformTerms } from '$lib/platform-terms.svelte';
  import { getWindowPresentationCapabilities } from '$lib/window-presentation';

  let { shortcut, class: className = '' }: { shortcut: string; class?: string } = $props();

  let platform = $state<ShortcutPresentationPlatform>('generic');
  const presented = $derived(presentShortcut(shortcut, platform));

  onMount(() => {
    void loadPlatformTerms();
    getWindowPresentationCapabilities()
      .then((capabilities) => (platform = capabilities.shortcutPresentationPlatform))
      .catch(() => (platform = 'generic'));
  });
</script>

<p class={className}>
  Press your keyboard shortcut (<span class="font-mono text-ink"
    >{presented.display || shortcut}</span
  >) or the {platformTerms.captureButtonCorner} Capture button to start a capture.
</p>
