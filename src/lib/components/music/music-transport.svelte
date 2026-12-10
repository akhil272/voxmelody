<script lang="ts">
  import DeckTransport from "#lib/components/shared/deck-transport.svelte";
  import { music } from "#lib/music/store.svelte.js";

  let audio = $state<HTMLAudioElement | null>(null);

  // Leaving the studio removes the player, which stops it without a pause event.
  $effect(() => {
    music.attach(audio);
    return () => {
      music.attach(null);
      music.playing = false;
    };
  });

  const take = $derived(music.take);
  const peaks = $derived(take?.recording.peaks ?? []);
  const duration = $derived((take?.recording.durationMs ?? 0) / 1000);
  const ready = $derived(!!take && !!music.url);

  /** A new take starts where the last one was when comparing, and keeps playing if it was. */
  function loaded() {
    if (!audio) return;
    audio.currentTime = Math.min(music.startAt, Math.max(0, audio.duration - 0.05));
    music.position = audio.currentTime;
    if (music.resume) void audio.play().catch(() => {});
  }

  function toggle() {
    if (!audio) return;
    if (audio.paused) void audio.play().catch(() => {});
    else audio.pause();
  }

  function seek(value: number) {
    if (audio && audio.readyState > 0) audio.currentTime = value;
    music.position = value;
  }
</script>

<audio
  bind:this={audio}
  src={music.url ?? undefined}
  preload="auto"
  onloadedmetadata={loaded}
  ontimeupdate={() => audio && (music.position = audio.currentTime)}
  onplay={() => (music.playing = true)}
  onpause={() => (music.playing = false)}
  onemptied={() => {
    music.playing = false;
    music.position = music.startAt;
  }}
></audio>

<DeckTransport
  {peaks}
  {duration}
  position={music.position}
  playing={music.playing}
  {ready}
  ontoggle={toggle}
  onseek={seek}
/>
