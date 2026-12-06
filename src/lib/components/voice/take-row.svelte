<script lang="ts">
  import EllipsisIcon from "@lucide/svelte/icons/ellipsis";
  import PlayIcon from "@lucide/svelte/icons/play";
  import SquareIcon from "@lucide/svelte/icons/square";
  import { Badge } from "#lib/components/ui/badge/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Popover, PopoverContent, PopoverTrigger } from "#lib/components/ui/popover/index.js";
  import { COPY } from "#lib/constants.js";
  import type { TakeLabel, TakeView } from "#lib/projects/types.js";
  import { cn, formatAgo, formatTakeLength } from "#lib/utils.js";

  interface Props {
    take: TakeView;
    label: TakeLabel;
    /** The voice's name, for takes made with another voice. */
    voiceName: string;
    playing: boolean;
    onchoose: () => void;
    onplay: () => void;
    onkeep: () => void;
    onremove: () => void;
  }

  let { take, label, voiceName, playing, onchoose, onplay, onkeep, onremove }: Props = $props();

  const copy = COPY.voice.takes;
  let menu = $state(false);
  const detail = $derived(
    take.silent
      ? copy.silent
      : take.lines
        ? copy.labels.lines(...take.lines)
        : label.kind === "text"
        ? copy.labels.text
        : label.kind === "voice"
          ? copy.labels.voice(voiceName)
          : label.kind === "speed"
            ? copy.labels.speed(label.speed)
            : label.kind === "delivery"
              ? label.name
              : formatAgo(label.createdMs),
  );

  function act(action: () => void) {
    menu = false;
    action();
  }
</script>

<div class={cn("flex items-center gap-1 rounded-lg pr-1 transition-colors", take.inUse ? "bg-accent" : "hover:bg-muted")}>
  <button
    type="button"
    role="radio"
    aria-checked={take.inUse}
    aria-label={copy.use(take.number)}
    class="flex min-w-0 flex-1 items-center gap-2.5 rounded-lg px-2 py-2 text-left outline-none focus-visible:ring-3 focus-visible:ring-ring/40"
    onclick={onchoose}
  >
    <span
      class={cn(
        "grid size-4 shrink-0 place-items-center rounded-full border-2",
        take.inUse ? "border-primary" : "border-muted-foreground/50",
      )}
    >
      {#if take.inUse}<span class="size-2 rounded-full bg-primary"></span>{/if}
    </span>
    <span class="flex min-w-0 flex-col">
      <span class="text-sm font-medium">{copy.take(take.number)}</span>
      <span class="truncate text-xs text-muted-foreground">{detail}</span>
    </span>
  </button>
  {#if take.keep}<Badge>{copy.kept}</Badge>{/if}
  <span class="text-xs text-muted-foreground tabular-nums">{formatTakeLength(take.durationMs)}</span>
  <Button
    variant="ghost"
    size="icon"
    aria-label={playing ? copy.stop : copy.play(take.number)}
    title={playing ? copy.stop : copy.play(take.number)}
    disabled={take.silent}
    onclick={onplay}
  >
    {#if playing}<SquareIcon class="text-primary" />{:else}<PlayIcon />{/if}
  </Button>
  <Popover bind:open={menu}>
    <PopoverTrigger>
      {#snippet child({ props })}
        <Button variant="ghost" size="icon" aria-label={copy.menu(take.number)} title={copy.menu(take.number)} {...props}>
          <EllipsisIcon />
        </Button>
      {/snippet}
    </PopoverTrigger>
    <PopoverContent class="w-40 p-1" align="end">
      <Button variant="ghost" size="sm" class="w-full justify-start" onclick={() => act(onkeep)}>
        {take.keep ? copy.unkeep : copy.keep}
      </Button>
      <!-- The take in use cannot be removed. -->
      <Button variant="ghost" size="sm" class="w-full justify-start" disabled={take.inUse} onclick={() => act(onremove)}>
        {copy.remove}
      </Button>
    </PopoverContent>
  </Popover>
</div>
