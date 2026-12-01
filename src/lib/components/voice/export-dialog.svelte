<script lang="ts">
  import Field from "#lib/components/shared/field.svelte";
  import OptionSelect from "#lib/components/shared/option-select.svelte";
  import { AlertDialog } from "#lib/components/ui/alert-dialog/index.js";
  import { Checkbox } from "#lib/components/ui/checkbox/index.js";
  import { CAPTION_FORMATS, COPY, EXPORT_BITRATES, EXPORT_FORMATS, EXPORT_LOUDNESS } from "#lib/constants.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import type { CaptionFormat, ExportFormat, ExportLoudness } from "#lib/projects/types.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { audiobookIssues, fixAudiobook } from "#lib/utils.js";
  import { exporter } from "#lib/voice/exporter.svelte.js";
  import { voice } from "#lib/voice/store.svelte.js";

  const copy = COPY.voice.exporter;
  const chapters = $derived(voice.project?.chapters ?? []);
  const choices = $derived(exporter.choices);
  const stale = $derived(exporter.stale);
  const book = $derived(choices.format === "m4b");
  // The check appears for files meant for audiobook platforms, and changes nothing until Fix.
  const issues = $derived(book || choices.loudness === "audiobook" ? audiobookIssues(choices) : null);

  const formats = EXPORT_FORMATS.map((value) => ({ value, label: copy.formats[value] }));
  const captionFormats = CAPTION_FORMATS.map((value) => ({ value, label: copy.captionFormats[value] }));
  const loudnesses = EXPORT_LOUDNESS.map((value) => ({ value, label: copy.loudnesses[value] }));
  const bitrates = EXPORT_BITRATES.map((value) => ({ value: String(value), label: copy.bitrate(value) }));
  const ranges = $derived([
    { value: "whole", label: copy.ranges.whole },
    ...(exporter.selection.length > 0 ? [{ value: "selection", label: copy.ranges.selection }] : []),
    ...chapters.map((title, index) => ({ value: `chapter:${index}`, label: copy.chapter(title) })),
  ]);
  const range = $derived(choices.range === "chapter" ? `chapter:${choices.chapter}` : choices.range);

  function setRange(value: string) {
    if (value.startsWith("chapter:")) {
      exporter.choices.range = "chapter";
      exporter.choices.chapter = Number(value.slice("chapter:".length));
      exporter.choices.perChapter = false;
    } else {
      exporter.choices.range = value === "selection" ? "selection" : "whole";
    }
  }

  function setCaptions(include: boolean) {
    exporter.choices.captions = include ? (choices.captions ?? CAPTION_FORMATS[0]) : null;
  }
</script>

<AlertDialog
  bind:open={exporter.open}
  title={copy.title}
  description={stale > 0 ? copy.outOfDate(stale) : copy.description}
  confirm={stale > 0 ? copy.updateAndExport : copy.export}
  cancel={copy.cancel}
  tone="default"
  secondary={stale > 0 ? { label: copy.exportAnyway, onclick: () => void exporter.run(true) } : undefined}
  onconfirm={() => void (stale > 0 ? exporter.updateAndExport() : exporter.run(false))}
>
  <div class="mt-3 flex flex-col gap-4">
    <Field label={copy.format}>
      <OptionSelect
        label={copy.format}
        value={choices.format}
        options={formats}
        onchange={(value: string) => (exporter.choices.format = value as ExportFormat)}
      />
      {#if book}<p class="text-xs text-muted-foreground">{copy.book}</p>{/if}
    </Field>
    {#if issues}
      <div class="flex flex-col gap-2 rounded-lg border bg-muted/40 p-3 text-sm" role="status">
        {#if issues.length === 0}
          <p class="font-medium">{copy.check.ready}</p>
          {#if choices.roomTone}<p class="text-xs text-muted-foreground">{copy.check.fixed}</p>{/if}
        {:else}
          <p class="font-medium">{copy.check.title(issues.length)}</p>
          <ul class="list-disc pl-5 text-muted-foreground">
            {#each issues as issue (issue)}<li>{copy.check.issues[issue]}</li>{/each}
          </ul>
          <Button size="sm" class="self-start" onclick={() => (exporter.choices = fixAudiobook(choices))}>{copy.check.fix}</Button>
        {/if}
      </div>
    {/if}
    {#if !book}
      <Checkbox bind:checked={() => choices.captions !== null, setCaptions} label={copy.captions} />
    {/if}
    {#if preferences.advanced}
      {#if choices.captions !== null && !book}
        <Field label={copy.captionFormat}>
          <OptionSelect
            label={copy.captionFormat}
            value={choices.captions}
            options={captionFormats}
            onchange={(value: string) => (exporter.choices.captions = value as CaptionFormat)}
          />
        </Field>
      {/if}
      <Field label={copy.loudness}>
        <OptionSelect
          label={copy.loudness}
          value={choices.loudness}
          options={loudnesses}
          onchange={(value: string) => (exporter.choices.loudness = value as ExportLoudness)}
        />
        {#if choices.loudness === "audiobook"}
          <p class="text-xs text-muted-foreground">{copy.audiobook}</p>
        {/if}
      </Field>
      {#if choices.format === "mp3" || book}
        <Field label={copy.quality}>
          <OptionSelect
            label={copy.quality}
            value={String(choices.bitrate)}
            options={bitrates}
            onchange={(value: string) => (exporter.choices.bitrate = Number(value))}
          />
        </Field>
      {/if}
      {#if ranges.length > 1}
        <Field label={copy.range}>
          <OptionSelect label={copy.range} value={range} options={ranges} onchange={setRange} />
        </Field>
      {/if}
      {#if chapters.length > 0 && choices.range !== "chapter" && !book}
        <Checkbox bind:checked={exporter.choices.perChapter} label={copy.perChapter} />
      {/if}
      {#if (voice.project?.speakers.length ?? 0) > 1 && !book}
        <Checkbox bind:checked={exporter.choices.perSpeaker} label={copy.perSpeaker} />
      {/if}
      <!-- Word times exist once the listening check has heard the takes. -->
      {#if choices.captions && !book && voice.project?.sentences.some(({ words }) => words.length > 0)}
        <Checkbox bind:checked={exporter.choices.phrases} label={copy.phrases} />
      {/if}
    {/if}
  </div>
</AlertDialog>
