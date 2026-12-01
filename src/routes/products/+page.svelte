<script lang="ts">
  import { goto } from "$app/navigation";
  import { navigationHistory } from "#lib/services/navigation-history.service.svelte.js";
  import MovementFormModal from "#lib/components/movements/MovementFormModal.svelte";
  import { page } from "$app/state";
  import { untrack } from "svelte";
  import { renderComponent } from "@tanstack/svelte-table";
  import type { Product } from "#lib/types.js";
  import { getProducts } from "#lib/services/db.service.js";
  import { productsService } from "#lib/services/products.service.svelte.js";
  import { categoriesService } from "#lib/services/categories.service.svelte.js";
  import { settingsService } from "#lib/services/settings.service.svelte.js";
  import { modalService } from "#lib/services/modal.service.svelte.js";
  import { createAppTable, createAppColumnHelper } from "#lib/components/ui/table.js";
  import { ArchivedList } from "#lib/utils/archived.svelte.js";
  import { appDataService } from "#lib/services/app-data.service.svelte.js";
  import DataTable from "#lib/components/ui/DataTable.svelte";
  import ProductFormModal from "#lib/components/products/ProductFormModal.svelte";
  import DeleteRecordModal from "#lib/components/ui/DeleteRecordModal.svelte";
  import ProductNameCell from "#lib/components/products/ProductNameCell.svelte";
  import ProductCategoryCell from "#lib/components/products/ProductCategoryCell.svelte";
  import StockBadge from "#lib/components/ui/StockBadge.svelte";
  import { resolveProductStockStatus } from "#lib/utils/stock.js";
  import { formatNumber } from "#lib/utils/format.js";
  import { normalizeSearch } from "#lib/utils/search.js";
  import Select from "#lib/components/ui/Select.svelte";
  import SearchInput from "#lib/components/ui/SearchInput.svelte";
  import Button from "#lib/components/ui/Button.svelte";
  import ExportMenu from "#lib/components/ui/ExportMenu.svelte";
  import { exportService } from "#lib/services/export.service.js";
  import {
    Search,
    Plus,
    Minus,
    History,
    Pencil,
    Trash,
    Archive,
    Undo2,
    X,
    TriangleAlert,
  } from "@lucide/svelte";
  import EmptyState from "#lib/components/ui/EmptyState.svelte";

  productsService.load();

  const columnHelper = createAppColumnHelper<Product>();

  let search = $state("");
  const archivedList = new ArchivedList<Product>(getProducts);
  const sourceItems = $derived(
    archivedList.showingArchived ? archivedList.items : productsService.items,
  );
  const activeError = $derived(
    archivedList.showingArchived ? archivedList.error : productsService.error,
  );
  const activeLoading = $derived(
    archivedList.showingArchived ? archivedList.loading : productsService.loading,
  );
  let stockFilter = $derived(page.url.searchParams.get("stock") ?? "");
  const targetId = $derived(page.url.searchParams.get("id"));
  let categoryFilter = $state("");

  function setStockFilter(value: string) {
    const previous = stockFilter;
    stockFilter = value;
    const url = new URL(page.url.href);
    if (value) url.searchParams.set("stock", value);
    else url.searchParams.delete("stock");
    if (url.href !== page.url.href) {
      void navigationHistory.replace(url, { shallow: true }).catch(() => {
        stockFilter = previous;
      });
    }
  }

  function clearTarget() {
    const url = new URL(page.url.href);
    url.searchParams.delete("id");
    void navigationHistory.replace(url, { shallow: true }).catch(() => {});
  }

  const hasActiveFilters = $derived(
    search.trim() !== "" || categoryFilter !== "" || stockFilter !== "" || Boolean(targetId),
  );

  function clearFilters() {
    search = "";
    categoryFilter = "";
    if (stockFilter) setStockFilter("");
    if (targetId) clearTarget();
  }

  // La lista de archivados refleja la URL; el efecto vive en la página, no en
  // `ArchivedList`, para que la clase pueda instanciarse fuera de un componente.
  $effect(() => {
    const active = page.url.searchParams.get("archived") === "1";
    untrack(() => archivedList.applyUrlState(active));
  });

  // Recarga la lista archivada si se restauró un respaldo con la vista abierta.
  let archivedDataVersion = untrack(() => appDataService.version);
  $effect(() => {
    const version = appDataService.version;
    if (version === archivedDataVersion) return;
    archivedDataVersion = version;
    archivedList.refreshIfActive();
  });

  $effect(() => {
    if (categoryFilter === "" || categoryFilter === "none") return;
    const exists = categoriesService.items.some(
      (category) => String(category.id) === categoryFilter,
    );
    if (!exists) categoryFilter = "";
  });

  function getProductStockStatus(product: Product) {
    return resolveProductStockStatus(
      product,
      settingsService.settings.stock_low_threshold,
      settingsService.settings.stock_medium_threshold,
    );
  }

  function thresholdTitle(product: Product): string {
    if (product.ignore_stock_alerts) {
      return `Alertas desactivadas para este producto (Stock actual: ${formatNumber(product.stock)} ${product.base_presentation_name ?? ""})`;
    }
    if (product.stock_low_threshold != null && product.stock_medium_threshold != null) {
      return `Límites personalizados: Bajo ≤ ${product.stock_low_threshold}, Medio ≤ ${product.stock_medium_threshold}`;
    }
    return `Límites globales: Bajo ≤ ${settingsService.settings.stock_low_threshold}, Medio ≤ ${settingsService.settings.stock_medium_threshold}`;
  }

  function statusRank(product: Product): number {
    if (product.ignore_stock_alerts) {
      return 4;
    }
    switch (getProductStockStatus(product)) {
      case "out":
        return 0;
      case "low":
        return 1;
      case "medium":
        return 2;
      case "high":
        return 3;
    }
  }

  const columns = columnHelper.columns([
    columnHelper.accessor("name", {
      header: () => "Nombre",
      meta: { width: "34%" },
      cell: (info) => renderComponent(ProductNameCell, { product: info.row.original }),
    }),
    columnHelper.accessor("category_name", {
      header: () => "Categoría",
      meta: { width: "22%" },
      cell: (info) => renderComponent(ProductCategoryCell, { product: info.row.original }),
    }),
    columnHelper.accessor("stock", {
      header: () => "Stock",
      meta: { align: "center", width: "14%" },
      cell: (info) =>
        `${formatNumber(info.getValue<number>())} ${info.row.original.base_presentation_name ?? ""}`,
    }),
    columnHelper.accessor(statusRank, {
      id: "status",
      header: () => "Estado",
      enableGlobalFilter: false,
      meta: { align: "center", width: "14%" },
      cell: (info) =>
        renderComponent(StockBadge, {
          status: getProductStockStatus(info.row.original),
          title: thresholdTitle(info.row.original),
          ignored: Boolean(info.row.original.ignore_stock_alerts),
        }),
    }),
  ]);

  const indexedProducts = $derived(
    sourceItems.map((product) => ({
      product,
      searchText: normalizeSearch(`${product.name} ${product.description ?? ""}`),
    })),
  );

  const filteredProducts = $derived.by(() => {
    const q = normalizeSearch(search);
    const cat = categoryFilter && categoryFilter !== "none" ? Number(categoryFilter) : null;
    const result: Product[] = [];
    for (const { product: p, searchText } of indexedProducts) {
      if (targetId && p.id !== Number(targetId)) continue;
      if (
        stockFilter === "low" &&
        (p.ignore_stock_alerts || !["low", "out"].includes(getProductStockStatus(p)))
      )
        continue;
      if (categoryFilter === "none") {
        if (p.category_id !== null) continue;
      } else if (cat !== null && p.category_id !== cat) continue;
      if (q && !searchText.includes(q)) continue;
      result.push(p);
    }
    return result;
  });

  const table = createAppTable({
    columns,
    get data() {
      return filteredProducts;
    },
    initialState: { pagination: { pageIndex: 0, pageSize: 50 } },
  });

  const categoryOptions = $derived([
    { value: "", label: "Todas las categorías" },
    { value: "none", label: "Sin categoría" },
    ...categoriesService.items.map((c) => ({
      value: String(c.id),
      label: c.name,
    })),
  ]);

  function openNew() {
    modalService.open(ProductFormModal);
  }

  function openEdit(product: Product) {
    modalService.open(ProductFormModal, { product });
  }

  function restoreArchived(product: Product) {
    void productsService.restore(product.id).then(() => archivedList.reload());
  }

  async function archiveProduct(product: Product) {
    const ok = await modalService.confirm(
      `¿Archivar el producto "${product.name}"? Se conservará el historial. El stock debe ser cero.`,
      "Archivar producto",
    );
    if (ok) {
      await productsService.archive(product.id);
    }
  }

  function deletePermanently(product: Product) {
    modalService.open(DeleteRecordModal, {
      recordType: "product",
      name: product.name,
      onConfirm: async (password: string) => {
        await productsService.deletePermanently(product.id, password);
        await archivedList.reload();
      },
    });
  }
