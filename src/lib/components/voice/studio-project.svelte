<script lang="ts">
  import { untrack } from "svelte";
  import BookOpenIcon from "@lucide/svelte/icons/book-open";
  import PlusIcon from "@lucide/svelte/icons/plus";
  import ChapterRail from "#lib/components/voice/chapter-rail.svelte";
  import DialogueBar from "#lib/components/voice/dialogue-bar.svelte";
  import ImportButton from "#lib/components/voice/import-button.svelte";
  import ListeningBar from "#lib/components/voice/listening-bar.svelte";
  import ScriptCard from "#lib/components/voice/script-card.svelte";
  import SentenceBar from "#lib/components/voice/sentence-bar.svelte";
  import TakesPanel from "#lib/components/voice/takes-panel.svelte";
  import VoiceActions from "#lib/components/voice/voice-actions.svelte";
  import VoiceControls from "#lib/components/voice/voice-controls.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { COPY } from "#lib/constants.js";
  import type { Sentence, SentenceRange, SentenceState } from "#lib/projects/types.js";
  import {
    blockSentences,
    insertParagraph,
    lastParagraph,
    paragraphStart,
    removeText,
    replaceText,
    sentenceAt,
    sentencesBetween,
    type Block,
  } from "#lib/utils.js";
  import { chapters } from "#lib/voice/chapters.svelte.js";
  import { exporter } from "#lib/voice/exporter.svelte.js";
  import { voice } from "#lib/voice/store.svelte.js";
  import { takes } from "#lib/voice/takes.svelte.js";

  interface Props {
    ranges: SentenceRange[];
    states: Record<number, SentenceState>;
    /** The sentence playing and the word being said, to highlight them. */
    playing: number | null;
    spoken: { from: number; to: number } | null;
    length: string;
    alert: string | null;
    /** The caret moved to a sentence, at a place in the script; the page moves the playhead there. */
    oncaret: (id: number | null, offset: number) => void;
  }

  let { ranges, states, playing, spoken, length, alert, oncaret }: Props = $props();

  const copy = COPY.voice.card;
  let railOpen = $state(false);
  /** The card being edited, by where it starts in the script; a new card waits at `at` until typed in. */
  let editing = $state<{ from: number; caret: number | null } | null>(null);
  let draft = $state<{ at: number } | null>(null);
  let selected = $state<number[]>([]);
  let selectedText = $state("");
  let caretId = $state<number | null>(null);
  let heading = $state<HTMLInputElement | null>(null);
  let canvas = $state<HTMLElement | null>(null);
  /** Counts changes of the card being edited, so a focus change in between never closes the new one. */
  let session = 0;

  const chapter = $derived(chapters.current);
  const sentences = $derived(voice.project?.sentences ?? []);
  const byId = $derived(new Map(sentences.map((sentence) => [sentence.id, sentence])));
  const generated = $derived(voice.project?.libraryId !== null && voice.project?.libraryId !== undefined);
  const targets = $derived(selected.length > 0 ? selected : caretId !== null ? [caretId] : []);
  const empty = $derived(!voice.script.trim());
  /** Where a new card goes: the end of this chapter. */
  const end = $derived(chapter.blocks.at(-1)?.to ?? chapter.heading?.to ?? voice.script.length);
  const position = $derived(
    chapters.list.length > 1 ? ` · ${COPY.voice.chapters.position(chapters.active + 1, chapters.list.length)}` : "",
  );

  function cardSentences(block: Block): { ranges: SentenceRange[]; sentences: Sentence[] } {
    const inside = blockSentences(block, ranges);
    return { ranges: inside, sentences: inside.flatMap(({ id }) => byId.get(id) ?? []) };
  }

  /** Editing a card starts one Undo step, so Ctrl+Z after it brings the whole card back. */
  function edit(block: Block, caret: number | null) {
    session += 1;
    if (editing?.from !== block.from) voice.remember();
    draft = null;
    editing = { from: block.from, caret };
  }

  function change(block: Block, text: string) {
    session += 1;
    if (!text.trim()) {
      // An emptied card stays open, waiting for new words.
      voice.script = removeText(voice.script, block.from, block.to);
      editing = null;
      draft = { at: Math.min(block.from, voice.script.length) };
      return;
    }
    voice.script = replaceText(voice.script, block.from, block.to, text);
    // A pasted paragraph break makes new cards; the caret follows to the last one.
    const last = lastParagraph(text);
    editing = { from: block.from + last, caret: text.length - last };
  }

  function split(block: Block, before: string, after: string) {
    session += 1;
    if (!before && !after) return;
    if (!after) {
      voice.script = replaceText(voice.script, block.from, block.to, before);
      editing = null;
      draft = { at: block.from + before.length };
      return;
    }
    const text = before ? `${before}\n\n${after}` : after;
    voice.script = replaceText(voice.script, block.from, block.to, text);
    if (!before) {
      editing = null;
      draft = { at: block.from };
    } else {
      editing = { from: block.from + before.length + 2, caret: 0 };
    }
  }

  function merge(block: Block, text: string) {
    session += 1;
    const index = chapter.blocks.findIndex((item) => item.from === block.from);
    const previous = chapter.blocks[index - 1];
    if (!previous) return;
    const joined = text.trim() ? `${previous.text} ${text.trim()}` : previous.text;
    voice.script = replaceText(voice.script, previous.from, block.to, joined);
    editing = { from: previous.from, caret: previous.text.length + (text.trim() ? 1 : 0) };
  }

  function write(text: string) {
    if (!draft || !text.trim()) return;
    session += 1;
    const at = Math.min(draft.at, voice.script.length);
    voice.remember();
    const from = paragraphStart(voice.script, at);
    voice.script = insertParagraph(voice.script, text, at);
    draft = null;
    const last = lastParagraph(text);
    editing = { from: from + last, caret: text.length - last };
  }

  function stop() {
    editing = null;
    draft = null;
    voice.leaveSentence();
  }

  /** Focus left a card: editing ends unless it moved to another card or the sentence bar, or a card was just made. */
  function left() {
    const before = session;
    setTimeout(() => {
      if (session !== before || (editing === null && draft === null)) return;
      if (canvas?.contains(document.activeElement)) return;
      stop();
    }, 120);
  }

  function report(block: Block, start: number, finish: number) {
    const from = block.from + start;
    const to = block.from + finish;
    selected = start === finish ? [] : sentencesBetween(ranges, from, to);
    exporter.selection = selected;
    selectedText = block.text.slice(start, finish);
    const here = sentenceAt(ranges, from);
    const inside = here && here.from <= to && here.to >= block.from ? here.id : null;
    if (inside !== caretId) oncaret(inside, from);
    caretId = inside;
  }

  function addCard() {
    session += 1;
    if (editing) voice.leaveSentence();
    editing = null;
    draft = { at: end };
  }

  // Playing moves to the chapter of the sentence being said, unless a card is being written in.
  $effect(() => {
    if (playing === null || editing || draft) return;
    const index = chapters.list.findIndex((item) =>
      [item.heading, ...item.blocks].some((block) => block && blockSentences(block, ranges).some(({ id }) => id === playing)),
    );
    if (index >= 0 && index !== chapters.active) chapters.select(index);
    document.querySelector(`[data-sentences~="${playing}"]`)?.scrollIntoView({ block: "nearest", behavior: "smooth" });
  });

  // A new audiobook, or a project with chapters, opens with the list beside it; other scripts keep the room.
  $effect(() => {
    void voice.opened;
    railOpen = untrack(() => (voice.project ? voice.project.chapters.length > 0 : voice.start === "book"));
  });

  // Chapters arriving, as from an imported book, open the list beside the cards.
  let counted = chapters.list.length;
  $effect(() => {
    const count = chapters.list.length;
    if (count > 1 && count > counted) railOpen = true;
    counted = count;
  });

  // Another chapter closes the card being written and clears what was selected.
  $effect(() => {
    void chapters.active;
    editing = null;
    draft = null;
    selected = [];
    selectedText = "";
    caretId = null;
  });
