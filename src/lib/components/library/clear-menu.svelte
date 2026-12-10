<script lang="ts">
  import ChevronDownIcon from "@lucide/svelte/icons/chevron-down";
  import TrashIcon from "@lucide/svelte/icons/trash-2";
  import MenuItem from "#lib/components/shared/menu-item.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Popover, PopoverContent, PopoverTrigger } from "#lib/components/ui/popover/index.js";
  import { COPY, LIBRARY_FILTERS } from "#lib/constants.js";
  import { library } from "#lib/library/store.svelte.js";
  import type { LibraryFilter } from "#lib/library/types.js";
  import { filterRecordings } from "#lib/utils.js";

  let { onclear }: { onclear: (kind: LibraryFilter) => void } = $props();

  const copy = COPY.library;
  let open = $state(false);

  function choose(kind: LibraryFilter) {
    open = false;
    onclear(kind);
  }
</script>

{#snippet item(kind: LibraryFilter)}
  {@const count = filterRecordings(library.recordings, kind).length}
  <MenuItem disabled={count === 0} onclick={() => choose(kind)}>
    <span class={["flex items-center justify-between gap-4", kind === "all" && "text-destructive"]}>
      {copy.clears[kind]}
      <span class="text-xs text-muted-foreground tabular-nums">{count}</span>
    </span>
  </MenuItem>
{/snippet}

<Popover bind:open>
  <PopoverTrigger>
    {#snippet child({ props })}
      <Button variant="outline" {...props}>
        <TrashIcon />
        {copy.clear}
        <ChevronDownIcon class="text-muted-foreground" />
      </Button>
    {/snippet}
  </PopoverTrigger>
  <PopoverContent class="w-52 p-1.5" align="end">
    {#each LIBRARY_FILTERS.filter(({ value }) => value !== "all") as { value } (value)}{@render item(value)}{/each}
    <div class="mt-1 border-t pt-1">{@render item("all")}</div>
  </PopoverContent>
</Popover>
