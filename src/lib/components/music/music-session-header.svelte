<script lang="ts">
  import CircleAlertIcon from "@lucide/svelte/icons/circle-alert";
  import CircleCheckIcon from "@lucide/svelte/icons/circle-check";
  import SessionsDialog from "#lib/components/music/sessions-dialog.svelte";
  import MusicSleeve from "#lib/components/music/music-sleeve.svelte";
  import PageHeader from "#lib/components/shared/page-header.svelte";
  import SessionMenu from "#lib/components/shared/session-menu.svelte";
  import TitleEditor from "#lib/components/shared/title-editor.svelte";
  import { AlertDialog } from "#lib/components/ui/alert-dialog/index.js";
  import { COPY, MAX_SESSION_NAME, RECENT_SESSIONS } from "#lib/constants.js";
  import * as api from "#lib/music/api.js";
  import { music } from "#lib/music/store.svelte.js";
  import type { MusicSessionSummary } from "#lib/music/types.js";
  import { formatDate } from "#lib/utils.js";

  const copy = COPY.music.session;
  let renaming = $state(false);
  let deleting = $state(false);
  let all = $state(false);
  let listed = $state<MusicSessionSummary[]>([]);
  const recent = $derived(
    listed.slice(0, RECENT_SESSIONS).map(({ id, name, takes, updatedMs }) => ({
      id,
      title: name || copy.untitled,
      detail: copy.details(takes, formatDate(updatedMs)),
    })),
  );
</script>

<PageHeader title={COPY.nav.music}>
  {#snippet heading()}
    <div class="flex min-w-0 flex-1 flex-col gap-1">
      {#if renaming && music.session}
        <TitleEditor
          title={music.title}
          maxlength={MAX_SESSION_NAME}
          oncancel={() => (renaming = false)}
          onsave={async (next: string) => {
            await music.rename(next);
            renaming = false;
          }}
        />
      {:else}
        <SessionMenu
          title={music.title}
          labels={{ ...copy, create: copy.newSession }}
          {recent}
          total={listed.length}
          current={music.session?.id ?? null}
          onshow={async () => (listed = await api.listSessions().catch(() => []))}
          oncreate={() => void music.newSession()}
          onrename={() => (renaming = true)}
          ondelete={() => (deleting = true)}
          onopen={(id: string) => void music.openSession(id)}
          onall={() => (all = true)}
        >
          {#snippet art(id)}<MusicSleeve {id} class="w-9 rounded-md" />{/snippet}
        </SessionMenu>
      {/if}
      <!-- A small receipt under the session it describes. -->
      <span class="flex min-h-4 items-center gap-1.5 text-xs text-muted-foreground" aria-live="polite">
        {#if music.saveError}
          <CircleAlertIcon class="size-3.5 text-destructive" />
          {copy.notSaved}
        {:else if music.saved && music.session}
          <CircleCheckIcon class="size-3.5 text-success" />
          {copy.saved}
        {/if}
      </span>
    </div>
  {/snippet}
</PageHeader>
<SessionsDialog bind:open={all} />
<AlertDialog
  bind:open={deleting}
  title={copy.deleteTitle(music.title)}
  description={copy.deleteDescription}
  confirm={copy.delete}
  cancel={copy.cancel}
  onconfirm={() => {
    deleting = false;
    void music.deleteSession();
  }}
/>
