<script lang="ts">
  import { COPY } from "#lib/constants.js";
  import { cn, drawSleeve } from "#lib/utils.js";

  interface Props {
    /** The session's id, which chooses its artwork. */
    id: string;
    /** Printed on the sleeve, as on a record cover. */
    name?: string;
    class?: string;
  }

  let { id, name, class: className }: Props = $props();

  let canvas = $state<HTMLCanvasElement | null>(null);
  let width = $state(0);

  $effect(() => {
    void width;
    if (canvas) drawSleeve(canvas, id);
  });
</script>

<!-- One sleeve per session: every take shares it, and renaming keeps it. -->
<div bind:clientWidth={width} class={cn("relative aspect-square shrink-0 overflow-hidden bg-cover", className)} aria-hidden="true">
  <canvas bind:this={canvas} class="absolute inset-0 size-full"></canvas>
  {#if name}
    <div class="absolute inset-x-0 top-0 h-1/4 bg-linear-to-b from-foreground/30 to-transparent"></div>
    <div class="absolute inset-x-0 bottom-0 h-3/5 bg-linear-to-t from-foreground/55 to-transparent"></div>
    <span class="absolute top-2.5 left-3 font-heading text-[0.625rem] font-semibold tracking-[0.2em] text-primary-foreground/85">
      {COPY.music.deck.brand}
    </span>
    <span
      class="absolute right-3 bottom-2.5 left-3 line-clamp-2 font-heading text-base leading-tight font-semibold tracking-tight text-primary-foreground"
    >
      {name}
    </span>
  {/if}
</div>
