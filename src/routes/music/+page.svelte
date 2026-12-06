<script lang="ts">
  import MusicComposition from "#lib/components/music/music-composition.svelte";
  import MusicControls from "#lib/components/music/music-controls.svelte";
  import MusicPlayer from "#lib/components/music/music-player.svelte";
  import RenderBar from "#lib/components/activity/render-bar.svelte";
  import PageHeader from "#lib/components/shared/page-header.svelte";
  import StudioPage from "#lib/components/shared/studio-page.svelte";
  import { COPY } from "#lib/constants.js";
  import { music } from "#lib/music/store.svelte.js";
</script>

<StudioPage id="music">
  <div class="flex h-full flex-col gap-4 p-6">
    <PageHeader title={COPY.nav.music}>
      {#snippet heading()}
        <h1 class="truncate text-[2rem] leading-tight font-semibold tracking-[-0.04em]">{COPY.nav.music}</h1>
      {/snippet}
    </PageHeader>
    <!-- The editor keeps its place before and after the first take; settings sit beside it from the start. -->
    <div class="flex min-h-0 flex-1 gap-4">
      <MusicComposition />
      <MusicControls />
    </div>
    <RenderBar job={music.job} label={COPY.music.generating} tone="music" />
    <MusicPlayer />
  </div>
</StudioPage>
