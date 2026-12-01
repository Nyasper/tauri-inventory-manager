<script lang="ts">
  import type { MovementType } from "#lib/types.js";
  import Badge from "#lib/components/ui/Badge.svelte";
  import { ArrowDownToLine, ArrowUpFromLine } from "@lucide/svelte";

  let { type }: { type: MovementType } = $props();
</script>

{#if type === "in"}
  <Badge
    fixedWidth
    background="var(--success-soft)"
    textColor="var(--success)"
    borderColor="var(--success-border)"
  >
    <ArrowDownToLine size={14} /> Entrada
  </Badge>
{:else}
  <Badge
    fixedWidth
    background="var(--danger-soft)"
    textColor="var(--danger)"
    borderColor="var(--danger-border)"
  >
    <ArrowUpFromLine size={14} /> Salida
  </Badge>
{/if}
