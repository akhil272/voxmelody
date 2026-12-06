<script lang="ts">
  import AudioLinesIcon from "@lucide/svelte/icons/audio-lines";
  import PenLineIcon from "@lucide/svelte/icons/pen-line";
  import PlusIcon from "@lucide/svelte/icons/plus";
  import Undo2Icon from "@lucide/svelte/icons/undo-2";
  import { tick } from "svelte";
  import MusicExamples from "#lib/components/music/music-examples.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Segmented } from "#lib/components/ui/segmented/index.js";
  import { AUTO_LENGTH, COPY, MAX_LYRICS_LENGTH, MAX_PROMPT_LENGTH, MUSIC_MODES, SONG_SECTIONS } from "#lib/constants.js";
  import { jobs } from "#lib/jobs/store.svelte.js";
  import { music } from "#lib/music/store.svelte.js";
  import type { MusicMode, SongSection } from "#lib/music/types.js";
  import { addSection, autosize, cn, formatEstimate, formatTime, insertText, takeName } from "#lib/utils.js";

  const copy = COPY.music;
  let briefBox = $state<HTMLTextAreaElement | null>(null);
  let lyricsBox = $state<HTMLTextAreaElement | null>(null);
  const overPrompt = $derived(music.promptLength > MAX_PROMPT_LENGTH);
  const overLyrics = $derived(music.lyricsLength > MAX_LYRICS_LENGTH);

  /** What Generate makes, said beside it: how long, and which take it creates or replaces. */
  const scope = $derived.by(() => {
    if (!music.session) return "";
    const length = music.trackSeconds === AUTO_LENGTH ? copy.fitLyrics : formatTime(music.trackSeconds);
    const next = takeName(music.session.nextTake);
    const take = music.makesRoom ? copy.replaces(takeName(music.makesRoom.number)) : copy.creates(next);
    return `${length} · ${take}`;
  });

  // A finished render teaches the estimate, so it is asked again.
  $effect(() => {
    void jobs.finished.length;
    void music.model;
    void music.mode;
    void music.refreshEstimate();
  });

  /** Puts text at the cursor, then puts the cursor after it. */
  async function insert(box: HTMLTextAreaElement | null, apply: (start: number, end: number) => number) {
    const start = box?.selectionStart ?? Number.MAX_SAFE_INTEGER;
    const end = box?.selectionEnd ?? start;
    const caret = apply(start, end);
    await tick();
    box?.focus();
    box?.setSelectionRange(caret, caret);
  }

  function addPhrase(phrase: string) {
    void insert(briefBox, (start, end) => {
      const { text, caret } = insertText(music.prompt, Math.min(start, music.prompt.length), Math.min(end, music.prompt.length), phrase, " ");
      music.prompt = text;
      return caret;
    });
  }

  function add(section: SongSection) {
    void insert(lyricsBox, (start, end) => {
      const { text, caret } = addSection(music.lyrics, section, Math.min(start, music.lyrics.length), Math.min(end, music.lyrics.length));
      music.lyrics = text;
      return caret;
    });
  }
</script>

