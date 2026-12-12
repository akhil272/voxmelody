<script lang="ts">
  import { Switch } from "#lib/components/ui/switch/index.js";

  interface Props {
    label: string;
    description: string;
    checked: boolean;
    onchange: (checked: boolean) => void;
    disabled?: boolean;
  }

  let { label, description, checked, onchange, disabled }: Props = $props();
</script>

<div class="flex items-start justify-between gap-3">
  <div class="min-w-0">
    <p class="text-sm font-medium">{label}</p>
    <p class="text-xs text-muted-foreground">{description}</p>
  </div>
  <Switch {checked} {label} hideLabel {disabled} {onchange} />
</div>
