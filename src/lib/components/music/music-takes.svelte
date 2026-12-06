<script lang="ts">
  import ArrowLeftRightIcon from "@lucide/svelte/icons/arrow-left-right";
  import SlidersHorizontalIcon from "@lucide/svelte/icons/sliders-horizontal";
  import StarIcon from "@lucide/svelte/icons/star";
  import Trash2Icon from "@lucide/svelte/icons/trash-2";
  import XIcon from "@lucide/svelte/icons/x";
  import MusicSleeve from "#lib/components/music/music-sleeve.svelte";
  import MusicTakeDetails from "#lib/components/music/music-take-details.svelte";
  import OptionSelect from "#lib/components/shared/option-select.svelte";
  import { AlertDialog } from "#lib/components/ui/alert-dialog/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Card } from "#lib/components/ui/card/index.js";
  import { COPY } from "#lib/constants.js";
  import { models } from "#lib/models/store.svelte.js";
  import { music, type CompareSide } from "#lib/music/store.svelte.js";
  import type { MusicTake } from "#lib/music/types.js";
  import { cn, describeTake, formatBytes, formatTime, takeName, takesBytes } from "#lib/utils.js";

  const copy = COPY.music.takes;
  const sides: CompareSide[] = ["a", "b"];

  let details = $state<MusicTake | null>(null);
  let removing = $state<MusicTake | null>(null);
  let clearing = $state(false);

  const loose = $derived(music.takes.filter((take) => !take.kept));
  const options = $derived(music.takes.map((take) => ({ value: String(take.number), label: takeName(take.number) })));

  function line(take: MusicTake) {
    const model = models.catalog.find((item) => item.id === take.recipe.model);
    const [, name, ...rest] = describeTake(take, model);
    return [name, formatTime(take.recording.durationMs / 1000), ...rest, formatBytes(take.recording.bytes ?? 0)].join(" · ");
  }

  /** The other side's take can't be chosen, so A and B always differ. */
  function sideOptions(side: CompareSide) {
    const other = music.compare?.[side === "a" ? "b" : "a"];
    return options.filter((option) => Number(option.value) !== other);
  }

</script>

<!-- The session's takes, opened from the player: listen, keep, compare two at the same moment, or clear. -->
<Card
  class="absolute inset-x-0 bottom-0 z-10 max-h-full min-h-0 gap-0 overflow-hidden p-0 shadow-xl duration-200 animate-in fade-in-0 slide-in-from-bottom-3"
  aria-label={copy.title}
  onkeydown={(event: KeyboardEvent) => event.key === "Escape" && !details && !removing && !clearing && (music.takesOpen = false)}
