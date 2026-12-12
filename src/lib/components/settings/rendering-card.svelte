<script lang="ts">
  import OptionSelect from "#lib/components/shared/option-select.svelte";
  import { Card } from "#lib/components/ui/card/index.js";
  import { Switch } from "#lib/components/ui/switch/index.js";
  import { CLOSE_ACTIONS, COPY } from "#lib/constants.js";
  import { preferences } from "#lib/preferences/store.svelte.js";
  import type { CloseAction } from "#lib/preferences/types.js";

  const copy = COPY.rendering;
</script>

<Card>
  <div class="flex items-center justify-between gap-4">
    <div class="min-w-0">
      <h3 class="font-semibold">{copy.close}</h3>
      <p class="text-sm text-muted-foreground">{copy.closeDescription}</p>
    </div>
    <div class="w-48 shrink-0">
      <OptionSelect
        label={copy.close}
        value={preferences.closeAction}
        options={CLOSE_ACTIONS}
        onchange={(action: string) => preferences.setCloseAction(action as CloseAction)}
      />
    </div>
  </div>
</Card>
<Card>
  <div class="flex items-center justify-between gap-4">
    <div class="min-w-0">
      <h3 class="font-semibold">{copy.keepAwake}</h3>
      <p class="text-sm text-muted-foreground">{copy.keepAwakeDescription}</p>
    </div>
    <Switch
      checked={preferences.keepAwake}
      label={copy.keepAwake}
      hideLabel
      onchange={(checked: boolean) => preferences.setKeepAwake(checked)}
    />
  </div>
</Card>
