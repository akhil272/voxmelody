<script lang="ts">
  import { Switch } from "#lib/components/ui/switch/index.js";
  import { COPY } from "#lib/constants.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import type { Snippet } from "svelte";

  /** `heading` replaces the title, as a project's name does in Voice Studio; `actions` sit before Advanced. */
  let { title, heading, actions }: { title: string; heading?: Snippet; actions?: Snippet } = $props();
</script>

<header class="flex items-center justify-between gap-4">
  {#if heading}{@render heading()}{:else}<h1 class="text-2xl font-semibold">{title}</h1>{/if}
  <div class="flex shrink-0 items-center gap-3">
    {@render actions?.()}
    <Switch
    label={COPY.models.advanced}
    checked={preferences.advanced}
    onchange={(checked: boolean) => preferences.setAdvanced(checked)}
    />
  </div>
</header>
