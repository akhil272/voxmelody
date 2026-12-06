<script lang="ts">
  import CircleCheckIcon from "@lucide/svelte/icons/circle-check";
  import DownloadIcon from "@lucide/svelte/icons/download";
  import LayersIcon from "@lucide/svelte/icons/layers";
  import StarIcon from "@lucide/svelte/icons/star";
  import MusicSleeve from "#lib/components/music/music-sleeve.svelte";
  import MusicTakeDetails from "#lib/components/music/music-take-details.svelte";
  import MusicTransport from "#lib/components/music/music-transport.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { COPY } from "#lib/constants.js";
  import { models } from "#lib/models/store.svelte.js";
  import { music } from "#lib/music/store.svelte.js";
  import { cn, describeTake, formatTime, takeName } from "#lib/utils.js";

  const copy = COPY.music.deck;
  let details = $state(false);

  const take = $derived(music.take);
  const meta = $derived(
    take
      ? [...describeTake(take, models.catalog.find((model) => model.id === take.recipe.model)), formatTime(take.recording.durationMs / 1000)]
      : [],
  );
  const eyebrow = $derived.by(() => {
    if (!take) return copy.fresh;
    const name = takeName(take.number);
    return music.side ? copy.side(COPY.music.takes.sides[music.side], name) : copy.selected(name);
  });
</script>

<!-- The player stays at the foot of the studio: the selected take with Keep, Export and the session's takes. -->
<section
  class="flex shrink-0 overflow-hidden rounded-xl bg-linear-110 from-cover via-cover to-cover-deep text-cover-foreground shadow-md"
  aria-label={copy.label}
>
  {#if music.session}
    <MusicSleeve id={music.session.id} name={music.title} class="w-32 xl:w-36" />
  {/if}
  <div class="flex min-w-0 flex-1 flex-col justify-center gap-3 px-5 py-3.5">
    <div class="flex items-start gap-4">
      <div class="flex min-w-0 flex-1 flex-col gap-0.5">
        {#if take}
          <button
            type="button"
            class="w-fit rounded-sm border-b border-dotted border-cover-foreground/50 font-heading text-[0.6875rem] font-semibold tracking-[0.16em] text-cover-foreground uppercase outline-none hover:text-primary-foreground focus-visible:ring-3 focus-visible:ring-cover-foreground/40"
            aria-label={`${copy.details}: ${takeName(take.number)}`}
            onclick={() => (details = true)}
          >
            {eyebrow}
          </button>
        {:else}
          <span class="font-heading text-[0.6875rem] font-semibold tracking-[0.16em] text-cover-foreground/80 uppercase">{eyebrow}</span>
        {/if}
        <h2 class="truncate font-heading text-xl font-semibold tracking-tight text-primary-foreground">{music.title}</h2>
        <p class="truncate text-xs text-cover-foreground/80">
          {take ? meta.join(" · ") : copy.empty}
        </p>
      </div>
      <div class="flex shrink-0 items-center gap-2">
        <Button
          variant="deck"
          size="sm"
          disabled={!take}
          aria-pressed={!!take?.kept}
          aria-label={take?.kept ? COPY.music.takes.unkeep : copy.keep}
          onclick={() => take && music.keep(take)}
        >
          <StarIcon class={cn(take?.kept && "fill-current text-warning-muted")} />
          <span class="max-lg:hidden">{take?.kept ? copy.kept : copy.keep}</span>
        </Button>
        <Button variant="deck" size="sm" disabled={!take} aria-label={copy.export} onclick={() => music.export()}>
          {#if take && music.exported === take.number}<CircleCheckIcon />{:else}<DownloadIcon />{/if}
          <span class="max-lg:hidden">{take && music.exported === take.number ? copy.exported : copy.export}</span>
        </Button>
        {#if music.takes.length > 0}
          <Button
            variant="deck"
            size="sm"
            aria-expanded={music.takesOpen}
            aria-pressed={music.takesOpen}
            aria-label={copy.takes(music.takes.length)}
            onclick={() => (music.takesOpen = !music.takesOpen)}
          >
            <LayersIcon />
            <span class="max-md:hidden">{copy.takes(music.takes.length)}</span>
          </Button>
        {/if}
      </div>
    </div>
    <MusicTransport />
  </div>
</section>
{#if take}<MusicTakeDetails bind:open={details} {take} />{/if}
