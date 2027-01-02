<script lang="ts">
  import Field from "#lib/components/shared/field.svelte";
  import OptionSelect from "#lib/components/shared/option-select.svelte";
  import OptionTiles from "#lib/components/shared/option-tiles.svelte";
  import { Checkbox } from "#lib/components/ui/checkbox/index.js";
  import { Dialog } from "#lib/components/ui/dialog/index.js";
  import {
    ADVANCED_TRANSCRIPT_FORMATS,
    COPY,
    DEFAULT_TRANSCRIPT_EXPORT,
    SUBTITLE_STYLES,
    TRANSCRIPT_FORMATS,
  } from "#lib/constants.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import { transcribe } from "#lib/transcribe/store.svelte.js";
  import type { SubtitleStyle, TranscriptFormat } from "#lib/transcribe/types.js";
  import { isSubtitle } from "#lib/utils.js";

  let { open = $bindable() }: { open: boolean } = $props();

  const copy = COPY.transcribe.exporter;
  let choices = $state({ ...DEFAULT_TRANSCRIPT_EXPORT });
  const formats = $derived(
    (preferences.advanced ? ADVANCED_TRANSCRIPT_FORMATS : TRANSCRIPT_FORMATS).map((value) => ({
      value,
      label: copy.formats[value],
      hint: copy.formatHints[value],
    })),
  );
  const styles = SUBTITLE_STYLES.map((value) => ({ value, label: copy.styles[value] }));
</script>

<Dialog
  bind:open
  title={copy.title}
  description={copy.description}
  close={COPY.dialog.close}
  confirm={copy.export}
  cancel={copy.cancel}
  onconfirm={() => void transcribe.export($state.snapshot(choices))}
>
  <div class="flex flex-col gap-5">
    <Field label={copy.format}>
      <OptionTiles
        label={copy.format}
        value={choices.format}
        options={formats}
        onchange={(value: string) => (choices.format = value as TranscriptFormat)}
      />
    </Field>
    {#if isSubtitle(choices.format)}
      <Field label={copy.style}>
        <OptionSelect
          label={copy.style}
          value={choices.style}
          options={styles}
          onchange={(value: string) => (choices.style = value as SubtitleStyle)}
        />
      </Field>
    {:else if choices.format === "txt"}
      <Checkbox bind:checked={choices.times} label={copy.times} />
    {/if}
  </div>
</Dialog>
