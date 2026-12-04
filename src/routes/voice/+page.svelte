<script lang="ts">
  import StudioPage from "#lib/components/shared/studio-page.svelte";
  import ExportDialog from "#lib/components/voice/export-dialog.svelte";
  import ImportDialog from "#lib/components/voice/import-dialog.svelte";
  import ProjectHeader from "#lib/components/voice/project-header.svelte";
  import ProjectTransport from "#lib/components/voice/project-transport.svelte";
  import QuickVoice from "#lib/components/voice/quick-voice.svelte";
  import StudioProject from "#lib/components/voice/studio-project.svelte";
  import { onMount, untrack } from "svelte";
  import { jobs } from "#lib/jobs/store.svelte.js";
  import { COPY, MAX_SCRIPT_LENGTH } from "#lib/constants.js";
  import type { SentenceState } from "#lib/projects/types.js";
  import { speakingRate } from "#lib/projects/api.js";
  import {
    countWords,
    formatSpokenLength,
    locateSentences,
    projectSeconds,
    sentenceState,
    spanAt,
    wordAt,
    wordAtOffset,
  } from "#lib/utils.js";
  import { chapters } from "#lib/voice/chapters.svelte.js";
  import { exporter } from "#lib/voice/exporter.svelte.js";
  import { importer } from "#lib/voice/importer.svelte.js";
  import { listening } from "#lib/voice/listening.svelte.js";
  import { playback } from "#lib/voice/playback.svelte.js";
  import { voice } from "#lib/voice/store.svelte.js";
  import { takes } from "#lib/voice/takes.svelte.js";
  import { words } from "#lib/voice/words.svelte.js";

  let dropping = $state(false);
  /** Seconds per character the chosen voice takes, once it has spoken here. */
  let rate = $state<number | null>(null);
  /** A word picked by clicking it, marked on the timeline. */
  let picked = $state<{ startMs: number; endMs: number } | null>(null);

  const sentences = $derived(voice.project?.sentences ?? []);
  const spans = $derived(voice.project?.spans ?? []);
  const ranges = $derived(locateSentences(voice.script, sentences));
  const states = $derived(
    Object.fromEntries(sentences.map((sentence) => [sentence.id, sentenceState(sentence, voice.rendering)])) as Record<
      number,
      SentenceState
    >,
  );
  const playing = $derived(
    playback.sentence ?? (playback.playing ? (spanAt(spans, playback.positionMs)?.id ?? null) : null),
  );
  // The word being said, once the listening check has timed the sentence's words.
  const spoken = $derived.by(() => {
    if (!playback.playing || playing === null) return null;
    const sentence = sentences.find(({ id }) => id === playing);
    const range = ranges.find(({ id }) => id === playing);
    if (!sentence?.words.length || !range) return null;
    const start = playback.sentence === null ? (spans.find(({ id }) => id === playing)?.startMs ?? 0) : 0;
    const word = wordAt(sentence.words, playback.positionMs - start);
    return word ? { from: range.from + word.from, to: range.from + word.to } : null;
  });
  const over = $derived(voice.length > MAX_SCRIPT_LENGTH);
  const alert = $derived(
    importer.error
      ? COPY.voice.importer[importer.error]
      : over
        ? COPY.voice.length.over(MAX_SCRIPT_LENGTH)
        : exporter.error
          ? COPY.voice.exporter.errors[exporter.error]
          : null,
  );
  const wordCount = $derived(countWords(voice.script));
  const lengthLine = $derived(
    voice.script.trim() ? formatSpokenLength(wordCount, projectSeconds(sentences, voice.length, rate, voice.speed)) : "",
  );
  const chapterTitle = $derived(chapters.list.length > 1 ? (chapters.current.title ?? null) : null);

  // The length follows the chosen voice's own pace once it has spoken here.
  $effect(() => {
    const settings = voice.settings;
    void jobs.finished.length;
    if (!settings) return;
    void speakingRate(settings.model, settings.voice)
      .then((value) => (rate = value))
      .catch(() => (rate = null));
  });

  // Scripts save on their own: after a pause in typing, and when the page closes.
  $effect(() => {
    void voice.script;
    void voice.settings;
    voice.scheduleSave();
  });
  // Leaving the studio saves and stops everything playing, takes and versions included.
  onMount(() => () => {
    void voice.save();
    playback.stop();
    takes.close();
  });

  // Another project closes the take list and starts at its first chapter.
  const projectId = $derived(voice.project?.id ?? null);
  $effect(() => {
    const id = projectId;
    untrack(() => {
      takes.close();
      chapters.select(0);
      void words.load(id);
    });
  });

  // Takes made before the check was installed are heard once it is.
  $effect(() => {
    void projectId;
    if (listening.installed) untrack(() => listening.listen());
  });

  function drop(event: DragEvent) {
    event.preventDefault();
    dropping = false;
    const file = event.dataTransfer?.files[0];
    if (file) void importer.read(file);
  }

  function dragOver(event: DragEvent) {
    if (!event.dataTransfer?.types.includes("Files")) return;
    event.preventDefault();
    dropping = true;
  }

  /** The caret moved to a sentence: the playhead follows, to the word clicked once words are timed. */
  function caret(id: number | null, offset: number) {
    voice.leaveSentence();
    if (id !== null && takes.sentence !== null) takes.open(id);
    const span = spans.find((item) => item.id === id);
    picked = null;
    if (!span) return;
    const sentence = sentences.find((item) => item.id === id);
    const range = ranges.find((item) => item.id === id);
    const word = sentence && range && !sentence.outOfDate ? wordAtOffset(sentence.words, offset - range.from) : null;
    playback.clearRange();
    if (word) picked = { startMs: span.startMs + word.startMs, endMs: span.startMs + word.endMs };
    playback.seek(picked?.startMs ?? span.startMs);
  }

  /** Outside a text box, Ctrl+Z undoes the last change to a card or chapter, and Ctrl+Enter plays. */
  function shortcut(event: KeyboardEvent) {
    const target = event.target as HTMLElement | null;
    if (target?.closest("input, textarea, [contenteditable=true], [role=dialog]")) return;
    const mod = event.ctrlKey || event.metaKey;
    if (mod && !event.shiftKey && event.key.toLowerCase() === "z") {
      event.preventDefault();
      void voice.undo();
    } else if (mod && event.key === "Enter") {
      event.preventDefault();
      playback.toggle();
    }
  }
</script>

<svelte:window onkeydown={shortcut} />

<StudioPage id="voice">
  <div
    class="relative flex h-full flex-col gap-4 p-6"
    role="region"
    aria-label={COPY.nav.voice}
    ondragover={dragOver}
    ondragleave={(event) => {
      if (!(event.currentTarget as HTMLElement).contains(event.relatedTarget as Node)) dropping = false;
    }}
    ondrop={drop}
  >
    <ProjectHeader />
    {#if voice.mode === "quick"}
      <QuickVoice length={lengthLine} {alert} />
    {:else}
      <StudioProject {ranges} {states} {playing} {spoken} length={lengthLine} {alert} oncaret={caret} />
    {/if}
    <ProjectTransport selected={[]} word={picked} chapter={chapterTitle} />
    {#if dropping}
      <div
        class="pointer-events-none absolute inset-4 grid place-items-center rounded-2xl border-2 border-dashed border-primary bg-accent/90 text-sm font-medium text-primary"
      >
        {COPY.voice.importer.drop}
      </div>
    {/if}
    <ImportDialog />
    <ExportDialog />
  </div>
</StudioPage>
