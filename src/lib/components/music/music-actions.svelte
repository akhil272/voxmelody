<script lang="ts">
  import { Button } from "#lib/components/ui/button/index.js";
  import { COPY } from "#lib/constants.js";
  import { jobs } from "#lib/jobs/store.svelte.js";
  import { music } from "#lib/music/store.svelte.js";
  import { formatEstimate } from "#lib/utils.js";

  const copy = COPY.music;

  // A finished render teaches the estimate, so it is asked again.
  $effect(() => {
    void jobs.finished.length;
    void music.refreshEstimate();
  });
</script>

<div class="flex flex-col gap-3">
  <Button variant="secondary" disabled={!music.ready} onclick={() => music.generate()}>{copy.generate}</Button>
  {#if music.estimate}<p class="text-center text-sm text-muted-foreground">{formatEstimate(music.estimate)}</p>{/if}
  {#if music.error}
    <p role="alert" class="text-sm text-destructive">{copy.errors[music.error]}</p>
  {:else if !music.model}
    <p class="text-sm text-muted-foreground">{copy.unavailable[music.mode]}</p>
  {/if}
</div>
