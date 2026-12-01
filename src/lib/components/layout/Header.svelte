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
    <div class="nav-controls" role="group" aria-label="Historial de navegación">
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
      <span class="nav-divider" aria-hidden="true"></span>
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
      <Search size={16} />
      <span class="palette-placeholder">Buscar o ejecutar acción…</span>
      <kbd>{PALETTE_KEYS_COMPACT}</kbd>
    </button>
    <button
      class="icon-btn"
      type="button"
      title={themeService.isDark
        ? "Cambiar a modo claro (Ctrl + T)"
        : "Cambiar a modo oscuro (Ctrl + T)"}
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
    gap: 1rem;
    height: 60px;
    padding: 0 1.75rem;
    border-bottom: 1px solid var(--border);
    background: var(--surface);
    flex-shrink: 0;
  }

  .title-wrap {
    display: flex;
    align-items: center;
    gap: 0.875rem;
    min-width: 0;
  }

  .nav-controls {
    display: inline-flex;
    align-items: center;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface);
    box-shadow: var(--shadow-xs);
    overflow: hidden;
  }

  .nav-divider {
    width: 1px;
    height: 14px;
    background: var(--border);
  }

  .nav-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 30px;
    height: 30px;
    border: none;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    transition:
      background-color 0.15s var(--ease),
      color 0.15s var(--ease);
  }

  .nav-btn:hover:not(:disabled) {
    background: var(--surface-2);
    color: var(--text);
  }

  .nav-btn:disabled {
    opacity: 0.3;
    cursor: not-allowed;
  }

  h1 {
    font-size: 1.1875rem;
    font-weight: 600;
    letter-spacing: -0.02em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .actions {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-shrink: 0;
  }

  .palette-btn {
    display: inline-flex;
    align-items: center;
    gap: 0.55rem;
    height: 36px;
    min-width: 230px;
    padding: 0 0.625rem 0 0.75rem;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface);
    color: var(--text-muted);
    font-size: 0.8125rem;
    box-shadow: var(--shadow-xs);
    cursor: pointer;
    transition:
      background-color 0.15s var(--ease),
      color 0.15s var(--ease),
      border-color 0.15s var(--ease),
      box-shadow 0.15s var(--ease);
  }

  .palette-btn:hover {
    background: var(--surface-2);
    color: var(--text);
    border-color: var(--border-strong);
  }

  .palette-placeholder {
    flex: 1;
    text-align: left;
  }

  .palette-btn kbd {
    padding: 0.1rem 0.375rem;
    border: 1px solid var(--border);
    border-radius: 5px;
    background: var(--surface-2);
    font-family: inherit;
    font-size: 0.6875rem;
    font-weight: 500;
    color: var(--text-muted);
  }

  .icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 36px;
    height: 36px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface);
    color: var(--text-muted);
    box-shadow: var(--shadow-xs);
    cursor: pointer;
    transition:
      background-color 0.15s var(--ease),
      color 0.15s var(--ease),
      border-color 0.15s var(--ease);
  }

  .icon-btn:hover {
    background: var(--surface-2);
    color: var(--text);
    border-color: var(--border-strong);
  }

  @media (max-width: 1050px) {
    .header {
      padding: 0 1.25rem;
    }

    .palette-btn {
      min-width: 170px;
    }
  }
</style>
