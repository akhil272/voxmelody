<script lang="ts">
  import ModelField from "#lib/components/shared/model-field.svelte";
  import VoiceActions from "#lib/components/voice/voice-actions.svelte";
  import VoiceAdvanced from "#lib/components/voice/voice-advanced.svelte";
  import VoiceField from "#lib/components/voice/voice-field.svelte";
  import AddSpeakerButton from "#lib/components/voice/add-speaker-button.svelte";
  import SpeakersPanel from "#lib/components/voice/speakers-panel.svelte";
  import WordsList from "#lib/components/voice/words-list.svelte";
  import Segmented from "#lib/components/ui/segmented/segmented.svelte";
  import Field from "#lib/components/shared/field.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Card } from "#lib/components/ui/card/index.js";
  import { Slider } from "#lib/components/ui/slider/index.js";
  import { COPY, ROUTES, SPEED } from "#lib/constants.js";
  import { models } from "#lib/models/store.svelte.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import { countOwnVoices } from "#lib/utils.js";
  import { speakers } from "#lib/voice/speakers.svelte.js";
  import { voice } from "#lib/voice/store.svelte.js";

  const copy = COPY.voice;
  const busy = $derived(voice.previewing);
  const ownVoices = $derived(countOwnVoices(voice.project?.sentences ?? []));
  const cloning = $derived(!!models.cloning && models.selected("voice")?.id === models.cloning.id);
  /** Models without a pace control show no Speed (D029). */
  const paced = $derived(models.selected("voice")?.voice?.speed !== false);
  let tab = $state("voice");
  const tabs = [
    { value: "voice", label: copy.panel.voice },
    { value: "words", label: copy.panel.words },
  ];
</script>

<!-- It shares a column with the sentences to check, so it shrinks and scrolls inside. -->
<Card class="min-h-64 w-72 gap-5">
  <Segmented label={copy.panel.label} value={tab} options={tabs} onchange={(next: string) => (tab = next)} />
  <div class="-mx-4 flex min-h-0 flex-col gap-5 overflow-y-auto px-4 [scrollbar-width:thin]">
    {#if tab === "words"}
      <WordsList />
    {:else}
    {#if speakers.list.length > 1}
      <SpeakersPanel />
    {:else if voice.choices.length > 0}
      <VoiceField disabled={busy} />
    {/if}
    {#if ownVoices > 0}
      <!-- The project's voice reaches sentences without their own. -->
      <p class="-mt-3 flex items-center justify-between gap-2 text-xs text-muted-foreground">
        {copy.ownVoices(ownVoices)}
        <Button variant="link" size="inline" onclick={() => voice.resetOwnVoices()}>{copy.reset}</Button>
      </p>
    {/if}
    <!-- The model follows the voice; Advanced keeps it for people who want it. -->
    {#if preferences.advanced}<ModelField kind="voice" disabled={busy} />{/if}
    {#if cloning}<Button variant="outline" href={ROUTES.voices}>{copy.manageVoices}</Button>{/if}
    {#if voice.project && speakers.list.length < 2 && voice.choices.length > 0}<AddSpeakerButton />{/if}
    <!-- Cloned voices keep their own pace. -->
    {#if !cloning && paced}
      <Field label={copy.speed} hint={copy.speedValue(voice.speed)}>
        <Slider bind:value={voice.speed} {...SPEED} label={copy.speed} disabled={busy} />
      </Field>
    {/if}
    {#if preferences.advanced}<VoiceAdvanced />{/if}
    {/if}
  </div>
  <VoiceActions />
</Card>
