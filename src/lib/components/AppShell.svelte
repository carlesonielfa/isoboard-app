<script lang="ts">
  import { onMount } from 'svelte';
  import type { Snippet } from 'svelte';
  import { getWindowPresentationCapabilities, watchMaximized } from '$lib/window-presentation';

  let { children, footer }: { children: Snippet; footer?: Snippet } = $props();
  let nativeBackdrop = $state(false);
  let customWindowShape = $state(false);
  let maximized = $state(false);

  onMount(() => {
    let stopWatching: (() => void) | undefined;
    let mounted = true;
    getWindowPresentationCapabilities()
      .then((capabilities) => {
        nativeBackdrop = capabilities.nativeBackdrop;
        document.documentElement.toggleAttribute(
          'data-custom-scrollbars',
          capabilities.customScrollbars,
        );
        customWindowShape = capabilities.customWindowShape;
        if (mounted && customWindowShape) {
          stopWatching = watchMaximized((value) => (maximized = value));
        }
      })
      .catch(() => (nativeBackdrop = false));
    return () => {
      mounted = false;
      stopWatching?.();
    };
  });
</script>

<!-- Without a system frame, the shell draws the window's corners and edge. -->
<main
  class={`app-shell bg-prismatic relative isolate flex h-dvh min-h-0 w-full min-w-0 flex-col overflow-hidden ${nativeBackdrop ? 'bg-surface-shell backdrop-blur-md' : 'bg-canvas'} ${customWindowShape && !maximized ? 'rounded-window border border-border' : ''}`}
>
  <div class="relative flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
    {@render children()}
  </div>
  {@render footer?.()}
</main>
