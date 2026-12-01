<script lang="ts">
  import DownloadIcon from "@lucide/svelte/icons/download";
  import PauseIcon from "@lucide/svelte/icons/pause";
  import PlayIcon from "@lucide/svelte/icons/play";
  import RepeatIcon from "@lucide/svelte/icons/repeat";
  import ProjectTimeline from "#lib/components/voice/project-timeline.svelte";
  import { Badge } from "#lib/components/ui/badge/index.js";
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
  const exportCopy = COPY.voice.exporter;
  const busy = $derived(playback.playing || playback.sentence !== null);
</script>

{#if voice.project && playback.url}
  <Card class="shrink-0 gap-3 py-3">
    <div class="flex items-center gap-4">
      <Button size="round" aria-label={busy ? copy.pause : copy.play} title={COPY.voice.editor.shortcut} onclick={() => playback.toggle()}>
        {#if busy}<PauseIcon />{:else}<PlayIcon />{/if}
      </Button>
      <span class="flex shrink-0 flex-col text-sm text-muted-foreground tabular-nums">
        <span>{formatTime(playback.positionMs / 1000)} / {formatTime(playback.durationMs / 1000)}</span>
        {#if chapter}<span class="max-w-40 truncate text-xs" title={chapter}>{chapter}</span>{/if}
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
      <span class="shrink-0 text-sm" aria-live="polite">
        {#if exporter.error}
          <span role="alert" class="text-destructive">{exportCopy.errors[exporter.error]}</span>
        {:else if exporter.state !== "idle"}
          <span class="text-muted-foreground">{exportCopy[exporter.state]}</span>
        {:else if exporter.done !== null}
          <Badge tone="success">{exportCopy.done(exporter.done)}</Badge>
        {/if}
      </span>
      <Button variant="outline" disabled={exporter.state !== "idle"} onclick={() => void exporter.show()}>
        <DownloadIcon />
        {exportCopy.button}
      </Button>
    </div>
  </Card>
{/if}