>
  <header class="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-2 border-b px-4 py-2.5">
    <h2 class="font-heading text-base font-semibold">{copy.title}</h2>
    <span class="text-xs text-muted-foreground tabular-nums">
      {copy.summary(music.takes.length, music.maxTakes, formatBytes(music.bytes))}
    </span>
    <div class="ml-auto flex items-center gap-1.5">
      <Button
        variant="outline"
        size="sm"
        disabled={music.takes.length < 2}
        aria-pressed={!!music.compare}
        class="aria-pressed:border-secondary/40 aria-pressed:bg-accent aria-pressed:text-secondary"
        onclick={() => (music.compare ? (music.compare = null) : music.startCompare())}
      >
        <ArrowLeftRightIcon />
        {copy.compare}
      </Button>
      <Button variant="ghost" size="sm" class="text-muted-foreground" disabled={loose.length === 0} onclick={() => (clearing = true)}>
        <Trash2Icon />
        {copy.clear}
      </Button>
      <Button variant="ghost" size="icon" class="size-8" aria-label={copy.close} onclick={() => (music.takesOpen = false)}>
        <XIcon />
      </Button>
    </div>
  </header>
  {#if music.compare}
    <div class="flex shrink-0 flex-wrap items-end gap-3 border-b bg-accent/50 px-4 py-3">
      <p class="w-full text-xs font-semibold">{copy.compareTitle}</p>
      {#each sides as side (side)}
        <label class="flex w-36 flex-col gap-1 text-xs font-medium text-muted-foreground">
          {side === "a" ? copy.takeA : copy.takeB}
          <OptionSelect
            label={side === "a" ? copy.takeA : copy.takeB}
            size="sm"
            value={String(music.compare[side])}
            options={sideOptions(side)}
            onchange={(value: string) => music.setCompare(side, Number(value))}
          />
        </label>
      {/each}
      <div class="flex gap-1 rounded-md bg-card p-1 shadow-xs" role="group" aria-label={copy.compare}>
        {#each sides as side (side)}
          <button
            type="button"
            class="h-7 rounded-sm px-3 text-xs font-semibold text-muted-foreground transition-colors outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/40 aria-pressed:bg-secondary aria-pressed:text-secondary-foreground"
            aria-pressed={music.side === side}
            onclick={() => music.hear(side)}
          >
            {copy.play(copy.sides[side])}
          </button>
        {/each}
      </div>
      <p class="pb-1.5 text-xs text-muted-foreground">{copy.compareHint}</p>
    </div>
  {/if}
  <ul class="min-h-0 flex-1 overflow-y-auto py-1 [scrollbar-width:thin]">
    {#each music.takes as take (take.number)}
      {@const current = take.number === music.selected}
      <li class={cn("group flex items-center gap-3 px-4 py-1.5", current && "bg-accent/60")}>
        <button
          type="button"
          class="flex min-w-0 flex-1 items-center gap-3 rounded-md text-left outline-none focus-visible:ring-3 focus-visible:ring-ring/40"
          aria-label={`${COPY.player.play}: ${takeName(take.number)}`}
          aria-current={current}
          disabled={!take.recording.available}
          onclick={() => music.select(take.number, false, true)}
        >
          <span class="relative">
            <MusicSleeve id={music.session?.id ?? ""} class="w-10 rounded-md" />
            {#if take.kept}
              <StarIcon class="absolute -top-1 -right-1 size-3.5 fill-warning text-warning drop-shadow-sm" />
            {/if}
          </span>
          <span class="flex min-w-0 flex-col">
            <span class="flex items-center gap-2 text-sm font-semibold">
              {takeName(take.number)}
              {#each sides.filter((side) => music.compare?.[side] === take.number) as side (side)}
                <span class="grid size-4 place-items-center rounded-sm bg-secondary text-[0.625rem] font-bold text-secondary-foreground">
                  {copy.sides[side]}
                </span>
              {/each}
              {#if current}
                <span class="text-[0.625rem] font-semibold tracking-wider text-secondary uppercase">{copy.playing}</span>
              {/if}
              {#if !take.recording.available}
                <span class="text-[0.625rem] font-semibold tracking-wider text-destructive uppercase">{copy.unavailable}</span>
              {/if}
            </span>
            <span class="truncate text-xs text-muted-foreground tabular-nums">{line(take)}</span>
          </span>
        </button>
        <div class="flex shrink-0 items-center gap-0.5">
          <Button
            variant="ghost"
            size="sm"
            aria-pressed={take.kept}
            class={cn("text-muted-foreground", take.kept && "text-foreground")}
            onclick={() => music.keep(take)}
          >
            <StarIcon class={cn(take.kept && "fill-warning text-warning")} />
            {take.kept ? COPY.music.deck.kept : copy.keep}
          </Button>
          <Button
            variant="ghost"
            size="icon"
            class="size-8 text-muted-foreground"
            aria-label={`${copy.settings}: ${takeName(take.number)}`}
            onclick={() => (details = take)}
          >
            <SlidersHorizontalIcon />
          </Button>
          <Button
            variant="ghost"
            size="icon"
            class="size-8 text-muted-foreground hover:text-destructive"
            aria-label={`${copy.remove}: ${takeName(take.number)}`}
            onclick={() => (removing = take)}
          >
            <Trash2Icon />
          </Button>
        </div>
      </li>
    {/each}
  </ul>
  <p class="shrink-0 border-t px-4 py-2 text-xs text-muted-foreground">{copy.limit(music.maxTakes)}</p>
</Card>

{#if details}
  <MusicTakeDetails bind:open={() => !!details, (next: boolean) => !next && (details = null)} take={details} />
{/if}
<AlertDialog
  bind:open={() => !!removing, (next: boolean) => !next && (removing = null)}
  title={removing ? copy.removeTitle(takeName(removing.number)) : ""}
  description={copy.removeDescription}
  confirm={copy.remove}
  cancel={copy.cancel}
  onconfirm={() => {
    const take = removing;
    removing = null;
    if (take) void music.remove([take.number]);
  }}
/>
<AlertDialog
  bind:open={clearing}
  title={copy.clearTitle}
  description={copy.clearDescription(loose.length, formatBytes(takesBytes(loose)))}
  confirm={copy.clear}
  cancel={copy.cancel}
  onconfirm={() => {
    clearing = false;
    void music.clearTakes();
  }}
/>
