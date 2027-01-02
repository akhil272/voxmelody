<script lang="ts">
  import { AlertDialog } from "#lib/components/ui/alert-dialog/index.js";
  import ConditionsDialog from "#lib/components/models/conditions-dialog.svelte";
  import ModelDetails from "#lib/components/models/model-details.svelte";
  import Field from "#lib/components/shared/field.svelte";
  import OptionSelect from "#lib/components/shared/option-select.svelte";
  import FavouriteButton from "#lib/components/models/favourite-button.svelte";
  import { Badge } from "#lib/components/ui/badge/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Card } from "#lib/components/ui/card/index.js";
  import { Progress } from "#lib/components/ui/progress/index.js";
  import { Segmented } from "#lib/components/ui/segmented/index.js";
  import { COPY, PACK_UI } from "#lib/constants.js";
  import { models } from "#lib/models/store.svelte.js";
  import type { ModelInfo } from "#lib/models/types.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import {
    cn,
    describeFit,
    formatBytes,
    familyKey,
    isSameModel,
    languagesBeside,
    packFor,
    packLanguages,
    pickVariant,
    suggestedLanguage,
    toPercent,
  } from "#lib/utils.js";

  /** `entry` is a model, or any size of a family, which then shows all its sizes. */
  let { model: entry, detailed = false }: { model: ModelInfo; detailed?: boolean } = $props();

  let confirming = $state(false);
  /** The licence conditions shown before a model that has them downloads. */
  let accepting = $state(false);
  let picked = $state<string | null>(null);
  /** The language picked here, in a family of language packs. */
  let spoken = $state<string | null>(null);

  const copy = COPY.models;
  const variants = $derived(models.variants(entry));
  const family = $derived(entry.family ? copy.families[entry.family] : undefined);
  /** Packs that differ in language, not size. */
  const languages = $derived(entry.kind === "transcribe" && variants.length > 1);
  // The size picked here, else the family's chosen or first installed size, else the first.
  // Languages start with the one being downloaded, and with this computer's before the first.
  const model: ModelInfo = $derived.by(() => {
    const chosen = entry.family ? preferences.variant(entry.family) : undefined;
    const installed = variants.find(({ id }) => models.isInstalled(id))?.id;
    if (!languages) return pickVariant(variants, picked ?? chosen ?? installed);
    const coming = variants.find(({ id }) => ["downloading", "paused"].includes(models.packs[id]?.state ?? ""))?.id;
    const named = packFor(variants, spoken ?? (coming ? "" : preferences.transcribe.language))?.id;
    return pickVariant(variants, named ?? coming ?? installed ?? packFor(variants, suggestedLanguage(variants))?.id);
  });
  const sizes = $derived(
    variants.map(({ id, variant }) => {
      const label = copy.variants[variant ?? ""] ?? id;
      return { value: id, label: models.isInstalled(id) ? copy.installedSize(label) : label };
    }),
  );
  const language = $derived(
    [spoken, preferences.transcribe.language].find((code) => code && model.languages.includes(code)) ??
      suggestedLanguage([model]),
  );
  const beside = $derived(languages ? languagesBeside(model, language) : []);
  const favouriteAliases = $derived(variants.length > 1 ? variants.map(({ id }) => id) : []);
  const id = $derived(model.id);
  const ui = $derived(PACK_UI[model.kind]);
  const recommended = $derived(isSameModel(models.recommended(model.kind), model));
  const Icon = $derived(ui.icon);
  const pack = $derived(models.packs[id]);
  const started = $derived(pack?.state === "downloading" || pack?.state === "paused");
  const moving = $derived((models.location?.movePercent ?? null) !== null);
  const report = $derived(describeFit(model, models.system, models.graphics, preferences.avoidGraphics));
  // Simple mode shows the fit for the recommended model and every warning; Advanced for every model.
  const showFit = $derived(!!report && (detailed || recommended || report.fit !== "well"));
  // A model this computer cannot run is never downloaded; one already here still works.
  const blocked = $derived(report?.fit === "memory" && pack?.state === "available");
  const fitId = $derived(`fit-${id}`);

  function download() {
    // The first language someone gets is the one they transcribe.
    if (languages && !preferences.transcribe.language) preferences.setTranscribe({ language });
    void models.download(id);
  }

  function pick(size: string) {
    picked = size;
    // An installed size becomes the family's size, here and in the studios.
    if (models.isInstalled(size) && model.family) {
      preferences.setVariant(model.kind, model.family, size, isSameModel(models.selected(model.kind), model));
    }
  }
</script>

