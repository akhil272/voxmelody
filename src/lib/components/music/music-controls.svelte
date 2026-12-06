<script lang="ts">
  import ArrowUpRightIcon from "@lucide/svelte/icons/arrow-up-right";
  import MinusIcon from "@lucide/svelte/icons/minus";
  import PlusIcon from "@lucide/svelte/icons/plus";
  import RotateCcwIcon from "@lucide/svelte/icons/rotate-ccw";
  import SlidersHorizontalIcon from "@lucide/svelte/icons/sliders-horizontal";
  import MusicAdvanced from "#lib/components/music/music-advanced.svelte";
  import MusicModelSelect from "#lib/components/music/music-model-select.svelte";
  import Field from "#lib/components/shared/field.svelte";
  import OptionSelect from "#lib/components/shared/option-select.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Card } from "#lib/components/ui/card/index.js";
  import { Input } from "#lib/components/ui/input/index.js";
  import { Slider } from "#lib/components/ui/slider/index.js";
  import { COPY, CUSTOM_LENGTH, LENGTH, MUSIC_KEYS, ROUTES, SONG_LANGUAGES, SONG_LENGTH } from "#lib/constants.js";
  import { music } from "#lib/music/store.svelte.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import { formatTime, lengthOptions } from "#lib/utils.js";

  const copy = COPY.music;
  const lengths = $derived(lengthOptions(music.mode));
  const custom = $derived((music.isSong ? music.songLength : music.length) === CUSTOM_LENGTH);
</script>

<!-- Track settings: the model, because it decides what can be made, then length and the musical controls it follows. -->
<Card class="max-h-full min-h-0 w-80 shrink-0 gap-0 self-start p-0">
  <header class="flex items-center justify-between gap-2 border-b px-4 py-2.5">
    <h2 class="flex items-center gap-2 font-heading text-lg font-semibold">
      <SlidersHorizontalIcon class="size-4.5 text-secondary" />
      {copy.settings}
    </h2>
    <Button variant="ghost" size="sm" class="-mr-1 text-secondary hover:text-secondary-hover" href={ROUTES.models}>
      {copy.models}
      <ArrowUpRightIcon />
    </Button>
  </header>
  <div class="flex min-h-0 flex-col gap-4 overflow-y-auto p-4 [scrollbar-width:thin]">
    <Field label={COPY.models.model}><MusicModelSelect /></Field>
    <Field label={copy.duration}>
      <OptionSelect
        label={copy.duration}
        value={music.isSong ? music.songLength : music.length}
        options={lengths}
        onchange={(value: string) => (music.isSong ? (music.songLength = value) : (music.length = value))}
      />
    </Field>
    {#if custom}
      {#if music.isSong}
        <Field label={copy.customLength} hint={formatTime(music.songSeconds)}>
          <Slider bind:value={music.songSeconds} {...SONG_LENGTH} label={copy.customLength} tone="music" />
        </Field>
      {:else}
        <Field label={copy.customLength} hint={formatTime(music.seconds)}>
          <Slider bind:value={music.seconds} {...LENGTH} label={copy.customLength} tone="music" />
        </Field>
      {/if}
    {/if}
    {#if music.features?.tempo}
      <div class="grid grid-cols-2 gap-3">
        <Field label={copy.tempo}>
          <Input
            aria-label={copy.tempo}
            inputmode="numeric"
            placeholder={copy.auto}
            maxlength={3}
            aria-invalid={music.tempo === null}
            class="aria-invalid:border-destructive"
            bind:value={music.bpm}
          />
        </Field>
        <Field label={copy.key}>
          <OptionSelect label={copy.key} value={music.key} options={MUSIC_KEYS} onchange={(key: string) => (music.key = key)} />
        </Field>
      </div>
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