</script>

<div class="toolbar">
  <div class="search">
    <SearchInput
      placeholder="Buscar productos..."
      ariaLabel="Buscar productos"
      bind:value={search}
    />
  </div>

  <div class="filter">
    <Select ariaLabel="Categoría" bind:value={categoryFilter} options={categoryOptions} />
  </div>

  <button
    type="button"
    class={["filter-chip danger", { active: stockFilter === "low" }]}
    aria-pressed={stockFilter === "low"}
    onclick={() => setStockFilter(stockFilter === "low" ? "" : "low")}
  >
    <TriangleAlert size={14} />
    <span>Stock bajo / agotado</span>
  </button>

  <button
    type="button"
    class={["filter-chip", { active: archivedList.showingArchived }]}
    aria-pressed={archivedList.showingArchived}
    onclick={() => (archivedList.showingArchived = !archivedList.showingArchived)}
  >
    <Archive size={14} />
    <span>Archivados</span>
  </button>

  {#if targetId}<Button variant="secondary" onclick={clearTarget}>Ver todos</Button>{/if}

  {#if hasActiveFilters}
    <Button variant="ghost" size="sm" icon={X} onclick={clearFilters}>Limpiar</Button>
  {/if}

  <div class="spacer"></div>

  <ExportMenu
    disabled={sourceItems.length === 0}
    entitySingular="producto"
    entityPlural="productos"
    onExport={(format) => exportService.exportProducts(format, archivedList.showingArchived)}
  />
  <Button icon={Plus} onclick={openNew}>Nuevo producto</Button>
</div>

<div class={["products", { updating: activeLoading }]}>
  {#if activeLoading && sourceItems.length > 0}
    <span class="updating-label" role="status">Actualizando…</span>
  {/if}
  {#if activeError}<p class="error" role="alert">{activeError}</p>
    <Button
      onclick={() =>
        archivedList.showingArchived ? archivedList.reload() : productsService.load()}
    >
      Reintentar
    </Button>
  {:else if activeLoading && sourceItems.length === 0}<p role="status">Cargando productos…</p>
  {:else if sourceItems.length === 0}
    {#if archivedList.showingArchived}
      <EmptyState
        icon={Archive}
        title="No hay productos archivados"
        description="Los productos que archives aparecerán aquí."
      />
    {:else}
      <EmptyState
        title="No hay productos"
        description="Crea tu primer producto para empezar a gestionar el inventario."
        actionLabel="Nuevo producto"
        onAction={openNew}
      />
    {/if}
  {:else if filteredProducts.length === 0}
    <EmptyState
      icon={Search}
      title="Sin resultados"
      description="Ningún producto coincide con la búsqueda o el filtro seleccionado."
    />
  {:else}
    <DataTable
      {table}
      fixedLayout
      showPagination
      onRowClick={openEdit}
      rowClickable={(product) => !product.isArchived}
      rowActionLabel={(product) => `Editar ${product.name}`}
      showSearch={false}
    >
      {#snippet actions(product)}
        {#if product.isArchived}
          <div class="actions">
            <button
              class="icon-btn"
              type="button"
              title="Restaurar"
              aria-label={`Restaurar ${product.name}`}
              onclick={(e) => {
                e.stopPropagation();
                restoreArchived(product);
              }}
            >
              <Undo2 size={16} />
            </button>
            <button
              class="icon-btn danger"
              type="button"
              title="Eliminar definitivamente"
              aria-label={`Eliminar definitivamente ${product.name}`}
              onclick={(e) => {
                e.stopPropagation();
                deletePermanently(product);
              }}
            >
              <Trash size={16} />
            </button>
          </div>
        {:else}
          <div class="actions">
            <button
              class="icon-btn"
              type="button"
              title="Registrar entrada"
              aria-label={`Registrar entrada de ${product.name}`}
              onclick={(e) => {
                e.stopPropagation();
                modalService.open(MovementFormModal, {
                  initialProductId: String(product.id),
                });
              }}
            >
              <Plus size={16} />
            </button>
            <button
              class="icon-btn"
              type="button"
              title="Registrar salida"
              aria-label={`Registrar salida de ${product.name}`}
              onclick={(e) => {
                e.stopPropagation();
                modalService.open(MovementFormModal, {
                  initialProductId: String(product.id),
                  initialType: "out",
                });
              }}
            >
              <Minus size={16} />
            </button>
            <button
              class="icon-btn"
              type="button"
              title="Ver movimientos"
              aria-label={`Ver movimientos de ${product.name}`}
              onclick={(e) => {
                e.stopPropagation();
                goto(`/movements?product=${product.id}`);
              }}
            >
              <History size={16} />
            </button>
            <button
              class="icon-btn"
              type="button"
              title="Editar"
              aria-label={`Editar ${product.name}`}
              onclick={(e) => {
                e.stopPropagation();
                openEdit(product);
              }}
            >
              <Pencil size={16} />
            </button>
            <span
              class="archive-wrap"
              title={product.stock > 0 ? "Archivar (el stock debe ser 0)." : "Archivar"}
            >
              <button
                class="icon-btn danger"
                type="button"
                aria-label={`Archivar ${product.name}`}
                disabled={product.stock > 0}
                onclick={(e) => {
                  e.stopPropagation();
                  archiveProduct(product);
                }}
              >
                <Archive size={16} />
              </button>
            </span>
          </div>
        {/if}
      {/snippet}
    </DataTable>
  {/if}
</div>

<style>
  .toolbar {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 0.625rem;
    margin-bottom: 1.25rem;
  }

  .search {
    width: 260px;
  }

  .filter {
    width: 200px;
  }

  .spacer {
    flex: 1;
  }

  .products {
    position: relative;
    display: flex;
    flex-direction: column;
  }

  .products.updating {
    cursor: progress;
  }

  .updating-label {
    position: absolute;
    top: 0.5rem;
    right: 0.75rem;
    z-index: 2;
    padding: 0.25rem 0.6rem;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--surface-elevated);
    color: var(--text-muted);
    box-shadow: var(--shadow-sm);
    font-size: 0.75rem;
  }

  .actions {
    display: flex;
    gap: 0.15rem;
  }

  .archive-wrap {
    display: inline-flex;
  }

  .icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 30px;
    height: 30px;
    border: none;
    border-radius: var(--radius-xs);
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    transition:
      background-color 0.12s var(--ease),
      color 0.12s var(--ease);
  }

  .icon-btn:hover:not(:disabled) {
    background: var(--surface-2);
    color: var(--text);
  }

  .icon-btn.danger:hover:not(:disabled) {
    background: var(--danger-soft);
    color: var(--danger);
  }
</style>
