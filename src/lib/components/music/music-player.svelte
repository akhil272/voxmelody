<script lang="ts">
  import CircleCheckIcon from "@lucide/svelte/icons/circle-check";
  import DownloadIcon from "@lucide/svelte/icons/download";
  import HeadphonesIcon from "@lucide/svelte/icons/headphones";
  import AudioPlayer from "#lib/components/shared/audio-player.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Card } from "#lib/components/ui/card/index.js";
  import { Dialog } from "#lib/components/ui/dialog/index.js";
  import { COPY } from "#lib/constants.js";
  import { music } from "#lib/music/store.svelte.js";
  import { cn, formatTime } from "#lib/utils.js";

  const copy = COPY.music.takes;
  let history = $state(false);
  const current = $derived(music.takes.find((take) => take.id === music.clip?.id));
</script>

<!-- The take in the player, with export and the take history beside it. -->
{#if music.clip}
  <Card class="shrink-0 py-3">
    <div class="flex items-center gap-4">
      <span class="flex w-44 shrink-0 flex-col">
        <span class="truncate text-sm font-semibold">{current ? copy.take(current.number) : music.clip.title}</span>
        <span class="truncate text-xs text-muted-foreground">{music.clip.title}</span>
      </span>
      {#key music.clip.url}
        <div class="min-w-0 flex-1">
          <AudioPlayer url={music.clip.url} peaks={music.clip.peaks} durationMs={music.clip.durationMs} tone="music" />
        </div>
      {/key}
      <Button variant="outline" size="sm" onclick={() => music.export()}>
        {#if music.exported}<CircleCheckIcon />{:else}<DownloadIcon />{/if}
        {music.exported ? COPY.clip.exported : COPY.voice.exporter.button}
      </Button>
      <Button variant="outline" size="sm" onclick={() => (history = true)}>{copy.count(music.takes.length)}</Button>
    </div>
  </Card>
{/if}
<Dialog bind:open={history} title={copy.title} description={copy.description} close={COPY.dialog.close}>
  <div class="flex max-h-[60vh] flex-col gap-1 overflow-y-auto [scrollbar-width:thin]">
    {#each music.takes as take (take.id)}
      <button
        type="button"
        class={cn(
          "flex items-center gap-2 rounded-lg border px-2.5 py-2 text-left transition-colors outline-none focus-visible:ring-3 focus-visible:ring-ring/40",
          take.id === music.clip?.id ? "border-secondary/30 bg-card" : "border-transparent hover:bg-muted",
        )}
        aria-label={`${copy.play}: ${copy.take(take.number)}`}
        onclick={() => {
          music.choose(take);
          history = false;
        }}
      >
        <span class="flex min-w-0 flex-1 flex-col">
          <span class="text-sm font-semibold">{copy.take(take.number)}</span>
          <span class="truncate text-xs text-muted-foreground tabular-nums">
            {take.title} · {formatTime(take.durationMs / 1000)}
          </span>
        </span>
        {#if take.id === music.clip?.id}
          <CircleCheckIcon class="size-4 shrink-0 text-secondary" />
        {:else}
          <HeadphonesIcon class="size-4 shrink-0 text-muted-foreground" />
        {/if}
      </button>
    {/each}
  </div>
</Dialog>
