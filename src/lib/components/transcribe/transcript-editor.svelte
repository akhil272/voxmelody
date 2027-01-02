<script lang="ts">
  import CaptionsIcon from "@lucide/svelte/icons/captions";
  import LoaderCircleIcon from "@lucide/svelte/icons/loader-circle";
  import { tick } from "svelte";
  import LanguageDownload from "#lib/components/transcribe/language-download.svelte";
  import TranscriptRow from "#lib/components/transcribe/transcript-row.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Card } from "#lib/components/ui/card/index.js";
  import { COPY, FILE_PROBLEMS } from "#lib/constants.js";
  import { models } from "#lib/models/store.svelte.js";
  import { transcribe } from "#lib/transcribe/store.svelte.js";
  import { followEnd, languageLabel, packFor, placeCaret } from "#lib/utils.js";

  const copy = COPY.transcribe;
  let list = $state<HTMLElement | null>(null);
  const transcript = $derived(transcribe.current);
  const problem = $derived(transcribe.error ?? transcript?.error ?? null);
  /** The language whose files are missing: the one chosen since, or the one that was heard. */
  const language = $derived(transcribe.language || transcript?.language || transcript?.settings.language || "");
  const heard = $derived(language === transcript?.language);
  const pack = $derived(problem === "language" ? packFor(transcribe.packs, language) : undefined);

  // The caret goes to its next line once that line is there.
  $effect(() => {
    const { caret } = transcribe;
    if (!caret) return;
    transcribe.caret = null;
    void tick().then(() => {
      const box = list?.querySelector<HTMLElement>(`[data-line="${caret.line}"]`);
      if (box) placeCaret(box, caret.offset);
    });
  });

  // The line being said stays in view, unless someone is typing.
  $effect(() => {
    const { spoken } = transcribe;
    if (spoken === null || !transcribe.playing || list?.contains(document.activeElement)) return;
    list?.querySelector(`[data-line="${spoken}"]`)?.scrollIntoView({ block: "nearest" });
  });
</script>

<Card class="min-h-0 min-w-0 flex-1 gap-0 p-0">
  {#if transcribe.lines.length > 0}
    {#if problem}
      <p role="alert" class="border-b px-6 py-2.5 text-sm text-destructive">{copy.errors[problem]}</p>
    {/if}
    <ul
      bind:this={list}
      class="flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto py-5 pr-6 pl-3 [scrollbar-width:thin]"
      aria-label={copy.editor}
      aria-busy={transcribe.busy}
    >
      {#each transcribe.lines as line, index (line.id)}
        <TranscriptRow
          {line}
          first={index === 0}
          active={transcribe.spoken === line.id}
          editable={!transcribe.busy}
          language={transcript?.language ?? ""}
          onplay={() => transcribe.play(line)}
          ontype={(text: string) => transcribe.type(line.id, text)}
          onsplit={(before: string, after: string) => void transcribe.split(line.id, before, after)}
          onmerge={(next: boolean) => {
            const joined = next ? transcribe.lines[index + 1] : line;
            if (joined) void transcribe.merge(joined.id);
          }}
          onstep={(by: -1 | 1) => transcribe.step(line.id, by)}
          onleave={() => void transcribe.flush()}
        />
      {/each}
    </ul>
  {:else if transcribe.busy}
    {#if transcribe.written}
      <div class="min-h-0 flex-1 overflow-y-auto px-8 py-6 [scrollbar-width:thin]" {@attach followEnd} aria-busy="true">
        <p class="leading-relaxed whitespace-pre-wrap select-text" dir="auto">{transcribe.written}</p>
      </div>
    {:else}
      <div class="flex flex-1 items-center justify-center gap-2.5 text-sm text-muted-foreground" role="status">
        <LoaderCircleIcon class="size-4 animate-spin text-primary" />
        {transcript?.durationMs ? copy.writing : copy.reading}
      </div>
    {/if}
  {:else}
    <div class="flex flex-1 flex-col items-center justify-center gap-4 p-8 text-center">
      <span class="grid size-14 place-items-center rounded-full bg-accent text-primary"><CaptionsIcon class="size-6" /></span>
      {#if pack}
        <div role="alert">
          {#if models.isInstalled(pack.id)}
            <h2 class="text-lg font-semibold">{copy.readyLanguage(languageLabel(language))}</h2>
          {:else}
            <h2 class="text-lg font-semibold">{(heard ? copy.heardLanguage : copy.needLanguage)(languageLabel(language))}</h2>
            <p class="mt-1 text-sm text-muted-foreground">{heard ? copy.getLanguage(languageLabel(language)) : copy.needLanguageHint}</p>
          {/if}
        </div>
        {#if models.isInstalled(pack.id)}
          <Button onclick={() => transcribe.again()}>{copy.start}</Button>
        {:else}
          <div class="w-full max-w-sm">
            <LanguageDownload {pack} name={languageLabel(language)} onget={() => void transcribe.getLanguage(pack.id)} />
          </div>
        {/if}
      {:else}
        <div role={problem ? "alert" : undefined}>
          <h2 class="text-lg font-semibold">{copy.empty}</h2>
          <p class="mt-1 text-sm text-muted-foreground">{problem ? copy.errors[problem] : copy.emptyHint}</p>
        </div>
        {#if problem && FILE_PROBLEMS.includes(problem)}
          <Button onclick={() => transcribe.chooseInstead()}>{copy.choose}</Button>
        {:else}
          <Button onclick={() => transcribe.again()}>{problem ? copy.retry : copy.start}</Button>
        {/if}
      {/if}
    </div>
  {/if}
</Card>
