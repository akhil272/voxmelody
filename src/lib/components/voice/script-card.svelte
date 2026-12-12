<script lang="ts">
  import ChevronDownIcon from "@lucide/svelte/icons/chevron-down";
  import LayersIcon from "@lucide/svelte/icons/layers";
  import LoaderCircleIcon from "@lucide/svelte/icons/loader-circle";
  import LockIcon from "@lucide/svelte/icons/lock";
  import PauseIcon from "@lucide/svelte/icons/pause";
  import PlayIcon from "@lucide/svelte/icons/play";
  import RotateCcwIcon from "@lucide/svelte/icons/rotate-ccw";
  import TriangleAlertIcon from "@lucide/svelte/icons/triangle-alert";
  import { tick } from "svelte";
  import MenuItem from "#lib/components/shared/menu-item.svelte";
  import DeliveryChip from "#lib/components/voice/delivery-chip.svelte";
  import VoicePicker from "#lib/components/voice/voice-picker.svelte";
  import { Popover, PopoverContent, PopoverTrigger } from "#lib/components/ui/popover/index.js";
  import { COPY, MAX_TAKE_SENTENCES } from "#lib/constants.js";
  import type { Sentence, SentenceRange } from "#lib/projects/types.js";
  import {
    autosize,
    cn,
    commonOf,
    deliveryLabel,
    deliveryRuns,
    deliveryTint,
    markPieces,
    patternMarks,
    ruleFor,
    sentenceState,
    sharedDelivery,
    textOffsetAt,
    wordPattern,
    worstState,
    type Mark,
  } from "#lib/utils.js";
  import { inspector } from "#lib/voice/inspector.svelte.js";
  import { playback } from "#lib/voice/playback.svelte.js";
  import { speakers } from "#lib/voice/speakers.svelte.js";
  import { voice } from "#lib/voice/store.svelte.js";
  import { takes } from "#lib/voice/takes.svelte.js";
  import { words } from "#lib/voice/words.svelte.js";
  import type { VoiceChoice } from "#lib/voice/types.js";

  interface Props {
    /** The paragraph's text and where it starts in the script; empty for a card not written yet. */
    text: string;
    from: number;
    sentences: Sentence[];
    ranges: SentenceRange[];
    editing: boolean;
    /** Where the caret goes when editing starts, counted in the card's text; the end when null. */
    caret: number | null;
    /** The sentence playing, to highlight it. */
    playing: number | null;
    /** The word being said, as a stretch of the script. */
    spoken: { from: number; to: number } | null;
    placeholder: string;
    /** Starts editing, with the caret where the card was clicked. */
    onedit: (caret: number | null) => void;
    onchange: (text: string) => void;
    /** Enter: the text before the caret stays, the rest starts a new card. */
    onsplit: (before: string, after: string) => void;
    /** Backspace at the start: the card joins the one before it. */
    onmerge: (text: string) => void;
    /** The caret or selection moved, counted in the card's text. */
    oncaret: (start: number, end: number) => void;
    onstop: () => void;
  }

  let {
    text,
    from,
    sentences,
    ranges,
    editing,
    caret,
    playing,
    spoken,
    placeholder,
    onedit,
    onchange,
    onsplit,
    onmerge,
    oncaret,
    onstop,
  }: Props = $props();

  const copy = COPY.voice.card;
  let box = $state<HTMLTextAreaElement | null>(null);
  let body = $state<HTMLElement | null>(null);
  let menu = $state(false);
  const ids = $derived(sentences.map(({ id }) => id));
  const generated = $derived(voice.project?.libraryId !== null && voice.project?.libraryId !== undefined);
  const status = $derived(worstState(sentences.map((sentence) => sentenceState(sentence, voice.rendering))));
  const seconds = $derived(sentences.reduce((total, { durationMs }) => total + durationMs, 0) / 1000);
  const busy = $derived(playing !== null && ids.includes(playing));
  const speaker = $derived(
    (voice.project?.speakers.length ?? 0) > 1
      ? voice.project?.speakers.find(({ id }) => id === sentences[0]?.speaker)
      : undefined,
  );
  /** The voice the card is read in: its own when its sentences share one, else the project's. */
  const ownVoice = $derived(commonOf(sentences.map(({ own }) => (own.voice ? `${own.voice.model}/${own.voice.voice}` : ""))));
  const voiceName = $derived.by(() => {
    const own = sentences[0]?.own.voice;
    if (ownVoice?.value && own) return voice.voiceName(own.model, own.voice);
    const project = voice.project?.voice;
    return project ? voice.voiceName(project.model, project.voice) : (voice.current?.voice.name ?? "");
  });
  /** The sentences said with a delivery, and which of them a label is pointing at. */
  const runs = $derived(deliveryRuns(sentences));
  let pointed = $state<number[]>([]);
  const delivered = $derived(new Map(runs.flatMap((run) => run.ids.map((id) => [`s${id}`, { id, delivery: run.delivery }]))));
  /** Delivery is offered only when every sentence's voice can take one. */
  const expressive = $derived(runs.length === 0 && sharedDelivery(sentences) !== null);
  const locked = $derived(sentences.length > 0 && sentences.every(({ own }) => own.locked));
  const flagged = $derived(sentences.some(({ flag }) => flag));
  const retake = $derived(
    generated &&
      sentences.length > 0 &&
      sentences.length <= MAX_TAKE_SENTENCES &&
      sentences.every(({ newTake }) => newTake),
  );
  const single = $derived(sentences.length === 1 ? sentences[0] : null);
  /** Speakers, choices and anything to act on always show above the passage. */
  const loud = $derived(
    editing || busy || !!speaker || runs.length > 0 || pointed.length > 0 || locked || flagged || (generated && status !== "current"),
  );
  const rules = $derived(words.effective);
  const pattern = $derived(wordPattern(rules));
  // The card's text cut into pieces: sentences, respelled words and the word being said.
  const pieces = $derived.by(() => {
    const marks: Mark[] = [
      ...ranges.map((range) => ({ from: range.from - from, to: range.to - from, mark: `s${range.id}` })),
      ...patternMarks(text, pattern, (found) => `w${found}`),
    ];
    if (spoken && spoken.from >= from && spoken.to <= from + text.length) {
      marks.push({ from: spoken.from - from, to: spoken.to - from, mark: "spoken" });
    }
    return markPieces(text, marks);
  });
  const outOfDate = $derived(new Set(sentences.filter(({ outOfDate }) => outOfDate).map(({ id }) => `s${id}`)));
  const flags = $derived(new Set(sentences.filter(({ flag }) => flag).map(({ id }) => `s${id}`)));

  // A card that starts editing takes the caret where it was clicked.
  $effect(() => {
    if (!editing || !box) return;
    const at = Math.min(caret ?? box.value.length, box.value.length);
    void tick().then(() => {
      box?.focus();
      box?.setSelectionRange(at, at);
    });
  });

  /** The wash behind a sentence said with a delivery; the sentence playing keeps its own highlight. */
  function wash(marks: string[]) {
    const found = delivered.get(marks.find((mark) => mark.startsWith("s")) ?? "");
    if (!found || found.id === playing) return undefined;
    return `background-color: ${deliveryTint(found.delivery, pointed.includes(found.id))}`;
  }

  function saidWith(marks: string[]) {
    const found = delivered.get(marks.find((mark) => mark.startsWith("s")) ?? "");
    return found ? COPY.voice.delivery.mark(deliveryLabel(found.delivery)) : undefined;
  }

  function saidAs(marks: string[]) {
    const found = marks.find((mark) => mark.startsWith("w"));
    const rule = found ? ruleFor(rules, found.slice(1)) : undefined;
    return rule ? COPY.voice.words.saidAs(rule.say) : undefined;
  }

  function open(event: MouseEvent) {
    if (editing) return;
    onedit(body ? textOffsetAt(body, event.clientX, event.clientY) : null);
  }

  function report() {
    if (box) oncaret(box.selectionStart, box.selectionEnd);
  }

  function key(event: KeyboardEvent) {
    const target = event.currentTarget as HTMLTextAreaElement;
    const mod = event.ctrlKey || event.metaKey;
    if (event.isComposing) return;
    if (event.key === "Enter" && mod) {
      event.preventDefault();
      void voice.playSentences(ids);
    } else if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      onsplit(target.value.slice(0, target.selectionStart).trimEnd(), target.value.slice(target.selectionEnd).trimStart());
    } else if (event.key === "Backspace" && target.selectionStart === 0 && target.selectionEnd === 0) {
      event.preventDefault();
      onmerge(target.value);
    } else if (mod && event.shiftKey && event.key.toLowerCase() === "s") {
      event.preventDefault();
      if (ids[0] !== undefined) void speakers.next(ids[0]);
    } else if (event.key === "Escape") {
      event.preventDefault();
      onstop();
    }
  }

  function chooseVoice({ voice: picked }: VoiceChoice) {
    menu = false;
    const project = voice.project?.voice;
    const same = project && picked.model === project.model && picked.id === project.voice;
    void voice.changeSentences(ids, { voice: same ? null : { model: picked.model, voice: picked.id } });
  }

  function chooseSpeaker(id: number) {
    menu = false;
    if (ids[0] !== undefined && id !== speaker?.id) void speakers.assign([ids[0]], id);
  }

  function play() {
    if (busy) playback.toggle();
    else void voice.playSentences(ids);
  }
