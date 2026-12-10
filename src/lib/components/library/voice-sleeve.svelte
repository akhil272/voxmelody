<script lang="ts">
  import { artSeed, cn, drawVoiceArt } from "#lib/utils.js";

  /** The id chooses the ribbon. */
  let { id, class: className }: { id: string; class?: string } = $props();

  let canvas = $state<HTMLCanvasElement | null>(null);
  let width = $state(0);

  $effect(() => {
    void width;
    if (canvas) drawVoiceArt(canvas, artSeed(id));
  });
</script>

<div
  bind:clientWidth={width}
  class={cn("relative aspect-square overflow-hidden bg-linear-145 from-cover to-cover-deep", className)}
  aria-hidden="true"
>
  <canvas bind:this={canvas} class="absolute inset-0 size-full"></canvas>
</div>
