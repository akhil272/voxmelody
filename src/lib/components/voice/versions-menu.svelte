<script lang="ts">
  import HistoryIcon from "@lucide/svelte/icons/history";
  import PlayIcon from "@lucide/svelte/icons/play";
  import SquareIcon from "@lucide/svelte/icons/square";
  import { Badge } from "#lib/components/ui/badge/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Popover, PopoverContent, PopoverTrigger } from "#lib/components/ui/popover/index.js";
  import { COPY } from "#lib/constants.js";
  import { describeChange, formatDate } from "#lib/utils.js";
  import { voice } from "#lib/voice/store.svelte.js";
  import { takes } from "#lib/voice/takes.svelte.js";

  const copy = COPY.voice.versions;
  let open = $state(false);

  async function show(next: boolean) {
    open = next;
    if (next) await takes.loadVersions();
    else takes.stopVersion();
  }
</script>

<Popover bind:open={() => open, show}>
  <PopoverTrigger>
    {#snippet child({ props })}
      <Button variant="outline" size="sm" disabled={!voice.project} {...props}>
        <HistoryIcon />
        {copy.open}
      </Button>
    {/snippet}
  </PopoverTrigger>
  <PopoverContent class="w-96 p-2" align="end">
    <div class="flex max-h-96 flex-col overflow-y-auto [scrollbar-width:thin]">
      {#each takes.versions as version (version.id)}
        {@const playing = takes.isPlayingVersion(version)}
        <div class="flex items-center gap-2 rounded-lg px-2 py-1.5 hover:bg-muted">
          <Button
            variant="ghost"
            size="icon"
            aria-label={playing ? copy.stop : copy.play}
            title={playing ? copy.stop : copy.play}
            disabled={!version.available}
            onclick={() => takes.playVersion(version)}
          >
            {#if playing}<SquareIcon class="text-primary" />{:else}<PlayIcon />{/if}
          </Button>
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate text-sm font-medium">
              {describeChange(version.change, (model, id) => voice.voiceName(model, id))}
            </span>
            <span class="truncate text-xs text-muted-foreground tabular-nums">
              {version.available ? formatDate(version.createdMs) : copy.unavailable}
            </span>
          </span>
          {#if version.exported}<Badge tone="success">{copy.exported}</Badge>{/if}
          {#if version.current}
            <Badge>{copy.current}</Badge>
          {:else}
            <Button variant="outline" size="sm" disabled={!version.available} onclick={() => takes.restore(version)}>
              {copy.restore}
            </Button>
          {/if}
        </div>
      {:else}
        <p class="px-2 py-4 text-center text-sm text-muted-foreground">{copy.none}</p>
      {/each}
    </div>
  </PopoverContent>
</Popover>
