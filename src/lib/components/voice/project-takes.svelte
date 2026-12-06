<script lang="ts">
  import CircleCheckIcon from "@lucide/svelte/icons/circle-check";
  import HeadphonesIcon from "@lucide/svelte/icons/headphones";
  import SquareIcon from "@lucide/svelte/icons/square";
  import { Badge } from "#lib/components/ui/badge/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { COPY } from "#lib/constants.js";
  import { cn, describeChange, formatDate } from "#lib/utils.js";
  import { voice } from "#lib/voice/store.svelte.js";
  import { takes } from "#lib/voice/takes.svelte.js";

  const copy = COPY.voice.versions;
  const versions = $derived(takes.versions);

  // A take playing stops when the list goes.
  $effect(() => () => takes.stopVersion());
</script>

<!-- Every full reading of the project, newest first: play one, or bring an earlier one back. -->
<div class="flex flex-col gap-1">
    {#each versions as version, index (version.id)}
      {@const playing = takes.isPlayingVersion(version)}
      <div
        class={cn(
          "group flex items-center gap-1 rounded-lg border transition-colors",
          version.current ? "border-primary/30 bg-card" : "border-transparent hover:bg-muted",
        )}
      >
        <button
          type="button"
          class="flex min-w-0 flex-1 items-center gap-2 rounded-lg px-2.5 py-2 text-left outline-none focus-visible:ring-3 focus-visible:ring-ring/40 disabled:opacity-50"
          aria-label={playing ? copy.stop : copy.play}
          title={formatDate(version.createdMs)}
          disabled={!version.available}
          onclick={() => takes.playVersion(version)}
        >
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="text-sm font-semibold">{copy.take(versions.length - index)}</span>
            <span class="truncate text-xs text-muted-foreground tabular-nums">
              {version.available ? describeChange(version.change, (model, id) => voice.voiceName(model, id)) : copy.unavailable}
            </span>
          </span>
          {#if playing}
            <SquareIcon class="size-4 shrink-0 text-primary" />
          {:else if version.current}
            <CircleCheckIcon class="size-4 shrink-0 text-primary" />
          {:else}
            <HeadphonesIcon class="size-4 shrink-0 text-muted-foreground" />
          {/if}
        </button>
        {#if version.exported}<Badge tone="success">{copy.exported}</Badge>{/if}
        {#if !version.current}
          <Button
            variant="ghost"
            size="sm"
            class="mr-1"
            disabled={!version.available || voice.rendering}
            onclick={() => takes.restore(version)}
          >
            {copy.restore}
          </Button>
        {/if}
      </div>
    {:else}
      <p class="py-1 text-xs text-muted-foreground">{copy.none}</p>
    {/each}
</div>
