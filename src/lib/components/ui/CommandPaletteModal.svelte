<script lang="ts">
  import { goto } from "$app/navigation";
  import type { Component } from "svelte";
  import type { LucideProps } from "@lucide/svelte";
  import Modal from "#lib/components/ui/Modal.svelte";
  import SearchInput from "#lib/components/ui/SearchInput.svelte";
  import ProductFormModal from "#lib/components/products/ProductFormModal.svelte";
  import MovementFormModal from "#lib/components/movements/MovementFormModal.svelte";
  import SupplierFormModal from "#lib/components/suppliers/SupplierFormModal.svelte";
  import { modalService } from "#lib/services/modal.service.svelte.js";
  import { productsService } from "#lib/services/products.service.svelte.js";
  import { suppliersService } from "#lib/services/suppliers.service.svelte.js";
  import { themeService } from "#lib/services/theme.service.svelte.js";
  import { openHelp, openSettings } from "#lib/services/keybindings.service.js";
  import { NAVIGATION } from "#lib/navigation.js";
  import { normalizeSearch } from "#lib/utils/search.js";
  import { formatNumber } from "#lib/utils/format.js";
  import {
    Plus,
    ArrowLeftRight,
    Truck,
    Settings,
    CircleHelp,
    Sun,
    Moon,
    Box,
  } from "@lucide/svelte";

  if (productsService.items.length === 0 && !productsService.loading) {
    void productsService.load();
  }

  interface PaletteItem {
    id: string;
    group: string;
    label: string;
    meta?: string;
    icon: Component<LucideProps>;
    searchable: string;
    run: () => void;
    secondaryAction?: {
      label: string;
      run: () => void;
    };
  }

  let query = $state("");
  let highlighted = $state(0);
  let listEl: HTMLDivElement | null = $state(null);

  const staticItems = $derived<PaletteItem[]>([
    {
      id: "action-new-product",
      group: "Acciones rápidas",
      label: "Nuevo producto",
      meta: "Crear producto en el catálogo",
      icon: Plus,
      searchable: "nuevo producto crear catalogo agregar",
      run: () => {
        modalService.close();
        modalService.open(ProductFormModal);
      },
    },
    {
      id: "action-new-movement",
      group: "Acciones rápidas",
      label: "Registrar movimiento",
      meta: "Entrada, salida o ajuste de stock",
      icon: ArrowLeftRight,
      searchable: "registrar movimiento entrada salida ajuste stock nuevo",
      run: () => {
        modalService.close();
        modalService.open(MovementFormModal);
      },
    },
    {
      id: "action-new-supplier",
      group: "Acciones rápidas",
      label: "Nuevo proveedor",
      meta: "Añadir proveedor",
      icon: Truck,
      searchable: "nuevo proveedor crear distribuidor",
      run: () => {
        modalService.close();
        modalService.open(SupplierFormModal);
      },
    },
    {
      id: "action-settings",
      group: "Acciones rápidas",
      label: "Abrir configuración",
      meta: "Ctrl + O",
      icon: Settings,
      searchable: "configuracion ajustes backup respaldo limites tema acento",
      run: () => {
        modalService.close();
        openSettings();
      },
    },
    {
      id: "action-help",
      group: "Acciones rápidas",
      label: "Abrir manual de ayuda",
      meta: "F1",
      icon: CircleHelp,
      searchable: "ayuda manual faq documentacion atajos",
      run: () => {
        modalService.close();
        openHelp();
      },
    },
    {
      id: "action-theme",
      group: "Acciones rápidas",
      label: themeService.isDark ? "Cambiar a modo claro" : "Cambiar a modo oscuro",
      meta: "Ctrl + T",
      icon: themeService.isDark ? Sun : Moon,
      searchable: "tema claro oscuro apariencia modo",
      run: () => {
        themeService.toggle();
        modalService.close();
      },
    },
    ...NAVIGATION.map((nav) => ({
      id: `nav-${nav.view}`,
      group: "Ir a vista",
      label: nav.label,
      meta: nav.href,
      icon: nav.icon,
      searchable: normalizeSearch(`${nav.label} ${nav.view} ir navegar`),
      run: () => {
        modalService.close();
        void goto(nav.href);
      },
    })),
  ]);

  const results = $derived.by<PaletteItem[]>(() => {
    const q = normalizeSearch(query);
    const terms = q ? q.split(" ").filter(Boolean) : [];
    const matches = (text: string) => terms.every((term) => text.includes(term));

    const matchedStatic = q
      ? staticItems.filter((item) => matches(item.searchable))
      : staticItems.slice(0, 6);

    const matchedProducts: PaletteItem[] = productsService.items
      .filter((p) => {
        if (!q) return false;
        return matches(
          normalizeSearch(`${p.name} ${p.description ?? ""} ${p.category_name ?? ""}`),
        );
      })
      .slice(0, 12)
      .map((p) => ({
        id: `product-${p.id}`,
        group: "Productos",
        label: p.name,
        meta: `${formatNumber(p.stock)} ${p.base_presentation_name ?? ""}`.trim(),
        icon: Box,
        searchable: "",
        run: () => {
          modalService.close();
          void goto(`/products?id=${p.id}`);
        },
        secondaryAction: {
          label: "Movimiento",
          run: () => {
            modalService.close();
            modalService.open(MovementFormModal, { initialProductId: String(p.id) });
          },
        },
      }));

    const matchedSuppliers: PaletteItem[] = suppliersService.items
      .filter((s) => {
        if (!q) return false;
        return matches(normalizeSearch(`${s.name} ${s.notes ?? ""}`));
      })
      .slice(0, 8)
      .map((s) => ({
        id: `supplier-${s.id}`,
        group: "Proveedores",
        label: s.name,
        meta: s.contacts[0] ?? "Proveedor",
        icon: Truck,
        searchable: "",
        run: () => {
          modalService.close();
          void goto(`/suppliers?id=${s.id}`);
        },
      }));

    return [...matchedProducts, ...matchedSuppliers, ...matchedStatic];
  });

  $effect(() => {
    void query;
    highlighted = 0;
  });

  function scrollIntoView(index: number) {
    const el = listEl?.querySelector<HTMLElement>(`[data-index="${index}"]`);
    el?.scrollIntoView({ block: "nearest" });
  }

  function handleKeydown(event: KeyboardEvent) {
    if (results.length === 0) return;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      highlighted = (highlighted + 1) % results.length;
      scrollIntoView(highlighted);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      highlighted = (highlighted - 1 + results.length) % results.length;
      scrollIntoView(highlighted);
    } else if (event.key === "Enter") {
      event.preventDefault();
      results[highlighted]?.run();
    }
  }
