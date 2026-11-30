<script lang="ts">
  import ModelCard from "#lib/components/models/model-card.svelte";
  import ModelFilters from "#lib/components/models/model-filters.svelte";
  import { COPY, DEFAULT_FILTER } from "#lib/constants.js";
  import { models } from "#lib/models/store.svelte.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import { familyKey, filterModels, groupFamilies } from "#lib/utils.js";

  let filter = $state({ ...DEFAULT_FILTER });

  const results = $derived(
    filterModels(
      models.catalog,
      filter,
      (id) => models.packs[id]?.totalBytes ?? 0,
      (model) => preferences.isFavourite(familyKey(model), [model.id]),
    ),
  );
  // Sizes of one family share a card.
  const cards = $derived(groupFamilies(results).map((sizes) => sizes[0]));
</script>

<div class="flex flex-col gap-2"><ModelFilters bind:filter /></div>
<div class="flex flex-col gap-3">
  {#each cards as model (familyKey(model))}
    <ModelCard {model} detailed />
  {:else}
    <p class="py-10 text-center text-sm text-muted-foreground">{COPY.models.noResults}</p>
  {/each}
</div>
