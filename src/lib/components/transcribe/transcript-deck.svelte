<script lang="ts">
  import CircleCheckIcon from "@lucide/svelte/icons/circle-check";
  import DownloadIcon from "@lucide/svelte/icons/download";
  import MicIcon from "@lucide/svelte/icons/mic";
  import { goto } from "$app/navigation";
  import CopyButton from "#lib/components/shared/copy-button.svelte";
  import DeckTransport from "#lib/components/shared/deck-transport.svelte";
  import TranscriptExportDialog from "#lib/components/transcribe/transcript-export-dialog.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { COPY, ROUTES } from "#lib/constants.js";
  import { models } from "#lib/models/store.svelte.js";
  import { transcribe } from "#lib/transcribe/store.svelte.js";
  import { languageLabel, modelName } from "#lib/utils.js";

  const copy = COPY.transcribe;
  let audio = $state<HTMLAudioElement | null>(null);
  let exporting = $state(false);

  // Leaving the page removes the player, which stops it without a pause event.
  $effect(() => {
    transcribe.attach(audio);
    return () => {
      transcribe.attach(null);
      transcribe.playing = false;
    };
  });

  const transcript = $derived(transcribe.current);
  const model = $derived(transcript ? models.find(transcript.model) : undefined);
  const details = $derived(
    [
      transcript?.language && languageLabel(transcript.language),
      transcript?.words && copy.words(transcript.words),
      model && modelName(model),
    ].filter(Boolean),
  );
  const ready = $derived(transcribe.lines.length > 0 && !transcribe.busy);

  async function send() {
    await transcribe.send();
    await goto(ROUTES.voice);
  }
</script>

<audio
  bind:this={audio}
  src={transcribe.url ?? undefined}
  preload="auto"
  onloadedmetadata={() => audio && (audio.currentTime = transcribe.position)}
  ontimeupdate={() => audio && (transcribe.position = audio.currentTime)}
  onplay={() => (transcribe.playing = true)}
  onpause={() => (transcribe.playing = false)}
></audio>

<!-- The recording stays at the foot of the page, with everything that can be done with its text. -->
<section
  class="flex shrink-0 flex-col gap-3 rounded-xl bg-linear-110 from-cover via-cover to-cover-deep px-5 py-3.5 text-cover-foreground shadow-md"
  aria-label={copy.deck}
>
  <div class="flex items-center gap-4">
    <p class="min-w-0 flex-1 truncate text-xs text-cover-foreground/80 tabular-nums">{details.join(" · ")}</p>
    <div class="flex shrink-0 items-center gap-2">
      <CopyButton value={() => transcribe.script()} label={copy.copy} variant="deck" size="sm" disabled={!ready} />
      <Button variant="deck" size="sm" disabled={!ready} onclick={send}>
        <MicIcon />
        {copy.send}
      </Button>
      <Button variant="deck" size="sm" disabled={!ready} onclick={() => (exporting = true)}>
        {#if transcribe.exported}<CircleCheckIcon />{:else}<DownloadIcon />{/if}
        {transcribe.exported ? copy.exported : copy.export}
      </Button>
    </div>
  </div>
  <DeckTransport
    peaks={transcript?.peaks ?? []}
    duration={(transcript?.durationMs ?? 0) / 1000}
    position={transcribe.position}
    playing={transcribe.playing}
    ready={!!transcribe.url}
    ontoggle={() => transcribe.toggle()}
    onseek={(seconds: number) => transcribe.seek(seconds)}
  />
</section>
<TranscriptExportDialog bind:open={exporting} />
