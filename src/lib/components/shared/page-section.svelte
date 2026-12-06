<script lang="ts">
  import ChevronDownIcon from "@lucide/svelte/icons/chevron-down";
  import type { Snippet } from "svelte";
  import { cn } from "#lib/utils.js";

  interface Props {
    title: string;
    children: Snippet;
    /** Starts closed and opens from its heading, for details most people never need. */
    collapsible?: boolean;
  }

  let { title, children, collapsible = false }: Props = $props();
  let open = $state(false);
</script>

<section class="flex flex-col gap-3">
  {#if collapsible}
    <h2 class="text-lg font-semibold">
      <button
        type="button"
        class="-mx-1 flex items-center gap-2 rounded-md px-1 outline-none hover:text-primary focus-visible:ring-3 focus-visible:ring-ring/40"
        aria-expanded={open}
        onclick={() => (open = !open)}
      >
        {title}
        <ChevronDownIcon class={cn("size-4 text-muted-foreground transition-transform", open && "rotate-180")} />
      </button>
    </h2>
    {#if open}{@render children()}{/if}
  {:else}
    <h2 class="text-lg font-semibold">{title}</h2>
    {@render children()}
  {/if}
</section>
