<script lang="ts">
  import { defaultKeymap, history, historyKeymap, isolateHistory } from "@codemirror/commands";
  import { EditorState } from "@codemirror/state";
  import { EditorView, keymap, placeholder as hint } from "@codemirror/view";
  import { onMount } from "svelte";
  import { COPY, NEW_DOCUMENT, NEXT_SPEAKER_SHORTCUT, PLAY_SHORTCUT } from "#lib/constants.js";
  import type { SentenceRange, SentenceState } from "#lib/projects/types.js";
  import {
    countsField,
    editorTheme,
    playingField,
    rangesField,
    sentenceAt,
    sentenceGutter,
    sentencesBetween,
    setCounts,
    setPlaying,
    setWords,
    setRanges,
    deliveriesField,
    flagsField,
    setDeliveries,
    setFlags,
    setSpoken,
    spokenField,
    setSpeakers,
    setStates,
    speakerGutter,
    speakersField,
    statesField,
    textChange,
    wordMarks,
  } from "#lib/utils.js";
  import type { SpeakerTag } from "#lib/utils.js";
  import type { Rule } from "#lib/projects/types.js";

  interface Props {
    value: string;
    label: string;
    placeholder: string;
    /** Changes when another project opens, which starts a fresh undo history; `NEW_DOCUMENT` before the first save. */
    document: string;
    ranges: SentenceRange[];
    states: Record<number, SentenceState>;
    /** How many takes each sentence has; more than one shows a count that opens them. */
    counts: Record<number, number>;
    /** Words said another way, underlined where they appear. */
    words: Rule[];
    /** The sentence being spoken, highlighted while it plays. */
    playing: number | null;
    /** Speaker tags for sentences that start a paragraph; empty for a single voice. */
    speakers: Record<number, SpeakerTag>;
    /** Each sentence with its own delivery, as its label. */
    deliveries: Record<number, string>;
    /** Sentences the listening check flagged. */
    flags: number[];
    /** The word being spoken, as a range of the script; null between words. */
    spoken: { from: number; to: number } | null;
    /** A place to move the caret to and show at the top, such as a chapter picked in the list. */
    jump?: { at: number; token: number } | null;
    oninput: () => void;
    /** The caret moved: the sentence it is in, and where in the script. */
    oncaret: (id: number | null, offset: number) => void;
    /** The selection changed: the sentences it touches and its text; empty when nothing is selected. */
    onselect: (ids: number[], text: string) => void;
    onplay: (ids: number[]) => void;
    onplayshortcut: () => void;
    ontakes: (id: number) => void;
    /** A speaker tag was clicked, with where to show the speaker list. */
    onspeaker: (id: number, anchor: { left: number; top: number }) => void;
    /** The next-speaker shortcut, for the sentence at the caret. */
    onnextspeaker: (id: number) => void;
  }

  let {
    value = $bindable(),
    label,
    placeholder,
    document: documentId,
    ranges,
    states,
    counts,
    words,
    playing,
    speakers,
    deliveries,
    flags,
    spoken,
    jump = null,
    oninput,
    oncaret,
    onselect,
    onplay,
    onplayshortcut,
    ontakes,
    onspeaker,
    onnextspeaker,
  }: Props = $props();

  const copy = COPY.voice.editor;
  let host = $state<HTMLDivElement | null>(null);
  let view: EditorView | null = null;
  let caret: number | null = null;
  let caretAt = -1;
  let loaded = "";

  function emitSelection(update: EditorView) {
    const { from, to, head } = update.state.selection.main;
    const ranges = update.state.field(rangesField);
    const here = sentenceAt(ranges, head)?.id ?? null;
    // A click on another word of the same sentence moves to that word.
    if (here !== caret || (from === to && head !== caretAt)) {
      caret = here;
      caretAt = head;
      oncaret(here, head);
    }
    if (from === to) return onselect([], "");
    onselect(sentencesBetween(ranges, from, to), update.state.sliceDoc(from, to));
  }

  function create(text: string) {
    return EditorState.create({
      doc: text,
      extensions: [
        history(),
        keymap.of([
          { key: PLAY_SHORTCUT, preventDefault: true, run: () => (onplayshortcut(), true) },
          {
            key: NEXT_SPEAKER_SHORTCUT,
            preventDefault: true,
            run: (target) => {
              const id = sentenceAt(target.state.field(rangesField), target.state.selection.main.head)?.id;
              if (id !== undefined && Object.keys(target.state.field(speakersField)).length > 0) onnextspeaker(id);
              return true;
            },
          },
          ...defaultKeymap,
          ...historyKeymap,
        ]),
        EditorView.lineWrapping,
        EditorView.contentAttributes.of({ "aria-label": label, spellcheck: "true" }),
        hint(placeholder),
        rangesField,
        statesField,
        countsField,
        playingField,
        speakersField,
        deliveriesField,
        flagsField,
        spokenField,
        speakerGutter(COPY.voice.speakers.tag, onspeaker),
        sentenceGutter({ ...copy, delivery: COPY.voice.delivery.mark, flag: copy.flag }, onplay, ontakes),
        wordMarks(COPY.voice.words.saidAs),
        editorTheme,
        EditorView.updateListener.of((update) => {
          if (update.docChanged) {
            value = update.state.doc.toString();
            loaded = value;
            oninput();
          }
          if (update.selectionSet || update.docChanged) emitSelection(update.view);
        }),
      ],
    });
  }

  onMount(() => {
    if (!host) return;
    loaded = value;
    view = new EditorView({ state: create(value), parent: host });
    return () => view?.destroy();
  });

  // Another project starts a fresh history. A script changed outside the editor, such as a take of
  // earlier text or an import, is applied as one edit, so Undo takes it back and the place is kept.
  let shown = "";
  $effect(() => {
    const id = documentId;
    const text = value;
    if (!view || (id === shown && text === loaded)) return;
    // A new script saved for the first time becomes its project; its history carries on.
    if (shown === NEW_DOCUMENT && text === view.state.doc.toString()) {
      shown = id;
      loaded = text;
      return;
    }
    if (id === shown) {
      const change = textChange(view.state.doc.toString(), text);
      loaded = text;
      if (change) view.dispatch({ changes: change, annotations: isolateHistory.of("full"), userEvent: "input.replace" });
      return;
    }
    shown = id;
    loaded = text;
    view.setState(create(text));
    view.dispatch({
      effects: [setRanges.of(ranges), setStates.of(states), setCounts.of(counts), setWords.of(words), setSpeakers.of(speakers), setDeliveries.of(deliveries), setFlags.of(flags)],
    });
  });

  $effect(() => {
    view?.dispatch({ effects: setRanges.of(ranges) });
  });

  $effect(() => {
    view?.dispatch({ effects: setStates.of(states) });
  });

  $effect(() => {
    view?.dispatch({ effects: setCounts.of(counts) });
  });

  $effect(() => {
    view?.dispatch({ effects: setWords.of(words) });
  });

  $effect(() => {
    view?.dispatch({ effects: setSpeakers.of(speakers) });
  });

  $effect(() => {
    view?.dispatch({ effects: setDeliveries.of(deliveries) });
  });

  $effect(() => {
    view?.dispatch({ effects: setFlags.of(flags) });
  });

  $effect(() => {
    view?.dispatch({ effects: setSpoken.of(spoken) });
  });

  $effect(() => {
    if (!view || !jump) return;
    const at = Math.min(jump.at, view.state.doc.length);
    view.dispatch({ selection: { anchor: at }, effects: EditorView.scrollIntoView(at, { y: "start", yMargin: 16 }) });
    view.focus();
  });

  $effect(() => {
    if (!view) return;
    view.dispatch({ effects: setPlaying.of(playing) });
    // Follows playback, unless the user is typing.
    const range = ranges.find((item) => item.id === playing);
    if (range && !view.hasFocus) {
      view.dispatch({ effects: EditorView.scrollIntoView(range.from, { y: "nearest" }) });
    }
  });
