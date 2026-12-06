<script lang="ts">
  import AudioLinesIcon from "@lucide/svelte/icons/audio-lines";
  import LightbulbIcon from "@lucide/svelte/icons/lightbulb";
  import MusicIcon from "@lucide/svelte/icons/music";
  import PlusIcon from "@lucide/svelte/icons/plus";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Segmented } from "#lib/components/ui/segmented/index.js";
  import { COPY, MAX_LYRICS_LENGTH, MAX_PROMPT_LENGTH, MUSIC_MODES, SONG_SECTIONS } from "#lib/constants.js";
  import { jobs } from "#lib/jobs/store.svelte.js";
  import { music } from "#lib/music/store.svelte.js";
  import type { MusicMode } from "#lib/music/types.js";
  import { addSection, autosize, cn, formatEstimate } from "#lib/utils.js";

  const copy = COPY.music;
  let lyricsBox = $state<HTMLTextAreaElement | null>(null);
  const first = $derived(music.takes.length === 0);
  const overPrompt = $derived(music.length > MAX_PROMPT_LENGTH);
  const overLyrics = $derived(music.lyricsLength > MAX_LYRICS_LENGTH);

  // A finished render teaches the estimate, so it is asked again.
  $effect(() => {
    void jobs.finished.length;
    void music.refreshEstimate();
  });

  function add(section: (typeof SONG_SECTIONS)[number]["value"]) {
    music.lyrics = addSection(music.lyrics, section);
    lyricsBox?.focus();
  }
</script>

<!-- The composition: what kind of track, the words that describe it, lyrics for a song, then Generate at its foot. -->
<section class="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden rounded-xl border bg-card shadow-xs" aria-label={copy.composition}>
  <header class="flex shrink-0 items-center gap-2.5 border-b px-5 py-3">
    <MusicIcon class="size-4.5 text-muted-foreground" />
    <h2 class="font-heading text-lg font-semibold">{copy.composition}</h2>
  </header>
  <div class="flex min-h-0 flex-1 flex-col gap-5 overflow-y-auto px-6 py-5 [scrollbar-width:thin]">
    <div class="self-start">
      <Segmented
        label={copy.mode}
        value={music.mode}
        options={MUSIC_MODES}
        onchange={(mode: string) => (music.mode = mode as MusicMode)}
      />
    </div>
    <div class="flex flex-col gap-2">
      <div class="flex items-center justify-between gap-2">
        <label for="music-brief" class="text-sm font-semibold">{copy.describe}</label>
        <Button variant="ghost" size="sm" class="text-muted-foreground" onclick={() => music.addExample(copy.examples)}>
          <LightbulbIcon />
          {copy.example}
        </Button>
      </div>
      <textarea
        id="music-brief"
        use:autosize
        rows="3"
        class="min-h-24 w-full resize-none bg-transparent text-base leading-[1.75] outline-none select-text placeholder:text-muted-foreground xl:text-[1.0625rem]"
        placeholder={music.isSong ? copy.songPlaceholder : copy.placeholder}
        aria-invalid={overPrompt}
        bind:value={music.prompt}
        oninput={() => music.clearError()}
      ></textarea>
      <p class={cn("text-right text-xs tabular-nums", overPrompt ? "text-destructive" : "text-muted-foreground")}>
        {COPY.editor.count(music.length, MAX_PROMPT_LENGTH)}
      </p>
    </div>
    {#if music.isSong}
      <!-- Lyrics stay when the track goes back to Instrumental, ready for the next song. -->
      <div class="flex flex-col gap-2 border-t pt-5">
        <label for="music-lyrics" class="text-sm font-semibold">{copy.lyrics}</label>
        <textarea
          id="music-lyrics"
          bind:this={lyricsBox}
          use:autosize
          rows="6"
          class="min-h-40 w-full resize-none bg-transparent text-base leading-[1.75] outline-none select-text placeholder:text-muted-foreground xl:text-[1.0625rem]"
          placeholder={copy.lyricsPlaceholder}
          aria-invalid={overLyrics}
          bind:value={music.lyrics}
          oninput={() => music.clearError()}
        ></textarea>
        <div class="flex items-center justify-between gap-2">
          <div class="flex flex-wrap gap-1">
            {#each SONG_SECTIONS as { value, label } (value)}
              <Button variant="ghost" size="sm" class="text-muted-foreground hover:text-secondary" onclick={() => add(value)}>
                <PlusIcon />
                {label}
              </Button>
            {/each}
          </div>
          <p class={cn("text-xs tabular-nums", overLyrics ? "text-destructive" : "text-muted-foreground")}>
            {COPY.editor.count(music.lyricsLength, MAX_LYRICS_LENGTH)}
          </p>
        </div>
      </div>
    {/if}
  </div>
  <div class="flex min-h-16 shrink-0 flex-wrap items-center justify-between gap-x-4 gap-y-2 border-t px-5 py-3 text-xs">
    <span class="flex items-center gap-2 font-medium text-muted-foreground">
      <MusicIcon class="size-4" />
      {copy.scopes[music.mode]}
    </span>
    <div class="ml-auto flex items-center gap-2" aria-live="polite">
      {#if music.error}
        <span role="alert" class="text-destructive">{copy.errors[music.error]}</span>
      {:else if !music.model}
        <span class="text-muted-foreground">{copy.unavailable[music.mode]}</span>
      {:else if music.estimate}
        <span class="text-muted-foreground tabular-nums">{formatEstimate(music.estimate)}</span>
      {/if}
      <Button variant="secondary" disabled={!music.ready} onclick={() => music.generate()}>
        <AudioLinesIcon />
        {first ? copy.generate : copy.newTake}
      </Button>
    </div>
  </div>
</section>
