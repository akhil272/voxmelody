<script lang="ts">
  import AudioPlayer from "#lib/components/shared/audio-player.svelte";
  import Field from "#lib/components/shared/field.svelte";
  import { COPY } from "#lib/constants.js";
  import { mix } from "#lib/mix/store.svelte.js";

  const copy = COPY.mix;
</script>

<!-- Mixes again after each change and keeps playing from the same place. -->
<Field label={copy.preview} hint={mix.previewing ? copy.previewing : undefined}>
  {#if mix.preview}
    <AudioPlayer url={mix.preview.url} peaks={mix.preview.peaks} durationMs={mix.preview.durationMs} />
  {:else if mix.previewError}
    <p role="alert" class="text-sm text-destructive">{copy.errors[mix.previewError]}</p>
  {:else}
    <div class="h-12 animate-pulse rounded-md bg-muted" aria-hidden="true"></div>
  {/if}
</Field>
