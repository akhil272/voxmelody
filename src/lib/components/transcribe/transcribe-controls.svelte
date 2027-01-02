<script lang="ts">
  import RefreshCwIcon from "@lucide/svelte/icons/refresh-cw";
  import AdvancedSection from "#lib/components/shared/advanced-section.svelte";
  import Field from "#lib/components/shared/field.svelte";
  import ModelField from "#lib/components/shared/model-field.svelte";
  import OptionSelect from "#lib/components/shared/option-select.svelte";
  import SettingsCard from "#lib/components/shared/settings-card.svelte";
  import LanguageDownload from "#lib/components/transcribe/language-download.svelte";
  import TranscribeAdvanced from "#lib/components/transcribe/transcribe-advanced.svelte";
  import { AlertDialog } from "#lib/components/ui/alert-dialog/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { COPY, DETECT_LANGUAGE } from "#lib/constants.js";
  import { models } from "#lib/models/store.svelte.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import { transcribe } from "#lib/transcribe/store.svelte.js";
  import { languageLabel, packFor, spokenLanguages } from "#lib/utils.js";

  const copy = COPY.transcribe;
  let asking = $state(false);
  const fixed = $derived(transcribe.recording !== "off");
  const { language } = $derived(transcribe);
  const options = $derived(spokenLanguages(transcribe.packs, (id) => models.isInstalled(id)));
  const pack = $derived(packFor(transcribe.packs, language));
  const repeatable = $derived(!fixed && !transcribe.busy && !!transcribe.current?.durationMs && transcribe.lines.length > 0);
</script>

<SettingsCard title={copy.settings} models={copy.models}>
  <ModelField kind="transcribe" disabled={fixed} />
  <Field label={copy.language}>
    <OptionSelect
      label={copy.language}
      value={language || DETECT_LANGUAGE}
      {options}
      disabled={fixed}
      onchange={(language: string) => preferences.setTranscribe({ language })}
    />
    {#if pack && !models.isInstalled(pack.id)}
      <LanguageDownload {pack} name={languageLabel(language)} onget={() => void models.download(pack.id)} />
    {/if}
  </Field>
  <AdvancedSection label={copy.advanced}><TranscribeAdvanced disabled={fixed} /></AdvancedSection>
  {#if repeatable}
    <Button
      variant="outline"
      onclick={() => (transcribe.current?.edited ? (asking = true) : void transcribe.again())}
    >
      <RefreshCwIcon />
      {copy.again}
    </Button>
  {/if}
</SettingsCard>
<AlertDialog
  bind:open={asking}
  title={copy.againTitle}
  description={copy.againDescription}
  confirm={copy.again}
  cancel={copy.cancel}
  onconfirm={() => {
    asking = false;
    void transcribe.again();
  }}
/>
