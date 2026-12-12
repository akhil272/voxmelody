<script lang="ts">
  import StarIcon from "@lucide/svelte/icons/star";
  import { Button } from "#lib/components/ui/button/index.js";
  import { COPY } from "#lib/constants.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import { cn } from "#lib/utils.js";

  /** `aliases` are older ids of the same model, such as one size of a family. */
  let { id, aliases = [], tabindex }: { id: string; aliases?: string[]; tabindex?: number } = $props();

  const favourite = $derived(preferences.isFavourite(id, aliases));
  const label = $derived(favourite ? COPY.models.unfavourite : COPY.models.favourite);
</script>

<Button
  variant="ghost"
  size="icon"
  aria-label={label}
  aria-pressed={favourite}
  title={label}
  {tabindex}
  onclick={() => preferences.toggleFavourite(id, aliases)}
>
  <StarIcon class={cn(favourite && "fill-warning text-warning")} />
</Button>
