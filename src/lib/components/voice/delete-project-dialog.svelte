<script lang="ts">
  import { AlertDialog } from "#lib/components/ui/alert-dialog/index.js";
  import { COPY } from "#lib/constants.js";
  import { voice } from "#lib/voice/store.svelte.js";

  interface Props {
    /** The project to delete; null keeps the dialog closed. */
    project: { id: string; title: string } | null;
    ondeleted?: () => void;
  }

  let { project = $bindable(), ondeleted }: Props = $props();

  const copy = COPY.voice.project;
</script>

<AlertDialog
  bind:open={() => project !== null, (next: boolean) => !next && (project = null)}
  tone="destructive"
  title={project ? copy.deleteTitle(project.title) : ""}
  description={copy.deleteDescription}
  confirm={copy.deleteConfirm}
  cancel={copy.cancel}
  onconfirm={async () => {
    const chosen = project;
    project = null;
    if (!chosen) return;
    await voice.deleteProject(chosen.id).catch(() => undefined);
    ondeleted?.();
  }}
/>
