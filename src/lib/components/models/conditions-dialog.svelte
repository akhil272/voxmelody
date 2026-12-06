<script lang="ts">
  import ExternalLinkIcon from "@lucide/svelte/icons/external-link";
  import { AlertDialog } from "#lib/components/ui/alert-dialog/index.js";
  import { Checkbox } from "#lib/components/ui/checkbox/index.js";
  import { COPY } from "#lib/constants.js";
  import { models } from "#lib/models/store.svelte.js";
  import type { ModelInfo } from "#lib/models/types.js";
  import { openExternal } from "#lib/utils/links.js";

  /**
   * Nothing downloads or speaks until the conditions are accepted; Rust checks the acceptance too
   * (D059, D091). `installed` accepts without downloading, for a model installed before they were shown.
   */
  let { model, open = $bindable(), installed = false }: { model: ModelInfo; open: boolean; installed?: boolean } = $props();

  const copy = COPY.models.conditions;
  let accepted = $state(false);

  $effect(() => {
    if (open) accepted = false;
  });
</script>

{#if model.conditions}
  {@const conditions = model.conditions}
  <AlertDialog
    bind:open
    title={copy.title(model.name)}
    description={copy.description}
    confirm={installed ? copy.confirm : copy.download}
    cancel={copy.cancel}
    tone="default"
    disabled={!accepted}
    onconfirm={() =>
      void (installed ? models.accept(model.id, conditions.version) : models.acceptAndDownload(model.id, conditions.version))}
  >
    <ul class="mt-2 list-disc space-y-1.5 pl-5 text-sm">
      {#each copy.points[model.id] ?? [] as point (point)}<li>{point}</li>{/each}
    </ul>
    <p class="mt-2 text-sm text-muted-foreground">{copy.responsibility}</p>
    <button
      type="button"
      class="mt-1 inline-flex w-fit items-center gap-1 text-sm font-medium text-primary hover:underline"
      onclick={() => openExternal(conditions.url)}
    >
      {copy.read}
      <ExternalLinkIcon class="size-3.5" />
    </button>
    <div class="mt-2"><Checkbox bind:checked={accepted} label={copy.accept} /></div>
  </AlertDialog>
{/if}
