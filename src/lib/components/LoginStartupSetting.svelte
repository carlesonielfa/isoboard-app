<script lang="ts">
  import { onMount } from 'svelte';
  import SettingsSwitch from '$lib/components/SettingsSwitch.svelte';
  import type { LoginStartupState } from '$lib/login-startup.svelte';
  import { loadPlatformTerms, platformTerms } from '$lib/platform-terms.svelte';

  let {
    state: login,
    disabled = false,
    onChange,
  }: {
    state: LoginStartupState;
    disabled?: boolean;
    onChange: (enabled: boolean) => void;
  } = $props();

  onMount(() => void loadPlatformTerms());
</script>

<SettingsSwitch
  variant="row"
  label="Launch at login"
  description={`Starts in the ${platformTerms.tray}.`}
  checked={login.enabled}
  disabled={disabled || login.loading || login.saving}
  onCheckedChange={onChange}
  infoLink={platformTerms.help.launchAtLogin}
/>
