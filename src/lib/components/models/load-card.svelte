<script lang="ts">
  import Field from "#lib/components/shared/field.svelte";
  import OptionSelect from "#lib/components/shared/option-select.svelte";
  import { Card } from "#lib/components/ui/card/index.js";
  import { Checkbox } from "#lib/components/ui/checkbox/index.js";
  import { isTauri } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { onBattery } from "#lib/preferences/api.js";
  import { COPY, GRAPHICS_OPTIONS, LOAD_SETTINGS } from "#lib/constants.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import type { LoadSetting } from "#lib/preferences/types.js";

  const copy = COPY.load;
  const graphics = $derived(preferences.avoidGraphics ? "avoid" : "use");
  let battery = $state(false);
  // Auto always gives way on battery; a manual choice only when asked to.
  const light = $derived(battery && (preferences.load === "auto" || preferences.lightOnBattery));

  onMount(() => {
    if (!isTauri()) return;
    const read = () => void onBattery().then((value) => (battery = value)).catch(() => undefined);
    read();
    const timer = setInterval(read, 15_000);
    return () => clearInterval(timer);
  });
</script>

<Card class="grid grid-cols-2 gap-6">
  <Field label={copy.load}>
    <OptionSelect
      label={copy.load}
      value={preferences.load}
      options={LOAD_SETTINGS}
      onchange={(load: string) => preferences.setLoad(load as LoadSetting)}
    />
    <p class="text-sm text-muted-foreground">{copy.loads[preferences.load].description}</p>
    {#if preferences.load !== "auto"}
      <Checkbox
        bind:checked={() => preferences.lightOnBattery, (next: boolean) => preferences.setLightOnBattery(next)}
        label={copy.lightOnBattery}
      />
    {/if}
    {#if light}<p class="text-sm text-muted-foreground" role="status">{copy.onBattery}</p>{/if}
  </Field>
  <Field label={copy.graphics}>
    <OptionSelect
      label={copy.graphics}
      value={graphics}
      options={GRAPHICS_OPTIONS}
      onchange={(choice: string) => preferences.setAvoidGraphics(choice === "avoid")}
    />
    <p class="text-sm text-muted-foreground">{copy.graphicsDescriptions[graphics]}</p>
  </Field>
</Card>
