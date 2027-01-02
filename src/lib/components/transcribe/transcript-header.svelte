<script lang="ts">
  import CircleAlertIcon from "@lucide/svelte/icons/circle-alert";
  import PlusIcon from "@lucide/svelte/icons/plus";
  import PageHeader from "#lib/components/shared/page-header.svelte";
  import SessionMenu from "#lib/components/shared/session-menu.svelte";
  import TitleEditor from "#lib/components/shared/title-editor.svelte";
  import { AlertDialog } from "#lib/components/ui/alert-dialog/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { COPY, RECENT_TRANSCRIPTS } from "#lib/constants.js";
  import { transcribe } from "#lib/transcribe/store.svelte.js";
  import { transcriptItem } from "#lib/utils.js";

  /** `all` opens the list of every transcript. */
  let { all = $bindable() }: { all: boolean } = $props();

  const copy = COPY.transcribe;
  let renaming = $state(false);
  let deleting = $state(false);
  const open = $derived(transcribe.recording === "off" ? transcribe.current : null);
  const recent = $derived(transcribe.list.slice(0, RECENT_TRANSCRIPTS).map(transcriptItem));
</script>

{#snippet create()}
  <Button variant="outline" onclick={() => transcribe.close()}>
    <PlusIcon />
    {copy.menu.create}
  </Button>
{/snippet}

<PageHeader title={COPY.nav.transcribe} actions={open ? create : undefined}>
  {#snippet heading()}
    <div class="flex min-w-0 flex-1 flex-col gap-1">
      {#if !open}
        <h1 class="text-[2rem] leading-tight font-semibold tracking-[-0.04em]">{COPY.nav.transcribe}</h1>
      {:else if renaming}
        <TitleEditor
          title={transcribe.title}
          oncancel={() => (renaming = false)}
          onsave={async (next: string) => {
            await transcribe.rename(next);
            renaming = false;
          }}
        />
      {:else}
        <SessionMenu
          title={transcribe.title}
          labels={{ ...copy.menu, menu: copy.menu.open }}
          {recent}
          total={transcribe.list.length}
          current={open.id}
          oncreate={() => void transcribe.close()}
          onrename={() => (renaming = true)}
          ondelete={() => (deleting = true)}
          onopen={(id: string) => void transcribe.open(id)}
          onall={() => (all = true)}
        />
      {/if}
      {#if transcribe.saveError}
        <span class="flex items-center gap-1.5 text-xs text-muted-foreground" role="alert">
          <CircleAlertIcon class="size-3.5 text-destructive" />
          {copy.notSaved}
        </span>
      {/if}
    </div>
  {/snippet}
</PageHeader>
{#if open}
  <AlertDialog
    bind:open={deleting}
    title={copy.deleteTitle(transcribe.title)}
    description={copy.deleteDescription}
    confirm={copy.menu.delete}
    cancel={copy.cancel}
    onconfirm={() => {
      deleting = false;
      void transcribe.delete(open.id);
    }}
  />
{/if}
