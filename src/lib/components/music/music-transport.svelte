<script lang="ts">
  import PauseIcon from "@lucide/svelte/icons/pause";
  import PlayIcon from "@lucide/svelte/icons/play";
  import { COPY } from "#lib/constants.js";
  import { music } from "#lib/music/store.svelte.js";
  import { cn, formatTime } from "#lib/utils.js";

  const copy = COPY.player;
  let audio = $state<HTMLAudioElement | null>(null);

  // Leaving the studio removes the player, which stops it without a pause event.
  $effect(() => {
    music.attach(audio);
    return () => {
      music.attach(null);
      music.playing = false;
    };
  });

  const take = $derived(music.take);
  const peaks = $derived(take?.recording.peaks ?? []);
  const loudest = $derived(Math.max(...peaks, 0.01));
  const duration = $derived((take?.recording.durationMs ?? 0) / 1000);
  const progress = $derived(duration ? music.position / duration : 0);
  const ready = $derived(!!take && !!music.url);

  /** A new take starts where the last one was when comparing, and keeps playing if it was. */
  function loaded() {
    if (!audio) return;
    audio.currentTime = Math.min(music.startAt, Math.max(0, audio.duration - 0.05));
    music.position = audio.currentTime;
    if (music.resume) void audio.play().catch(() => {});
  }

  function toggle() {
    if (!audio) return;
    if (audio.paused) void audio.play().catch(() => {});
    else audio.pause();
  }

  function seek(event: Event) {
    const value = Number((event.currentTarget as HTMLInputElement).value);
    if (audio && audio.readyState > 0) audio.currentTime = value;
    music.position = value;
  }
</script>

<audio
  bind:this={audio}
  src={music.url ?? undefined}
  preload="auto"
  onloadedmetadata={loaded}
  ontimeupdate={() => audio && (music.position = audio.currentTime)}
  onplay={() => (music.playing = true)}
  onpause={() => (music.playing = false)}
  onemptied={() => {
    music.playing = false;
    music.position = music.startAt;
  }}
></audio>

<div class="flex items-center gap-4">
  <button
    type="button"
    class="grid size-11 shrink-0 place-items-center rounded-full bg-cover-foreground text-cover shadow-sm transition-colors outline-none hover:bg-primary-foreground focus-visible:ring-3 focus-visible:ring-cover-foreground/50 disabled:opacity-40 [&_svg]:size-4.5"
    aria-label={music.playing ? copy.pause : copy.play}
    disabled={!ready}
    onclick={toggle}
  >
    {#if music.playing}<PauseIcon class="fill-current" />{:else}<PlayIcon class="ml-0.5 fill-current" />{/if}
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
      value={music.position}
      disabled={!ready}
      aria-label={copy.seek}
      aria-valuetext={`${formatTime(music.position)} / ${formatTime(duration)}`}
      oninput={seek}
    />
  </div>
  <span class="shrink-0 font-heading text-xs text-cover-foreground/80 tabular-nums">
    {formatTime(music.position)} / {formatTime(duration)}
  </span>
</div>
