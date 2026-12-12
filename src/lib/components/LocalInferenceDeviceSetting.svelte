<script lang="ts">
  import SettingsSwitch from '$lib/components/SettingsSwitch.svelte';
  import { commands } from '$lib/generated/bindings';
  import { docsLinks } from '$lib/docs-links';

  let {
    preferCpu,
    disabled = false,
    available,
    onChange,
  }: {
    preferCpu: boolean;
    disabled?: boolean;
    available: boolean;
    onChange: (enabled: boolean) => void;
  } = $props();

  // Null where the platform offers no choice of device; the row stays hidden.
  // The previous device stays shown while a changed preference is detected.
  let device = $state<string | null>(null);

  $effect(() => {
    void preferCpu;
    if (!available) return;
    let current = true;
    commands
      .getLocalInferenceDevice()
      .then((detected) => {
        if (current) device = detected;
      })
      .catch(() => undefined);
    return () => {
      current = false;
    };
  });
</script>

{#if device !== null}
  <SettingsSwitch
    variant="row"
    label="Prefer CPU for local inference"
    description={`Runs on ${device}.`}
    checked={preferCpu}
    {disabled}
    onCheckedChange={onChange}
    infoLink={docsLinks.localInferenceDevice}
  />
{/if}
