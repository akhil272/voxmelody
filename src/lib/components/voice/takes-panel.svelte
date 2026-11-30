<script lang="ts">
  import XIcon from "@lucide/svelte/icons/x";
  import TakeRow from "#lib/components/voice/take-row.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Card } from "#lib/components/ui/card/index.js";
  import Switch from "#lib/components/ui/switch/switch.svelte";
  import { COPY, MAX_NEW_TAKES } from "#lib/constants.js";
  import { takeLabel } from "#lib/utils.js";
  import { voice } from "#lib/voice/store.svelte.js";
  import { takes } from "#lib/voice/takes.svelte.js";

  const copy = COPY.voice.takes;
  const sentences = $derived(voice.project?.sentences ?? []);
  const index = $derived(sentences.findIndex(({ id }) => id === takes.sentence));
  const sentence = $derived(index >= 0 ? sentences[index] : null);
  /** The settings the sentence is spoken with now, to tell what sets each take apart. */
  const settings = $derived.by(() => {
    const project = voice.project;
    if (!project || !sentence) return null;
    const { own } = sentence;
    if (own.locked) return own.locked;
    return {
      ...project.voice,
      ...(own.voice ? { model: own.voice.model, voice: own.voice.voice } : {}),
      speed: own.speed ?? project.voice.speed,
    };
  });

  // The list follows renders and edits of the project.
  $effect(() => {
    void voice.project;
    void takes.refresh();
  });
</script>

<Card class="max-h-full w-80 shrink-0 gap-4 self-start">
  {#if sentence}
    <div class="flex items-start justify-between gap-2">
      <h2 class="pt-1.5 text-sm font-semibold">{copy.title(index + 1, takes.list.length)}</h2>
      <Button variant="ghost" size="icon" aria-label={copy.close} title={copy.close} onclick={() => takes.close()}>
        <XIcon />
      </Button>
    </div>
    <blockquote class="line-clamp-4 shrink-0 border-l-2 border-primary/40 pl-3 text-sm text-muted-foreground">
      {sentence.text}
    </blockquote>
    <div class="-mx-4 flex min-h-0 flex-col gap-0.5 overflow-y-auto px-4 [scrollbar-width:thin]" role="radiogroup">
      {#each [...takes.list].reverse() as take (take.key)}
        {@const label = takeLabel(take, sentence.text, settings)}
        <TakeRow
          {take}
          {label}
          voiceName={label.kind === "voice" ? voice.voiceName(label.model, label.voice) : ""}
          playing={takes.isPlaying(take)}
          onchoose={() => takes.choose(take)}
          onplay={() => takes.play(take)}
          onkeep={() => takes.keep(take)}
          onremove={() => takes.remove(take)}
        />
      {:else}
        <p class="py-2 text-sm text-muted-foreground">{copy.none}</p>
      {/each}
    </div>
    {#if sentence.newTake}
      <div class="flex gap-2">
        <Button class="flex-1" disabled={voice.rendering} onclick={() => takes.make(1)}>{copy.newTake}</Button>
        <Button class="flex-1" variant="outline" disabled={voice.rendering} onclick={() => takes.make(MAX_NEW_TAKES)}>
          {copy.tryThree}
        </Button>
      </div>
      {#if takes.making}<p class="text-sm text-muted-foreground" aria-live="polite">{copy.making}</p>{/if}
    {:else}
      <p class="text-sm text-muted-foreground">{copy.oneReading}</p>
    {/if}
    <Switch checked={takes.context} label={copy.context} onchange={(next: boolean) => (takes.context = next)} />
  {/if}
</Card>
