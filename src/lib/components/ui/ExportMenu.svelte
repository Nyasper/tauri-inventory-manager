<script lang="ts">
  import {
    EXPORT_FORMATS,
    type ExportFormat,
    type ExportResult,
  } from "#lib/services/export.service.js";
  import { feedbackService } from "#lib/services/feedback.service.svelte.js";
  import { errorMessage } from "#lib/utils/errors.js";
  import { formatNumber } from "#lib/utils/format.js";
  import { ChevronDown, Download, FileSpreadsheet, FileText } from "@lucide/svelte";

  let {
    onExport,
    entitySingular,
    entityPlural,
    disabled = false,
    direction = "down",
    align = "right",
  }: {
    onExport: (format: ExportFormat) => Promise<ExportResult | null>;
    entitySingular: string;
    entityPlural: string;
    disabled?: boolean;
    direction?: "down" | "up";
    align?: "left" | "right";
  } = $props();

  let open = $state(false);
  let exportingFormat = $state<ExportFormat | null>(null);
  let containerEl = $state<HTMLDivElement | null>(null);

  const busy = $derived(exportingFormat !== null);
  const triggerDisabled = $derived(disabled || busy);

  $effect(() => {
    if (!open) return;

    function handlePointerDown(event: PointerEvent) {
      if (containerEl && !containerEl.contains(event.target as Node)) {
        open = false;
      }
    }

    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        event.stopPropagation();
        open = false;
      }
    }

    document.addEventListener("pointerdown", handlePointerDown);
    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("pointerdown", handlePointerDown);
      document.removeEventListener("keydown", handleKeyDown);
    };
  });

  async function selectFormat(format: ExportFormat) {
    open = false;
    if (busy) return;
    exportingFormat = format;
    try {
      const result = await onExport(format);
      if (result) {
        const entity = result.count === 1 ? entitySingular : entityPlural;
        const label = format.toUpperCase();
        feedbackService.success(
          `Se exportaron ${formatNumber(result.count)} ${entity} a ${label}.`,
        );
      }
    } catch (e) {
      feedbackService.error(errorMessage(e));
    } finally {
      exportingFormat = null;
    }
  }
</script>

<div class="export-menu" bind:this={containerEl}>
  <button
    type="button"
    class="trigger"
    disabled={triggerDisabled}
    aria-haspopup="menu"
    aria-expanded={open}
    onclick={() => (open = !open)}
  >
    <Download size={16} />
    <span>{busy ? `Exportando ${exportingFormat?.toUpperCase()}…` : "Exportar"}</span>
    <span class={["chevron", { rotated: open }]} aria-hidden="true">
      <ChevronDown size={14} />
    </span>
  </button>

  {#if open}
    <div
      class={["menu", `dir-${direction}`, `align-${align}`]}
      role="menu"
      aria-label="Formato de exportación"
    >
      {#each EXPORT_FORMATS as option (option.format)}
        <button
          type="button"
          class="menu-item"
          role="menuitem"
          onclick={() => selectFormat(option.format)}
        >
          <span class="item-icon" aria-hidden="true">
            {#if option.format === "csv"}
              <FileSpreadsheet size={16} />
            {:else}
              <FileText size={16} />
            {/if}
          </span>
          <span class="item-text">
            <span class="item-label">{option.label}</span>
            <span class="item-hint">{option.hint}</span>
          </span>
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .export-menu {
    position: relative;
    display: inline-flex;
  }

  .trigger {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 0.45rem;
    height: 36px;
    padding: 0 0.7rem 0 0.825rem;
    font-size: 0.875rem;
    font-weight: 500;
    white-space: nowrap;
    cursor: pointer;
    border-radius: var(--radius-sm);
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text);
    box-shadow: var(--shadow-xs);
    transition:
      background-color 0.15s var(--ease),
      border-color 0.15s var(--ease);
  }

  .trigger:hover:not(:disabled) {
    background: var(--surface-2);
    border-color: var(--border-strong);
  }

  .trigger:disabled {
    opacity: 0.48;
    cursor: not-allowed;
  }

  .chevron {
    display: inline-flex;
    align-items: center;
    color: var(--text-muted);
    transition: transform 0.15s var(--ease);
  }

  .chevron.rotated {
    transform: rotate(180deg);
  }

  .menu {
    position: absolute;
    z-index: 40;
    min-width: 16rem;
    padding: 0.35rem;
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    background: var(--surface-elevated);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    box-shadow: var(--shadow-lg);
  }

  .menu.dir-down {
    top: calc(100% + 0.4rem);
  }

  .menu.dir-up {
    bottom: calc(100% + 0.4rem);
  }

  .menu.align-right {
    right: 0;
  }

  .menu.align-left {
    left: 0;
  }

  .menu-item {
    display: flex;
    align-items: flex-start;
    gap: 0.65rem;
    width: 100%;
    padding: 0.55rem 0.65rem;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text);
    text-align: left;
    cursor: pointer;
    transition: background-color 0.12s var(--ease);
  }

  .menu-item:hover,
  .menu-item:focus-visible {
    background: var(--surface-2);
    outline: none;
  }

  .item-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 30px;
    height: 30px;
    border-radius: var(--radius-xs);
    background: var(--primary-soft);
    color: var(--primary);
    flex-shrink: 0;
  }

  .item-text {
    display: flex;
    flex-direction: column;
    gap: 0.125rem;
  }

  .item-label {
    font-size: 0.875rem;
    font-weight: 600;
    line-height: 1.25;
  }

  .item-hint {
    font-size: 0.75rem;
    color: var(--text-muted);
    line-height: 1.25;
  }
</style>
