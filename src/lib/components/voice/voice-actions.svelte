<script lang="ts">
  import CircleCheckIcon from "@lucide/svelte/icons/circle-check";
  import LoaderCircleIcon from "@lucide/svelte/icons/loader-circle";
  import SparklesIcon from "@lucide/svelte/icons/sparkles";
  import { Button } from "#lib/components/ui/button/index.js";
  import { COPY } from "#lib/constants.js";
  import { jobs } from "#lib/jobs/store.svelte.js";
  import { formatEstimate } from "#lib/utils.js";
  import { voice } from "#lib/voice/store.svelte.js";

  interface Props {
    /** Words and spoken length of the script. */
    length: string;
    /** A problem with the script itself, such as a file that couldn't be imported. */
    alert: string | null;
  }

  let { length, alert }: Props = $props();

  const copy = COPY.voice;

  // A finished render teaches the estimate, so it is asked again.
  $effect(() => {
    void jobs.finished.length;
    void voice.refreshEstimate();
  });

  /** Generated once: edits render on their own and this shows their state. */
  const generated = $derived(voice.project?.libraryId !== null && voice.project?.libraryId !== undefined);
  const sentences = $derived(voice.project?.sentences ?? []);
  const waiting = $derived(sentences.filter(({ outOfDate, failed }) => outOfDate && !failed).length);
  const failed = $derived(sentences.filter(({ failed }) => failed).length);
  const total = $derived(Math.max(voice.renderTotal, 1));
  const done = $derived(Math.min(Math.max(voice.renderTotal - waiting + 1, 1), total));
  const hint = $derived(voice.needs ? copy.needs[voice.needs] : null);
  const problem = $derived(alert ?? (voice.error ? copy.errors[voice.error] : null));
</script>

<!-- The script's one status line: its length, then what its audio needs and the action for it. -->
<div class="flex min-h-9 shrink-0 items-center justify-between gap-4 text-xs tabular-nums">
  <span class="truncate text-muted-foreground">{length}</span>
  <div class="flex shrink-0 items-center gap-2" aria-live="polite">
    {#if problem}<span role="alert" class="text-destructive">{problem}</span>{/if}
    {#if voice.rendering}
      <span class="flex items-center gap-1.5 text-muted-foreground">
        <LoaderCircleIcon class="size-3.5 animate-spin text-primary" />
        <!-- A render queued behind another one says so, rather than looking stuck at the start. -->
        {voice.job?.state === "waiting" ? copy.waiting : copy.rendering(done, total)}
      </span>
      <Button variant="outline" size="sm" onclick={() => voice.cancelRender()}>{copy.cancel}</Button>
    {:else if !generated}
      {#if hint}
        <span class="text-muted-foreground">{hint}</span>
      {:else if voice.estimate}
        <span class="text-muted-foreground">{formatEstimate(voice.estimate)}</span>
      {/if}
      <Button size="sm" disabled={!voice.ready} onclick={() => voice.generate()}>
        <SparklesIcon />
        {copy.generate}
      </Button>
    {:else if voice.pendingAll}
      <span class="text-muted-foreground">{copy.newVoice(waiting)}</span>
      <Button size="sm" onclick={() => voice.updateAll()}>{copy.updateAll}</Button>
    {:else if failed > 0}
      <span class="text-destructive">{copy.failed(failed)}</span>
      <Button variant="outline" size="sm" onclick={() => voice.retry()}>{copy.retry}</Button>
    {:else if waiting > 0 || voice.project?.renderOutOfDate}
      <span class="text-muted-foreground">{waiting > 0 ? copy.outOfDate(waiting) : copy.rejoin}</span>
      <Button variant="outline" size="sm" onclick={() => voice.update()}>{copy.update}</Button>
    {:else}
      <span class="flex items-center gap-1.5 text-muted-foreground">
        <CircleCheckIcon class="size-3.5 text-success" />
        {copy.upToDate}
      </span>
    {/if}
  </div>
</div>
