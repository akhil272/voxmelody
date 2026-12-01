<script lang="ts">
  import { AlertDialog } from "#lib/components/ui/alert-dialog/index.js";
  import { COPY } from "#lib/constants.js";
  import { importer } from "#lib/voice/importer.svelte.js";
  import { voice } from "#lib/voice/store.svelte.js";

  const copy = COPY.voice.importer;
  // An empty script has nothing to add to, so the only choice is Import.
  const empty = $derived(!voice.script.trim());
  const chapters = $derived(importer.pending?.chapters ?? []);
</script>

<AlertDialog
  bind:open={() => importer.pending !== null, (open: boolean) => !open && importer.cancel()}
  title={copy.title}
  description={empty ? copy.chaptersFound(chapters.length) : copy.description(importer.pending?.name ?? "")}
  confirm={empty ? copy.import : copy.add}
  cancel={copy.cancel}
  tone="default"
  secondary={empty ? undefined : { label: copy.replace, onclick: () => void importer.choose(false) }}
  onconfirm={() => void importer.choose(!empty)}
>
  {#if chapters.length > 0}
    <!-- A preview of the chapters found, since books are laid out in many ways. -->
    <ol class="mt-3 flex max-h-64 flex-col gap-1 overflow-y-auto rounded-lg border p-2 text-sm [scrollbar-width:thin]">
      {#each chapters as chapter, index (index)}
        <li class="flex items-baseline justify-between gap-3 rounded px-2 py-1 odd:bg-muted/50">
          <span class="min-w-0 truncate">{chapter.title}</span>
          <span class="shrink-0 text-xs text-muted-foreground tabular-nums">{copy.words(chapter.words)}</span>
        </li>
      {/each}
    </ol>
  {/if}
</AlertDialog>
