<script lang="ts">
  import RenderBar from "#lib/components/activity/render-bar.svelte";
  import StudioPage from "#lib/components/shared/studio-page.svelte";
  import ProjectHeader from "#lib/components/voice/project-header.svelte";
  import ProjectTransport from "#lib/components/voice/project-transport.svelte";
  import ScriptEditor from "#lib/components/voice/script-editor.svelte";
  import SelectionToolbar from "#lib/components/voice/selection-toolbar.svelte";
  import TakesPanel from "#lib/components/voice/takes-panel.svelte";
  import VoiceControls from "#lib/components/voice/voice-controls.svelte";
  import { onMount, untrack } from "svelte";
  import { COPY, MAX_SCRIPT_LENGTH } from "#lib/constants.js";
  import type { SentenceState } from "#lib/projects/types.js";
  import { cn, locateSentences, sentenceState, spanAt } from "#lib/utils.js";
  import { playback } from "#lib/voice/playback.svelte.js";
  import { voice } from "#lib/voice/store.svelte.js";
  import { takes } from "#lib/voice/takes.svelte.js";

  let selected = $state<number[]>([]);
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
    void projectId;
    untrack(() => takes.close());
  });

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
      <div class="relative flex min-h-0 flex-1 flex-col gap-2">
        <ScriptEditor
          bind:value={voice.script}
          label={COPY.voice.script}
          placeholder={COPY.home.voicePlaceholder}
          document={voice.project?.id ?? "new"}
          {ranges}
          {states}
          {counts}
          {playing}
          oninput={() => voice.clearError()}
          oncaret={caret}
          onselect={(ids: number[], at: { left: number; top: number } | null) => {
            selected = ids;
            anchor = at;
          }}
          onplay={(ids: number[]) => voice.playSentences(ids)}
          onplayshortcut={() => (selected.length > 0 ? voice.playSentences(selected) : playback.toggle())}
          ontakes={(id: number) => takes.open(id)}
        />
        {#if anchor && selected.length > 0 && voice.project}
          <SelectionToolbar ids={selected} {anchor} />
        {/if}
        <p class={cn("text-right text-xs tabular-nums", over ? "text-destructive" : "text-muted-foreground")}>
          {COPY.editor.count(voice.length, MAX_SCRIPT_LENGTH)}
        </p>
      </div>
      {#if takes.sentence !== null}<TakesPanel />{:else}<VoiceControls />{/if}
    </div>
    <ProjectTransport {selected} />
    <RenderBar job={voice.job} label={COPY.voice.generating} />
  </div>
</StudioPage>
