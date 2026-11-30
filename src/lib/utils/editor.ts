import { StateEffect, StateField, type Extension } from "@codemirror/state";
import { Decoration, EditorView, GutterMarker, gutter } from "@codemirror/view";
import type { SentenceRange, SentenceState } from "#lib/projects/types.js";
import { worstState } from "./sentences.js";

/** Pieces of the script editor built on CodeMirror. */

export const setRanges = StateEffect.define<SentenceRange[]>();
export const setStates = StateEffect.define<Record<number, SentenceState>>();
export const setPlaying = StateEffect.define<number | null>();

/** Sentence ranges, moved along as text is typed until the next save brings exact ones. */
export const rangesField = StateField.define<SentenceRange[]>({
  create: () => [],
  update(value, transaction) {
    for (const effect of transaction.effects) if (effect.is(setRanges)) return effect.value;
    if (!transaction.docChanged) return value;
    const { changes } = transaction;
    return value.map((range) => ({ ...range, from: changes.mapPos(range.from, 1), to: changes.mapPos(range.to, -1) }));
  },
});

export const statesField = StateField.define<Record<number, SentenceState>>({
  create: () => ({}),
  update(value, transaction) {
    for (const effect of transaction.effects) if (effect.is(setStates)) return effect.value;
    return value;
  },
});

const playingMark = Decoration.mark({ class: "cm-playing" });

/** The sentence being spoken, highlighted. */
export const playingField = StateField.define<number | null>({
  create: () => null,
  update(value, transaction) {
    for (const effect of transaction.effects) if (effect.is(setPlaying)) return effect.value;
    return value;
  },
  provide: (field) =>
    EditorView.decorations.compute([field, rangesField], (state) => {
      const id = state.field(field);
      const range = state.field(rangesField).find((item) => item.id === id);
      if (!range || range.to <= range.from) return Decoration.none;
      return Decoration.set([playingMark.range(range.from, range.to)]);
    }),
});

export interface GutterLabels {
  play: string;
  states: Record<SentenceState, string>;
}

/** The gutter mark for one line: the most important state among the sentences that start on it. */
class LineMark extends GutterMarker {
  state: SentenceState;
  ids: number[];
  labels: GutterLabels;

  constructor(state: SentenceState, ids: number[], labels: GutterLabels) {
    super();
    this.state = state;
    this.ids = ids;
    this.labels = labels;
  }

  eq(other: LineMark) {
    return other.state === this.state && other.ids.join() === this.ids.join();
  }

  toDOM() {
    const button = document.createElement("button");
    button.type = "button";
    button.className = `cm-line-mark is-${this.state}`;
    // Never colour alone: the state is in the label and the tooltip.
    const text = this.state === "current" ? this.labels.play : `${this.labels.states[this.state]}. ${this.labels.play}`;
    button.title = text;
    button.setAttribute("aria-label", text);
    button.dataset.ids = this.ids.join(",");
    return button;
  }
}

/** A play button and state mark beside each line that starts a sentence. */
export function sentenceGutter(labels: GutterLabels, onplay: (ids: number[]) => void): Extension {
  return gutter({
    class: "cm-sentence-gutter",
    lineMarker(view, line) {
      const starting = view.state
        .field(rangesField)
        .filter((range) => range.from >= line.from && range.from <= line.to);
      if (starting.length === 0) return null;
      const known = view.state.field(statesField);
      const ids = starting.map(({ id }) => id);
      return new LineMark(worstState(ids.map((id) => known[id] ?? "current")), ids, labels);
    },
    lineMarkerChange: (update) =>
      update.docChanged ||
      update.transactions.some((transaction) =>
        transaction.effects.some((effect) => effect.is(setRanges) || effect.is(setStates)),
      ),
    domEventHandlers: {
      mousedown(_view, _line, event) {
        const target = (event.target as HTMLElement).closest<HTMLElement>(".cm-line-mark");
        if (!target?.dataset.ids) return false;
        onplay(target.dataset.ids.split(",").map(Number));
        return true;
      },
    },
  });
}

/** The editor in the brand's colours, from the tokens in `layout.css`. */
export const editorTheme = EditorView.theme({
  "&": { height: "100%", fontSize: "1rem", backgroundColor: "var(--card)", color: "var(--foreground)" },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": { fontFamily: "inherit", lineHeight: "1.75", padding: "0.75rem 0" },
  ".cm-content": { padding: "0 1rem 0 0.25rem", caretColor: "var(--primary)" },
  ".cm-line": { padding: "0" },
  ".cm-placeholder": { color: "var(--muted-foreground)" },
  ".cm-gutters": { backgroundColor: "transparent", border: "none" },
  ".cm-sentence-gutter .cm-gutterElement": { display: "flex", alignItems: "start", justifyContent: "center", width: "2rem" },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection": {
    backgroundColor: "color-mix(in oklab, var(--primary) 22%, transparent) !important",
  },
  ".cm-playing": { backgroundColor: "var(--accent)", borderRadius: "0.25rem", boxShadow: "0 0 0 2px var(--accent)" },
});
