<script lang="ts">
  import Field from "#lib/components/shared/field.svelte";
  import OptionSelect from "#lib/components/shared/option-select.svelte";
  import AddSpeakerButton from "#lib/components/voice/add-speaker-button.svelte";
  import SpeakerRow from "#lib/components/voice/speaker-row.svelte";
  import ModelCard from "#lib/components/models/model-card.svelte";
  import Switch from "#lib/components/ui/switch/switch.svelte";
  import { AlertDialog } from "#lib/components/ui/alert-dialog/index.js";
  import { COPY } from "#lib/constants.js";
  import { models } from "#lib/models/store.svelte.js";
  import type { Speaker } from "#lib/projects/types.js";
  import { voice } from "#lib/voice/store.svelte.js";
  import { speakers } from "#lib/voice/speakers.svelte.js";

  const copy = COPY.voice.speakers;
  let removing = $state<Speaker | null>(null);
  let heir = $state("");
  const others = $derived(
    speakers.list.filter(({ id }) => id !== removing?.id).map(({ id, name }) => ({ value: String(id), label: name })),
  );

  const natural = $derived(!!voice.project?.natural);
  /** What Natural conversation needs that is not installed yet. */
  const missing = $derived(
    [models.conversation, models.listener].filter((model) => !!model && !models.isInstalled(model.id)),
  );

  function remove(speaker: Speaker) {
    removing = speaker;
    heir = speakers.list.find(({ id }) => id !== speaker.id)?.id.toString() ?? "";
  }
</script>

<section class="flex flex-col gap-4" aria-label={copy.title}>
  <p class="text-sm font-medium">{copy.title}</p>
  {#each speakers.list as speaker (speaker.id)}
    <SpeakerRow {speaker} onremove={() => remove(speaker)} />
  {/each}
  {#if speakers.error}<p role="alert" class="text-xs text-destructive">{copy.error}</p>{/if}
  <AddSpeakerButton />
  {#if models.conversation && speakers.list.length >= 2}
    <div class="flex flex-col gap-1 border-t pt-4">
      <Switch checked={natural} label={copy.natural} onchange={(next: boolean) => speakers.setNatural(next)} />
      <p class="text-xs text-muted-foreground">{copy.naturalHint}</p>
    </div>
    {#if natural}
      {#each missing as model (model!.id)}<ModelCard model={model!} />{/each}
    {/if}
  {/if}
</section>

<AlertDialog
  bind:open={() => removing !== null, (open: boolean) => !open && (removing = null)}
  title={copy.removeTitle(removing?.name ?? "")}
  description={copy.removeDescription(removing?.name ?? "")}
  confirm={copy.remove}
  cancel={copy.cancel}
  onconfirm={() => {
    if (removing && heir) void speakers.remove(removing.id, Number(heir));
    removing = null;
  }}
>
  <div class="mt-3">
    <Field label={copy.giveTo}>
      <OptionSelect label={copy.giveTo} value={heir} options={others} onchange={(value: string) => (heir = value)} />
    </Field>
  </div>
</AlertDialog>
