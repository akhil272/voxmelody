<script lang="ts">
  import ArrowUpRightIcon from "@lucide/svelte/icons/arrow-up-right";
  import MinusIcon from "@lucide/svelte/icons/minus";
  import PlusIcon from "@lucide/svelte/icons/plus";
  import RotateCcwIcon from "@lucide/svelte/icons/rotate-ccw";
  import SlidersHorizontalIcon from "@lucide/svelte/icons/sliders-horizontal";
  import MusicAdvanced from "#lib/components/music/music-advanced.svelte";
  import Field from "#lib/components/shared/field.svelte";
  import ModelField from "#lib/components/shared/model-field.svelte";
  import OptionSelect from "#lib/components/shared/option-select.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Card } from "#lib/components/ui/card/index.js";
  import { Slider } from "#lib/components/ui/slider/index.js";
  import {
    BPM,
    COPY,
    LENGTH,
    LENGTH_MODES,
    MUSIC_KEYS,
    ROUTES,
    SONG_LANGUAGES,
    SONG_LENGTH,
    TEMPO_MODES,
  } from "#lib/constants.js";
  import { music } from "#lib/music/store.svelte.js";
  import type { LengthMode, TempoMode } from "#lib/music/types.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import { formatTime } from "#lib/utils.js";

  const copy = COPY.music;
  const custom = $derived(music.tempo === "custom");
  const customLength = $derived(music.songLength === "custom");
</script>

<!-- Track settings: the model, because it decides what can be made, and the length; the rest waits under Advanced controls. -->
<Card class="max-h-full min-h-0 w-72 shrink-0 gap-0 self-start p-0">
  <header class="flex items-center justify-between gap-2 border-b px-4 py-3">
    <h2 class="font-heading text-lg font-semibold">{copy.settings}</h2>
    <Button variant="ghost" size="sm" class="text-muted-foreground" href={ROUTES.models}>
      {copy.models}
      <ArrowUpRightIcon />
    </Button>
  </header>
  <div class="flex min-h-0 flex-col gap-5 overflow-y-auto p-4 [scrollbar-width:thin]">
    <ModelField kind="music" fits={music.fits} always />
    {#if music.isSong}
      <Field label={copy.songLength} hint={customLength ? formatTime(music.songSeconds) : undefined}>
        <OptionSelect
          label={copy.songLength}
          value={music.songLength}
          options={LENGTH_MODES}
          onchange={(mode: string) => (music.songLength = mode as LengthMode)}
        />
        {#if customLength}
          <Slider bind:value={music.songSeconds} {...SONG_LENGTH} label={copy.songLength} tone="music" />
        {/if}
      </Field>
    {:else}
      <Field label={copy.duration} hint={formatTime(music.seconds)}>
        <Slider bind:value={music.seconds} {...LENGTH} label={copy.duration} tone="music" />
      </Field>
    {/if}
    <section class="flex flex-col gap-4 border-t pt-3" aria-label={copy.advanced}>
      <button
        type="button"
        class="-mx-1 flex items-center gap-2 rounded-md px-1 py-1 text-sm font-medium outline-none hover:text-secondary focus-visible:ring-3 focus-visible:ring-ring/40"
        aria-expanded={preferences.advanced}
        onclick={() => preferences.setAdvanced(!preferences.advanced)}
      >
        <SlidersHorizontalIcon class="size-4 text-muted-foreground" />
        <span class="flex-1 text-left">{copy.advanced}</span>
        {#if preferences.advanced}<MinusIcon class="size-4" />{:else}<PlusIcon class="size-4" />{/if}
      </button>
      {#if preferences.advanced}
        <!-- Only what the chosen model follows. -->
        {#if music.features?.tempo}
          <Field label={copy.tempo} hint={custom ? copy.bpm(music.bpm) : undefined}>
            <OptionSelect
              label={copy.tempo}
              value={music.tempo}
              options={TEMPO_MODES}
              onchange={(mode: string) => (music.tempo = mode as TempoMode)}
            />
            {#if custom}<Slider bind:value={music.bpm} {...BPM} label={copy.tempo} tone="music" />{/if}
          </Field>
          <Field label={copy.key}>
            <OptionSelect label={copy.key} value={music.key} options={MUSIC_KEYS} onchange={(key: string) => (music.key = key)} />
          </Field>
        {/if}
        {#if music.isSong && music.features?.language}
          <Field label={copy.language}>
            <OptionSelect
              label={copy.language}
              value={music.language}
              options={SONG_LANGUAGES}
              onchange={(language: string) => (music.language = language)}
            />
          </Field>
        {/if}
        <MusicAdvanced />
        <Button
          variant="ghost"
          size="sm"
          class="-ml-2 self-start text-muted-foreground"
          disabled={!music.customised}
          onclick={() => music.resetAdvanced()}
        >
          <RotateCcwIcon />
          {copy.resetAdvanced}
        </Button>
      {/if}
    </section>
  </div>
</Card>
