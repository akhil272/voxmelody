<script lang="ts">
  import ChevronDownIcon from "@lucide/svelte/icons/chevron-down";
  import EllipsisIcon from "@lucide/svelte/icons/ellipsis";
  import LayersIcon from "@lucide/svelte/icons/layers";
  import LockIcon from "@lucide/svelte/icons/lock";
  import PlayIcon from "@lucide/svelte/icons/play";
  import RefreshCwIcon from "@lucide/svelte/icons/refresh-cw";
  import SparklesIcon from "@lucide/svelte/icons/sparkles";
  import MenuItem from "#lib/components/shared/menu-item.svelte";
  import DeliveryForm from "#lib/components/voice/delivery-form.svelte";
  import PronunciationForm from "#lib/components/voice/pronunciation-form.svelte";
  import VoicePicker from "#lib/components/voice/voice-picker.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Popover, PopoverContent, PopoverTrigger } from "#lib/components/ui/popover/index.js";
  import {
    COPY,
    FINE_SPEED_OPTIONS,
    MAX_RESPELL_LENGTH,
    MAX_TAKE_SENTENCES,
    PAUSE_AFTER_OPTIONS,
    SPEED_OPTIONS,
  } from "#lib/constants.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import type { OwnChange } from "#lib/projects/types.js";
  import { activeDelivery, cn, commonOf, contextSentences, deliveryLabel, deliveryTint, isRespellable, sentenceNumber, sharedDelivery } from "#lib/utils.js";
  import { voice } from "#lib/voice/store.svelte.js";
  import { takes } from "#lib/voice/takes.svelte.js";
  import type { VoiceChoice } from "#lib/voice/types.js";

  interface Props {
    /** The selected sentences, or the one the caret is in. */
    ids: number[];
    /** The selected text; empty when only the caret is placed. */
    text: string;
  }

  let { ids, text }: Props = $props();

  const copy = COPY.voice.toolbar;
  let open = $state<"voice" | "pace" | "more" | "words" | "delivery" | null>(null);
  const sentences = $derived(voice.project?.sentences ?? []);
  const chosen = $derived(sentences.filter(({ id }) => ids.includes(id)));
  const respell = $derived(ids.length === 1 && isRespellable(text, MAX_RESPELL_LENGTH));
  const locked = $derived(chosen.length > 0 && chosen.every(({ own }) => own.locked));
  const cloned = $derived(!!voice.current?.cloned && chosen.every(({ own }) => !own.voice));
  /** Delivery shows only when every chosen sentence's voice is expressive. */
  const expressive = $derived(sharedDelivery(chosen) !== null);
  /** The delivery every chosen sentence has, named on the button. */
  const delivery = $derived.by(() => {
    const said = chosen.map(activeDelivery);
    return commonOf(said.map((item) => JSON.stringify(item))) ? said[0] : null;
  });
  /** Only some of a sentence's words are selected; delivery still changes all of it. */
  const partial = $derived(!!text.trim() && !!chosen.at(-1) && (!text.includes(chosen[0].text) || !text.includes(chosen.at(-1)!.text)));
  /** Speed shows only when every chosen sentence's voice has a pace control. */
  const paced = $derived(chosen.every(({ speed }) => speed));
  /** Every chosen sentence's voice reads differently each time. */
  const retake = $derived(
    chosen.length > 0 && chosen.length <= MAX_TAKE_SENTENCES && chosen.every(({ newTake }) => newTake),
  );
  const speeds = $derived(preferences.advanced ? FINE_SPEED_OPTIONS : SPEED_OPTIONS);
  // The current choices, checked in their menus; mixed selections check nothing.
  const speed = $derived(commonOf(chosen.map(({ own }) => own.speed ?? null)));
  const pause = $derived(commonOf(chosen.map(({ own }) => own.pauseAfter ?? null)));
  const single = $derived(chosen.length === 1 ? chosen[0] : null);
  const label = $derived(single ? copy.sentence(sentenceNumber(sentences, single.id)) : copy.count(chosen.length));

  function setOpen(menu: typeof open, next: boolean) {
    open = next ? menu : open === menu ? null : open;
  }

  async function change(next: OwnChange) {
    open = null;
    await voice.changeSentences(ids, next);
  }

  /** Choosing the project's own voice clears the sentence's voice instead of keeping a copy of it. */
  function chooseVoice({ voice: picked }: VoiceChoice) {
    const project = voice.project?.voice;
    const same = project && (voice.project?.speakers.length ?? 0) < 2 && picked.model === project.model && picked.id === project.voice;
    void change({ voice: same ? null : { model: picked.model, voice: picked.id } });
  }

  function showTakes() {
    open = null;
    if (single) takes.open(single.id);
  }

  /** The line with the paragraphs before and after it, to hear how a turn lands. */
  function playContext() {
    open = null;
    if (single) void voice.playSentences(contextSentences(sentences, single.id));
  }

  async function copyText() {
    open = null;
    await navigator.clipboard.writeText(chosen.map(({ text }) => text).join(" "));
  }
</script>

<!-- Docked above the script, so it never covers the words being worked on. -->
<!-- Narrow windows keep the menus' words and show the plain actions as icons. -->
<div
  class="@container flex h-11 shrink-0 items-center gap-1 overflow-x-auto border-b bg-muted/40 px-2 [scrollbar-width:none]"
  role="toolbar"
  aria-label={copy.label(chosen.length)}
