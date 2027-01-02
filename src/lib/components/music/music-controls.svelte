<script lang="ts">
  import RotateCcwIcon from "@lucide/svelte/icons/rotate-ccw";
  import AdvancedSection from "#lib/components/shared/advanced-section.svelte";
  import MusicAdvanced from "#lib/components/music/music-advanced.svelte";
  import MusicModelSelect from "#lib/components/music/music-model-select.svelte";
  import Field from "#lib/components/shared/field.svelte";
  import OptionSelect from "#lib/components/shared/option-select.svelte";
  import SettingsCard from "#lib/components/shared/settings-card.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Input } from "#lib/components/ui/input/index.js";
  import { Slider } from "#lib/components/ui/slider/index.js";
  import { COPY, CUSTOM_LENGTH, LENGTH, MUSIC_KEYS, SONG_LANGUAGES, SONG_LENGTH } from "#lib/constants.js";
  import { music } from "#lib/music/store.svelte.js";
  import { formatTime, lengthOptions } from "#lib/utils.js";

  const copy = COPY.music;
  const lengths = $derived(lengthOptions(music.mode));
  const custom = $derived((music.isSong ? music.songLength : music.length) === CUSTOM_LENGTH);
</script>

<!-- Track settings: the model, because it decides what can be made, then length and the musical controls it follows. -->
<SettingsCard title={copy.settings} models={copy.models} tone="music">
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
  <AdvancedSection label={copy.advanced} tone="music">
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
  </AdvancedSection>
</SettingsCard>
