<script lang="ts">
  import PauseIcon from "@lucide/svelte/icons/pause";
  import PlayIcon from "@lucide/svelte/icons/play";
  import CheckIcon from "@lucide/svelte/icons/check";
  import DownloadIcon from "@lucide/svelte/icons/download";
  import RepeatIcon from "@lucide/svelte/icons/repeat";
  import { untrack } from "svelte";
  import ProjectTakes from "#lib/components/voice/project-takes.svelte";
  import { Dialog } from "#lib/components/ui/dialog/index.js";
  import { jobs } from "#lib/jobs/store.svelte.js";
  import { takes } from "#lib/voice/takes.svelte.js";
  import ProjectTimeline from "#lib/components/voice/project-timeline.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Card } from "#lib/components/ui/card/index.js";
  import { COPY } from "#lib/constants.js";
  import { cn, formatTime, speakerColours } from "#lib/utils.js";
  import { exporter } from "#lib/voice/exporter.svelte.js";
  import { playback } from "#lib/voice/playback.svelte.js";
  import { voice } from "#lib/voice/store.svelte.js";

  interface Props {
    selected: number[];
    /** A word picked in the script, marked on the timeline. */
    word?: { startMs: number; endMs: number } | null;
    /** The chapter at the playhead, in long projects. */
    chapter?: string | null;
  }

  let { selected, word = null, chapter = null }: Props = $props();

  const copy = COPY.player;
  const busy = $derived(playback.playing || playback.sentence !== null);
  const exportCopy = COPY.voice.exporter;
  const takeCopy = COPY.voice.versions;
  let history = $state(false);
  const versions = $derived(takes.versions);
  const current = $derived(versions.findIndex(({ current }) => current));
  /** What the player holds: the take in use, and the voice reading it. */
  const title = $derived(
    current >= 0 ? `${takeCopy.take(versions.length - current)} · ${takeCopy.whole}` : (voice.project?.title ?? ""),
  );
  const meta = $derived(
    voice.current ? `${voice.current.voice.name} · ${COPY.voice.speedValue(voice.speed)}` : "",
  );

  // The take list follows the project, its renders and its restores.
  $effect(() => {
    void voice.project?.id;
    void voice.project?.libraryId;
    void jobs.finished.length;
    untrack(() => void takes.loadVersions());
  });
  /** Export sits on the player, so what is exported is what you hear; while it runs it says what it is doing. */
  const exportLabel = $derived(
    exporter.state !== "idle" ? exportCopy[exporter.state] : exporter.done !== null ? exportCopy.done(exporter.done) : exportCopy.button,
  );
</script>

{#if voice.project && playback.url}
  <Card class="shrink-0 gap-3 py-3">
    <div class="flex items-center gap-4">
      <Button size="round" aria-label={busy ? copy.pause : copy.play} title={COPY.voice.editor.shortcut} onclick={() => playback.toggle()}>
        {#if busy}<PauseIcon />{:else}<PlayIcon />{/if}
      </Button>
      <span class="flex w-44 shrink-0 flex-col">
        <span class="truncate text-sm font-semibold">{title}</span>
        <span class="truncate text-xs text-muted-foreground" title={chapter ?? undefined}>{chapter ?? meta}</span>
      </span>
      <ProjectTimeline
        colours={speakerColours(voice.project)}
        spans={voice.project.spans}
        sentences={voice.project.sentences}
        durationMs={playback.durationMs}
        positionMs={playback.positionMs}
        {selected}
        {word}
        onseek={(ms: number) => {
          playback.clearRange();
          playback.seek(ms);
        }}
      />
      <span class="shrink-0 text-xs text-muted-foreground tabular-nums">
        {formatTime(playback.positionMs / 1000)} / {formatTime(playback.durationMs / 1000)}
      </span>
      <Button
        variant="ghost"
        size="icon"
        aria-label={COPY.voice.editor.loop}
        aria-pressed={playback.loop}
        title={COPY.voice.editor.loop}
        class={cn(playback.loop && "bg-accent text-primary")}
        onclick={() => (playback.loop = !playback.loop)}
      >
        <RepeatIcon />
      </Button>
      <Button variant="outline" size="sm" disabled={exporter.state !== "idle"} onclick={() => void exporter.show()}>
        {#if exporter.done !== null && exporter.state === "idle"}<CheckIcon />{:else}<DownloadIcon />{/if}
        {exportLabel}
      </Button>
      <Button variant="outline" size="sm" disabled={versions.length === 0} onclick={() => (history = true)}>
        {takeCopy.count(versions.length)}
      </Button>
    </div>
  </Card>
{/if}
<Dialog bind:open={history} title={takeCopy.title} description={takeCopy.description} close={COPY.dialog.close}>
  <div class="max-h-[60vh] overflow-y-auto [scrollbar-width:thin]">
    {#if history}<ProjectTakes />{/if}
  </div>
</Dialog>
