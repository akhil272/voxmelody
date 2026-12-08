<script lang="ts">
  import ArrowUpRightIcon from "@lucide/svelte/icons/arrow-up-right";
  import MinusIcon from "@lucide/svelte/icons/minus";
  import PlusIcon from "@lucide/svelte/icons/plus";
  import SlidersHorizontalIcon from "@lucide/svelte/icons/sliders-horizontal";
  import Field from "#lib/components/shared/field.svelte";
  import ModelField from "#lib/components/shared/model-field.svelte";
  import SpeakersPanel from "#lib/components/voice/speakers-panel.svelte";
  import VoiceAdvanced from "#lib/components/voice/voice-advanced.svelte";
  import VoiceNarrator from "#lib/components/voice/voice-narrator.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Card } from "#lib/components/ui/card/index.js";
  import { Slider } from "#lib/components/ui/slider/index.js";
  import { COPY, PAUSE, ROUTES, SPEED } from "#lib/constants.js";
  import { models } from "#lib/models/store.svelte.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import { countOwnVoices, wordsIn } from "#lib/utils.js";
  import { inspector } from "#lib/voice/inspector.svelte.js";
  import { listening } from "#lib/voice/listening.svelte.js";
  import { speakers } from "#lib/voice/speakers.svelte.js";
  import { voice } from "#lib/voice/store.svelte.js";
  import { words } from "#lib/voice/words.svelte.js";

  const copy = COPY.voice;
  const panel = copy.panel;
  const busy = $derived(voice.previewing);
  const ownVoices = $derived(countOwnVoices(voice.project?.sentences ?? []));
  /** Models without a pace control show no speed (D029); Pocket TTS keeps a recording's own pace. */
  const paced = $derived(
    models.selected("voice")?.voice?.family !== "pocket" && models.selected("voice")?.voice?.speed !== false,
  );
  /** Words in this script that are said another way. */
  const respelled = $derived(wordsIn(voice.script, words.effective).length);
  const checking = $derived(listening.installed || listening.flagged.length > 0);
</script>

<!-- Narration: the voice and its pace; everything else waits under Advanced controls. It scrolls inside, never under the player. -->
<Card class="max-h-full min-h-0 w-72 shrink-0 gap-0 self-start p-0">
  <header class="flex items-center justify-between gap-2 border-b px-4 py-3">
    <h2 class="font-heading text-lg font-semibold">{panel.narration}</h2>
    <Button variant="ghost" size="sm" class="text-muted-foreground" href={ROUTES.models}>
      {panel.models}
      <ArrowUpRightIcon />
    </Button>
  </header>
  <div class="flex min-h-0 flex-col gap-5 overflow-y-auto p-4 [scrollbar-width:thin]">
    {#if speakers.list.length > 1}
      <SpeakersPanel />
    {:else if voice.choices.length > 0}
      <VoiceNarrator disabled={busy} />
    {/if}
    {#if ownVoices > 0}
      <!-- The project's voice reaches sentences without their own. -->
      <p class="-mt-3 flex items-center justify-between gap-2 text-xs text-muted-foreground">
        {copy.ownVoices(ownVoices)}
        <Button variant="link" size="inline" onclick={() => voice.resetOwnVoices()}>{copy.reset}</Button>
      </p>
    {/if}
    {#if paced}
      <Field label={panel.speed} hint={copy.speedValue(voice.speed)}>
        <Slider bind:value={voice.speed} {...SPEED} label={panel.speed} disabled={busy} />
      </Field>
    {/if}
    <!-- The gaps between sentences and paragraphs, for every model; changing them only joins the audio again. -->
    <Field label={copy.pauses} hint={copy.pauseValue(voice.pause)}>
      <Slider bind:value={voice.pause} {...PAUSE} label={copy.pauses} disabled={busy} />
    </Field>
    {#if voice.current?.cloned}<Button variant="outline" href={ROUTES.voices}>{copy.manageVoices}</Button>{/if}
    <section class="flex flex-col gap-4 border-t pt-3" aria-label={panel.advanced}>
      <button
        type="button"
        class="-mx-1 flex items-center gap-2 rounded-md px-1 py-1 text-sm font-medium outline-none hover:text-primary focus-visible:ring-3 focus-visible:ring-ring/40"
        aria-expanded={preferences.advanced}
        onclick={() => preferences.setAdvanced(!preferences.advanced)}
      >
        <SlidersHorizontalIcon class="size-4 text-muted-foreground" />
        <span class="flex-1 text-left">{panel.advanced}</span>
        {#if preferences.advanced}<MinusIcon class="size-4" />{:else}<PlusIcon class="size-4" />{/if}
      </button>
      {#if preferences.advanced}
        <ModelField kind="voice" disabled={busy} />
        <VoiceAdvanced />
        <Field label={panel.pronunciation}>
          <Button variant="outline" size="sm" class="w-full" onclick={() => (inspector.review = "words")}>
            {respelled > 0 ? panel.editPronunciation(respelled) : panel.addPronunciation}
          </Button>
        </Field>
        {#if checking}
          <Field label={panel.check}>
            <Button variant="outline" size="sm" class="w-full" onclick={() => (inspector.review = "check")}>
              {listening.flagged.length > 0 ? panel.review(listening.flagged.length) : panel.reviewAll}
            </Button>
          </Field>
        {/if}
      {/if}
    </section>
  </div>
</Card>
