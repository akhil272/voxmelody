<script lang="ts">
  import LoaderCircleIcon from "@lucide/svelte/icons/loader-circle";
  import MicIcon from "@lucide/svelte/icons/mic";
  import PauseIcon from "@lucide/svelte/icons/pause";
  import SquareIcon from "@lucide/svelte/icons/square";
  import { Button } from "#lib/components/ui/button/index.js";
  import { COPY } from "#lib/constants.js";
  import { transcribe } from "#lib/transcribe/store.svelte.js";
  import { cn, formatTime } from "#lib/utils.js";

  const copy = COPY.transcribe.recorder;
  const state = $derived(transcribe.recording);
  const running = $derived(state === "on" || state === "paused");
</script>

<!-- The microphone, in the place of the player it becomes. -->
<section
  class="flex shrink-0 items-center gap-5 rounded-xl bg-linear-110 from-cover via-cover to-cover-deep px-5 py-4 text-cover-foreground shadow-md"
  aria-label={copy.label}
>
  <span class="flex w-28 shrink-0 items-center gap-2.5 text-sm font-medium" role="status">
    <span class={cn("size-2.5 rounded-full", state === "on" ? "animate-pulse bg-destructive" : "bg-cover-foreground/40")}></span>
    {state === "off" ? "" : copy[state]}
  </span>
  <div class="flex h-11 min-w-0 flex-1 items-center justify-end gap-[2px] overflow-hidden" aria-hidden="true">
    {#each transcribe.levels as level, index (index)}
      <span class="w-1 shrink-0 rounded-full bg-cobalt-bright" style:height="{Math.max(6, Math.sqrt(level) * 100)}%"></span>
    {/each}
  </div>
  <span class="shrink-0 font-heading text-sm tabular-nums">{formatTime(transcribe.seconds)}</span>
  <div class="flex shrink-0 items-center gap-2">
    <Button variant="deck" disabled={!running} onclick={() => transcribe.pause()}>
      {#if state === "paused"}<MicIcon />{copy.resume}{:else}<PauseIcon />{copy.pause}{/if}
    </Button>
    <Button disabled={!running} onclick={() => transcribe.stop()}>
      {#if state === "finishing"}<LoaderCircleIcon class="animate-spin" />{:else}<SquareIcon class="fill-current" />{/if}
      {copy.stop}
    </Button>
  </div>
</section>
