<script lang="ts">
  import { AlertDialog } from "#lib/components/ui/alert-dialog/index.js";
  import { COPY } from "#lib/constants.js";
  import { importer } from "#lib/voice/importer.svelte.js";

  const copy = COPY.voice.importer;
</script>

<AlertDialog
  bind:open={() => importer.pending !== null, (open: boolean) => !open && importer.cancel()}
  title={copy.title}
  description={copy.description(importer.pending?.name ?? "")}
  confirm={copy.add}
  cancel={copy.cancel}
  tone="default"
  secondary={{ label: copy.replace, onclick: () => void importer.choose(false) }}
  onconfirm={() => void importer.choose(true)}
/>
