<script lang="ts">
  import RenderBar from "#lib/components/activity/render-bar.svelte";
  import ClipCard from "#lib/components/shared/clip-card.svelte";
  import StudioPage from "#lib/components/shared/studio-page.svelte";
  import TextEditor from "#lib/components/shared/text-editor.svelte";
  import ProjectHeader from "#lib/components/voice/project-header.svelte";
  import VoiceControls from "#lib/components/voice/voice-controls.svelte";
  import { onMount } from "svelte";
  import { COPY, MAX_SCRIPT_LENGTH } from "#lib/constants.js";
  import { voice } from "#lib/voice/store.svelte.js";

  // Scripts save on their own: after a pause in typing, and when the page closes.
  $effect(() => {
    void voice.script;
    void voice.settings;
    voice.scheduleSave();
  });
  onMount(() => () => void voice.save());
</script>

<StudioPage id="voice">
  <div class="flex h-full flex-col gap-5 p-8">
    <ProjectHeader />
    <div class="flex min-h-0 flex-1 gap-5">
      <TextEditor
        bind:value={voice.script}
        label={COPY.voice.script}
        placeholder={COPY.home.voicePlaceholder}
        length={voice.length}
        limit={MAX_SCRIPT_LENGTH}
        oninput={() => voice.clearError()}
      />
      <VoiceControls />
    </div>
    <ClipCard clip={voice.clip} exported={voice.exported} onexport={() => voice.export()} />
    <RenderBar job={voice.job} label={COPY.voice.generating} />
  </div>
</StudioPage>
