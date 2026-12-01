<script lang="ts">
  import ChevronDownIcon from "@lucide/svelte/icons/chevron-down";
  import EllipsisIcon from "@lucide/svelte/icons/ellipsis";
  import PlayIcon from "@lucide/svelte/icons/play";
  import RefreshCwIcon from "@lucide/svelte/icons/refresh-cw";
  import DeliveryForm from "#lib/components/voice/delivery-form.svelte";
  import PronunciationForm from "#lib/components/voice/pronunciation-form.svelte";
  import VoicePicker from "#lib/components/voice/voice-picker.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Popover, PopoverContent, PopoverTrigger } from "#lib/components/ui/popover/index.js";
  import { COPY, MAX_RESPELL_LENGTH, PAUSE_AFTER_OPTIONS, SPEED_OPTIONS } from "#lib/constants.js";
  import { contextSentences, isRespellable, sharedDelivery } from "#lib/utils.js";
  import type { OwnChange } from "#lib/projects/types.js";
  import { voice } from "#lib/voice/store.svelte.js";
  import { takes } from "#lib/voice/takes.svelte.js";
  import type { VoiceChoice } from "#lib/voice/types.js";

  interface Props {
    ids: number[];
    anchor: { left: number; top: number };
    /** The selected text. */
    text: string;
  }

  let { ids, anchor, text }: Props = $props();

  const copy = COPY.voice.toolbar;
  let open = $state<"voice" | "speed" | "pause" | "more" | "words" | "delivery" | null>(null);
  const respell = $derived(ids.length === 1 && isRespellable(text, MAX_RESPELL_LENGTH));
  const chosen = $derived(voice.project?.sentences.filter(({ id }) => ids.includes(id)) ?? []);
  const locked = $derived(chosen.length > 0 && chosen.every(({ own }) => own.locked));
  const cloned = $derived(!!voice.current?.cloned && chosen.every(({ own }) => !own.voice));
  /** Delivery shows only when every selected sentence's voice is expressive. */
  const expressive = $derived(sharedDelivery(chosen) !== null);
  /** Speed shows only when every selected sentence's voice has a pace control. */
  const paced = $derived(chosen.every(({ speed }) => speed));
  /** Every selected sentence's voice reads differently each time. */
  const retake = $derived(chosen.length > 0 && chosen.every(({ newTake }) => newTake));

  function showTakes() {
    open = null;
    takes.open(ids[0]);
  }

  async function change(next: OwnChange) {
    open = null;
    await voice.changeSentences(ids, next);
  }

  function setOpen(menu: typeof open, next: boolean) {
    open = next ? menu : open === menu ? null : open;
  }

  /** The line with the paragraphs before and after it, to hear how a turn lands. */
  function playContext() {
    open = null;
    void voice.playSentences(contextSentences(voice.project?.sentences ?? [], ids[0]));
  }

  async function copyText() {
    open = null;
    await navigator.clipboard.writeText(chosen.map(({ text }) => text).join(" "));
  }
</script>

<!-- Sits just above the selection; Escape and clicking elsewhere close its menus, never trapping focus. -->
<div
  class="absolute z-20 flex -translate-y-full items-center gap-1 rounded-xl border bg-popover p-1 shadow-lg"
  style:left="{Math.max(anchor.left - 8, 8)}px"
  style:top="{Math.max(anchor.top - 8, 44)}px"
  role="toolbar"
  aria-label={copy.label(ids.length)}
