<script lang="ts">
  import CircleCheckIcon from "@lucide/svelte/icons/circle-check";
  import DownloadIcon from "@lucide/svelte/icons/download";
  import FileTextIcon from "@lucide/svelte/icons/file-text";
  import MusicIcon from "@lucide/svelte/icons/music";
  import PencilIcon from "@lucide/svelte/icons/pencil";
  import TrashIcon from "@lucide/svelte/icons/trash-2";
  import { goto } from "$app/navigation";
  import { untrack } from "svelte";
  import RecordingCover from "#lib/components/library/recording-cover.svelte";
  import DeckTransport from "#lib/components/shared/deck-transport.svelte";
  import TitleEditor from "#lib/components/shared/title-editor.svelte";
  import { Badge } from "#lib/components/ui/badge/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { COPY, RECORDING_UI, ROUTES } from "#lib/constants.js";
  import { player } from "#lib/library/player.svelte.js";
  import { library } from "#lib/library/store.svelte.js";
  import type { Recording } from "#lib/library/types.js";
  import { models } from "#lib/models/store.svelte.js";
  import { music } from "#lib/music/store.svelte.js";
  import { formatDate, recordingModel, takeName } from "#lib/utils.js";
  import { voice } from "#lib/voice/store.svelte.js";

  let { recording, ondelete }: { recording: Recording; ondelete: () => void } = $props();

  const copy = COPY.library;
  let audio = $state<HTMLAudioElement | null>(null);
  let renamingId = $state<number | null>(null);

  // Leaving the Library removes the player, which stops it without a pause event.
  $effect(() => {
    player.attach(audio);
    return () => player.attach(null);
  });

  // Chosen here, after the player is attached, so a new selection always has somewhere to play.
  $effect(() => {
    const next = recording;
    untrack(() => void player.load(next));
  });

  const id = $derived(recording.id);
  const project = $derived(recording.project ? library.projects[recording.project] : undefined);
  const take = $derived(library.takes[id]);
  const exported = $derived(library.exportedIds.includes(id));
  const meta = $derived(
    [
      RECORDING_UI[recording.kind].title,
      take && takeName(take.number),
      recordingModel(models.catalog, recording),
      recording.cloned ? copy.cloned : recording.designed && copy.designed,
      formatDate(recording.createdMs),
    ].filter(Boolean),
  );

  async function openProject() {
    if (!recording.project) return;
    await voice.openProject(recording.project);
    await goto(ROUTES.voice);
  }

  async function openSession() {
    if (!take) return;
    await music.openSession(take.session);
    await goto(ROUTES.music);
  }
</script>

<audio
  bind:this={audio}
  src={player.url ?? undefined}
  preload="auto"
  onloadedmetadata={() => player.ready()}
  ontimeupdate={() => audio && player.url && (player.position = audio.currentTime)}
  onplay={() => (player.playing = true)}
  onpause={() => (player.playing = false)}
></audio>

<!-- The listening desk: whatever is chosen in the list plays here, with its actions. -->
<section
  class="flex shrink-0 overflow-hidden rounded-xl bg-linear-110 from-cover via-cover to-cover-deep text-cover-foreground shadow-md"
  aria-label={copy.player}
>
  <RecordingCover {recording} class="w-36" />
  <div class="flex min-w-0 flex-1 flex-col justify-center gap-3 px-5 py-3.5">
    <div class="flex items-start gap-4">
      <div class="flex min-w-0 flex-1 flex-col gap-0.5">
        <span class="font-heading text-[0.6875rem] font-semibold tracking-[0.16em] text-cover-foreground/80 uppercase">
          {player.playing ? copy.playing : copy.player}
        </span>
        {#if renamingId === id}
          <div class="text-foreground">
            <TitleEditor
              title={recording.title}
              oncancel={() => (renamingId = null)}
              onsave={async (title: string) => {
                await library.rename(id, title);
                renamingId = null;
              }}
            />
          </div>
        {:else}
          <h2 class="truncate font-heading text-xl font-semibold tracking-tight text-primary-foreground" title={recording.title}>
            {recording.title}
          </h2>
        {/if}
        <p class="truncate text-xs text-cover-foreground/80 tabular-nums">{meta.join(" · ")}</p>
      </div>
      <div class="flex shrink-0 items-center gap-2">
        {#if project?.renderOutOfDate}<Badge tone="warning">{copy.outOfDate}</Badge>{/if}
        {#if project}
          <Button variant="deck" size="sm" class="px-2" aria-label={copy.openProject} title={copy.openProject} onclick={openProject}>
            <FileTextIcon />
          </Button>
        {:else if take}
          <Button variant="deck" size="sm" class="px-2" aria-label={copy.openSession} title={copy.openSession} onclick={openSession}>
            <MusicIcon />
          </Button>
        {/if}
        <Button variant="deck" size="sm" class="px-2" aria-label={copy.rename} title={copy.rename} onclick={() => (renamingId = id)}>
          <PencilIcon />
        </Button>
        <Button variant="deck" size="sm" class="px-2" aria-label={copy.delete} title={copy.delete} onclick={ondelete}>
          <TrashIcon />
        </Button>
        {#if recording.available}
          <Button variant="deck" size="sm" onclick={() => library.export(recording)}>
            {#if exported}<CircleCheckIcon />{:else}<DownloadIcon />{/if}
            {exported ? COPY.clip.exported : copy.export}
          </Button>
        {:else}
          <Button variant="deck" size="sm" onclick={() => library.relink(id)}>{copy.relink}</Button>
        {/if}
      </div>
    </div>
    <DeckTransport
      peaks={recording.peaks}
      duration={recording.durationMs / 1000}
      position={player.position}
      playing={player.playing}
      ready={!!player.url}
      ontoggle={() => player.toggle(id)}
      onseek={(seconds: number) => player.seek(seconds)}
    />
  </div>
</section>
