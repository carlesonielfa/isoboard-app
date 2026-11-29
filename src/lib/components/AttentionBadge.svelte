<script lang="ts">
  import Tooltip from '$lib/components/Tooltip.svelte';
  import { cn } from '$lib/utils';

  /**
   * The `!` badge that marks something waiting for the user. Its tooltip says
   * what needs attention; with `onclick` it opens the place that resolves it.
   */
  let {
    label,
    onclick,
    nested = false,
    class: className = '',
  }: {
    /** What needs attention, shown as the tooltip. */
    label: string;
    /** Opens the place that resolves it. */
    onclick?: () => void;
    /**
     * Set when the badge sits inside another control, such as a tab, which
     * cannot hold a button. The badge then answers pointer clicks only, and the
     * control around it must carry the reason in its accessible name.
     */
    nested?: boolean;
    class?: string;
  } = $props();

  const badge = 'inline-flex size-3.5 shrink-0 rounded-full';
</script>

<!-- Circle and mark are one drawing, so they share sub-pixel placement and the
   mark stays centered wherever text puts the badge. -->
{#snippet mark()}
  <svg viewBox="0 0 14 14" class="size-full" aria-hidden="true">
    <circle cx="7" cy="7" r="7" class="fill-ink" />
    <rect x="6.15" y="2.9" width="1.7" height="5.2" rx="0.85" class="fill-canvas" />
    <circle cx="7" cy="10.2" r="0.95" class="fill-canvas" />
  </svg>
{/snippet}

<Tooltip content={label}>
  {#snippet trigger(props)}
    {#if nested}
      <!-- Pointer shortcut inside a control; keyboard users reach the same
         place through the control itself. An empty title hides the control's
         own native tooltip while hovering the badge. -->
      <span
        {...props}
        tabindex="-1"
        aria-hidden="true"
        title=""
        class={cn(badge, onclick && 'cursor-pointer', className)}
        onclick={(event) => {
          (props.onclick as ((event: MouseEvent) => void) | undefined)?.(event);
          onclick?.();
        }}>{@render mark()}</span
      >
    {:else if onclick}
      <button
        {...props}
        type="button"
        aria-label={label}
        class={cn(
          badge,
          'cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-focus/50',
          className,
        )}
        onclick={(event) => {
          (props.onclick as ((event: MouseEvent) => void) | undefined)?.(event);
          onclick();
        }}>{@render mark()}</button
      >
    {:else}
      <span
        {...props}
        role="img"
        aria-label={label}
        class={cn(
          badge,
          'outline-none focus-visible:ring-2 focus-visible:ring-focus/50',
          className,
        )}>{@render mark()}</span
      >
    {/if}
  {/snippet}
</Tooltip>
