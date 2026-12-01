<script lang="ts">
  import Field from "#lib/components/shared/field.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Checkbox } from "#lib/components/ui/checkbox/index.js";
  import { Input } from "#lib/components/ui/input/index.js";
  import { Segmented } from "#lib/components/ui/segmented/index.js";
  import { Slider } from "#lib/components/ui/slider/index.js";
  import { COPY, DELIVERY_INTENSITY, MAX_DELIVERY_INSTRUCTION, NATURAL_DELIVERY } from "#lib/constants.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import { chosenDelivery, sharedDelivery } from "#lib/utils.js";
  import { voice } from "#lib/voice/store.svelte.js";

  /** Delivery for the selected sentences; the result is a new take, and the old one stays (Phase 14). */
  let { ids, onclose }: { ids: number[]; onclose: () => void } = $props();

  const copy = COPY.voice.delivery;
  const sentences = $derived(voice.project?.sentences.filter(({ id }) => ids.includes(id)) ?? []);
  const options = $derived(sharedDelivery(sentences));
  // Starts from the first sentence's own delivery.
  const first = $derived(sentences[0]?.own.delivery);
  // svelte-ignore state_referenced_locally
  let choice = $state(first?.choice ?? NATURAL_DELIVERY);
  // svelte-ignore state_referenced_locally
  let intensity = $state(first?.intensity ?? DELIVERY_INTENSITY.max);
  // svelte-ignore state_referenced_locally
  let instruction = $state(first?.instruction ?? "");
  let speakerWide = $state(false);

  // "Use for all of John's lines" appears only when every selected line is one speaker's.
  const speaker = $derived.by(() => {
    const project = voice.project;
    const id = sentences[0]?.speaker;
    if (!project || project.speakers.length < 2 || id === null || id === undefined) return null;
    if (!sentences.every((sentence) => sentence.speaker === id)) return null;
    return project.speakers.find((item) => item.id === id) ?? null;
  });
  const targets = $derived(
    speakerWide && speaker
      ? (voice.project?.sentences.filter((sentence) => sentence.speaker === speaker.id && sentence.delivery) ?? []).map(
          ({ id }) => id,
        )
      : ids,
  );

  async function apply() {
    if (!options) return;
    onclose();
    await voice.changeSentences(targets, { delivery: chosenDelivery(choice, intensity, instruction, options) });
  }
</script>

{#if options}
  <div class="flex flex-col gap-4">
    <p class="font-heading font-semibold">{copy.title}</p>
    <Segmented
      label={copy.title}
      value={choice}
      options={options.choices.map((value) => ({ value, label: copy.choices[value] ?? value }))}
      onchange={(next: string) => (choice = next)}
    />
    {#if options.intensity && choice !== NATURAL_DELIVERY}
      <Field label={copy.intensity}>
        <Slider bind:value={intensity} {...DELIVERY_INTENSITY} label={copy.intensity} />
        <div class="flex justify-between text-xs text-muted-foreground"><span>{copy.subtle}</span><span>{copy.strong}</span></div>
      </Field>
    {/if}
    {#if options.instruction && preferences.advanced}
      <Field label={copy.instruction}>
        <Input bind:value={instruction} maxlength={MAX_DELIVERY_INSTRUCTION} placeholder={copy.instructionPlaceholder} />
      </Field>
    {/if}
    {#if speaker}
      <Checkbox bind:checked={speakerWide} label={copy.speaker(speaker.name)} />
    {:else}
      <p class="text-xs text-muted-foreground">{copy.appliesTo(ids.length)}</p>
    {/if}
    <div class="flex justify-end gap-2">
      <Button variant="outline" onclick={onclose}>{copy.cancel}</Button>
      <Button onclick={apply}>{copy.apply}</Button>
    </div>
  </div>
{/if}