</script>

<Modal title="Búsqueda rápida" onClose={() => modalService.close()} width="md">
  <div class="palette" onkeydown={handleKeydown} role="presentation">
    <SearchInput
      bind:value={query}
      placeholder="Buscar productos, proveedores o acciones…"
      ariaLabel="Buscar productos, proveedores o acciones"
    />

    <div class="results" bind:this={listEl} role="listbox" aria-label="Resultados">
      {#if results.length === 0}
        <p class="empty">Sin resultados para «{query.trim()}».</p>
      {:else}
        {#each results as item, index (item.id)}
          {const Icon = item.icon}
          {#if index === 0 || results[index - 1].group !== item.group}
            <span class="group-title">{item.group}</span>
          {/if}
          <div
            class={["item-row", { active: index === highlighted }]}
            data-index={index}
            onmouseenter={() => (highlighted = index)}
            role="presentation"
          >
            <button
              type="button"
              class="item-main"
              role="option"
              aria-selected={index === highlighted}
              onclick={item.run}
            >
              <Icon size={16} />
              <span class="item-label">{item.label}</span>
              {#if item.meta}
                <span class="item-meta">{item.meta}</span>
              {/if}
            </button>
            {#if item.secondaryAction}
              <button
                type="button"
                class="item-action"
                onclick={(e) => {
                  e.stopPropagation();
                  item.secondaryAction?.run();
                }}
              >
                {item.secondaryAction.label}
              </button>
            {/if}
          </div>
        {/each}
      {/if}
    </div>

    <div class="palette-hint">
      <span><kbd>↑</kbd> <kbd>↓</kbd> navegar</span>
      <span><kbd>Enter</kbd> abrir</span>
      <span><kbd>Esc</kbd> cerrar</span>
    </div>
  </div>
</Modal>

<style>
  .palette {
    display: flex;
    flex-direction: column;
    gap: 0.875rem;
  }

  .results {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
    max-height: 360px;
    overflow-y: auto;
    padding-right: 0.125rem;
  }

  .group-title {
    margin-top: 0.5rem;
    padding: 0 0.5rem;
    font-size: 0.6875rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
  }

  .group-title:first-child {
    margin-top: 0;
  }

  .item-row {
    display: flex;
    align-items: center;
    gap: 0.375rem;
    border-radius: var(--radius-sm);
    padding-right: 0.4rem;
    transition: background-color 0.12s var(--ease);
  }

  .item-row.active {
    background: var(--primary-soft);
    box-shadow: inset 0 0 0 1px var(--primary-border);
  }

  .item-main {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 0.65rem;
    padding: 0.55rem 0.65rem;
    border: none;
    background: transparent;
    color: var(--text);
    text-align: left;
    cursor: pointer;
  }

  .item-row.active .item-main {
    color: var(--primary);
  }

  .item-label {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 500;
  }

  .item-meta {
    font-size: 0.75rem;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .item-action {
    border: 1px solid var(--border);
    border-radius: var(--radius-xs);
    background: var(--surface);
    color: var(--text-secondary);
    font-size: 0.75rem;
    font-weight: 500;
    padding: 0.25rem 0.55rem;
    cursor: pointer;
    flex-shrink: 0;
    transition:
      background-color 0.12s var(--ease),
      border-color 0.12s var(--ease),
      color 0.12s var(--ease);
  }

  .item-action:hover {
    background: var(--surface-2);
    border-color: var(--border-strong);
    color: var(--text);
  }

  .empty {
    padding: 2rem 0.5rem;
    text-align: center;
    color: var(--text-muted);
    font-size: 0.875rem;
  }

  .palette-hint {
    display: flex;
    gap: 1.125rem;
    padding-top: 0.625rem;
    border-top: 1px solid var(--border);
    font-size: 0.75rem;
    color: var(--text-muted);
  }

  kbd {
    padding: 0.08rem 0.35rem;
    border: 1px solid var(--border);
    border-radius: 5px;
    background: var(--surface-2);
    font-family: inherit;
    font-size: 0.7rem;
    font-weight: 500;
  }
</style>
