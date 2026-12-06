<script lang="ts">
  import CheckList from "#lib/components/voice/check-list.svelte";
  import WordsList from "#lib/components/voice/words-list.svelte";
  import { Dialog } from "#lib/components/ui/dialog/index.js";
  import { COPY } from "#lib/constants.js";
  import { inspector } from "#lib/voice/inspector.svelte.js";

  const panel = COPY.voice.panel;
</script>

<!-- Pronunciation and the listening check open over the studio, only when asked for. -->
<Dialog
  bind:open={() => inspector.review !== null, (open: boolean) => !open && (inspector.review = null)}
  title={inspector.review === "check" ? panel.check : panel.pronunciation}
  close={COPY.dialog.close}
>
  <div class="max-h-[60vh] overflow-y-auto [scrollbar-width:thin]">
    {#if inspector.review === "check"}
      <CheckList />
    {:else if inspector.review === "words"}
      <WordsList />
    {/if}
  </div>
</Dialog>
