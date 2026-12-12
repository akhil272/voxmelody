<script lang="ts">
  import { COPY } from "#lib/constants.js";
  import type { Sentence, Span } from "#lib/projects/types.js";
  import { cn, fitPeaks, formatTime, loudestPeak } from "#lib/utils.js";

  interface Props {
    spans: Span[];
    sentences: Sentence[];
    durationMs: number;
    positionMs: number;
    /** Sentences selected in the text, marked on the timeline. */
    selected: number[];
    /** Each sentence's speaker colour; empty for a single voice. */
    colours: Record<number, number>;
    /** A word picked in the script. */
    word: { startMs: number; endMs: number } | null;
    onseek: (ms: number) => void;
  }

  let { spans, sentences, durationMs, positionMs, selected, colours, word, onseek }: Props = $props();

  const byId = $derived(new Map(sentences.map((sentence) => [sentence.id, sentence])));
  // Takes from before waveforms were kept show a flat bar.
  const loudest = $derived(loudestPeak(sentences.map(({ peaks }) => peaks)));
  /** A quiet line of bars for audio without a waveform, as wide as its sentence. */
  const flat = (px: number) => Array.from({ length: Math.max(1, Math.floor(px / 3)) }, () => 0.25);
  const percent = (ms: number) => (durationMs > 0 ? (ms / durationMs) * 100 : 0);
  let width = $state(0);

  function seek(event: MouseEvent) {
    const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
    onseek(((event.clientX - box.left) / box.width) * durationMs);
  }

  function step(event: KeyboardEvent) {
    const moves: Record<string, number> = { ArrowLeft: -5000, ArrowRight: 5000, Home: -Infinity, End: Infinity };
    if (!(event.key in moves)) return;
    event.preventDefault();
    onseek(positionMs + moves[event.key]);
  }
</script>

<!-- Clicking moves the playhead and never opens a menu. -->
<div
  class="relative h-12 min-w-0 flex-1 cursor-pointer overflow-hidden rounded-md outline-none focus-visible:ring-3 focus-visible:ring-ring/40"
  role="slider"
  tabindex="0"
  aria-label={COPY.player.seek}
  aria-valuemin={0}
  aria-valuemax={Math.round(durationMs / 1000)}
  aria-valuenow={Math.round(positionMs / 1000)}
  aria-valuetext={formatTime(positionMs / 1000)}
  onclick={seek}
  onkeydown={step}
  bind:clientWidth={width}
>
  {#each spans as span (span.id)}
    {@const sentence = byId.get(span.id)}
    {@const peaks = sentence?.peaks.length
      ? fitPeaks(sentence.peaks, (percent(span.endMs - span.startMs) / 100) * width)
      : flat((percent(span.endMs - span.startMs) / 100) * width)}
    <div
      class={cn(
        "absolute inset-y-0 flex items-center gap-px overflow-hidden rounded-sm",
        selected.includes(span.id) && "bg-accent",
        sentence?.outOfDate && "opacity-40",
      )}
      style:left="{percent(span.startMs)}%"
      style:width="{Math.max(percent(span.endMs - span.startMs), 0.2)}%"
      title={sentence?.outOfDate ? COPY.voice.editor.states.outOfDate : undefined}
    >
      {#each peaks as peak, index (index)}
        {@const at = span.startMs + ((index + 0.5) / peaks.length) * (span.endMs - span.startMs)}
        <span
          class={cn("min-h-0.5 flex-1 rounded-full", at <= positionMs ? "bg-primary" : "bg-muted-foreground/30")}
          style:height="{Math.min(sentence?.peaks.length ? peak / loudest : peak, 1) * 100}%"
        ></span>
      {/each}
      {#if colours[span.id] !== undefined}
        <span
          class="absolute inset-x-0 bottom-0 h-0.5 rounded-full opacity-70"
          style:background-color="var(--speaker-{colours[span.id]})"
        ></span>
      {/if}
    </div>
  {/each}
  {#if word}
    <div
      class="pointer-events-none absolute inset-y-0 rounded-sm bg-primary/15 ring-1 ring-primary/40"
      style:left="{percent(word.startMs)}%"
      style:width="{Math.max(percent(word.endMs - word.startMs), 0.2)}%"
    ></div>
  {/if}
  <div class="pointer-events-none absolute inset-y-0 w-0.5 rounded-full bg-primary" style:left="{percent(positionMs)}%"></div>
</div>
