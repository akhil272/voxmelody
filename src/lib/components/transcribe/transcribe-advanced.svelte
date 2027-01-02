<script lang="ts">
  import Field from "#lib/components/shared/field.svelte";
  import SwitchField from "#lib/components/shared/switch-field.svelte";
  import { Slider } from "#lib/components/ui/slider/index.js";
  import { Textarea } from "#lib/components/ui/textarea/index.js";
  import { BEAM, COPY, DEFAULT_BEAM } from "#lib/constants.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import { transcribe } from "#lib/transcribe/store.svelte.js";
  import { parseTerms } from "#lib/utils.js";

  let { disabled }: { disabled: boolean } = $props();

  const copy = COPY.transcribe;
  const chosen = $derived(preferences.transcribe);
  const whisper = $derived(transcribe.model?.transcribe?.runtime === "whisper");
  // Typed text keeps its commas and spaces; only the terms are kept.
  let terms = $state(preferences.transcribe.vocabulary.join(", "));
</script>

<Field label={copy.vocabulary}>
  <Textarea
    rows={2}
    {disabled}
    aria-label={copy.vocabulary}
    placeholder={copy.vocabularyPlaceholder}
    oninput={() => preferences.setTranscribe({ vocabulary: parseTerms(terms) })}
    bind:value={terms}
  />
  <p class="text-xs text-muted-foreground">{copy.vocabularyHint}</p>
</Field>
<!-- Only what the chosen model follows. -->
{#if whisper}
  <Field label={copy.beam} hint={String(chosen.beam || DEFAULT_BEAM)}>
    <Slider
      bind:value={() => chosen.beam || DEFAULT_BEAM, (beam: number) => preferences.setTranscribe({ beam })}
      {...BEAM}
      {disabled}
      label={copy.beam}
    />
    <p class="text-xs text-muted-foreground">{copy.beamHint}</p>
  </Field>
  <SwitchField
    label={copy.cpuOnly}
    description={copy.cpuOnlyHint}
    checked={chosen.cpuOnly}
    {disabled}
    onchange={(cpuOnly: boolean) => preferences.setTranscribe({ cpuOnly })}
  />
{/if}
