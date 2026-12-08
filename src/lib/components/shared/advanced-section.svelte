<script lang="ts">
  import MinusIcon from "@lucide/svelte/icons/minus";
  import PlusIcon from "@lucide/svelte/icons/plus";
  import SlidersHorizontalIcon from "@lucide/svelte/icons/sliders-horizontal";
  import type { Snippet } from "svelte";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import { cn } from "#lib/utils.js";

  interface Props {
    label: string;
    tone?: "voice" | "music";
    children: Snippet;
  }

  let { label, tone = "voice", children }: Props = $props();
</script>

<!-- Open or closed together on every page. -->
<section class="flex flex-col gap-4 border-t pt-3" aria-label={label}>
  <button
    type="button"
    class={cn(
      "-mx-1 flex items-center gap-2 rounded-md px-1 py-1 text-sm font-medium outline-none focus-visible:ring-3 focus-visible:ring-ring/40",
      tone === "voice" ? "hover:text-primary" : "hover:text-secondary",
    )}
    aria-expanded={preferences.advanced}
    onclick={() => preferences.setAdvanced(!preferences.advanced)}
  >
    <SlidersHorizontalIcon class="size-4 text-muted-foreground" />
    <span class="flex-1 text-left">{label}</span>
    {#if preferences.advanced}<MinusIcon class="size-4" />{:else}<PlusIcon class="size-4" />{/if}
  </button>
  {#if preferences.advanced}{@render children()}{/if}
</section>