<Card class="text-left">
  <div class="flex items-start gap-4">
    <span class="grid size-11 shrink-0 place-items-center rounded-md bg-accent">
      <Icon class={cn("size-5", ui.tone === "voice" ? "text-primary" : "text-secondary")} />
    </span>
    <div class="min-w-0 flex-1">
      <h3 class="font-semibold">{family?.name ?? model.name}</h3>
      <p class="text-sm text-muted-foreground">{family?.description ?? copy.descriptions[id]}</p>
    </div>
    {#if recommended && pack?.state === "available"}<Badge tone="success">{copy.recommended}</Badge>{/if}
    {#if pack && pack.state !== "available"}
      <Badge tone={pack.state === "installed" ? "success" : "neutral"}>{copy.states[pack.state]}</Badge>
    {/if}
    {#if detailed}<FavouriteButton id={familyKey(model)} aliases={favouriteAliases} />{/if}
  </div>

  {#if languages}
    <Field label={copy.languagePack}>
      <OptionSelect
        label={copy.languagePack}
        value={language}
        options={packLanguages(variants, (id) => models.isInstalled(id), copy.installedSize)}
        onchange={(value: string) => (spoken = value)}
      />
      {#if beside.length > 0}<p class="text-xs text-muted-foreground">{copy.alsoIncludes(beside.join(", "))}</p>{/if}
    </Field>
  {:else if variants.length > 1}
    <div class="flex flex-wrap items-center gap-3">
      <Segmented
        label={copy.sizeChoice}
        value={id}
        options={sizes}
        onchange={pick}
      />
      <p class="text-sm text-muted-foreground">{copy.descriptions[id]}</p>
    </div>
  {/if}

  {#if copy.notes[id]}<p class="text-sm text-muted-foreground">{copy.notes[id]}</p>{/if}
  {#if detailed}<ModelDetails {model} />{/if}
  {#if pack && started}
    <Progress value={toPercent(pack.downloadedBytes, pack.totalBytes)} label={model.name} tone={ui.tone} />
  {/if}
  {#if model.conditions}
    <p class="text-sm text-warning">{copy.conditions.label}</p>
  {:else if model.restricted}
    <p class="text-sm text-warning">{copy.restricted}</p>
  {/if}
  {#if pack?.error}
    <p role="alert" class="text-sm text-destructive">{copy.errors[pack.error]}</p>
  {:else if report && showFit}
    <div id={fitId} class="space-y-0.5 text-sm">
      <p class={report.fit === "well" ? "text-muted-foreground" : "font-medium text-warning"}>{copy.fits[report.fit]}</p>
      {#if report.reason}
        <p class="text-muted-foreground">{report.reason} {report.estimate ?? ""}</p>
      {/if}
    </div>
  {/if}

  <div class="flex items-center justify-between gap-4">
    <span class="text-sm text-muted-foreground tabular-nums">
      {#if pack && started}
        {copy.progress(formatBytes(pack.downloadedBytes), formatBytes(pack.totalBytes))}
      {:else if pack}
        {formatBytes(pack.state === "available" ? pack.downloadBytes : pack.totalBytes)}
      {/if}
    </span>
    <div class="flex gap-2">
      {#if pack && pack.state !== "available"}
        <Button variant="outline" disabled={moving} onclick={() => (confirming = true)}>
          {started ? copy.cancel : copy.remove}
        </Button>
      {/if}
      {#if pack?.state === "installed" && models.needsAcceptance(model)}
        <Button variant={ui.button} onclick={() => (accepting = true)}>{copy.conditions.review}</Button>
      {/if}
      {#if pack?.state === "downloading"}
        <Button variant={ui.button} disabled={moving} onclick={() => models.pause(id)}>{copy.pause}</Button>
      {:else if pack?.state !== "installed"}
        <Button
          variant={ui.button}
          disabled={!pack || moving || blocked}
          aria-describedby={blocked ? fitId : undefined}
          onclick={() => (model.conditions && pack?.state === "available" ? (accepting = true) : download())}
        >
          {pack?.error ? copy.retry : pack?.state === "paused" ? copy.resume : copy.download}
        </Button>
      {/if}
    </div>
  </div>
</Card>

<AlertDialog
  bind:open={confirming}
  title={started ? copy.cancelTitle : copy.removeTitle}
  description={started ? copy.cancelDescription : copy.removeDescription}
  confirm={started ? copy.discard : copy.remove}
  cancel={copy.keep}
  onconfirm={() => {
    confirming = false;
    void models.remove(id);
  }}
/>

<ConditionsDialog {model} bind:open={accepting} installed={pack?.state === "installed"} />
