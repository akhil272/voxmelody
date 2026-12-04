<script lang="ts">
  import ModelField from "#lib/components/shared/model-field.svelte";
  import VoiceAdvanced from "#lib/components/voice/voice-advanced.svelte";
  import VoiceField from "#lib/components/voice/voice-field.svelte";
  import AddSpeakerButton from "#lib/components/voice/add-speaker-button.svelte";
  import CheckList from "#lib/components/voice/check-list.svelte";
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
  import { inspector } from "#lib/voice/inspector.svelte.js";
  import { listening } from "#lib/voice/listening.svelte.js";
  import { speakers } from "#lib/voice/speakers.svelte.js";
  import { voice } from "#lib/voice/store.svelte.js";

  const copy = COPY.voice;
  const busy = $derived(voice.previewing);
  const ownVoices = $derived(countOwnVoices(voice.project?.sentences ?? []));
  const cloning = $derived(!!models.cloning && models.selected("voice")?.id === models.cloning.id);
  /** Models without a pace control show no Speed (D029). */
  const paced = $derived(models.selected("voice")?.voice?.speed !== false);
  /** Check appears once the listening check is installed, or when something is flagged. */
  const checking = $derived(listening.installed || listening.flagged.length > 0);
  const tab = $derived(inspector.tab === "check" && !checking ? "voice" : inspector.tab);
  const tabs = $derived([
    { value: "voice", label: copy.panel.voice },
    { value: "words", label: copy.panel.words },
    ...(checking ? [{ value: "check", label: copy.panel.check, badge: listening.flagged.length }] : []),
  ]);
</script>

<!-- The inspector: the project's voice, its words and what to check. It scrolls inside, never under the player. -->
<Card class="max-h-full min-h-0 w-72 shrink-0 gap-4 self-stretch py-4">
  <div class="px-4">
    <Segmented label={copy.panel.label} value={tab} options={tabs} onchange={(next: string) => (inspector.tab = next)} />
  </div>
  <div class="flex min-h-0 flex-1 flex-col gap-5 overflow-y-auto px-4 [scrollbar-width:thin]">
    {#if tab === "words"}
      <WordsList />
    {:else if tab === "check"}
      <CheckList />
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
      {#if cloning}<Button variant="outline" href={ROUTES.voices}>{copy.manageVoices}</Button>{/if}
      {#if voice.project && speakers.list.length < 2 && voice.choices.length > 0}<AddSpeakerButton />{/if}
      <!-- Cloned voices keep their own pace. -->
      {#if !cloning && paced}
        <Field label={copy.speed} hint={copy.speedValue(voice.speed)}>
          <Slider bind:value={voice.speed} {...SPEED} label={copy.speed} disabled={busy} />
        </Field>
      {/if}
      {#if preferences.advanced}
        <!-- The model follows the voice; Advanced keeps it, and the engine controls, for people who want them. -->
        <section class="flex flex-col gap-4 border-t pt-4" aria-label={copy.panel.advanced}>
          <p class="text-xs font-medium tracking-wide text-muted-foreground uppercase">{copy.panel.advanced}</p>
          <ModelField kind="voice" disabled={busy} />
          <VoiceAdvanced />
        </section>
      {/if}
    {/if}
  </div>
</Card>
