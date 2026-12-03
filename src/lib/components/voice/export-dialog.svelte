<script lang="ts">
  import TriangleAlertIcon from "@lucide/svelte/icons/triangle-alert";
  import Field from "#lib/components/shared/field.svelte";
  import OptionSelect from "#lib/components/shared/option-select.svelte";
  import OptionTiles from "#lib/components/shared/option-tiles.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Checkbox } from "#lib/components/ui/checkbox/index.js";
  import { Dialog } from "#lib/components/ui/dialog/index.js";
  import { CAPTION_FORMATS, COPY, EXPORT_BITRATES, EXPORT_FORMATS, EXPORT_LOUDNESS } from "#lib/constants.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import type { CaptionFormat, ExportFormat, ExportLoudness } from "#lib/projects/types.js";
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

  const formats = EXPORT_FORMATS.map((value) => ({ value, label: copy.formats[value], hint: copy.formatHints[value] }));
  const captionFormats = CAPTION_FORMATS.map((value) => ({ value, label: copy.captionFormats[value] }));
  const loudnesses = EXPORT_LOUDNESS.map((value) => ({ value, label: copy.loudnesses[value] }));
  const bitrates = EXPORT_BITRATES.map((value) => ({ value: String(value), label: copy.bitrate(value) }));
  const ranges = $derived([
    { value: "whole", label: copy.ranges.whole },
    ...(exporter.selection.length > 0 ? [{ value: "selection", label: copy.ranges.selection }] : []),
    ...chapters.map((title, index) => ({ value: `chapter:${index}`, label: copy.chapter(title) })),
  ]);
  const range = $derived(choices.range === "chapter" ? `chapter:${choices.chapter}` : choices.range);
  /** Split files and timed captions, each shown only where it applies. */
  const perChapter = $derived(chapters.length > 0 && choices.range !== "chapter" && !book);
  const perSpeaker = $derived((voice.project?.speakers.length ?? 0) > 1 && !book);
  // Word times exist once the listening check has heard the takes.
  const phrases = $derived(!!choices.captions && !book && !!voice.project?.sentences.some(({ words }) => words.length > 0));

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

<Dialog
  bind:open={exporter.open}
  title={copy.title}
  description={copy.description}
  close={COPY.dialog.close}
  confirm={stale > 0 ? copy.updateAndExport : copy.export}
  cancel={copy.cancel}
  secondary={stale > 0 ? { label: copy.exportAnyway, onclick: () => void exporter.run(true) } : undefined}
  onconfirm={() => void (stale > 0 ? exporter.updateAndExport() : exporter.run(false))}
>
  <div class="flex flex-col gap-5">
    {#if stale > 0}
      <p class="flex items-center gap-2 rounded-xl border border-warning/30 bg-warning-muted px-3 py-2 text-sm text-warning" role="status">
        <TriangleAlertIcon class="size-4 shrink-0" />
        {copy.outOfDate(stale)}
      </p>
    {/if}
    <Field label={copy.format}>
      <OptionTiles
        label={copy.format}
        value={choices.format}
        options={formats}
        onchange={(value: string) => (exporter.choices.format = value as ExportFormat)}
      />
      {#if book}<p class="text-xs text-muted-foreground">{copy.book}</p>{/if}
    </Field>
    {#if issues}
      <div class="flex items-start justify-between gap-3 rounded-xl border bg-muted/40 p-3 text-sm" role="status">
        {#if issues.length === 0}
          <div class="flex flex-col gap-1">
            <p class="font-medium">{copy.check.ready}</p>
            {#if choices.roomTone}<p class="text-xs text-muted-foreground">{copy.check.fixed}</p>{/if}
          </div>
        {:else}
          <div class="flex flex-col gap-1">
            <p class="font-medium">{copy.check.title(issues.length)}</p>
            <ul class="list-disc pl-5 text-muted-foreground">
              {#each issues as issue (issue)}<li>{copy.check.issues[issue]}</li>{/each}
            </ul>
          </div>
          <Button size="sm" onclick={() => (exporter.choices = fixAudiobook(choices))}>{copy.check.fix}</Button>
        {/if}
      </div>
    {/if}
    {#if preferences.advanced}
      <div class="grid grid-cols-2 gap-3">
        <Field label={copy.loudness}>
          <OptionSelect
            label={copy.loudness}
            value={choices.loudness}
            options={loudnesses}
            onchange={(value: string) => (exporter.choices.loudness = value as ExportLoudness)}
          />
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
      </div>
    {/if}
    {#if !book || (preferences.advanced && (perChapter || perSpeaker || phrases))}
      <div class="flex flex-col gap-3 rounded-xl border bg-muted/30 p-3">
        {#if !book}
          <Checkbox bind:checked={() => choices.captions !== null, setCaptions} label={copy.captions} />
        {/if}
        {#if preferences.advanced}
          {#if phrases}<Checkbox bind:checked={exporter.choices.phrases} label={copy.phrases} />{/if}
          {#if perChapter}<Checkbox bind:checked={exporter.choices.perChapter} label={copy.perChapter} />{/if}
          {#if perSpeaker}<Checkbox bind:checked={exporter.choices.perSpeaker} label={copy.perSpeaker} />{/if}
        {/if}
      </div>
    {/if}
  </div>
</Dialog>
