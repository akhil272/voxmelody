<script lang="ts">
  import CheckIcon from "@lucide/svelte/icons/check";
  import SearchIcon from "@lucide/svelte/icons/search";
  import Trash2Icon from "@lucide/svelte/icons/trash-2";
  import type { Snippet } from "svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Dialog } from "#lib/components/ui/dialog/index.js";
  import { Input } from "#lib/components/ui/input/index.js";
  import { BROWSE_SEARCH_FROM, COPY } from "#lib/constants.js";
  import { cn, groupByAge, matchesSearch, type BrowseItem } from "#lib/utils.js";

  interface Props {
    open: boolean;
    title: string;
    description: string;
    /** Labels the search box, such as "Search projects". */
    search: string;
    /** Shown when there is nothing to list. */
    none: string;
    /** Newest first. */
    items: BrowseItem[];
    /** The one open now, checked in the list. */
    current: string | null;
    /** Drawn before each name, such as cover art. */
    art?: Snippet<[string]>;
    onopen: (id: string) => void;
    /** Offers Delete on each row. */
    ondelete?: (item: BrowseItem) => void;
  }

  let { open = $bindable(), title, description, search, none, items, current, art, onopen, ondelete }: Props = $props();

  const copy = COPY.browse;
  let query = $state("");
  const searchable = $derived(items.length >= BROWSE_SEARCH_FROM);
  const found = $derived(items.filter((item) => matchesSearch(item.title, query)));
  const groups = $derived(groupByAge(found, ({ updatedMs }) => updatedMs));

  // Each time it opens it shows everything.
  $effect(() => {
    if (open) query = "";
  });

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (query.trim() && found[0]) onopen(found[0].id);
  }
</script>

<!-- Everything of one kind, however many: newest first by age, with a search once there are more than a few. -->
<Dialog bind:open {title} {description} close={COPY.dialog.close} size="lg">
  {#if searchable}
    <form class="sticky top-0 z-10 bg-card pb-3" onsubmit={submit}>
      <div class="relative">
        <SearchIcon class="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted-foreground" />
        <Input class="pl-9" type="search" aria-label={search} placeholder={search} bind:value={query} />
      </div>
    </form>
  {/if}
  <!-- The height holds while searching, so the dialog never jumps. -->
  <div class={cn("-mx-2", searchable && "h-[min(28rem,55vh)]")}>
    {#each groups as group (group.age)}
      <section class="pb-3" aria-label={copy.ages[group.age]}>
        <h3 class="px-2 pb-1 font-sans text-xs font-medium tracking-normal text-muted-foreground">{copy.ages[group.age]}</h3>
        <ul class="flex flex-col">
          {#each group.items as item (item.id)}
            <li class="group flex items-center gap-1 rounded-lg pr-1 hover:bg-muted">
              <button
                type="button"
                class="flex min-w-0 flex-1 items-center gap-2.5 rounded-lg px-2 py-2 text-left outline-none focus-visible:ring-3 focus-visible:ring-ring/40"
                aria-current={item.id === current || undefined}
                onclick={() => onopen(item.id)}
              >
                {@render art?.(item.id)}
                <span class="min-w-0 flex-1 truncate text-sm font-medium" title={item.title}>{item.title}</span>
                <span class="shrink-0 text-xs text-muted-foreground tabular-nums">{item.detail}</span>
                <CheckIcon class={cn("size-4 shrink-0 text-primary", item.id !== current && "invisible")} />
              </button>
              {#if ondelete}
                <Button
                  variant="ghost"
                  size="icon"
                  class="size-8 shrink-0 text-muted-foreground opacity-0 group-focus-within:opacity-100 group-hover:opacity-100 hover:text-destructive"
                  aria-label={copy.delete(item.title)}
                  title={copy.delete(item.title)}
                  onclick={() => ondelete(item)}
                >
                  <Trash2Icon />
                </Button>
              {/if}
            </li>
          {/each}
        </ul>
      </section>
    {:else}
      <p class="px-2 py-6 text-center text-sm text-muted-foreground">{items.length === 0 ? none : copy.noMatch}</p>
    {/each}
  </div>
</Dialog>
