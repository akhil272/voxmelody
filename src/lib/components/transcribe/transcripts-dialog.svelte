<script lang="ts">
  import BrowseDialog from "#lib/components/shared/browse-dialog.svelte";
  import { AlertDialog } from "#lib/components/ui/alert-dialog/index.js";
  import { COPY } from "#lib/constants.js";
  import { transcribe } from "#lib/transcribe/store.svelte.js";
  import { transcriptItem, type BrowseItem } from "#lib/utils.js";

  let { open = $bindable() }: { open: boolean } = $props();

  const copy = COPY.transcribe;
  /** Asked about before it is deleted. */
  let asked = $state<BrowseItem | null>(null);
  const items = $derived(transcribe.list.map(transcriptItem));
</script>

<BrowseDialog
  bind:open
  title={copy.all}
  description={copy.allDescription}
  search={copy.search}
  none={copy.menu.none}
  {items}
  current={transcribe.current?.id ?? null}
  onopen={(id: string) => {
    open = false;
    void transcribe.open(id);
  }}
  ondelete={(item: BrowseItem) => (asked = item)}
/>
<AlertDialog
  bind:open={() => !!asked, (next: boolean) => !next && (asked = null)}
  title={copy.deleteTitle(asked?.title ?? "")}
  description={copy.deleteDescription}
  confirm={copy.menu.delete}
  cancel={copy.cancel}
  onconfirm={() => {
    if (asked) void transcribe.delete(asked.id);
    asked = null;
  }}
/>
