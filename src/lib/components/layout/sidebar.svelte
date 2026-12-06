<script lang="ts">
  import NavList from "#lib/components/layout/nav-list.svelte";
  import { COPY, FOOTER_NAV, MAIN_NAV } from "#lib/constants.js";
</script>

<!-- Destinations grouped by what you do there: make something, then find what you made. -->
<nav aria-label={COPY.navigation} class="flex w-48 shrink-0 flex-col justify-between border-r bg-sidebar px-3 pt-5 pb-3">
  <div class="flex flex-col gap-5">
    {#each MAIN_NAV as group, index (index)}
      <div class="flex flex-col gap-1.5">
        {#if group.label}
          <p class="px-3 text-[0.625rem] font-semibold tracking-[0.14em] text-muted-foreground uppercase">{group.label}</p>
        {/if}
        <NavList items={group.items} />
      </div>
    {/each}
  </div>
  <div class="border-t pt-3"><NavList items={FOOTER_NAV} /></div>
</nav>
