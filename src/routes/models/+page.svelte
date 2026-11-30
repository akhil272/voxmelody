<script lang="ts">
  import { onMount } from "svelte";
  import LoadCard from "#lib/components/models/load-card.svelte";
  import ModelCatalog from "#lib/components/models/model-catalog.svelte";
  import SystemCard from "#lib/components/models/system-card.svelte";
  import PageSection from "#lib/components/shared/page-section.svelte";
  import ModelOverview from "#lib/components/models/model-overview.svelte";
  import PageHeader from "#lib/components/shared/page-header.svelte";
  import { COPY } from "#lib/constants.js";
  import { models } from "#lib/models/store.svelte.js";
  import { preferences } from "#lib/preferences/store.svelte.js";

  // How each model suits this computer depends on its graphics card.
  onMount(() => void models.loadGraphics());
</script>

<div class="mx-auto flex max-w-4xl flex-col gap-6 p-8">
  <PageHeader title={COPY.nav.models} />
  {#if preferences.advanced}
    <PageSection title={COPY.system.title}>
      <SystemCard />
      <LoadCard />
    </PageSection>
    <ModelCatalog />
  {:else}
    <ModelOverview />
  {/if}
</div>
