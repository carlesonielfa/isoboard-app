<script lang="ts">
  import { onMount } from 'svelte';
  import { productConfig } from '$lib/product-config';
  import BundledDocumentLinks from '$lib/components/BundledDocumentLinks.svelte';
  import { loadPlatformTerms, platformTerms } from '$lib/platform-terms.svelte';
  let { disabled = false }: { disabled?: boolean } = $props();

  onMount(() => void loadPlatformTerms());
</script>

<BundledDocumentLinks
  variant="link"
  {disabled}
  documents={productConfig.thirdPartyDocuments}
  recovery={`Could not open the document. ${platformTerms.legalFolder}`}
/>
