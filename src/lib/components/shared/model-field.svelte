<script lang="ts">
  import Field from "#lib/components/shared/field.svelte";
  import ModelSelect from "#lib/components/shared/model-select.svelte";
  import { COPY } from "#lib/constants.js";
  import { models } from "#lib/models/store.svelte.js";
  import type { ModelInfo, StudioKind } from "#lib/models/types.js";
  import { preferences } from "#lib/preferences/store.svelte.js";

  let {
    kind,
    disabled,
    fits,
    always = false,
  }: {
    kind: StudioKind;
    disabled?: boolean;
    fits?: (model: ModelInfo) => boolean;
    /** Shown even with one model, where the model decides what the studio can make. */
    always?: boolean;
  } = $props();
</script>

<!-- With one model there is nothing to choose. -->
{#if always || preferences.advanced || models.installedFamilies(kind, fits).length > 1}
  <Field label={COPY.models.model}><ModelSelect {kind} {disabled} {fits} /></Field>
{/if}
