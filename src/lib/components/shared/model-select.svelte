<script lang="ts">
  import OptionSelect from "#lib/components/shared/option-select.svelte";
  import { COPY } from "#lib/constants.js";
  import { models } from "#lib/models/store.svelte.js";
  import type { ModelInfo, StudioKind } from "#lib/models/types.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import { familyKey, toModelOptions } from "#lib/utils.js";

  let {
    kind,
    disabled,
    fits,
  }: { kind: StudioKind; disabled?: boolean; fits?: (model: ModelInfo) => boolean } = $props();

  const selected = $derived(models.selected(kind, fits));
  // One entry per family; the selected model stands for its own family.
  const installed = $derived(
    models
      .installedFamilies(kind, fits)
      .map((model) => (selected && familyKey(model) === familyKey(selected) ? selected : model)),
  );
</script>

{#if selected}
  <OptionSelect
    label={COPY.models.model}
    value={selected.id}
    options={toModelOptions(installed)}
    {disabled}
    onchange={(id: string) => preferences.setModel(kind, id)}
  />
{/if}
