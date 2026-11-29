<script lang="ts">
  import { FolderOpen } from '@lucide/svelte';
  import { revealItemInDir } from '@tauri-apps/plugin-opener';
  import Button from '$lib/components/Button.svelte';
  import SettingsRow from '$lib/components/SettingsRow.svelte';
  import { docsLinks } from '$lib/docs-links';

  let {
    path,
    unknownSettings = [],
    newerVersion = null,
    disabled = false,
  }: {
    path: string;
    unknownSettings?: string[];
    newerVersion?: number | null;
    disabled?: boolean;
  } = $props();
  let error = $state('');

  async function reveal() {
    error = '';
    try {
      await revealItemInDir(path);
    } catch {
      error = 'Could not show the file. Open the path above in your file manager.';
    }
  }
</script>

{#snippet notices()}
  {#if newerVersion !== null}
    <p class="m-0 text-xs text-warning" role="status" data-attention-target="newer-config">
      A newer version of isoboard saved this file, so settings can't be changed here. Update
      isoboard to change them.
    </p>
  {/if}
  {#if unknownSettings.length > 0}
    <p class="m-0 text-xs text-warning">
      Ignored, and kept when saving:
      <span class="select-text font-mono [overflow-wrap:anywhere]"
        >{unknownSettings.join(', ')}</span
      >. Check the spelling, or update isoboard if a newer version added these settings.
    </p>
  {/if}
  {#if error}
    <p class="m-0 text-xs text-danger" role="alert">{error}</p>
  {/if}
{/snippet}

{#if path}
  <SettingsRow
    label="Configuration file"
    collapsible
    below={error || unknownSettings.length > 0 || newerVersion !== null ? notices : undefined}
    infoLink={docsLinks.configurationFile}
  >
    {#snippet details()}
      <span class="select-text font-mono [overflow-wrap:anywhere]">{path}</span>
    {/snippet}
    {#snippet control()}
      <Button variant="outline" size="sm" type="button" {disabled} onclick={() => void reveal()}>
        <FolderOpen class="size-4" strokeWidth={1.75} aria-hidden="true" />
        Show file
      </Button>
    {/snippet}
  </SettingsRow>
{/if}
