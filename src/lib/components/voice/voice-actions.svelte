<script lang="ts">
  import { Button } from "#lib/components/ui/button/index.js";
  import { COPY } from "#lib/constants.js";
  import { jobs } from "#lib/jobs/store.svelte.js";
  import { formatEstimate } from "#lib/utils.js";
  import { voice } from "#lib/voice/store.svelte.js";

  const copy = COPY.voice;

  // A finished render teaches the estimate, so it is asked again.
  $effect(() => {
    void jobs.finished.length;
    void voice.refreshEstimate();
  });
</script>

<div class="flex flex-col gap-3">
  <Button disabled={!voice.ready} onclick={() => voice.generate()}>{copy.generate}</Button>
  {#if voice.needs}<p class="text-center text-sm text-muted-foreground">{copy.needs[voice.needs]}</p>{/if}
  {#if voice.estimate && !voice.needs}<p class="text-center text-sm text-muted-foreground">{formatEstimate(voice.estimate)}</p>{/if}
  {#if voice.error}
    <p role="alert" class="text-sm text-destructive">{copy.errors[voice.error]}</p>
  {/if}
</div>
