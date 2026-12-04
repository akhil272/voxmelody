<script lang="ts">
  import MinusIcon from "@lucide/svelte/icons/minus";
  import SquareIcon from "@lucide/svelte/icons/square";
  import XIcon from "@lucide/svelte/icons/x";
  import ActivityPill from "#lib/components/activity/activity-pill.svelte";
  import Logo from "#lib/components/brand/logo.svelte";
  import ModeSwitch from "#lib/components/voice/mode-switch.svelte";
  import { page } from "$app/state";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Switch } from "#lib/components/ui/switch/index.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import { COPY, ROUTES } from "#lib/constants.js";
  import { closeWindow, cn, isMacPlatform, minimizeWindow, toggleMaximizeWindow } from "#lib/utils.js";

  const CONTROLS = [
    { label: COPY.window.minimize, icon: MinusIcon, action: minimizeWindow, variant: "ghost" },
    { label: COPY.window.maximize, icon: SquareIcon, action: toggleMaximizeWindow, variant: "ghost" },
    { label: COPY.window.close, icon: XIcon, action: closeWindow, variant: "close" },
  ] as const;

  const isMac = isMacPlatform();
</script>

<header
  data-tauri-drag-region
  class={cn("relative flex h-11 shrink-0 items-center justify-between border-b bg-card pl-4", isMac && "pl-20")}
>
  <div class="pointer-events-none flex items-center gap-2 text-sm font-semibold">
    <Logo class="h-4" />
    {COPY.appName}
  </div>
  <!-- Voice Studio's two ways of working sit in the middle, as in a document app. -->
  {#if page.url.pathname === ROUTES.voice}
    <div class="absolute left-1/2 -translate-x-1/2"><ModeSwitch /></div>
  {/if}
  <div class={cn("flex h-full items-center gap-3", isMac && "pr-3")}>
    <ActivityPill />
    <!-- One switch for the whole app: model names and engine controls wherever they apply. -->
    <Switch
      size="sm"
      label={COPY.models.advanced}
      checked={preferences.advanced}
      onchange={(checked: boolean) => preferences.setAdvanced(checked)}
    />
    {#if !isMac}
      <div class="flex h-full">
        {#each CONTROLS as { label, icon: Icon, action, variant } (label)}
          <Button {variant} size="window" aria-label={label} onclick={action}><Icon /></Button>
        {/each}
      </div>
    {/if}
  </div>
</header>