</script>

<!-- Framed by the page, with the sentence bar above it. -->
<div bind:this={host} class="script-editor relative h-full min-h-40 overflow-hidden"></div>

<style>
  .script-editor :global(.cm-editor) {
    height: 100%;
  }
  .script-editor :global(.cm-line-mark) {
    position: relative;
    margin-top: 0.35rem;
    width: 1.25rem;
    height: 1.25rem;
    border-radius: 9999px;
    cursor: pointer;
    color: var(--primary);
  }
  /* The play triangle appears on hover and keyboard focus; the state mark shows otherwise. */
  .script-editor :global(.cm-line-mark::after) {
    content: "";
    position: absolute;
    inset: 0;
    margin: auto;
    width: 0;
    height: 0;
    border-style: solid;
    border-width: 0.3rem 0 0.3rem 0.5rem;
    border-color: transparent transparent transparent currentColor;
    opacity: 0;
    transform: translateX(1px);
  }
  .script-editor :global(.cm-gutterElement:hover .cm-line-mark::after),
  .script-editor :global(.cm-line-mark:focus-visible::after) {
    opacity: 1;
  }
  .script-editor :global(.cm-gutterElement:hover .cm-line-mark::before),
  .script-editor :global(.cm-line-mark:focus-visible::before) {
    opacity: 0;
  }
  .script-editor :global(.cm-line-mark::before) {
    content: "";
    position: absolute;
    inset: 0.3rem;
    border-radius: 9999px;
  }
  .script-editor :global(.cm-line-mark.is-outOfDate::before) {
    background: linear-gradient(90deg, var(--primary) 50%, transparent 50%);
    box-shadow: inset 0 0 0 1.5px var(--primary);
  }
  .script-editor :global(.cm-line-mark.is-rendering::before) {
    inset: 0.2rem;
    border: 2px solid var(--accent);
    border-top-color: var(--primary);
    animation: spin 0.8s linear infinite;
  }
  .script-editor :global(.cm-line-mark.is-failed::before) {
    background: var(--destructive);
    border-radius: 0.15rem;
    inset: 0.35rem;
    transform: rotate(45deg);
  }
  .script-editor :global(.cm-take-count) {
    margin-top: 0.125rem;
    min-width: 1.125rem;
    border-radius: 9999px;
    padding: 0 0.25rem;
    background: var(--accent);
    color: var(--accent-foreground);
    font-size: 0.6875rem;
    font-weight: 600;
    line-height: 1.125rem;
    cursor: pointer;
  }
  .script-editor :global(.cm-take-count:hover),
  .script-editor :global(.cm-take-count:focus-visible) {
    background: var(--primary);
    color: var(--primary-foreground);
    outline: none;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
