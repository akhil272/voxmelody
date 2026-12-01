<script lang="ts">
  import Field from "#lib/components/shared/field.svelte";
  import OptionSelect from "#lib/components/shared/option-select.svelte";
  import { Slider } from "#lib/components/ui/slider/index.js";
  import Switch from "#lib/components/ui/switch/switch.svelte";
  import { AUTO, COPY, PAUSE, VOICE_STEPS } from "#lib/constants.js";
  import { models } from "#lib/models/store.svelte.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import { listening } from "#lib/voice/listening.svelte.js";
  import { voice } from "#lib/voice/store.svelte.js";

  const copy = COPY.voice;
  const busy = $derived(voice.previewing);
  const threads = $derived({ min: AUTO, max: models.system?.cpuThreads ?? 1, step: 1 });
  const selected = $derived(models.selected("voice"));
  // Installed sizes of the selected model's family, such as Kitten Nano and Mini.
  const sizes = $derived(
    selected?.family ? models.variants(selected).filter(({ id }) => models.isInstalled(id)) : [],
  );
  const family = $derived(selected?.family ? COPY.models.families[selected.family] : undefined);
  // Each model family has its own controls.
  const supertonic = $derived(selected?.voice?.family === "supertonic");
</script>

{#if selected?.family && family && sizes.length > 1}
  <Field label={COPY.models.familySize(family.short)}>
    <OptionSelect
      label={COPY.models.familySize(family.short)}
      value={selected.id}
      options={sizes.map(({ id, variant }) => ({ value: id, label: COPY.models.variants[variant ?? ""] ?? id }))}
      disabled={busy}
      onchange={(id: string) => preferences.setVariant("voice", selected.family ?? "", id, true)}
    />
  </Field>
{/if}
{#if supertonic}
  <Field label={copy.steps} hint={voice.steps === AUTO ? copy.auto : String(voice.steps)}>
    <Slider bind:value={voice.steps} {...VOICE_STEPS} label={copy.steps} disabled={busy} />
  </Field>
{/if}
<!-- Pauses space the project's sentences and paragraphs, for every model. -->
<Field label={copy.pauses} hint={copy.speedValue(voice.pause)}>
  <Slider bind:value={voice.pause} {...PAUSE} label={copy.pauses} disabled={busy} />
</Field>
<Field label={copy.threads} hint={voice.threads === AUTO ? copy.auto : String(voice.threads)}>
  <Slider bind:value={voice.threads} {...threads} label={copy.threads} disabled={busy} />
</Field>
<!-- Only voices that read differently each time can be tried again. -->
{#if listening.installed}
  <div class="flex flex-col gap-1">
    <Switch
      checked={preferences.retryMisread}
      label={COPY.voice.check.retry}
      onchange={(next: boolean) => preferences.setRetryMisread(next)}
    />
    <p class="text-xs text-muted-foreground">{COPY.voice.check.retryHint}</p>
  </div>
{/if}
