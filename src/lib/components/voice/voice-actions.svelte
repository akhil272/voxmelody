<script lang="ts">
  import { Button } from "#lib/components/ui/button/index.js";
  import { COPY } from "#lib/constants.js";
  import { jobs } from "#lib/jobs/store.svelte.js";
  import { formatEstimate } from "#lib/utils.js";
  import { voice } from "#lib/voice/store.svelte.js";

  const copy = COPY.voice;
  const label = $derived({ generate: copy.generate, update: copy.update, upToDate: copy.upToDate }[voice.status]);
  // What Generate needs, or what Update will change.
  const hint = $derived.by(() => {
    if (voice.needs) return copy.needs[voice.needs];
    if (voice.status !== "update" || !voice.project) return null;
    return voice.project.outOfDate > 0 ? copy.outOfDate(voice.project.outOfDate) : copy.rejoin;
  });

  // A finished render teaches the estimate, so it is asked again.
  $effect(() => {
    void jobs.finished.length;
    void voice.refreshEstimate();
  });
</script>

<div class="flex flex-col gap-3">
  <Button disabled={!voice.ready} onclick={() => voice.generate()}>{label}</Button>
  {#if hint}<p class="text-center text-sm text-muted-foreground">{hint}</p>{/if}
  {#if voice.estimate && !hint && voice.status === "generate"}<p class="text-center text-sm text-muted-foreground">{formatEstimate(voice.estimate)}</p>{/if}
  {#if voice.error}
    <p role="alert" class="text-sm text-destructive">{copy.errors[voice.error]}</p>
  {/if}
</div>
