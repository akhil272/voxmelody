<script lang="ts">
  import RenderBar from "#lib/components/activity/render-bar.svelte";
  import MusicComposition from "#lib/components/music/music-composition.svelte";
  import MusicControls from "#lib/components/music/music-controls.svelte";
  import MusicDeck from "#lib/components/music/music-deck.svelte";
  import MusicSessionHeader from "#lib/components/music/music-session-header.svelte";
  import MusicTakes from "#lib/components/music/music-takes.svelte";
  import StudioPage from "#lib/components/shared/studio-page.svelte";
  import { COPY } from "#lib/constants.js";
  import { music } from "#lib/music/store.svelte.js";

  $effect(() => {
    void music.open();
  });

  // The draft is saved a moment after each change, and when leaving the studio.
  $effect(() => {
    void music.snapshot;
    music.scheduleSave();
  });
  $effect(() => () => void music.save());
</script>

<StudioPage id="music">
  <div class="flex h-full flex-col gap-4 p-6">
    <MusicSessionHeader />
    <!-- The editor keeps its place before and after the first take; settings sit beside it from the start. -->
    <div class="relative flex min-h-0 flex-1 gap-4">
      <MusicComposition />
      <MusicControls />
      <!-- Takes open over the editor from the player, so the editor never shrinks. -->
      {#if music.takesOpen && music.takes.length}<MusicTakes />{/if}
    </div>
    <RenderBar job={music.job} label={COPY.music.generating} tone="music" />
    <!-- The player is fixed at the foot, so listening and export stay in reach while writing. -->
    <MusicDeck />
  </div>
</StudioPage>