>
  <span class="px-2 text-xs whitespace-nowrap text-muted-foreground tabular-nums">{copy.count(ids.length)}</span>
  <Button variant="ghost" size="sm" onclick={() => voice.playSentences(ids)}>
    <PlayIcon />
    {copy.play}
  </Button>
  {#if retake}
    <Button variant="ghost" size="sm" disabled={voice.rendering} onclick={() => voice.newTakes(ids, 1)}>
      <RefreshCwIcon />
      {copy.newTake}
    </Button>
  {/if}
  {#if respell}
    <Popover open={open === "words"} onOpenChange={(next) => setOpen("words", next)}>
      <PopoverTrigger>
        {#snippet child({ props })}
          <Button variant="ghost" size="sm" {...props}>{COPY.voice.words.button}</Button>
        {/snippet}
      </PopoverTrigger>
      <PopoverContent class="w-96 p-4" align="start">
        <PronunciationForm word={text} sentence={ids[0]} onclose={() => (open = null)} />
      </PopoverContent>
    </Popover>
  {/if}
  <Popover open={open === "voice"} onOpenChange={(next) => setOpen("voice", next)}>
    <PopoverTrigger>
      {#snippet child({ props })}
        <Button variant="ghost" size="sm" {...props}>{copy.voice}<ChevronDownIcon /></Button>
      {/snippet}
    </PopoverTrigger>
    <PopoverContent class="w-[420px] max-w-[calc(100vw-2rem)] p-0" align="start">
      <VoicePicker
        onchoose={({ voice: picked }: VoiceChoice) => change({ voice: { model: picked.model, voice: picked.id } })}
        onclose={() => (open = null)}
      />
    </PopoverContent>
  </Popover>
  {#if expressive}
    <Popover open={open === "delivery"} onOpenChange={(next) => setOpen("delivery", next)}>
      <PopoverTrigger>
        {#snippet child({ props })}
          <Button variant="ghost" size="sm" {...props}>{COPY.voice.delivery.button}<ChevronDownIcon /></Button>
        {/snippet}
      </PopoverTrigger>
      <PopoverContent class="w-96 p-4" align="start">
        <DeliveryForm {ids} onclose={() => (open = null)} />
      </PopoverContent>
    </Popover>
  {/if}
  {#if !cloned && paced}
    <Popover open={open === "speed"} onOpenChange={(next) => setOpen("speed", next)}>
      <PopoverTrigger>
        {#snippet child({ props })}
          <Button variant="ghost" size="sm" {...props}>{copy.speed}<ChevronDownIcon /></Button>
        {/snippet}
      </PopoverTrigger>
      <PopoverContent class="w-40 p-1" align="start">
        {#each SPEED_OPTIONS as speed (speed)}
          <Button variant="ghost" size="sm" class="w-full justify-start" onclick={() => change({ speed })}>
            {COPY.voice.speedValue(speed)}
          </Button>
        {/each}
        <Button variant="ghost" size="sm" class="w-full justify-start" onclick={() => change({ speed: null })}>
          {copy.projectSpeed}
        </Button>
      </PopoverContent>
    </Popover>
  {/if}
  <Popover open={open === "pause"} onOpenChange={(next) => setOpen("pause", next)}>
    <PopoverTrigger>
      {#snippet child({ props })}
        <Button variant="ghost" size="sm" {...props}>{copy.pauseAfter}<ChevronDownIcon /></Button>
      {/snippet}
    </PopoverTrigger>
    <PopoverContent class="w-40 p-1" align="start">
      {#each PAUSE_AFTER_OPTIONS as option (option.label)}
        <Button variant="ghost" size="sm" class="w-full justify-start" onclick={() => change({ pauseAfter: option.value })}>
          {copy.pauses[option.label]}
        </Button>
      {/each}
    </PopoverContent>
  </Popover>
  <Popover open={open === "more"} onOpenChange={(next) => setOpen("more", next)}>
    <PopoverTrigger>
      {#snippet child({ props })}
        <Button variant="ghost" size="icon" aria-label={copy.more} title={copy.more} {...props}><EllipsisIcon /></Button>
      {/snippet}
    </PopoverTrigger>
    <PopoverContent class="w-52 p-1" align="end">
      <Button variant="ghost" size="sm" class="w-full justify-start" onclick={() => change({ lock: !locked })}>
        {locked ? copy.unlock : copy.lock}
      </Button>
      <Button variant="ghost" size="sm" class="w-full justify-start" onclick={() => change({ reset: true })}>
        {copy.reset}
      </Button>
      {#if ids.length === 1}
        <Button variant="ghost" size="sm" class="w-full justify-start" onclick={showTakes}>{copy.takes}</Button>
      {/if}
      <Button variant="ghost" size="sm" class="w-full justify-start" onclick={copyText}>{copy.copy}</Button>
      {#if (voice.project?.speakers.length ?? 0) > 1}
        <Button variant="ghost" size="sm" class="w-full justify-start" onclick={playContext}>
          {COPY.voice.speakers.context}
        </Button>
      {/if}
    </PopoverContent>
  </Popover>
</div>
