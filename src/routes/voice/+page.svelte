<script lang="ts">
  import RenderBar from "#lib/components/activity/render-bar.svelte";
  import StudioPage from "#lib/components/shared/studio-page.svelte";
  import ProjectHeader from "#lib/components/voice/project-header.svelte";
  import ProjectTransport from "#lib/components/voice/project-transport.svelte";
  import ScriptEditor from "#lib/components/voice/script-editor.svelte";
  import SelectionToolbar from "#lib/components/voice/selection-toolbar.svelte";
  import TakesPanel from "#lib/components/voice/takes-panel.svelte";
  import ImportButton from "#lib/components/voice/import-button.svelte";
  import ImportDialog from "#lib/components/voice/import-dialog.svelte";
  import ExportDialog from "#lib/components/voice/export-dialog.svelte";
  import VoiceControls from "#lib/components/voice/voice-controls.svelte";
  import { onMount, untrack } from "svelte";
  import { jobs } from "#lib/jobs/store.svelte.js";
  import { COPY, MAX_SCRIPT_LENGTH } from "#lib/constants.js";
  import type { SentenceState } from "#lib/projects/types.js";
  import { countWords, formatSpokenLength, locateSentences, projectSeconds, sentenceState, spanAt } from "#lib/utils.js";
  import { speakingRate } from "#lib/projects/api.js";
  import { exporter } from "#lib/voice/exporter.svelte.js";
  import { importer } from "#lib/voice/importer.svelte.js";
  import { words } from "#lib/voice/words.svelte.js";
  import { playback } from "#lib/voice/playback.svelte.js";
  import { voice } from "#lib/voice/store.svelte.js";
  import { takes } from "#lib/voice/takes.svelte.js";

  let selected = $state<number[]>([]);
  let selectedText = $state("");
  let dropping = $state(false);
  /** Seconds per character the chosen voice takes, once it has spoken here. */
  let rate = $state<number | null>(null);
  let anchor = $state<{ left: number; top: number } | null>(null);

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
  const over = $derived(voice.length > MAX_SCRIPT_LENGTH);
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
  onMount(() => () => {
    void voice.save();
    playback.pause();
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

  /** Clicking into a sentence moves the playhead to it, or jumps there while playing. */
  function caret(id: number | null) {
    voice.leaveSentence();
    if (id !== null && takes.sentence !== null) takes.open(id);
    const span = spans.find((item) => item.id === id);
    if (!span) return;
    playback.clearRange();
    playback.seek(span.startMs);
  }
</script>

<StudioPage id="voice">
  <div class="flex h-full flex-col gap-5 p-8">
    <ProjectHeader />
    <div class="flex min-h-0 flex-1 gap-5">
      <div
        class="relative flex min-h-0 flex-1 flex-col gap-2"
        role="region"
        aria-label={COPY.voice.script}
        ondragover={dragOver}
        ondragleave={() => (dropping = false)}
        ondrop={drop}
      >
        <ScriptEditor
          bind:value={voice.script}
          label={COPY.voice.script}
          placeholder={COPY.home.voicePlaceholder}
          document={voice.project?.id ?? "new"}
          {ranges}
          {states}
          {counts}
          words={words.effective}
          {playing}
          oninput={() => voice.clearError()}
          oncaret={caret}
          onselect={(ids: number[], at: { left: number; top: number } | null, text: string) => {
            selected = ids;
            exporter.selection = ids;
            anchor = at;
            selectedText = text;
          }}
          onplay={(ids: number[]) => voice.playSentences(ids)}
          onplayshortcut={() => (selected.length > 0 ? voice.playSentences(selected) : playback.toggle())}
          ontakes={(id: number) => takes.open(id)}
        />
        {#if anchor && selected.length > 0 && voice.project}
          <SelectionToolbar ids={selected} {anchor} text={selectedText} />
        {/if}
        {#if !voice.script}
          <!-- The empty editor offers a file as well as typing. -->
          <div class="pointer-events-none absolute inset-x-0 top-24 flex flex-col items-center gap-3 px-8 text-center">
            <p class="text-sm text-muted-foreground">{COPY.voice.importer.empty}</p>
            <div class="pointer-events-auto"><ImportButton /></div>
          </div>
        {/if}
        {#if dropping}
          <div
            class="pointer-events-none absolute inset-0 bottom-6 grid place-items-center rounded-xl border-2 border-dashed border-primary bg-primary/5 text-sm font-medium text-primary"
          >
            {COPY.voice.importer.drop}
          </div>
        {/if}
        <div class="flex items-center justify-between gap-4 text-xs tabular-nums">
          <span class="text-muted-foreground">{voice.script.trim() ? lengthLine : ""}</span>
          {#if importer.error}
            <span role="alert" class="text-destructive">{COPY.voice.importer[importer.error]}</span>
          {:else if over}
            <span role="alert" class="text-destructive">{COPY.voice.length.over(MAX_SCRIPT_LENGTH)}</span>
          {/if}
        </div>
      </div>
      {#if takes.sentence !== null}<TakesPanel />{:else}<VoiceControls />{/if}
    </div>
    <ProjectTransport {selected} />
    <RenderBar job={voice.job} label={COPY.voice.generating} />
    <ImportDialog />
    <ExportDialog />
  </div>
</StudioPage>
