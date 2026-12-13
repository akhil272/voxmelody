<script lang="ts">
  import LocationCard from "#lib/components/models/location-card.svelte";
  import SystemCard from "#lib/components/models/system-card.svelte";
  import AssistantCard from "#lib/components/settings/assistant-card.svelte";
  import RenderingCard from "#lib/components/settings/rendering-card.svelte";
  import SaveFolderCard from "#lib/components/settings/save-folder-card.svelte";
  import WordsCard from "#lib/components/settings/words-card.svelte";
  import PageSection from "#lib/components/shared/page-section.svelte";
  import { COPY } from "#lib/constants.js";
</script>

<div class="mx-auto flex max-w-4xl flex-col gap-6 p-8">
  <h1 class="text-2xl font-semibold">{COPY.nav.settings}</h1>
  <PageSection title={COPY.location.title}>
    <SaveFolderCard />
    <LocationCard />
  </PageSection>
  <PageSection title={COPY.rendering.title}>
    <RenderingCard />
  </PageSection>
  <PageSection title={COPY.pronunciation.title}>
    <WordsCard />
  </PageSection>
  <PageSection title={COPY.assistant.title}>
    <AssistantCard client="claude" />
    <AssistantCard client="codex" />
  </PageSection>
  <PageSection title={COPY.system.title}>
    <SystemCard />
  </PageSection>
</div>
