<script lang="ts">
  import { onMount } from "svelte";
  import ModelCard from "#lib/components/models/model-card.svelte";
  import AudioPlayer from "#lib/components/shared/audio-player.svelte";
  import Field from "#lib/components/shared/field.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Card } from "#lib/components/ui/card/index.js";
  import { Input } from "#lib/components/ui/input/index.js";
  import { Segmented } from "#lib/components/ui/segmented/index.js";
  import { Textarea } from "#lib/components/ui/textarea/index.js";
  import { design } from "#lib/clones/design.svelte.js";
  import { COPY, MAX_DESCRIPTION_LENGTH, MAX_DESIGN_LINE_LENGTH, MAX_VOICE_NAME_LENGTH } from "#lib/constants.js";
  import { models } from "#lib/models/store.svelte.js";

  let { onclose }: { onclose: () => void } = $props();

  const copy = COPY.clones.design;
  let description = $state("");
  let line = $state(copy.defaultLine);
  let name = $state("");

  const model = $derived(models.designer);
  const installed = $derived(!!model && models.isInstalled(model.id));
  const making = $derived(design.making > 0);
  const canCreate = $derived(installed && !making && description.trim() !== "" && line.trim() !== "");
  const chosen = $derived(design.versions.find(({ index }) => index === design.chosen));
  const canSave = $derived(!making && !!chosen && name.trim() !== "");
  const versions = $derived(
    design.versions.map(({ index }) => ({ value: String(index), label: copy.version(index + 1) })),
  );

  async function save() {
    if (await design.save(name)) onclose();
  }

  onMount(() => () => void design.discard());
</script>

<Card class="gap-5">
  <h2 class="text-lg font-semibold">{copy.title}</h2>
  {#if model && !installed}<ModelCard {model} />{/if}
  <Field label={copy.description}>
    <Textarea
      aria-label={copy.description}
      rows={2}
      maxlength={MAX_DESCRIPTION_LENGTH}
      placeholder={copy.descriptionPlaceholder}
      disabled={making}
      bind:value={description}
    />
  </Field>
  <Field label={copy.line}>
    <Input aria-label={copy.line} maxlength={MAX_DESIGN_LINE_LENGTH} disabled={making} bind:value={line} />
  </Field>
  <p class="text-sm text-muted-foreground">{copy.notice}</p>
  <div class="flex items-center justify-end gap-3">
    {#if making}
      <span class="text-sm text-muted-foreground" role="status">{copy.creating(design.making)}</span>
    {/if}
    <Button
      variant={design.versions.length > 0 ? "outline" : "default"}
      disabled={!canCreate}
      onclick={() => design.create(description, line)}
    >
      {design.versions.length > 0 ? copy.again : copy.create}
    </Button>
  </div>

  {#if design.versions.length > 0}
    <section class="flex flex-col gap-3 border-t pt-4" aria-label={copy.choose}>
      <div class="flex items-center justify-between gap-3">
        <h3 class="text-sm font-medium">{copy.choose}</h3>
        <Segmented
          label={copy.choose}
          value={String(design.chosen ?? 0)}
          options={versions}
          onchange={(value: string) => (design.chosen = Number(value))}
        />
      </div>
      {#if chosen}
        {#key chosen.url}
          <AudioPlayer url={chosen.url} peaks={chosen.peaks} durationMs={chosen.durationMs} autoplay />
        {/key}
      {/if}
      <Field label={COPY.clones.name}>
        <Input aria-label={COPY.clones.name} maxlength={MAX_VOICE_NAME_LENGTH} bind:value={name} />
      </Field>
    </section>
  {/if}

  {#if design.error && COPY.clones.errors[design.error]}
    <p role="alert" class="text-sm text-destructive">{COPY.clones.errors[design.error]}</p>
  {/if}
  <div class="flex justify-end gap-2">
    <Button variant="outline" onclick={onclose}>{COPY.clones.cancel}</Button>
    <Button disabled={!canSave} onclick={save}>{copy.save}</Button>
  </div>
</Card>
