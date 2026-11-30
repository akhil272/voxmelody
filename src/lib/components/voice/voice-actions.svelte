<script lang="ts">
  import CheckIcon from "@lucide/svelte/icons/check";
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

  /** Generated once: edits render on their own and the panel shows their state instead of a button. */
  const generated = $derived(voice.project?.libraryId !== null && voice.project?.libraryId !== undefined);
  const sentences = $derived(voice.project?.sentences ?? []);
  const waiting = $derived(sentences.filter(({ outOfDate, failed }) => outOfDate && !failed).length);
  const failed = $derived(sentences.filter(({ failed }) => failed).length);
  const done = $derived(Math.min(Math.max(voice.renderTotal - waiting + 1, 1), Math.max(voice.renderTotal, 1)));
  const hint = $derived(voice.needs ? copy.needs[voice.needs] : null);
</script>

<div class="flex flex-col gap-3">
  {#if !generated}
    <Button disabled={!voice.ready || voice.rendering} onclick={() => voice.generate()}>{copy.generate}</Button>
    {#if hint}<p class="text-center text-sm text-muted-foreground">{hint}</p>{/if}
    {#if voice.estimate && !hint}
      <p class="text-center text-sm text-muted-foreground">{formatEstimate(voice.estimate)}</p>
    {/if}
  {:else}
    <div class="flex min-h-10 items-center justify-between gap-2 text-sm" aria-live="polite">
      {#if voice.rendering}
        <span class="text-muted-foreground tabular-nums">{copy.rendering(done, Math.max(voice.renderTotal, 1))}</span>
        <Button variant="outline" size="sm" onclick={() => voice.cancelRender()}>{copy.cancel}</Button>
      {:else if voice.pendingAll}
        <span class="text-muted-foreground">{copy.newVoice(waiting)}</span>
        <Button size="sm" onclick={() => voice.updateAll()}>{copy.updateAll}</Button>
      {:else if failed > 0}
        <span class="text-destructive">{copy.failed(failed)}</span>
        <Button variant="outline" size="sm" onclick={() => voice.retry()}>{copy.retry}</Button>
      {:else if waiting > 0 || voice.project?.renderOutOfDate}
        <span class="text-muted-foreground">{waiting > 0 ? copy.outOfDate(waiting) : copy.rejoin}</span>
      {:else}
        <span class="flex items-center gap-1.5 text-muted-foreground"><CheckIcon class="size-4 text-primary" />{copy.upToDate}</span>
      {/if}
    </div>
  {/if}
  {#if voice.error}
    <p role="alert" class="text-sm text-destructive">{copy.errors[voice.error]}</p>
  {/if}
</div>
