<script lang="ts">
  import type { Snippet } from "svelte";

  /** `heading` replaces the title, as a project's name does in Voice Studio. Advanced is in the title bar. */
  let { title, heading, actions }: { title: string; heading?: Snippet; actions?: Snippet } = $props();
</script>

<header class="flex items-center justify-between gap-4">
  {#if heading}{@render heading()}{:else}<h1 class="text-2xl font-semibold">{title}</h1>{/if}
  {#if actions}<div class="flex shrink-0 items-center gap-3">{@render actions()}</div>{/if}
</header>
