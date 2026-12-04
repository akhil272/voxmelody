<script lang="ts">
  import ArrowRightIcon from "@lucide/svelte/icons/arrow-right";
  import CircleCheckIcon from "@lucide/svelte/icons/circle-check";
  import FileAudioIcon from "@lucide/svelte/icons/file-audio";
  import FileUpIcon from "@lucide/svelte/icons/file-up";
  import LoaderCircleIcon from "@lucide/svelte/icons/loader-circle";
  import MessagesSquareIcon from "@lucide/svelte/icons/messages-square";
  import SparklesIcon from "@lucide/svelte/icons/sparkles";
  import VoiceButton from "#lib/components/voice/voice-button.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Slider } from "#lib/components/ui/slider/index.js";
  import { COPY, SPEED } from "#lib/constants.js";
  import { models } from "#lib/models/store.svelte.js";
  import { autosize } from "#lib/utils.js";
  import { exporter } from "#lib/voice/exporter.svelte.js";
  import { importer } from "#lib/voice/importer.svelte.js";
  import { playback } from "#lib/voice/playback.svelte.js";
  import { voice } from "#lib/voice/store.svelte.js";
  import type { VoiceChoice } from "#lib/voice/types.js";

  let { length, alert }: { length: string; alert: string | null } = $props();

  const copy = COPY.voice.quick;
  const generated = $derived(voice.project?.libraryId !== null && voice.project?.libraryId !== undefined);
  const stale = $derived(
    voice.pendingAll || !!voice.project?.renderOutOfDate || !!voice.project?.sentences.some(({ outOfDate }) => outOfDate),
  );
  /** Models without a pace control show no Speed (D029); cloned voices keep their own. */
  const paced = $derived(models.selected("voice")?.voice?.speed !== false && !voice.current?.cloned);
  /** Speakers and chapters still apply here; they are changed in the Studio. */
  const kept = $derived((voice.project?.speakers.length ?? 0) > 1 || (voice.project?.chapters.length ?? 0) > 0);
  const problem = $derived(alert ?? (voice.error ? COPY.voice.errors[voice.error] : null));

  function run() {
    if (!generated) return void voice.generate();
    return void (voice.pendingAll ? voice.updateAll() : voice.update());
  }

  function studio(then?: () => void) {
    void voice.setMode("studio").then(then);
  }
</script>

<!-- Quick Voice: text, a voice and Generate. Everything else waits in the Studio. -->
<div class="min-h-0 flex-1 overflow-y-auto">
  <div class="mx-auto flex w-full max-w-3xl flex-col gap-5 py-2">
    <div class="flex items-end justify-between gap-4">
      <div class="flex flex-col gap-0.5">
        <h2 class="text-lg font-semibold">{copy.title}</h2>
        <p class="text-sm text-muted-foreground">{copy.hint}</p>
      </div>
      <Button variant="outline" size="sm" onclick={() => studio()}>
        {copy.studio}
        <ArrowRightIcon />
      </Button>
    </div>
    <div class="overflow-hidden rounded-2xl border bg-card shadow-xs">
      <textarea
        use:autosize
        bind:value={voice.script}
        rows="8"
        spellcheck="true"
        aria-label={COPY.voice.script}
        placeholder={COPY.voice.placeholders.quick}
        class="block max-h-[50vh] min-h-40 w-full resize-none overflow-y-auto bg-transparent p-5 text-[0.9375rem] leading-relaxed outline-none select-text placeholder:text-muted-foreground"
        oninput={() => voice.clearError()}
      ></textarea>
      <div class="flex flex-wrap items-center justify-between gap-3 border-t bg-muted/40 px-4 py-3">
        <div class="flex min-w-0 flex-wrap items-center gap-3">
          {#if voice.choices.length > 0}
            <div class="w-60">
              <VoiceButton choice={voice.current} onchoose={(choice: VoiceChoice) => voice.choose(choice)} />
            </div>
          {/if}
          {#if paced}
            <div class="flex h-12 items-center gap-3 rounded-lg border bg-card px-3">
              <span class="text-xs font-medium text-muted-foreground">{COPY.voice.speed}</span>
              <div class="w-24"><Slider bind:value={voice.speed} {...SPEED} label={COPY.voice.speed} /></div>
              <span class="w-10 text-right text-xs font-semibold tabular-nums">{COPY.voice.speedValue(voice.speed)}</span>
            </div>
          {/if}
        </div>
        <div class="flex items-center gap-3" aria-live="polite">
          <span class="text-xs text-muted-foreground tabular-nums">{length}</span>
          {#if voice.rendering}
            <span class="flex items-center gap-1.5 text-sm text-muted-foreground">
              <LoaderCircleIcon class="size-4 animate-spin text-primary" />
              {copy.generating}
            </span>
            <Button variant="outline" size="sm" onclick={() => voice.cancelRender()}>{COPY.voice.cancel}</Button>
          {:else if generated && !stale}
            <span class="flex items-center gap-1.5 text-sm text-muted-foreground">
              <CircleCheckIcon class="size-4 text-success" />
              {COPY.voice.upToDate}
            </span>
          {:else}
            <Button disabled={!voice.ready && !(generated && stale)} onclick={run}>
              <SparklesIcon />
              {generated ? copy.update : COPY.voice.generate}
            </Button>
          {/if}
        </div>
      </div>
    </div>
    {#if problem}<p role="alert" class="text-sm text-destructive">{problem}</p>{/if}
    {#if kept}<p class="text-sm text-muted-foreground">{copy.kept}</p>{/if}
    <div class="grid grid-cols-3 gap-3">
      <button
        type="button"
        class="flex flex-col items-start gap-1.5 rounded-xl border bg-card p-3.5 text-left transition-colors outline-none hover:border-primary/40 focus-visible:ring-3 focus-visible:ring-ring/40"
        onclick={() => importer.pick()}
      >
        <FileUpIcon class="size-4 text-primary" />
        <span class="text-sm font-semibold">{copy.tips.book.title}</span>
        <span class="text-xs text-muted-foreground">{copy.tips.book.description}</span>
      </button>
      <button
        type="button"
        class="flex flex-col items-start gap-1.5 rounded-xl border bg-card p-3.5 text-left transition-colors outline-none hover:border-primary/40 focus-visible:ring-3 focus-visible:ring-ring/40"
        onclick={() => studio()}
      >
        <MessagesSquareIcon class="size-4 text-secondary" />
        <span class="text-sm font-semibold">{copy.tips.speakers.title}</span>
        <span class="text-xs text-muted-foreground">{copy.tips.speakers.description}</span>
      </button>
      <button
        type="button"
        class="flex flex-col items-start gap-1.5 rounded-xl border bg-card p-3.5 text-left transition-colors outline-none hover:border-primary/40 focus-visible:ring-3 focus-visible:ring-ring/40 disabled:pointer-events-none disabled:opacity-50"
        disabled={!playback.url}
        onclick={() => void exporter.show()}
      >
        <FileAudioIcon class="size-4 text-warning" />
        <span class="text-sm font-semibold">{copy.tips.export.title}</span>
        <span class="text-xs text-muted-foreground">{copy.tips.export.description}</span>
      </button>
    </div>
  </div>
</div>
