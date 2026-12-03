import { StateEffect, StateField, type Extension } from "@codemirror/state";
import {
  Decoration,
  EditorView,
  GutterMarker,
  MatchDecorator,
  ViewPlugin,
  gutter,
  type DecorationSet,
  type ViewUpdate,
} from "@codemirror/view";
import type { Rule, SentenceRange, SentenceState } from "#lib/projects/types.js";
import { worstState } from "./sentences.js";
import type { SpeakerTag } from "./speakers.js";
import { ruleFor, wordPattern } from "./words.js";

/** Pieces of the script editor built on CodeMirror. */

export const setRanges = StateEffect.define<SentenceRange[]>();
export const setStates = StateEffect.define<Record<number, SentenceState>>();
export const setPlaying = StateEffect.define<number | null>();
export const setCounts = StateEffect.define<Record<number, number>>();
export const setWords = StateEffect.define<Rule[]>();
export const setSpeakers = StateEffect.define<Record<number, SpeakerTag>>();
export const setDeliveries = StateEffect.define<Record<number, string>>();
export const setFlags = StateEffect.define<number[]>();
/** The word being spoken, as a range of the document; null between words. */
export const setSpoken = StateEffect.define<{ from: number; to: number } | null>();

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

/** How many takes each sentence has. */
export const countsField = StateField.define<Record<number, number>>({
  create: () => ({}),
  update(value, transaction) {
    for (const effect of transaction.effects) if (effect.is(setCounts)) return effect.value;
    return value;
  },
});

/** The delivery of each sentence that has its own, by sentence, as its label. */
export const deliveriesField = StateField.define<Record<number, string>>({
  create: () => ({}),
  update(value, transaction) {
    for (const effect of transaction.effects) if (effect.is(setDeliveries)) return effect.value;
    return value;
  },
});

/** Speaker tags for sentences that start a paragraph, by sentence. */
export const speakersField = StateField.define<Record<number, SpeakerTag>>({
  create: () => ({}),
  update(value, transaction) {
    for (const effect of transaction.effects) if (effect.is(setSpeakers)) return effect.value;
    return value;
  },
});

/** Sentences the listening check flagged. */
export const flagsField = StateField.define<number[]>({
  create: () => [],
  update(value, transaction) {
    for (const effect of transaction.effects) if (effect.is(setFlags)) return effect.value;
    return value;
  },
});

const spokenMark = Decoration.mark({ class: "cm-spoken" });

