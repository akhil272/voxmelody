<script lang="ts">
  import StudioPage from "#lib/components/shared/studio-page.svelte";
  import ProjectHeader from "#lib/components/voice/project-header.svelte";
  import ProjectTransport from "#lib/components/voice/project-transport.svelte";
  import ScriptEditor from "#lib/components/voice/script-editor.svelte";
  import SentenceBar from "#lib/components/voice/sentence-bar.svelte";
  import VoiceActions from "#lib/components/voice/voice-actions.svelte";
  import TakesPanel from "#lib/components/voice/takes-panel.svelte";
  import ImportButton from "#lib/components/voice/import-button.svelte";
  import ImportDialog from "#lib/components/voice/import-dialog.svelte";
  import ExportDialog from "#lib/components/voice/export-dialog.svelte";
  import DialogueBar from "#lib/components/voice/dialogue-bar.svelte";
  import ChapterList from "#lib/components/voice/chapter-list.svelte";
  import ListeningBar from "#lib/components/voice/listening-bar.svelte";
  import SpeakerMenu from "#lib/components/voice/speaker-menu.svelte";
  import VoiceControls from "#lib/components/voice/voice-controls.svelte";
  import { onMount, untrack } from "svelte";
  import { jobs } from "#lib/jobs/store.svelte.js";
  import { COPY, MAX_SCRIPT_LENGTH, NEW_DOCUMENT } from "#lib/constants.js";
  import type { SentenceState } from "#lib/projects/types.js";
  import {
    countWords,
    formatSpokenLength,
    locateSentences,
    projectSeconds,
    sentenceState,
    spanAt,
    chapterAt,
    chapterRows,
    sentenceDeliveries,
    sentenceFlags,
    speakerTags,
    wordAt,
    wordAtOffset,
  } from "#lib/utils.js";
  import { speakingRate } from "#lib/projects/api.js";
  import { exporter } from "#lib/voice/exporter.svelte.js";
  import { listening } from "#lib/voice/listening.svelte.js";
  import { importer } from "#lib/voice/importer.svelte.js";
  import { speakers } from "#lib/voice/speakers.svelte.js";
  import { words } from "#lib/voice/words.svelte.js";
  import { playback } from "#lib/voice/playback.svelte.js";
  import { voice } from "#lib/voice/store.svelte.js";
  import { takes } from "#lib/voice/takes.svelte.js";

  let selected = $state<number[]>([]);
  let selectedText = $state("");
  /** The sentence the caret is in, which the sentence bar acts on when nothing is selected. */
  let caretId = $state<number | null>(null);
  let dropping = $state(false);
  /** Seconds per character the chosen voice takes, once it has spoken here. */
  let rate = $state<number | null>(null);
  /** The speaker list opened from a paragraph's tag. */
  let speakerMenu = $state<{ sentence: number; anchor: { left: number; top: number } } | null>(null);
  const tags = $derived(speakerTags(voice.project));

  const sentences = $derived(voice.project?.sentences ?? []);
  const deliveries = $derived(sentenceDeliveries(sentences));
  const flags = $derived(sentenceFlags(sentences));
  /** A word picked by clicking it, marked on the timeline. */
  let picked = $state<{ startMs: number; endMs: number } | null>(null);
  const spans = $derived(voice.project?.spans ?? []);
  const ranges = $derived(locateSentences(voice.script, sentences));
  const states = $derived(
    Object.fromEntries(sentences.map((sentence) => [sentence.id, sentenceState(sentence, voice.rendering)])) as Record<
      number,
      SentenceState
    >,
  );
  // Projects with two or more headings show a chapter list.
  const chapters = $derived(chapterRows(sentences, voice.project?.chapters ?? [], states));
  const currentChapter = $derived(chapterAt(chapters, spans, playback.positionMs));
  let jump = $state<{ at: number; token: number } | null>(null);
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
  const generated = $derived(voice.project?.libraryId !== null && voice.project?.libraryId !== undefined);
  const targets = $derived(selected.length > 0 ? selected : caretId !== null ? [caretId] : []);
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
  const lengthLine = $derived(formatSpokenLength(wordCount, projectSeconds(sentences, voice.length, rate, voice.speed)));

  // The length follows the chosen voice's own pace once it has spoken here.
  $effect(() => {
    const settings = voice.settings;
    void jobs.finished.length;
    if (!settings) return;
    void speakingRate(settings.model, settings.voice)
      .then((value) => (rate = value))
      .catch(() => (rate = null));
  });
  const counts = $derived(Object.fromEntries(sentences.map(({ id, takeCount }) => [id, takeCount])));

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

  // Another project closes the take list.
  const projectId = $derived(voice.project?.id ?? null);
  $effect(() => {
    const id = projectId;
    untrack(() => {
      takes.close();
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

  /** Clicking into a sentence moves the playhead to it, or to the word clicked once words are timed. */
  function caret(id: number | null, offset: number) {
    caretId = id;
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
</script>

<StudioPage id="voice">
  <div class="flex h-full flex-col gap-4 p-6">
    <ProjectHeader />
    <DialogueBar />
    <ListeningBar />
    <div class="flex min-h-0 flex-1 gap-4">
      {#if chapters.length > 1}
        <ChapterList
          rows={chapters}
          current={currentChapter}
          onjump={(id: number) => {
            const range = ranges.find((item) => item.id === id);
            if (range) jump = { at: range.from, token: (jump?.token ?? 0) + 1 };
          }}
        />
      {/if}
      <div class="flex min-h-0 min-w-0 flex-1 flex-col gap-1.5">
        <div
          class="relative flex min-h-0 flex-1 flex-col overflow-hidden rounded-xl border bg-card"
          role="region"
          aria-label={COPY.voice.script}
          ondragover={dragOver}
          ondragleave={() => (dropping = false)}
          ondrop={drop}
        >
          {#if generated}<SentenceBar ids={targets} text={selectedText} />{/if}
          <div class="relative min-h-0 flex-1">
            <ScriptEditor
              bind:value={voice.script}
              label={COPY.voice.script}
              placeholder={COPY.voice.placeholders[voice.start]}
              document={voice.project?.id ?? NEW_DOCUMENT}
              {ranges}
              {states}
              {counts}
              words={words.effective}
              {playing}
              oninput={() => voice.clearError()}
              oncaret={caret}
              onselect={(ids: number[], text: string) => {
                selected = ids;
                exporter.selection = ids;
                selectedText = text;
              }}
              onplay={(ids: number[]) => voice.playSentences(ids)}
              onplayshortcut={() => (selected.length > 0 ? voice.playSentences(selected) : playback.toggle())}
              ontakes={(id: number) => takes.open(id)}
              speakers={tags}
              {deliveries}
              {flags}
              {spoken}
              {jump}
              onspeaker={(sentence: number, at: { left: number; top: number }) => (speakerMenu = { sentence, anchor: at })}
              onnextspeaker={(id: number) => void speakers.next(id)}
            />
            {#if speakerMenu}
              <SpeakerMenu sentence={speakerMenu.sentence} anchor={speakerMenu.anchor} onclose={() => (speakerMenu = null)} />
            {/if}
            {#if !voice.script}
              <!-- The empty editor says what to write for the kind of project, and offers a file. -->
              <div class="pointer-events-none absolute inset-x-0 top-28 flex flex-col items-center gap-3 px-8 text-center">
                <p class="max-w-sm text-sm text-muted-foreground">{COPY.voice.empty[voice.start]}</p>
                <div class="pointer-events-auto"><ImportButton /></div>
              </div>
            {/if}
          </div>
          {#if dropping}
            <div
              class="pointer-events-none absolute inset-2 grid place-items-center rounded-xl border-2 border-dashed border-primary bg-primary/5 text-sm font-medium text-primary"
            >
              {COPY.voice.importer.drop}
            </div>
          {/if}
        </div>
        <VoiceActions length={voice.script.trim() ? lengthLine : ""} {alert} />
      </div>
      {#if takes.sentence !== null}
        <TakesPanel />
      {:else}
        <VoiceControls />
      {/if}
    </div>
    <ProjectTransport {selected} word={picked} chapter={chapters.length > 1 ? (currentChapter?.title ?? null) : null} />
    <ImportDialog />
    <ExportDialog />
  </div>
</StudioPage>
