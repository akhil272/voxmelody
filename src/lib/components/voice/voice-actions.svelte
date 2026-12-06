<script lang="ts">
  import CircleCheckIcon from "@lucide/svelte/icons/circle-check";
  import LoaderCircleIcon from "@lucide/svelte/icons/loader-circle";
  import AudioLinesIcon from "@lucide/svelte/icons/audio-lines";
  import OptionSelect from "#lib/components/shared/option-select.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { COPY, MAX_TAKE_SENTENCES } from "#lib/constants.js";
  import { jobs } from "#lib/jobs/store.svelte.js";
  import { formatEstimate } from "#lib/utils.js";
  import { voice } from "#lib/voice/store.svelte.js";

  interface Props {
    /** A problem with the script itself, such as a file that couldn't be imported. */
    alert: string | null;
    /** Sentences selected in the script, which can be generated on their own once the script has audio. */
    selection: number[];
  }

  let { alert, selection }: Props = $props();
  let scope = $state<"whole" | "selection">("whole");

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
  /** Only voices that read differently each time can make another take. */
  const retakes = $derived(sentences.filter(({ id, newTake }) => newTake && selection.includes(id)).map(({ id }) => id));
  const scopes = $derived([
    { value: "whole", label: copy.scopes.whole },
    ...(generated && selection.length > 0 ? [{ value: "selection", label: copy.scopes.selection(selection.length) }] : []),
  ]);
  const tooMany = $derived(retakes.length > MAX_TAKE_SENTENCES);
  const chosen = $derived(scopes.some(({ value }) => value === scope) ? scope : "whole");
</script>

<!-- The foot of the script: what to generate, then what its audio needs and the action for it. -->
<div class="flex min-h-16 shrink-0 flex-wrap items-center justify-between gap-x-4 gap-y-2 border-t px-5 py-3 text-xs tabular-nums">
  <span class="flex items-center gap-2 font-medium text-muted-foreground">
    {copy.generateFor}
    <OptionSelect
      label={copy.generateFor}
      size="sm"
      class="w-48 text-foreground"
      value={chosen}
      options={scopes}
      disabled={voice.rendering}
      onchange={(value: string) => (scope = value as "whole" | "selection")}
    />
  </span>
  <div class="ml-auto flex shrink-0 items-center gap-2" aria-live="polite">
    {#if problem}<span role="alert" class="text-destructive">{problem}</span>{/if}
    {#if voice.rendering}
      <span class="flex items-center gap-1.5 text-muted-foreground">
        <LoaderCircleIcon class="size-3.5 animate-spin text-primary" />
        <!-- A render queued behind another one says so, rather than looking stuck at the start. -->
        {voice.job?.state === "waiting" ? copy.waiting : copy.rendering(done, total)}
      </span>
      <Button variant="outline" size="sm" onclick={() => voice.cancelRender()}>{copy.cancel}</Button>
    {:else if chosen === "selection"}
      <!-- The new take covers only sentences whose voice reads differently each time. -->
      {#if retakes.length === 0}
        <span class="text-muted-foreground">{copy.takes.oneReading}</span>
      {:else if tooMany}
        <span class="text-muted-foreground">{copy.tooMany(MAX_TAKE_SENTENCES)}</span>
      {:else}
        <span class="text-muted-foreground">{copy.eligible(retakes.length, selection.length)}</span>
      {/if}
      <Button disabled={retakes.length === 0 || tooMany} onclick={() => voice.newTakes(retakes, 1)}>
        <AudioLinesIcon />
        {copy.newTake}
      </Button>
    {:else if !generated}
      {#if hint}
        <span class="text-muted-foreground">{hint}</span>
      {:else if voice.estimate}
        <span class="text-muted-foreground">{formatEstimate(voice.estimate)}</span>
      {/if}
      <Button disabled={!voice.ready} onclick={() => voice.generate()}>
        <AudioLinesIcon />
        {copy.generate}
      </Button>
    {:else if voice.pendingAll}
      <span class="text-muted-foreground">{copy.newVoice(waiting)}</span>
      <Button onclick={() => voice.updateAll()}>{copy.updateAll}</Button>
    {:else if failed > 0}
      <span class="text-destructive">{copy.failed(failed)}</span>
      <Button variant="outline" size="sm" onclick={() => voice.retry()}>{copy.retry}</Button>
    {:else if waiting > 0 || voice.project?.renderOutOfDate}
      <span class="text-muted-foreground">{waiting > 0 ? copy.outOfDate(waiting) : copy.rejoin}</span>
      <Button onclick={() => voice.update()}>
        <AudioLinesIcon />
        {copy.update}
      </Button>
    {:else}
      <span class="flex items-center gap-1.5 text-muted-foreground">
        <CircleCheckIcon class="size-3.5 text-success" />
        {copy.upToDate}
      </span>
    {/if}
  </div>
</div>
