<script lang="ts">
  import type { StockStatus } from "#lib/types.js";
  import { STOCK_LABELS } from "#lib/utils/stock.js";
  import Badge from "./Badge.svelte";
  import { BellOff } from "@lucide/svelte";

  let {
    status,
    title,
    ignored = false,
  }: {
    status: StockStatus;
    title?: string;
    ignored?: boolean;
  } = $props();

  const styles: Record<StockStatus, { bg: string; color: string; border: string; dot: string }> = {
    out: {
      bg: "var(--stock-out-soft)",
      color: "var(--stock-out)",
      border: "var(--stock-out-border)",
      dot: "var(--stock-out)",
    },
    low: {
      bg: "var(--danger-soft)",
      color: "var(--danger)",
      border: "var(--danger-border)",
      dot: "var(--danger)",
    },
    medium: {
      bg: "var(--warning-soft)",
      color: "var(--warning)",
      border: "var(--warning-border)",
      dot: "var(--warning)",
    },
    high: {
      bg: "var(--success-soft)",
      color: "var(--success)",
      border: "var(--success-border)",
      dot: "var(--success)",
    },
  };
</script>

{#if ignored}
  <Badge
    background="var(--surface-2)"
    textColor="var(--text-muted)"
    borderColor="var(--border)"
    {title}
  >
    <BellOff size={12} />
    <span>Sin alertas</span>
  </Badge>
{:else}
  <Badge
    background={styles[status].bg}
    textColor={styles[status].color}
    borderColor={styles[status].border}
    {title}
  >
    <span class="dot" style:background={styles[status].dot} aria-hidden="true"></span>
    <span>{STOCK_LABELS[status]}</span>
  </Badge>
{/if}

<style>
  .dot {
    width: 6px;
    height: 6px;
    border-radius: 999px;
    flex-shrink: 0;
  }
</style>