<!-- The composition: the kind of track and the words that describe it, lyrics for a song, then Generate at its foot. -->
<section class="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden rounded-xl border bg-card shadow-xs" aria-label={copy.composition}>
  <header class="flex shrink-0 items-center gap-2.5 border-b px-5 py-2.5">
    <PenLineIcon class="size-4.5 text-secondary" />
    <h2 class="font-heading text-lg font-semibold">{copy.composition}</h2>
    <div class="ml-auto">
      <Segmented
        label={copy.mode}
        value={music.mode}
        options={MUSIC_MODES}
        onchange={(mode: string) => (music.mode = mode as MusicMode)}
      />
    </div>
  </header>
  <div class="flex min-h-0 flex-1 flex-col gap-5 overflow-y-auto px-5 py-4 [scrollbar-width:thin]">
    <div class="flex flex-col gap-2">
      <div class="flex items-center justify-between gap-2">
        <label for="music-brief" class="text-sm font-semibold">{copy.describe}</label>
        <div class="flex items-center gap-1">
          {#if music.restorable}
            <Button variant="ghost" size="sm" class="text-muted-foreground" onclick={() => music.restore()}>
              <Undo2Icon />
              {copy.restore}
            </Button>
          {/if}
          <MusicExamples onadd={addPhrase} />
        </div>
      </div>
      <div
        class={cn(
          "flex flex-col rounded-lg border bg-muted/40 px-3.5 pt-3 pb-2 transition-colors focus-within:border-secondary/50 focus-within:bg-card focus-within:ring-3 focus-within:ring-secondary/15",
          overPrompt && "border-destructive",
        )}
      >
        <textarea
          id="music-brief"
          bind:this={briefBox}
          use:autosize
          rows="2"
          class="min-h-14 w-full resize-none bg-transparent text-base leading-relaxed outline-none select-text placeholder:text-muted-foreground"
          placeholder={music.isSong ? copy.songPlaceholder : copy.placeholder}
          aria-invalid={overPrompt}
          bind:value={music.prompt}
          oninput={() => music.clearError()}
        ></textarea>
        <p class={cn("text-right text-xs tabular-nums", overPrompt ? "text-destructive" : "text-muted-foreground")}>
          {COPY.editor.count(music.promptLength, MAX_PROMPT_LENGTH)}
        </p>
      </div>
      {#if !music.prompt.trim() && music.starters.length}
        <!-- A blank page gets a few starting points written for the chosen model. -->
        <div class="flex flex-wrap items-center gap-1.5" role="group" aria-label={copy.startFrom}>
          <span class="mr-1 text-xs text-muted-foreground">{copy.startFrom}</span>
          {#each music.starters as example (example.label)}
            <button
              type="button"
              class="inline-flex h-7 items-center rounded-full border bg-card px-3 text-xs font-medium transition-colors outline-none hover:border-secondary/40 hover:bg-accent hover:text-secondary focus-visible:ring-3 focus-visible:ring-ring/40"
              title={example.prompt}
              onclick={() => music.useExample(example)}
            >
              {example.label}
            </button>
          {/each}
        </div>
      {/if}
    </div>
    {#if music.isSong}
      <!-- Lyrics stay when the track goes back to Instrumental, ready for the next song. -->
      <div class="flex flex-col gap-2">
        <label for="music-lyrics" class="text-sm font-semibold">{copy.lyrics}</label>
        <div
          class={cn(
            "flex flex-col rounded-lg border bg-muted/40 px-3.5 pt-3 pb-2 transition-colors focus-within:border-secondary/50 focus-within:bg-card focus-within:ring-3 focus-within:ring-secondary/15",
            overLyrics && "border-destructive",
          )}
        >
          <textarea
            id="music-lyrics"
            bind:this={lyricsBox}
            use:autosize
            rows="5"
            class="min-h-32 w-full resize-none bg-transparent font-sans text-base leading-relaxed outline-none select-text placeholder:text-muted-foreground"
            placeholder={copy.lyricsPlaceholder}
            aria-invalid={overLyrics}
            bind:value={music.lyrics}
            oninput={() => music.clearError()}
          ></textarea>
          <p class={cn("text-right text-xs tabular-nums", overLyrics ? "text-destructive" : "text-muted-foreground")}>
            {COPY.editor.count(music.lyricsLength, MAX_LYRICS_LENGTH)}
          </p>
        </div>
        <div class="flex flex-wrap gap-1.5" role="group" aria-label={copy.sectionsLabel}>
          {#each SONG_SECTIONS as { value, label } (value)}
            <button
              type="button"
              class="inline-flex h-7 items-center gap-1 rounded-full border bg-card px-2.5 text-xs font-medium text-muted-foreground transition-colors outline-none hover:border-secondary/40 hover:bg-accent hover:text-secondary focus-visible:ring-3 focus-visible:ring-ring/40"
              onmousedown={(event) => event.preventDefault()}
              onclick={() => add(value)}
            >
              <PlusIcon class="size-3.5" />
              {label}
            </button>
          {/each}
        </div>
      </div>
    {/if}
  </div>
  <div class="flex min-h-16 shrink-0 flex-wrap items-center justify-between gap-x-4 gap-y-2 border-t bg-muted/30 px-5 py-3">
    <div class="flex min-w-0 flex-col" aria-live="polite">
      <strong class="text-sm font-semibold">{copy.scopes[music.mode]}</strong>
      {#if music.error}
        <span role="alert" class="text-xs text-destructive">{copy.errors[music.error]}</span>
      {:else if !music.model}
        <span class="text-xs text-muted-foreground">{copy.unavailable[music.mode]}</span>
      {:else if music.reason}
        <span class="text-xs text-muted-foreground">{copy.reasons[music.reason]}</span>
      {:else}
        <span class="truncate text-xs text-muted-foreground tabular-nums">
          {scope}{#if music.estimate}{` · ${formatEstimate(music.estimate)}`}{/if}
        </span>
      {/if}
    </div>
    <Button variant="secondary" disabled={!music.ready} onclick={() => music.generate()}>
      <AudioLinesIcon />
      {copy.generate}
    </Button>
  </div>
</section>
