<script lang="ts">
  import PlayIcon from "@lucide/svelte/icons/play";
  import { Button } from "#lib/components/ui/button/index.js";
  import { COPY } from "#lib/constants.js";
  import { voice } from "#lib/voice/store.svelte.js";

  const copy = COPY.voice;
</script>

<div class="flex flex-col gap-3">
  <Button variant="outline" disabled={!voice.ready || voice.previewing} onclick={() => voice.playPreview()}>
    <PlayIcon />
    {voice.previewing ? copy.previewing : copy.preview}
  </Button>
  <Button disabled={!voice.ready} onclick={() => voice.generate()}>{copy.generate}</Button>
  {#if voice.error}
    <p role="alert" class="text-sm text-destructive">{copy.errors[voice.error]}</p>
  {/if}
</div>
