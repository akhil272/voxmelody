<script lang="ts">
  import CheckIcon from "@lucide/svelte/icons/check";
  import ChevronDownIcon from "@lucide/svelte/icons/chevron-down";
  import CircleAlertIcon from "@lucide/svelte/icons/circle-alert";
  import CircleCheckIcon from "@lucide/svelte/icons/circle-check";
  import PencilIcon from "@lucide/svelte/icons/pencil";
  import PlusIcon from "@lucide/svelte/icons/plus";
  import Trash2Icon from "@lucide/svelte/icons/trash-2";
  import SessionsDialog from "#lib/components/music/sessions-dialog.svelte";
  import MusicSleeve from "#lib/components/music/music-sleeve.svelte";
  import MenuItem from "#lib/components/shared/menu-item.svelte";
  import PageHeader from "#lib/components/shared/page-header.svelte";
  import TitleEditor from "#lib/components/shared/title-editor.svelte";
  import { AlertDialog } from "#lib/components/ui/alert-dialog/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Popover, PopoverContent, PopoverTrigger } from "#lib/components/ui/popover/index.js";
  import { COPY, MAX_SESSION_NAME, RECENT_SESSIONS } from "#lib/constants.js";
  import * as api from "#lib/music/api.js";
  import { music } from "#lib/music/store.svelte.js";
  import type { MusicSessionSummary } from "#lib/music/types.js";
  import { formatDate } from "#lib/utils.js";

  const copy = COPY.music.session;
  let renaming = $state(false);
  let deleting = $state(false);
  let open = $state(false);
  let all = $state(false);
  let listed = $state<MusicSessionSummary[]>([]);
  const recent = $derived(listed.slice(0, RECENT_SESSIONS));

  async function showMenu(next: boolean) {
    open = next;
    if (next) listed = await api.listSessions().catch(() => []);
  }

  function run(action: () => void) {
    open = false;
    action();
  }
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
        <!-- The title opens the session menu: new, rename, delete and other sessions sit with what they affect. -->
        <Popover bind:open={() => open, showMenu}>
          <PopoverTrigger>
            {#snippet child({ props })}
              <button
                {...props}
                type="button"
                class="group flex min-w-0 items-center gap-2 self-start rounded-lg pr-1 text-left outline-none hover:bg-muted/70 focus-visible:ring-3 focus-visible:ring-ring/40"
                aria-label={`${copy.menu}: ${music.title}`}
              >
                <h1 class="truncate text-[2rem] leading-tight font-semibold tracking-[-0.04em]">{music.title}</h1>
                <ChevronDownIcon class="size-5 shrink-0 text-muted-foreground transition-colors group-hover:text-foreground" />
              </button>
            {/snippet}
          </PopoverTrigger>
          <PopoverContent class="max-h-(--bits-popover-content-available-height) w-80 overflow-y-auto p-1.5 [scrollbar-width:thin]" align="start">
            <div class="flex flex-col">
              <MenuItem onclick={() => run(() => void music.newSession())}>
                <span class="flex items-center gap-2.5"><PlusIcon class="size-4 text-muted-foreground" />{copy.newSession}</span>
              </MenuItem>
              <MenuItem onclick={() => run(() => (renaming = true))}>
                <span class="flex items-center gap-2.5"><PencilIcon class="size-4 text-muted-foreground" />{copy.rename}</span>
              </MenuItem>
              <MenuItem onclick={() => run(() => (deleting = true))}>
                <span class="flex items-center gap-2.5"><Trash2Icon class="size-4 text-muted-foreground" />{copy.delete}</span>
              </MenuItem>
              <p class="mt-2 mb-1 border-t px-2 pt-2.5 text-[0.625rem] font-semibold tracking-[0.14em] text-muted-foreground uppercase">
                {copy.recent}
              </p>
              {#each recent as session (session.id)}
                <button
                  type="button"
                  class="flex items-center gap-2.5 rounded-lg px-2 py-1.5 text-left transition-colors outline-none hover:bg-muted focus-visible:bg-muted"
                  onclick={() => run(() => void music.openSession(session.id))}
                >
                  <MusicSleeve id={session.id} class="w-9 rounded-md" />
                  <span class="flex min-w-0 flex-1 flex-col">
                    <span class="truncate text-sm font-medium">{session.name || copy.untitled}</span>
                    <span class="truncate text-xs text-muted-foreground tabular-nums">
                      {copy.details(session.takes, formatDate(session.updatedMs))}
                    </span>
                  </span>
                  {#if session.id === music.session?.id}<CheckIcon class="size-4 shrink-0 text-secondary" />{/if}
                </button>
              {/each}
              {#if recent.length < 2}
                <p class="px-2 py-3 text-center text-xs text-muted-foreground">{copy.none}</p>
              {:else}
                <div class="mt-1 border-t pt-1">
                  <Button variant="link" size="sm" onclick={() => run(() => (all = true))}>{copy.showAll(listed.length)}</Button>
                </div>
              {/if}
            </div>
          </PopoverContent>
        </Popover>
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