</script>

<DialogueBar />
<ListeningBar />
<div class="flex min-h-0 flex-1 gap-4">
  {#if railOpen}
    <ChapterRail
      {ranges}
      {states}
      onhide={() => (railOpen = false)}
      onrename={() => {
        heading?.focus();
        heading?.select();
      }}
    />
  {/if}
  <div class="flex min-h-0 min-w-0 flex-1 flex-col gap-1.5">
    <section
      bind:this={canvas}
      class="flex min-h-0 flex-1 flex-col overflow-hidden rounded-xl border bg-card"
      aria-label={COPY.voice.script}
      onfocusout={left}
    >
      {#if generated}<SentenceBar ids={targets} text={selectedText} />{/if}
      <div class="min-h-0 flex-1 overflow-y-auto px-6 py-5">
        <div class="mx-auto flex max-w-3xl flex-col">
          <div class="mb-4 flex items-center gap-2">
            {#if !railOpen}
              <Button variant="ghost" size="sm" class="shrink-0 text-muted-foreground" onclick={() => (railOpen = true)}>
                <BookOpenIcon />
                {COPY.voice.chapters.label}
              </Button>
            {/if}
            {#if chapter.title !== null || railOpen}
              <!-- The chapter's title is its heading in the script; renaming it here renames both. -->
              <input
                bind:this={heading}
                class="min-w-0 flex-1 border-b border-transparent bg-transparent pb-1 font-heading text-xl font-semibold outline-none select-text placeholder:text-muted-foreground/70 focus:border-border"
                value={chapter.title ?? ""}
                placeholder={COPY.voice.chapters.untitled}
                aria-label={COPY.voice.chapters.heading}
                onchange={(event) => chapters.rename(chapters.active, event.currentTarget.value)}
                onkeydown={(event) => event.key === "Enter" && event.currentTarget.blur()}
              />
            {/if}
          </div>
          <div class="flex flex-col gap-2.5">
            {#each chapter.blocks as block (block.from)}
              {@const inside = cardSentences(block)}
              <div data-sentences={inside.ranges.map(({ id }) => id).join(" ")}>
                <ScriptCard
                  text={block.text}
                  from={block.from}
                  sentences={inside.sentences}
                  ranges={inside.ranges}
                  editing={editing?.from === block.from}
                  caret={editing?.from === block.from ? editing.caret : null}
                  {playing}
                  {spoken}
                  placeholder={copy.placeholder}
                  onedit={(caret: number | null) => edit(block, caret)}
                  onchange={(text: string) => change(block, text)}
                  onsplit={(before: string, after: string) => split(block, before, after)}
                  onmerge={(text: string) => merge(block, text)}
                  oncaret={(start: number, finish: number) => report(block, start, finish)}
                  onstop={stop}
                />
              </div>
            {/each}
            {#if draft || chapter.blocks.length === 0}
              <ScriptCard
                text=""
                from={draft?.at ?? end}
                sentences={[]}
                ranges={[]}
                editing={draft !== null}
                caret={0}
                playing={null}
                spoken={null}
                placeholder={empty ? COPY.voice.placeholders[voice.start] : copy.placeholder}
                onedit={() => (draft = { at: end })}
                onchange={write}
                onsplit={(before: string) => write(before)}
                onmerge={() => undefined}
                oncaret={() => undefined}
                onstop={stop}
              />
            {/if}
          </div>
          {#if empty}
            <div class="mt-6 flex flex-col items-center gap-3 text-center">
              <p class="max-w-sm text-sm text-muted-foreground">{COPY.voice.empty[voice.start]}</p>
              <ImportButton />
            </div>
          {:else}
            <div class="mt-3 flex items-center justify-between gap-4">
              <Button variant="ghost" size="sm" class="text-muted-foreground hover:text-primary" onclick={addCard}>
                <PlusIcon />
                {copy.add}
              </Button>
              <span class="hidden text-xs text-muted-foreground xl:inline">{copy.tips}</span>
            </div>
          {/if}
        </div>
      </div>
    </section>
    <VoiceActions length={voice.script.trim() ? `${length}${position}` : ""} {alert} />
  </div>
  {#if takes.sentence !== null}
    <TakesPanel />
  {:else}
    <VoiceControls />
  {/if}
</div>
