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
  import { cn, formatTime } from "#lib/utils.js";
  import { playback } from "#lib/voice/playback.svelte.js";
  import { voice } from "#lib/voice/store.svelte.js";

  let { selected }: { selected: number[] } = $props();

  const copy = COPY.player;
  const busy = $derived(playback.playing || playback.sentence !== null);
</script>

{#if voice.project && playback.url}
  <Card class="shrink-0 gap-3 py-3">
    <div class="flex items-center gap-4">
      <Button size="round" aria-label={busy ? copy.pause : copy.play} title={COPY.voice.editor.shortcut} onclick={() => playback.toggle()}>
        {#if busy}<PauseIcon />{:else}<PlayIcon />{/if}
      </Button>
      <span class="shrink-0 text-sm text-muted-foreground tabular-nums">
        {formatTime(playback.positionMs / 1000)} / {formatTime(playback.durationMs / 1000)}
      </span>
      <ProjectTimeline
        spans={voice.project.spans}
        sentences={voice.project.sentences}
        durationMs={playback.durationMs}
        positionMs={playback.positionMs}
        {selected}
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
      {#if voice.exported}<Badge tone="success">{COPY.clip.exported}</Badge>{/if}
      <Button variant="outline" onclick={() => voice.export()}>
        <DownloadIcon />
        {COPY.clip.export}
      </Button>
    </div>
  </Card>
{/if}
