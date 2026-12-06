<script lang="ts">
  import { page } from "$app/state";
  import type { NavItem } from "#lib/constants.js";
  import { cn, isActiveRoute } from "#lib/utils.js";

  let { items }: { items: NavItem[] } = $props();
</script>

<ul class="flex flex-col gap-0.5">
  {#each items as { href, label, icon: Icon } (href)}
    {@const active = isActiveRoute(page.url.pathname, href)}
    <li>
      <a
        {href}
        draggable="false"
        aria-current={active ? "page" : undefined}
        class={cn(
          "flex h-9 items-center gap-3 rounded-lg px-3 text-[0.8125rem] font-medium text-foreground/75 transition-colors outline-none hover:bg-accent/70 hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/40 [&_svg]:size-[1.125rem]",
          active && "bg-accent font-semibold text-primary hover:bg-accent hover:text-primary",
        )}
      >
        <Icon />
        <span class="flex-1 truncate">{label}</span>
        {#if active}<span class="size-1.5 rounded-full bg-current" aria-hidden="true"></span>{/if}
      </a>
    </li>
  {/each}
</ul>
