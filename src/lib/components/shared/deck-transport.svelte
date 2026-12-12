<script lang="ts">
  import PauseIcon from "@lucide/svelte/icons/pause";
  import PlayIcon from "@lucide/svelte/icons/play";
  import { COPY } from "#lib/constants.js";
  import { cn, formatTime, loudestPeak } from "#lib/utils.js";

  interface Props {
    peaks: number[];
    /** In seconds, as is the position. */
    duration: number;
    position: number;
    playing: boolean;
    ready: boolean;
    ontoggle: () => void;
    onseek: (seconds: number) => void;
  }

  let { peaks, duration, position, playing, ready, ontoggle, onseek }: Props = $props();

  const copy = COPY.player;
  const loudest = $derived(loudestPeak([peaks]));
  const progress = $derived(duration ? position / duration : 0);
</script>

<!-- Play, the waveform and the time, on a dark player. -->
<div class="flex items-center gap-4">
  <button
    type="button"
    class="grid size-11 shrink-0 place-items-center rounded-full bg-cover-foreground text-cover shadow-sm transition-colors outline-none hover:bg-primary-foreground focus-visible:ring-3 focus-visible:ring-cover-foreground/50 disabled:opacity-40 [&_svg]:size-4.5"
    aria-label={playing ? copy.pause : copy.play}
    disabled={!ready}
    onclick={ontoggle}
  >
    {#if playing}<PauseIcon class="fill-current" />{:else}<PlayIcon class="ml-0.5 fill-current" />{/if}
  </button>
  <div class="relative h-11 min-w-0 flex-1 rounded-md focus-within:ring-3 focus-within:ring-cover-foreground/40">
    {#if peaks.length}
      <div class="flex h-full items-center gap-[2px]" aria-hidden="true">
        {#each peaks as peak, index (index)}
          <span
            class={cn(
              "min-h-0.5 flex-1 rounded-full transition-colors",
              index / peaks.length < progress ? "bg-cobalt-bright" : "bg-cover-foreground/35",
            )}
            style:height="{Math.max(4, Math.pow(peak / loudest, 1.3) * 100)}%"
          ></span>
        {/each}
      </div>
    {:else}
      <div class="absolute inset-x-0 top-1/2 h-px bg-cover-foreground/30" aria-hidden="true"></div>
    {/if}
    <input
      type="range"
      class="absolute inset-0 size-full cursor-pointer opacity-0 disabled:cursor-default"
      min="0"
      max={duration || 1}
      step="0.01"
      value={position}
      disabled={!ready}
      aria-label={copy.seek}
      aria-valuetext={`${formatTime(position)} / ${formatTime(duration)}`}
      oninput={(event) => onseek(Number(event.currentTarget.value))}
    />
  </div>
  <span class="shrink-0 font-heading text-xs text-cover-foreground/80 tabular-nums">
    {formatTime(position)} / {formatTime(duration)}
  </span>
</div>
