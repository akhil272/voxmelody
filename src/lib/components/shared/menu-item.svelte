<script lang="ts">
  import CheckIcon from "@lucide/svelte/icons/check";
  import type { Snippet } from "svelte";
  import { cn } from "#lib/utils.js";

  interface Props {
    /** Marks the current choice, as a menu does. */
    checked?: boolean;
    disabled?: boolean;
    onclick: () => void;
    children: Snippet;
  }

  let { checked, disabled, onclick, children }: Props = $props();
</script>

<button
  type="button"
  role={checked === undefined ? "menuitem" : "menuitemradio"}
  aria-checked={checked}
  {disabled}
  class={cn(
    "flex h-8 w-full items-center gap-2 rounded-md px-2 text-left text-sm transition-colors outline-none hover:bg-muted focus-visible:bg-muted disabled:pointer-events-none disabled:opacity-50",
    checked && "font-medium",
  )}
  {onclick}
>
  <span class="min-w-0 flex-1 truncate">{@render children()}</span>
  {#if checked}<CheckIcon class="size-4 shrink-0 text-primary" />{/if}
</button>