>
  {#if chosen.length === 0}
    <p class="truncate px-2 text-xs text-muted-foreground" title={copy.hint}>{copy.hint}</p>
  {:else}
    <span class="hidden px-2 text-xs font-medium whitespace-nowrap text-muted-foreground tabular-nums @xl:inline">{label}</span>
    <Button variant="ghost" size="sm" aria-label={copy.play} title={copy.play} onclick={() => voice.playSentences(ids)}>
      <PlayIcon />
      <span class="hidden @3xl:inline">{copy.play}</span>
    </Button>
    {#if retake}
      <Button
        variant="ghost"
        size="sm"
        class="text-primary"
        aria-label={copy.newTake}
        title={copy.newTake}
        disabled={voice.rendering}
        onclick={() => voice.newTakes(ids, 1)}
      >
        <RefreshCwIcon />
        <span class="hidden @3xl:inline">{copy.newTake}</span>
      </Button>
    {/if}
    <div class="mx-1 h-4 w-px bg-border"></div>
    <Popover open={open === "voice"} onOpenChange={(next) => setOpen("voice", next)}>
      <PopoverTrigger>
        {#snippet child({ props })}
          <Button variant="ghost" size="sm" {...props}>{copy.voice}<ChevronDownIcon /></Button>
        {/snippet}
      </PopoverTrigger>
      <PopoverContent class="w-[420px] max-w-[calc(100vw-2rem)] p-0" align="start">
        <VoicePicker onchoose={chooseVoice} onclose={() => (open = null)} />
      </PopoverContent>
    </Popover>
    {#if expressive}
      <Popover open={open === "delivery"} onOpenChange={(next) => setOpen("delivery", next)}>
        <PopoverTrigger>
          {#snippet child({ props })}
            <Button variant="ghost" size="sm" {...props} style={delivery ? `background-color: ${deliveryTint(delivery)}` : undefined}>
              {#if delivery}<SparklesIcon />{deliveryLabel(delivery)}{:else}{COPY.voice.delivery.button}{/if}
              <ChevronDownIcon />
            </Button>
          {/snippet}
        </PopoverTrigger>
        <PopoverContent class="w-96 p-4" align="start">
          <DeliveryForm {ids} {partial} onclose={() => (open = null)} />
        </PopoverContent>
      </Popover>
    {/if}
    <Popover open={open === "pace"} onOpenChange={(next) => setOpen("pace", next)}>
      <PopoverTrigger>
        {#snippet child({ props })}
          <Button variant="ghost" size="sm" {...props}>{copy.pace}<ChevronDownIcon /></Button>
        {/snippet}
      </PopoverTrigger>
      <PopoverContent class="max-h-[min(28rem,var(--bits-popover-content-available-height))] w-48 overflow-y-auto p-1" align="start">
        {#if !cloned && paced}
          <p class="px-2 pt-1.5 pb-1 text-xs font-medium text-muted-foreground">{copy.speed}</p>
          <MenuItem checked={speed?.value === null} onclick={() => change({ speed: null })}>{copy.sameAsProject}</MenuItem>
          {#each speeds as option (option)}
            <MenuItem checked={speed?.value === option} onclick={() => change({ speed: option })}>
              {COPY.voice.speedValue(option)}
            </MenuItem>
          {/each}
          <div class="my-1 h-px bg-border"></div>
        {/if}
        <p class="px-2 pt-1.5 pb-1 text-xs font-medium text-muted-foreground">{copy.pauseAfter}</p>
        {#each PAUSE_AFTER_OPTIONS as option (option.label)}
          <MenuItem checked={pause?.value === option.value} onclick={() => change({ pauseAfter: option.value })}>
            {copy.pauses[option.label]}
          </MenuItem>
        {/each}
      </PopoverContent>
    </Popover>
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
    <Button
      variant="ghost"
      size="sm"
      class={cn(locked && "bg-warning-muted text-warning hover:bg-warning-muted")}
      aria-pressed={locked}
      aria-label={locked ? copy.locked : copy.lock}
      title={copy.lockHint}
      onclick={() => change({ lock: !locked })}
    >
      <LockIcon />
      <span class="hidden @3xl:inline">{locked ? copy.locked : copy.lock}</span>
    </Button>
    <Popover open={open === "more"} onOpenChange={(next) => setOpen("more", next)}>
      <PopoverTrigger>
        {#snippet child({ props })}
          <Button variant="ghost" size="icon" class="size-8" aria-label={copy.more} title={copy.more} {...props}><EllipsisIcon /></Button>
        {/snippet}
      </PopoverTrigger>
      <PopoverContent class="w-56 p-1" align="end">
        <MenuItem onclick={() => change({ reset: true })}>{copy.reset}</MenuItem>
        <MenuItem onclick={copyText}>{copy.copy}</MenuItem>
        {#if single && (voice.project?.speakers.length ?? 0) > 1}
          <MenuItem onclick={playContext}>{COPY.voice.speakers.context}</MenuItem>
        {/if}
      </PopoverContent>
    </Popover>
    {#if single && single.takeCount > 0}
      <Button
        variant="ghost"
        size="sm"
        class="ml-auto"
        aria-label={copy.takeCount(single.takeCount)}
        title={copy.takeCount(single.takeCount)}
        onclick={showTakes}
      >
        <LayersIcon />
        <span class="hidden @2xl:inline">{copy.takeCount(single.takeCount)}</span>
        <span class="tabular-nums @2xl:hidden">{single.takeCount}</span>
      </Button>
    {/if}
  {/if}
</div>
