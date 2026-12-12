<script lang="ts">
  import type { SetupPath, SetupStep } from '$lib/setup-state';

  let {
    step,
    path = 'local',
    showModelStep = false,
    showPermissionsStep = true,
    complete = [],
  }: {
    step: SetupStep;
    path?: SetupPath;
    showModelStep?: boolean;
    /** False when setup skipped Permissions because nothing needed a request. */
    showPermissionsStep?: boolean;
    complete?: SetupStep[];
  } = $props();

  const steps: { id: SetupStep; label: string }[] = $derived([
    ...(showPermissionsStep ? [{ id: 'permissions' as const, label: 'Permissions' }] : []),
    { id: path === 'local' ? 'local' : 'provider', label: 'Set up AI Model' },
    ...(showModelStep ? [{ id: 'profile' as const, label: 'Model' }] : []),
    { id: 'capture', label: 'Start capturing' },
  ]);
  const columns: Record<number, string> = { 2: 'grid-cols-2', 3: 'grid-cols-3', 4: 'grid-cols-4' };
</script>

<ol class={`m-0 grid list-none gap-1 p-0 ${columns[steps.length]}`} aria-label="Setup progress">
  {#each steps as item, index (item.id)}
    <li class="min-w-0">
      <div
        class={`flex min-h-9 items-center gap-2 rounded-control px-2 py-1.5 text-left ${item.id === step ? 'bg-ink text-canvas' : 'text-ink'}`}
        aria-current={item.id === step ? 'step' : undefined}
      >
        <span
          class={`mt-0.5 flex size-5 shrink-0 items-center justify-center rounded-full border text-[0.65rem] font-semibold ${item.id === step ? 'border-canvas/60' : complete.includes(item.id) ? 'border-success bg-success text-canvas' : 'border-border-strong'}`}
          aria-hidden="true">{complete.includes(item.id) ? '✓' : index + 1}</span
        >
        <span class="min-w-0">
          <span class="block truncate text-xs font-semibold">{item.label}</span>
        </span>
      </div>
    </li>
  {/each}
</ol>