/** The word being spoken, underlined. */
export const spokenField = StateField.define<{ from: number; to: number } | null>({
  create: () => null,
  update(value, transaction) {
    for (const effect of transaction.effects) if (effect.is(setSpoken)) return effect.value;
    // Typing moves on from a word, until playback reports the next one.
    return transaction.docChanged ? null : value;
  },
  provide: (field) =>
    EditorView.decorations.from(field, (word) =>
      word && word.to > word.from ? Decoration.set([spokenMark.range(word.from, word.to)]) : Decoration.none,
    ),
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
  takes: (count: number) => string;
  delivery: (choice: string) => string;
  /** The listening check flagged the sentence. */
  flag: string;
}

/** A sentence on the line with more than one take, and how many. */
interface TakeCount {
  id: number;
  count: number;
}

/** The gutter mark for one line: the most important state among the sentences that start on it. */
class LineMark extends GutterMarker {
  state: SentenceState;
  ids: number[];
  labels: GutterLabels;
  takes: TakeCount | null;
  /** The delivery of a sentence on the line, if one has its own. */
  delivery: string | null;
  /** A sentence on the line may not match the script. */
  flagged: boolean;

  constructor(
    state: SentenceState,
    ids: number[],
    labels: GutterLabels,
    takes: TakeCount | null,
    delivery: string | null,
    flagged: boolean,
  ) {
    super();
    this.state = state;
    this.ids = ids;
    this.labels = labels;
    this.takes = takes;
    this.delivery = delivery;
    this.flagged = flagged;
  }

  eq(other: LineMark) {
    return (
      other.state === this.state &&
      other.ids.join() === this.ids.join() &&
      other.takes?.id === this.takes?.id &&
      other.takes?.count === this.takes?.count &&
      other.delivery === this.delivery &&
      other.flagged === this.flagged
    );
  }

  toDOM() {
    const marks = document.createElement("div");
    marks.className = "cm-line-marks";
    marks.append(this.#play());
    if (this.takes) {
      const count = document.createElement("button");
      count.type = "button";
      count.className = "cm-take-count";
      count.textContent = String(this.takes.count);
      count.title = this.labels.takes(this.takes.count);
      count.setAttribute("aria-label", count.title);
      count.dataset.takes = String(this.takes.id);
      marks.append(count);
    }
    if (this.delivery) {
      // A small spark: the label carries the meaning, so it is never colour alone.
      const mark = document.createElement("span");
      mark.className = "cm-delivery-mark";
      mark.textContent = "✦";
      mark.title = this.labels.delivery(this.delivery);
      mark.setAttribute("role", "img");
      mark.setAttribute("aria-label", mark.title);
      marks.append(mark);
    }
    if (this.flagged) {
      // An amber "!" with its meaning in the label, so it is never colour alone.
      const flag = document.createElement("span");
      flag.className = "cm-flag-mark";
      flag.textContent = "!";
      flag.title = this.labels.flag;
      flag.setAttribute("role", "img");
      flag.setAttribute("aria-label", flag.title);
      marks.append(flag);
    }
    return marks;
  }

  #play() {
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
export function sentenceGutter(
  labels: GutterLabels,
  onplay: (ids: number[]) => void,
  ontakes: (id: number) => void,
): Extension {
  return gutter({
    class: "cm-sentence-gutter",
    lineMarker(view, line) {
      const starting = view.state
        .field(rangesField)
        .filter((range) => range.from >= line.from && range.from <= line.to);
      if (starting.length === 0) return null;
      const known = view.state.field(statesField);
      const ids = starting.map(({ id }) => id);
      const counts = view.state.field(countsField);
      const many = ids.find((id) => (counts[id] ?? 0) > 1);
      const takes = many === undefined ? null : { id: many, count: counts[many] };
      const deliveries = view.state.field(deliveriesField);
      const delivered = ids.find((id) => deliveries[id]);
      const delivery = delivered === undefined ? null : deliveries[delivered];
      const flagged = ids.some((id) => view.state.field(flagsField).includes(id));
      return new LineMark(worstState(ids.map((id) => known[id] ?? "current")), ids, labels, takes, delivery, flagged);
    },
    lineMarkerChange: (update) =>
      update.docChanged ||
      update.transactions.some((transaction) =>
        transaction.effects.some(
          (effect) =>
            effect.is(setRanges) ||
            effect.is(setStates) ||
            effect.is(setCounts) ||
            effect.is(setDeliveries) ||
            effect.is(setFlags),
        ),
      ),
    domEventHandlers: {
      mousedown(_view, _line, event) {
        const count = (event.target as HTMLElement).closest<HTMLElement>(".cm-take-count");
        if (count?.dataset.takes) {
          ontakes(Number(count.dataset.takes));
          return true;
        }
        const target = (event.target as HTMLElement).closest<HTMLElement>(".cm-line-mark");
        if (!target?.dataset.ids) return false;
        onplay(target.dataset.ids.split(",").map(Number));
        return true;
      },
    },
  });
}

/** A paragraph's speaker, as a quiet tag in its colour that opens the speaker list. */
class SpeakerMark extends GutterMarker {
  id: number;
  tag: SpeakerTag;
  label: (name: string) => string;

  constructor(id: number, tag: SpeakerTag, label: (name: string) => string) {
    super();
    this.id = id;
    this.tag = tag;
    this.label = label;
  }

  eq(other: SpeakerMark) {
    const { tag } = other;
    return other.id === this.id && tag.name === this.tag.name && tag.colour === this.tag.colour && tag.continued === this.tag.continued;
  }

  toDOM() {
    const button = document.createElement("button");
    button.type = "button";
    button.className = this.tag.continued ? "cm-speaker-tag is-continued" : "cm-speaker-tag";
    button.style.setProperty("--tag", `var(--speaker-${this.tag.colour})`);
    // The name shows where the speaker changes; a paragraph by the same speaker gets a dot.
    if (!this.tag.continued) button.textContent = this.tag.name;
    button.title = this.label(this.tag.name);
    button.setAttribute("aria-label", button.title);
    button.dataset.sentence = String(this.id);
    return button;
  }
}

/** Speaker tags beside paragraphs, once a project has two or more speakers. */
export function speakerGutter(
  label: (name: string) => string,
  onspeaker: (id: number, anchor: { left: number; top: number }) => void,
): Extension {
  return gutter({
    class: "cm-speaker-gutter",
    lineMarker(view, line) {
      const tags = view.state.field(speakersField);
      const starting = view.state
        .field(rangesField)
        .find((range) => range.from >= line.from && range.from <= line.to && tags[range.id]);
      return starting ? new SpeakerMark(starting.id, tags[starting.id], label) : null;
    },
    lineMarkerChange: (update) =>
      update.docChanged ||
      update.transactions.some((transaction) =>
        transaction.effects.some((effect) => effect.is(setRanges) || effect.is(setSpeakers)),
      ),
    domEventHandlers: {
      mousedown(view, _line, event) {
        const target = (event.target as HTMLElement).closest<HTMLElement>(".cm-speaker-tag");
        if (!target?.dataset.sentence) return false;
        const box = target.getBoundingClientRect();
        const host = view.dom.getBoundingClientRect();
        onspeaker(Number(target.dataset.sentence), { left: box.left - host.left, top: box.bottom - host.top });
        return true;
      },
    },
  });
}

/** Underlines each word said another way, with how it is said on hover. Only visible lines are searched. */
export function wordMarks(saidAs: (say: string) => string) {
  const build = (rules: Rule[]) => {
    const regexp = wordPattern(rules);
    if (!regexp) return null;
    return new MatchDecorator({
      regexp,
      decoration: (match) => {
        const rule = ruleFor(rules, match[0]);
        return Decoration.mark({ class: "cm-said-as", attributes: rule ? { title: saidAs(rule.say) } : {} });
      },
    });
  };
  return ViewPlugin.fromClass(
    class {
      decorator: MatchDecorator | null = null;
      decorations: DecorationSet = Decoration.none;

      update(update: ViewUpdate) {
        const next = update.transactions.flatMap((transaction) =>
          transaction.effects.filter((effect) => effect.is(setWords)),
        );
        if (next.length > 0) {
          this.decorator = build(next[next.length - 1].value);
          this.decorations = this.decorator?.createDeco(update.view) ?? Decoration.none;
        } else if (this.decorator) {
          this.decorations = this.decorator.updateDeco(update, this.decorations);
        }
      }
    },
    { decorations: (plugin) => plugin.decorations },
  );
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
  // The sentence column keeps its width before the first render, so text never shifts when marks appear.
  ".cm-sentence-gutter": { minWidth: "2rem" },
  ".cm-sentence-gutter .cm-gutterElement": { display: "flex", alignItems: "start", justifyContent: "center", width: "2rem" },
  ".cm-line-marks": { display: "flex", flexDirection: "column", alignItems: "center" },
  ".cm-delivery-mark": { color: "var(--primary)", fontSize: "0.6875rem", lineHeight: "1rem" },
  ".cm-flag-mark": {
    marginTop: "0.125rem",
    width: "1rem",
    height: "1rem",
    borderRadius: "9999px",
    backgroundColor: "var(--warning-muted)",
    color: "var(--warning)",
    fontSize: "0.6875rem",
    fontWeight: "700",
    lineHeight: "1rem",
    textAlign: "center",
  },
  ".cm-speaker-gutter .cm-gutterElement": { display: "flex", alignItems: "start", justifyContent: "end", maxWidth: "6.5rem", paddingLeft: "0.5rem" },
  ".cm-speaker-tag": {
    marginTop: "0.3rem",
    maxWidth: "6rem",
    overflow: "hidden",
    textOverflow: "ellipsis",
    whiteSpace: "nowrap",
    borderRadius: "9999px",
    padding: "0 0.5rem",
    fontSize: "0.75rem",
    fontWeight: "600",
    lineHeight: "1.25rem",
    cursor: "pointer",
    color: "var(--tag)",
    backgroundColor: "color-mix(in oklab, var(--tag) 10%, transparent)",
  },
  ".cm-speaker-tag.is-continued": {
    marginTop: "0.6rem",
    width: "0.5rem",
    height: "0.5rem",
    padding: "0",
    backgroundColor: "color-mix(in oklab, var(--tag) 55%, transparent)",
  },
  ".cm-speaker-tag:hover, .cm-speaker-tag:focus-visible": {
    outline: "none",
    backgroundColor: "color-mix(in oklab, var(--tag) 20%, transparent)",
  },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection": {
    backgroundColor: "color-mix(in oklab, var(--primary) 22%, transparent) !important",
  },
  ".cm-said-as": { textDecoration: "underline dotted", textDecorationColor: "var(--muted-foreground)", textUnderlineOffset: "0.25em" },
  ".cm-spoken": { textDecoration: "underline 2px", textDecorationColor: "var(--primary)", textUnderlineOffset: "0.3em" },
  ".cm-playing": { backgroundColor: "var(--accent)", borderRadius: "0.25rem", boxShadow: "0 0 0 2px var(--accent)" },
});

/**
 * The one change that turns `before` into `after`: the part between their common start and end.
 * Applied as an edit, it keeps Undo, the caret and the scroll position.
 */
export function textChange(before: string, after: string): { from: number; to: number; insert: string } | null {
  if (before === after) return null;
  let start = 0;
  const limit = Math.min(before.length, after.length);
  while (start < limit && before.charCodeAt(start) === after.charCodeAt(start)) start += 1;
  let end = 0;
  while (
    end < limit - start &&
    before.charCodeAt(before.length - 1 - end) === after.charCodeAt(after.length - 1 - end)
  ) {
    end += 1;
  }
  return { from: start, to: before.length - end, insert: after.slice(start, after.length - end) };
}
