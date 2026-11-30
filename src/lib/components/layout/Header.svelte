<script lang="ts">
  import { page } from "$app/state";
  import { Sun, Moon, ArrowLeft, ArrowRight, Search } from "@lucide/svelte";
  import { themeService } from "#lib/services/theme.service.svelte.js";
  import { navigationHistory } from "#lib/services/navigation-history.service.svelte.js";
  import {
    NAV_BACK_KEYS,
    NAV_FORWARD_KEYS,
    PALETTE_KEYS,
    PALETTE_KEYS_COMPACT,
    openPalette,
  } from "#lib/services/keybindings.service.js";
  import { PAGE_TITLES } from "#lib/navigation.js";

  const title = $derived.by(() => {
    const path = page.url.pathname;
    for (const [key, value] of Object.entries(PAGE_TITLES)) {
      const match = key === "/" ? path === "/" : path.startsWith(key);
      if (match) return value;
    }
    return "Gestor de Inventario";
  });
</script>

<header class="header">
  <div class="title-wrap">
    <div class="nav-controls">
      <button
        class="nav-btn"
        type="button"
        title={`Atrás (${NAV_BACK_KEYS})`}
        aria-label="Ir atrás en el historial"
        disabled={!navigationHistory.canGoBack}
        onclick={() => navigationHistory.back()}
      >
        <ArrowLeft size={16} />
      </button>
      <button
        class="nav-btn"
        type="button"
        title={`Adelante (${NAV_FORWARD_KEYS})`}
        aria-label="Ir adelante en el historial"
        disabled={!navigationHistory.canGoForward}
        onclick={() => navigationHistory.forward()}
      >
        <ArrowRight size={16} />
      </button>
    </div>
    <h1>{title}</h1>
  </div>

  <div class="actions">
    <button
      class="palette-btn"
      type="button"
      title={`Búsqueda rápida (${PALETTE_KEYS})`}
      aria-label="Abrir búsqueda rápida"
      onclick={openPalette}
    >
      <Search size={15} />
      <span>Buscar…</span>
      <kbd>{PALETTE_KEYS_COMPACT}</kbd>
    </button>
    <button
      class="icon-btn"
      type="button"
      aria-label="Cambiar tema"
      onclick={() => themeService.toggle()}
    >
      {#if themeService.isDark}
        <Sun size={18} />
      {:else}
        <Moon size={18} />
      {/if}
    </button>
  </div>
</header>

<style>
  .header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 1rem 1.5rem;
    border-bottom: 1px solid var(--border);
    background: var(--surface);
  }

  .title-wrap {
    display: flex;
    align-items: center;
    gap: 0.75rem;
  }

  .nav-controls {
    display: flex;
    align-items: center;
    gap: 0.25rem;
  }

  .nav-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface);
    color: var(--text-muted);
    cursor: pointer;
    transition:
      background-color 0.15s,
      color 0.15s,
      border-color 0.15s,
      opacity 0.15s;
  }

  .nav-btn:hover:not(:disabled) {
    background: var(--surface-2);
    color: var(--text);
    border-color: var(--border-strong);
  }

  .nav-btn:disabled {
    opacity: 0.35;
    cursor: not-allowed;
  }

  h1 {
    font-size: 1.25rem;
  }

  .actions {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }

  .palette-btn {
    display: inline-flex;
    align-items: center;
    gap: 0.5rem;
    height: 34px;
    padding: 0 0.625rem;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface-2);
    color: var(--text-muted);
    font-size: 0.8125rem;
    cursor: pointer;
    transition:
      background-color 0.15s,
      color 0.15s,
      border-color 0.15s;
  }

  .palette-btn:hover {
    background: var(--surface-3);
    color: var(--text);
    border-color: var(--border-strong);
  }

  .palette-btn kbd {
    padding: 0.05rem 0.3rem;
    border: 1px solid var(--border);
    border-radius: 4px;
    background: var(--surface);
    font-family: inherit;
    font-size: 0.6875rem;
    color: var(--text-muted);
  }

  .icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 34px;
    height: 34px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface);
    color: var(--text-muted);
    cursor: pointer;
    transition:
      background-color 0.15s,
      color 0.15s;
  }

  .icon-btn:hover {
    background: var(--surface-2);
    color: var(--text);
  }
</style>
