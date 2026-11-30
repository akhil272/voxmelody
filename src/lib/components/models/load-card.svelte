<script lang="ts">
  import Field from "#lib/components/shared/field.svelte";
  import OptionSelect from "#lib/components/shared/option-select.svelte";
  import { Card } from "#lib/components/ui/card/index.js";
  import { COPY, GRAPHICS_OPTIONS, LOAD_SETTINGS } from "#lib/constants.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import type { LoadSetting } from "#lib/preferences/types.js";

  const copy = COPY.load;
  const graphics = $derived(preferences.avoidGraphics ? "avoid" : "use");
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
