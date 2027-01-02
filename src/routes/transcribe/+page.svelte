<script lang="ts">
  import { isTauri } from "@tauri-apps/api/core";
  import RenderBar from "#lib/components/activity/render-bar.svelte";
  import StudioPage from "#lib/components/shared/studio-page.svelte";
  import RecordingDeck from "#lib/components/transcribe/recording-deck.svelte";
  import RecordingPanel from "#lib/components/transcribe/recording-panel.svelte";
  import TranscribeControls from "#lib/components/transcribe/transcribe-controls.svelte";
  import TranscribeStart from "#lib/components/transcribe/transcribe-start.svelte";
  import TranscriptDeck from "#lib/components/transcribe/transcript-deck.svelte";
  import TranscriptEditor from "#lib/components/transcribe/transcript-editor.svelte";
  import TranscriptHeader from "#lib/components/transcribe/transcript-header.svelte";
  import TranscriptsDialog from "#lib/components/transcribe/transcripts-dialog.svelte";
  import { COPY } from "#lib/constants.js";
  import { onDropped } from "#lib/transcribe/api.js";
  import { transcribe } from "#lib/transcribe/store.svelte.js";

  const copy = COPY.transcribe;
  let all = $state(false);
  const recording = $derived(transcribe.recording !== "off");

  // Files dropped on other pages are left alone.
  $effect(() => {
    if (!isTauri()) return;
    const stop = onDropped(() => void transcribe.drop());
    return () => void stop.then((unlisten) => unlisten());
  });
  $effect(() => () => void transcribe.flush());
</script>

<StudioPage id="transcribe">
  <div class="relative flex h-full flex-col gap-4 p-6">
    <TranscriptHeader bind:all />
    <div class="flex min-h-0 flex-1 gap-4">
      {#if recording}<RecordingPanel />{:else if transcribe.current}<TranscriptEditor />{:else}<TranscribeStart onall={() => (all = true)} />{/if}
      <TranscribeControls />
    </div>
    {#if recording}
      <RecordingDeck />
    {:else if transcribe.current}
      <!-- A recording already has its live text, which this pass makes more accurate. -->
      <RenderBar job={transcribe.job} label={transcribe.lines.length > 0 ? copy.refining : copy.writing} />
      <TranscriptDeck />
    {/if}
    {#if transcribe.dragging && !recording}
      <div class="absolute inset-3 z-10 grid place-items-center rounded-2xl border-2 border-dashed border-primary bg-accent/95">
        <p class="font-heading text-xl font-semibold text-primary">{copy.dropNow}</p>
      </div>
    {/if}
  </div>
</StudioPage>
<TranscriptsDialog bind:open={all} />
