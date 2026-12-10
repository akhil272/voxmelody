<script lang="ts">
  import VoiceSleeve from "#lib/components/library/voice-sleeve.svelte";
  import MusicSleeve from "#lib/components/music/music-sleeve.svelte";
  import { library } from "#lib/library/store.svelte.js";
  import type { Recording } from "#lib/library/types.js";
  import { cn } from "#lib/utils.js";

  let { recording, class: className }: { recording: Recording; class?: string } = $props();

  /** Takes share their session's artwork and renders their project's. */
  const art = $derived(recording.project ?? library.takes[recording.id]?.session ?? `recording-${recording.id}`);
  let seen = $state(false);

  // Drawn once it scrolls into view, so a long library opens at once.
  function watch(node: HTMLElement) {
    const observer = new IntersectionObserver(
      ([entry]) => {
        if (!entry.isIntersecting) return;
        seen = true;
        observer.disconnect();
      },
      { rootMargin: "200px" },
    );
    observer.observe(node);
    return () => observer.disconnect();
  }
</script>

<div class={cn("aspect-square shrink-0 overflow-hidden bg-muted", className)} aria-hidden="true" {@attach watch}>
  {#if seen}
    {#if recording.kind === "voice"}
      <VoiceSleeve id={art} class="size-full" />
    {:else}
      <MusicSleeve id={art} class="size-full" />
    {/if}
  {/if}
</div>
