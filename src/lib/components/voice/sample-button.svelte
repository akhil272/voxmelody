<script lang="ts">
  import LoaderIcon from "@lucide/svelte/icons/loader-circle";
  import PlayIcon from "@lucide/svelte/icons/play";
  import SquareIcon from "@lucide/svelte/icons/square";
  import { Button } from "#lib/components/ui/button/index.js";
  import { COPY } from "#lib/constants.js";
  import { voice } from "#lib/voice/store.svelte.js";
  import type { VoiceChoice } from "#lib/voice/types.js";

  /** `tabindex` -1 keeps it out of the tab order inside the picker, where Space plays. */
  let { choice, tabindex }: { choice: VoiceChoice; tabindex?: number } = $props();

  const copy = COPY.voice.picker;
  const sample = $derived(voice.sample?.key === choice.key ? voice.sample : null);
  const label = $derived(
    sample?.playing ? copy.stop : sample ? copy.loading(choice.voice.name) : copy.play(choice.voice.name),
  );
</script>

<Button
  variant="ghost"
  size="icon"
  class="shrink-0 rounded-full text-primary hover:bg-accent"
  aria-label={label}
  title={label}
  {tabindex}
  onclick={(event: MouseEvent) => {
    event.stopPropagation();
    void voice.toggleSample(choice);
  }}
>
  {#if sample?.playing}
    <SquareIcon class="fill-current" />
  {:else if sample}
    <LoaderIcon class="animate-spin" />
  {:else}
    <PlayIcon class="fill-current" />
  {/if}
</Button>
