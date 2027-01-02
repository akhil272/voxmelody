<script lang="ts">
  import CheckIcon from "@lucide/svelte/icons/check";
  import ChevronDownIcon from "@lucide/svelte/icons/chevron-down";
  import PencilIcon from "@lucide/svelte/icons/pencil";
  import PlusIcon from "@lucide/svelte/icons/plus";
  import Trash2Icon from "@lucide/svelte/icons/trash-2";
  import type { Snippet } from "svelte";
  import MenuItem from "#lib/components/shared/menu-item.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Popover, PopoverContent, PopoverTrigger } from "#lib/components/ui/popover/index.js";

  interface Props {
    title: string;
    /** What each part of the menu is called. */
    labels: {
      menu: string;
      create: string;
      rename: string;
      delete: string;
      recent: string;
      none: string;
      showAll: (count: number) => string;
    };
    /** The newest few. */
    recent: { id: string; title: string; detail: string }[];
    /** How many there are in all. */
    total: number;
    /** The open one, checked in the list. */
    current: string | null;
    /** Drawn before each name, such as cover art. */
    art?: Snippet<[string]>;
    /** Runs when the menu opens, to bring its list up to date. */
    onshow?: () => void;
    oncreate: () => void;
    onrename: () => void;
    ondelete: () => void;
    onopen: (id: string) => void;
    onall: () => void;
  }

  let { title, labels, recent, total, current, art, onshow, oncreate, onrename, ondelete, onopen, onall }: Props = $props();

  let open = $state(false);
  const actions = $derived([
    { label: labels.create, icon: PlusIcon, run: oncreate },
    { label: labels.rename, icon: PencilIcon, run: onrename },
    { label: labels.delete, icon: Trash2Icon, run: ondelete },
  ]);

  function show(next: boolean) {
    open = next;
    if (next) onshow?.();
  }

  function run(action: () => void) {
    open = false;
    action();
  }
</script>

<!-- The page's title opens its menu: new, rename, delete and the others sit with what they affect. -->
<Popover bind:open={() => open, show}>
  <PopoverTrigger>
    {#snippet child({ props })}
      <button
        {...props}
        type="button"
        class="group flex max-w-full min-w-0 items-center gap-2 self-start rounded-lg pr-1 text-left outline-none hover:bg-muted/70 focus-visible:ring-3 focus-visible:ring-ring/40"
        aria-label={`${labels.menu}: ${title}`}
      >
        <h1 class="truncate text-[2rem] leading-tight font-semibold tracking-[-0.04em]">{title}</h1>
        <ChevronDownIcon class="size-5 shrink-0 text-muted-foreground transition-colors group-hover:text-foreground" />
      </button>
    {/snippet}
  </PopoverTrigger>
  <PopoverContent class="max-h-(--bits-popover-content-available-height) w-80 overflow-y-auto p-1.5 [scrollbar-width:thin]" align="start">
    <div class="flex flex-col">
      {#each actions as { label, icon: Icon, run: action } (label)}
        <MenuItem onclick={() => run(action)}>
          <span class="flex items-center gap-2.5"><Icon class="size-4 text-muted-foreground" />{label}</span>
        </MenuItem>
      {/each}
      <p class="mt-2 mb-1 border-t px-2 pt-2.5 text-[0.625rem] font-semibold tracking-[0.14em] text-muted-foreground uppercase">
        {labels.recent}
      </p>
      {#each recent as item (item.id)}
        <button
          type="button"
          class="flex items-center gap-2.5 rounded-lg px-2 py-1.5 text-left transition-colors outline-none hover:bg-muted focus-visible:bg-muted"
          onclick={() => run(() => onopen(item.id))}
        >
          {@render art?.(item.id)}
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate text-sm font-medium">{item.title}</span>
            <span class="truncate text-xs text-muted-foreground tabular-nums">{item.detail}</span>
          </span>
          {#if item.id === current}<CheckIcon class="size-4 shrink-0 text-secondary" />{/if}
        </button>
      {/each}
      {#if recent.length < 2}
        <p class="px-2 py-3 text-center text-xs text-muted-foreground">{labels.none}</p>
      {:else}
        <div class="mt-1 border-t pt-1">
          <Button variant="link" size="sm" onclick={() => run(onall)}>{labels.showAll(total)}</Button>
        </div>
      {/if}
    </div>
  </PopoverContent>
</Popover>