</script>

<!-- One paragraph of the script: its text, edited in place, then who reads it and what its audio needs. -->
<article
  class={cn(
    "group -mx-3 rounded-xl px-3 py-1.5 transition-colors",
    busy ? "bg-accent/60" : editing ? "bg-muted/60" : "hover:bg-muted/40",
  )}
>
  {#if editing}
    <div class="relative">
      {#if runs.length > 0}
        <!-- The same text under the box, for its washes: it must wrap exactly as the box does. -->
        <div
          aria-hidden="true"
          class="pointer-events-none absolute inset-0 text-base leading-[1.75] wrap-break-word whitespace-pre-wrap text-transparent select-none xl:text-[1.0625rem]"
        >{#each pieces as piece (piece.from)}<span class="rounded-sm" style={wash(piece.marks)}>{piece.text}</span>{/each}</div>
      {/if}
    <textarea
      bind:this={box}
      use:autosize
      value={text}
      {placeholder}
      rows="1"
      spellcheck="true"
      aria-label={COPY.voice.script}
      class="relative block w-full resize-none bg-transparent text-base leading-[1.75] xl:text-[1.0625rem] text-foreground/90 outline-none select-text placeholder:text-muted-foreground"
      oninput={(event) => onchange(event.currentTarget.value)}
      onkeydown={key}
      onkeyup={report}
      onmouseup={report}
      onselect={report}
      onfocus={report}
    ></textarea>
    </div>
  {:else}
    <!-- Clicking the text edits it where it was clicked; Enter does the same from the keyboard. -->
    <div
      bind:this={body}
      role="textbox"
      tabindex="0"
      aria-multiline="true"
      aria-label={COPY.voice.script}
      class={cn(
        "cursor-text rounded-sm text-base leading-[1.75] xl:text-[1.0625rem] text-foreground/90 whitespace-pre-wrap outline-none select-text focus-visible:ring-3 focus-visible:ring-ring/40",
        !text && "text-muted-foreground",
      )}
      onmouseup={open}
      onkeydown={(event) => {
        if (event.key !== "Enter") return;
        event.preventDefault();
        onedit(null);
      }}
    >
      <!-- No whitespace between the pieces: the text keeps its own spacing. -->
      {#if text}{#each pieces as piece (piece.from)}{@const sentence = piece.marks.find((mark) => mark.startsWith("s"))}{@const said = saidAs(piece.marks)}<span
            class={cn(
              "rounded-sm",
              sentence && playing !== null && sentence === `s${playing}` && "bg-accent",
              sentence && outOfDate.has(sentence) && "underline decoration-warning/60 decoration-dotted underline-offset-4",
              sentence && flags.has(sentence) && "underline decoration-warning decoration-wavy underline-offset-4",
              said && "underline decoration-primary decoration-dotted decoration-2 underline-offset-4",
              piece.marks.includes("spoken") && "rounded bg-primary text-primary-foreground",
            )}
            style={piece.marks.includes("spoken") ? undefined : wash(piece.marks)}
            title={said ?? saidWith(piece.marks)}>{piece.text}</span
          >{/each}{:else}{placeholder}{/if}
    </div>
  {/if}
  {#if sentences.length > 0 || text}
    <!-- Under the text, so each passage reads first; its details stay out of the way until it is pointed at, unless it needs something. -->
    <div
      class={cn(
        "mt-1 flex min-h-7 items-center justify-between gap-2 transition-opacity",
        !loud && "opacity-0 group-focus-within:opacity-100 group-hover:opacity-100",
      )}
    >
      <div class="flex min-w-0 flex-wrap items-center gap-1.5">
        {#if generated && sentences.length > 0}
          <button
            type="button"
            class={cn(
              "grid size-6 shrink-0 place-items-center rounded-full transition-colors outline-none focus-visible:ring-3 focus-visible:ring-ring/40",
              busy ? "bg-primary text-primary-foreground" : "bg-muted text-foreground hover:bg-primary hover:text-primary-foreground",
            )}
            aria-label={busy ? copy.stop : copy.play}
            title={busy ? copy.stop : copy.play}
            onclick={play}
          >
            {#if busy}<PauseIcon class="size-3" />{:else}<PlayIcon class="size-3 translate-x-px" />{/if}
          </button>
        {/if}
        {#if sentences.length > 0}
          <Popover bind:open={menu}>
            <PopoverTrigger>
              {#snippet child({ props })}
                <button
                  {...props}
                  type="button"
                  class={cn(
                    "flex h-6 max-w-48 items-center gap-1.5 rounded-full border px-2.5 text-xs font-semibold transition-colors outline-none focus-visible:ring-3 focus-visible:ring-ring/40",
                    speaker ? "" : "border-border bg-muted/60 font-medium text-muted-foreground hover:text-foreground",
                  )}
                  style={speaker
                    ? `color: var(--speaker-${speaker.colour}); border-color: color-mix(in oklab, var(--speaker-${speaker.colour}) 30%, transparent); background-color: color-mix(in oklab, var(--speaker-${speaker.colour}) 10%, transparent)`
                    : undefined}
                  aria-label={speaker ? copy.speaker(speaker.name) : copy.voice(voiceName)}
                >
                  {#if speaker}<span class="size-1.5 shrink-0 rounded-full" style="background-color: var(--speaker-{speaker.colour})"></span>{/if}
                  <span class="truncate">{speaker?.name ?? voiceName}</span>
                  <ChevronDownIcon class="size-3 shrink-0" />
                </button>
              {/snippet}
            </PopoverTrigger>
            {#if speaker}
              <PopoverContent class="w-52 p-1" align="start">
                {#each speakers.list as item (item.id)}
                  <MenuItem checked={item.id === speaker.id} onclick={() => chooseSpeaker(item.id)}>
                    <span class="flex items-center gap-2">
                      <span class="size-2 rounded-full" style="background-color: var(--speaker-{item.colour})"></span>
                      {item.name}
                    </span>
                  </MenuItem>
                {/each}
              </PopoverContent>
            {:else}
              <PopoverContent class="w-[420px] max-w-[calc(100vw-2rem)] p-0" align="start">
                <VoicePicker onchoose={chooseVoice} onclose={() => (menu = false)} />
              </PopoverContent>
            {/if}
          </Popover>
        {/if}
        {#each runs as run (run.ids[0])}
          <DeliveryChip
            ids={run.ids}
            delivery={run.delivery}
            excerpt={run.ids.length < sentences.length ? run.text : undefined}
            onpoint={(active: boolean) => (pointed = active ? run.ids : [])}
          />
        {:else}
          {#if expressive}
            <DeliveryChip {ids} delivery={null} onpoint={(active: boolean) => (pointed = active ? ids : [])} />
          {/if}
        {/each}
        {#if locked}
          <span class="flex h-6 items-center gap-1 rounded-full bg-warning-muted px-2 text-xs font-medium text-warning">
            <LockIcon class="size-3" />
            {copy.locked}
          </span>
        {/if}
        {#if flagged}
          <button
            type="button"
            class="flex h-6 items-center gap-1 rounded-full bg-warning-muted px-2 text-xs font-medium text-warning outline-none hover:brightness-95 focus-visible:ring-3 focus-visible:ring-ring/40"
            onclick={() => (inspector.review = "check")}
          >
            <TriangleAlertIcon class="size-3" />
            {copy.check}
          </button>
        {/if}
      </div>
      {#if generated && sentences.length > 0}
        <div class="flex shrink-0 items-center gap-1 text-xs">
          {#if status === "rendering"}
            <span class="flex items-center gap-1 rounded-full bg-accent px-2 py-0.5 font-medium text-accent-foreground">
              <LoaderCircleIcon class="size-3 animate-spin" />
              {copy.rendering}
            </span>
          {:else if status === "failed"}
            <button
              type="button"
              class="rounded-full bg-destructive/10 px-2 py-0.5 font-medium text-destructive outline-none hover:bg-destructive/15"
              onclick={() => voice.retry()}
            >
              {copy.failed} · {copy.retry}
            </button>
          {:else if status === "outOfDate"}
            <button
              type="button"
              class="flex items-center gap-1 rounded-full border border-warning/30 bg-warning-muted px-2 py-0.5 font-medium text-warning outline-none hover:brightness-95"
              onclick={() => voice.update()}
            >
              <span class="size-1.5 rounded-full bg-warning"></span>
              {copy.outOfDate} · {copy.render}
            </button>
          {:else if seconds > 0}
            <span class="px-1 text-muted-foreground tabular-nums">{copy.seconds(seconds)}</span>
          {/if}
          {#if retake}
            <button
              type="button"
              class="grid size-7 place-items-center rounded-lg text-muted-foreground opacity-70 transition outline-none group-hover:opacity-100 hover:bg-accent hover:text-primary focus-visible:opacity-100"
              aria-label={copy.newTake}
              title={copy.newTake}
              disabled={voice.rendering}
              onclick={() => voice.newTakes(ids, 1)}
            >
              <RotateCcwIcon class="size-3.5" />
            </button>
          {/if}
          {#if single && single.takeCount > 1}
            <button
              type="button"
              class={cn(
                "flex h-6 items-center gap-1 rounded-md px-2 font-medium transition-colors outline-none",
                takes.sentence === single.id ? "bg-primary text-primary-foreground" : "bg-muted text-muted-foreground hover:bg-accent hover:text-primary",
              )}
              onclick={() => takes.open(single.id)}
            >
              <LayersIcon class="size-3" />
              {COPY.voice.toolbar.takeCount(single.takeCount)}
            </button>
          {/if}
        </div>
      {/if}
    </div>
  {/if}
</article>
