<script lang="ts">
  import ArrowLeftRightIcon from "@lucide/svelte/icons/arrow-left-right";
  import HeadphonesIcon from "@lucide/svelte/icons/headphones";
  import SampleButton from "#lib/components/voice/sample-button.svelte";
  import VoicePicker from "#lib/components/voice/voice-picker.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Popover, PopoverContent, PopoverTrigger } from "#lib/components/ui/popover/index.js";
  import { COPY } from "#lib/constants.js";
  import { artSeed, describeVoice, drawVoiceArt, easeToward } from "#lib/utils.js";
  import { voice } from "#lib/voice/store.svelte.js";
  import type { VoiceChoice } from "#lib/voice/types.js";

  let { disabled }: { disabled?: boolean } = $props();

  const copy = COPY.voice.picker;
  let open = $state(false);
  let canvas = $state<HTMLCanvasElement | null>(null);
  let width = $state(0);

  const choice = $derived(voice.current);
  const seed = $derived(artSeed(choice?.key ?? ""));
  /** The ribbon comes alive while the voice's sample plays. */
  const playing = $derived(!!choice && voice.sample?.key === choice.key && voice.sample.playing);

  // The waves keep their place between previews; energy eases in and out so they never jump.
  let phase = 0;
  let energy = 0;
  let frame = 0;
  let last = 0;

  function step(now: number) {
    const elapsed = last ? Math.min(now - last, 64) : 16;
    last = now;
    energy = easeToward(energy, playing ? 1 : 0, elapsed, playing ? 220 : 420);
    phase += (elapsed / 1000) * (0.25 + 1.9 * energy);
    if (canvas) drawVoiceArt(canvas, seed, phase, energy);
    frame = playing || energy > 0 ? requestAnimationFrame(step) : 0;
    if (!frame) last = 0;
  }

  $effect(() => {
    void width;
    void seed;
    const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (!canvas) return;
    if (still || (!playing && energy === 0)) {
      drawVoiceArt(canvas, seed, phase, 0);
      return;
    }
    if (!frame) frame = requestAnimationFrame(step);
  });

  $effect(() => () => {
    cancelAnimationFrame(frame);
    frame = 0;
  });

  function choose(next: VoiceChoice) {
    voice.choose(next);
    open = false;
  }
</script>

<!-- The narrator on a preview card: its ribbon, name and language, the sample, and Change voice under it. -->
<section class="flex flex-col gap-2.5" aria-label={COPY.voice.panel.voice}>
  <div
    bind:clientWidth={width}
    class="relative h-36 overflow-hidden rounded-xl bg-linear-145 from-cover via-cover to-cover-deep text-cover-foreground shadow-sm"
  >
    <div class="absolute -top-10 -right-8 size-40 rounded-full bg-cover-glow/50 blur-3xl" aria-hidden="true"></div>
    <canvas bind:this={canvas} class="absolute inset-0 size-full" aria-hidden="true"></canvas>
    <div class="absolute right-14 bottom-3 left-4 flex min-w-0 flex-col">
      <strong class="truncate font-heading text-2xl leading-tight font-semibold tracking-tight text-primary-foreground">
        {choice?.voice.name ?? copy.none}
      </strong>
      {#if choice}<span class="truncate text-xs text-cover-foreground">{describeVoice(choice, true)}</span>{/if}
    </div>
    {#if choice}
      <SampleButton
        {choice}
        icon={HeadphonesIcon}
        class="absolute right-3 bottom-3 size-10 border border-primary-foreground/35 bg-primary-foreground/10 text-primary-foreground backdrop-blur-sm hover:bg-primary-foreground/25 hover:text-primary-foreground"
      />
    {/if}
  </div>
  <Popover bind:open>
    <PopoverTrigger {disabled}>
      {#snippet child({ props })}
        <Button variant="outline" size="sm" class="w-full" {disabled} {...props}>
          <ArrowLeftRightIcon />
          {choice ? copy.change : copy.choose}
        </Button>
      {/snippet}
    </PopoverTrigger>
    <PopoverContent class="w-[420px] max-w-[calc(100vw-2rem)] p-0" align="end" side="left">
      <VoicePicker onchoose={choose} onclose={() => (open = false)} />
    </PopoverContent>
  </Popover>
</section>
