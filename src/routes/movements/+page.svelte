<script lang="ts">
  import { renderComponent } from "@tanstack/svelte-table";
  import type { Movement, MovementType, Product, Supplier } from "#lib/types.js";
  import { getProducts, getSuppliers } from "#lib/services/db.service.js";
  import { appDataService } from "#lib/services/app-data.service.svelte.js";
  import { movementsService } from "#lib/services/movements.service.svelte.js";
  import { settingsService } from "#lib/services/settings.service.svelte.js";
  import { productsService } from "#lib/services/products.service.svelte.js";
  import { suppliersService } from "#lib/services/suppliers.service.svelte.js";
  import { modalService } from "#lib/services/modal.service.svelte.js";
  import { createAppTable, createAppColumnHelper } from "#lib/components/ui/table.js";
  import DataTable from "#lib/components/ui/DataTable.svelte";
  import CancelMovementModal from "#lib/components/movements/CancelMovementModal.svelte";
  import DeleteMovementsModal from "#lib/components/movements/DeleteMovementsModal.svelte";
  import { navigationHistory } from "#lib/services/navigation-history.service.svelte.js";
  import { page } from "$app/state";
  import Select from "#lib/components/ui/Select.svelte";
  import SearchableSelect from "#lib/components/ui/SearchableSelect.svelte";
  import SearchInput from "#lib/components/ui/SearchInput.svelte";
  import MovementFormModal from "#lib/components/movements/MovementFormModal.svelte";
  import MovementDetailModal from "#lib/components/movements/MovementDetailModal.svelte";
  import EditMovementSupplierModal from "#lib/components/movements/EditMovementSupplierModal.svelte";
  import MovementTypeCell from "#lib/components/movements/MovementTypeCell.svelte";
  import MovementProductCell from "#lib/components/movements/MovementProductCell.svelte";
  import MovementSupplierCell from "#lib/components/movements/MovementSupplierCell.svelte";
  import { formatNumber, formatDateTime } from "#lib/utils/format.js";
  import { exportService } from "#lib/services/export.service.js";
  import Button from "#lib/components/ui/Button.svelte";
  import ExportMenu from "#lib/components/ui/ExportMenu.svelte";
  import {
    Plus,
    Pencil,
    ArrowLeftRight,
    Trash,
    Undo2,
    X,
    ChevronFirst,
    ChevronLeft,
    ChevronRight,
    ChevronLast,
  } from "@lucide/svelte";
  import EmptyState from "#lib/components/ui/EmptyState.svelte";

  productsService.load();

  const columnHelper = createAppColumnHelper<Movement>();

  let typeFilter = $state<"all" | MovementType>("all");
  let searchInput = $state("");
  let search = $state("");
  let productFilter = $derived(page.url.searchParams.get("product") ?? "");
  let supplierFilter = $state("");
  let fromDate = $state("");
  let toDate = $state("");
  let statusFilter = $state("all");

  const dateRangeInvalid = $derived(Boolean(fromDate && toDate && fromDate > toDate));
  const hasActiveFilters = $derived(
    typeFilter !== "all" ||
      searchInput.trim() !== "" ||
      productFilter !== "" ||
      supplierFilter !== "" ||
      fromDate !== "" ||
      toDate !== "" ||
      statusFilter !== "all",
  );

  function clearFilters() {
    typeFilter = "all";
    searchInput = "";
    search = "";
    supplierFilter = "";
    fromDate = "";
    toDate = "";
    statusFilter = "all";
    if (productFilter) setProductFilter("");
  }

  function setProductFilter(value: string) {
    const previous = productFilter;
    productFilter = value;
    const url = new URL(page.url.href);
    if (value) url.searchParams.set("product", value);
    else url.searchParams.delete("product");
    if (url.href !== page.url.href) {
      void navigationHistory.replace(url, { shallow: true }).catch(() => {
        productFilter = previous;
      });
    }
  }

  let archivedProducts = $state.raw<Product[]>([]);
  let archivedSuppliers = $state.raw<Supplier[]>([]);

  $effect(() => {
    void appDataService.version;
    let cancelled = false;
    void Promise.all([getProducts(true).catch(() => []), getSuppliers(true).catch(() => [])]).then(
      ([prods, supps]) => {
        if (cancelled) return;
        archivedProducts = prods;
        archivedSuppliers = supps;
      },
    );
    return () => {
      cancelled = true;
    };
  });

  const productOptions = $derived([
    { value: "", label: "Todos" },
    ...productsService.items.map((p) => ({ value: String(p.id), label: p.name })),
    ...archivedProducts.map((p) => ({
      value: String(p.id),
      label: p.name,
      sublabel: "Archivado",
    })),
  ]);
  const supplierOptions = $derived([
    { value: "", label: "Todos" },
    ...suppliersService.items.map((s) => ({ value: String(s.id), label: s.name })),
    ...archivedSuppliers.map((s) => ({
      value: String(s.id),
      label: s.name,
      sublabel: "Archivado",
    })),
  ]);

  $effect(() => {
    const value = searchInput;
    const timer = setTimeout(() => {
      search = value;
    }, 200);
    return () => clearTimeout(timer);
  });

  const pageSize = $derived(settingsService.settings.movements_page_size);

  const filters = $derived({
    search,
    product: productFilter,
    supplier: supplierFilter,
    from: fromDate,
    to: toDate,
    status: statusFilter,
    type: typeFilter,
    pageSize,
  });
  const queryKey = $derived(JSON.stringify(filters));
  let paginationState = $state<{ key: string; page: number } | null>(null);
  const currentPage = $derived(
    paginationState !== null && paginationState.key === queryKey ? paginationState.page : 0,
  );

  const lastPage = $derived(Math.max(0, Math.ceil(movementsService.total / pageSize) - 1));

  function goToPage(targetPage: number) {
    paginationState = { key: queryKey, page: targetPage };
  }

  function reload() {
    void movementsService.load({ ...filters, page: currentPage });
  }

  $effect(() => {
    movementsService.load({ ...filters, page: currentPage });
  });

  $effect(() => {
    if (movementsService.loading) return;
    if (movementsService.total === 0) {
      if (currentPage !== 0) goToPage(0);
      return;
    }
    if (currentPage > lastPage) goToPage(lastPage);
  });

  const columns = columnHelper.columns([
    columnHelper.accessor((m) => (m.type === "in" ? "Entrada" : "Salida"), {
      id: "type",
      header: () => "Tipo",
      meta: { align: "center" },
      cell: (info) => renderComponent(MovementTypeCell, { type: info.row.original.type }),
    }),
    columnHelper.accessor("product_name", {
      header: () => "Producto",
      cell: (info) => renderComponent(MovementProductCell, { movement: info.row.original }),
    }),
    columnHelper.accessor("presentation_name", {
      header: () => "Presentación",
      cell: (info) => info.getValue<string>() ?? "—",
    }),
    columnHelper.accessor("quantity", {
      header: () => "Cantidad",
      meta: { align: "center" },
      cell: (info) => formatNumber(info.getValue<number>()),
    }),
    columnHelper.accessor("supplier_name", {
      header: () => "Proveedor",
      cell: (info) => renderComponent(MovementSupplierCell, { movement: info.row.original }),
    }),
    columnHelper.accessor(
      (m) => (m.cancelled_at ? "Anulado" : m.kind === "adjustment" ? "Ajuste" : "Vigente"),
      {
        id: "status",
        header: () => "Estado",
        meta: { align: "center" },
      },
    ),
    columnHelper.accessor((m) => m.cancellation_reason ?? m.reason ?? m.notes ?? "—", {
      id: "reason",
      header: () => "Motivo / notas",
    }),
    columnHelper.accessor("created_at", {
      header: () => "Fecha",
      meta: { align: "center" },
      cell: (info) => formatDateTime(info.getValue<string>()),
    }),
  ]);

  const table = createAppTable({
    columns,
    defaultColumn: { enableSorting: false },
    get data() {
      return movementsService.items;
    },
    manualPagination: true,
  });

  function openNew() {
    modalService.open(MovementFormModal);
  }

  function cancelMovement(movement: Movement) {
    modalService.open(CancelMovementModal, { movement });
  }

  function editSupplier(movement: Movement) {
    modalService.open(EditMovementSupplierModal, { movement });
  }

  const typeFilterOptions: { value: "all" | MovementType; label: string }[] = [
    { value: "all", label: "Todos" },
    { value: "in", label: "Entradas" },
    { value: "out", label: "Salidas" },
  ];
</script>

<div class="page">
  <div class="toolbar">
    <div class="type-filter">
      {#each typeFilterOptions as filter (filter.value)}
        <button
          class={["filter-btn", { active: typeFilter === filter.value }]}
          type="button"
          onclick={() => (typeFilter = filter.value)}
        >
          {filter.label}
        </button>
      {/each}
    </div>

    <div class="spacer"></div>

    {#if hasActiveFilters}
      <Button variant="secondary" icon={X} onclick={clearFilters}>Limpiar filtros</Button>
    {/if}
    <Button icon={Plus} onclick={openNew}>Nuevo movimiento</Button>
  </div>

  <div class="filter-panel">
    <div class="filter-grid">
      <div class="search-field">
        <span class="field-label">Buscar</span>
        <SearchInput
          bind:value={searchInput}
          placeholder="Producto, proveedor, notas, motivo…"
          ariaLabel="Buscar movimientos"
          onClear={() => (search = "")}
        />
      </div>
      <div>
        <SearchableSelect
          label="Producto"
          value={productFilter}
          onchange={(value) => setProductFilter(value)}
          options={productOptions}
          placeholder="Todos"
          searchPlaceholder="Buscar producto..."
          clearable
        />
      </div>
      <div>
        <SearchableSelect
          label="Proveedor"
          bind:value={supplierFilter}
          options={supplierOptions}
          placeholder="Todos"
          searchPlaceholder="Buscar proveedor..."
          clearable
        />
      </div>
      <label>Desde<input class="field" type="date" bind:value={fromDate} /></label>
      <label>Hasta<input class="field" type="date" bind:value={toDate} /></label>
      <div>
        <Select
          label="Estado"
          bind:value={statusFilter}
          options={[
            { value: "all", label: "Todos" },
            { value: "active", label: "Vigentes" },
            { value: "cancelled", label: "Anulados" },
          ]}
        />
      </div>
    </div>

    {#if dateRangeInvalid}
      <p class="date-warning" role="status">
        La fecha «Desde» es posterior a «Hasta»; no habrá resultados hasta corregir el rango.
      </p>
    {/if}
  </div>

  <div class={["table-state", { updating: movementsService.loading }]}>
    {#if movementsService.loading && movementsService.items.length > 0}
      <span class="updating-label" role="status">Actualizando…</span>
    {/if}
    {#if movementsService.error}
      <div class="state">
        <p role="alert" class="error">{movementsService.error}</p>
        <Button onclick={reload}>Reintentar</Button>
      </div>
    {:else if movementsService.loading && movementsService.items.length === 0}
      <p role="status">Cargando movimientos…</p>
    {:else if movementsService.items.length === 0}
      <EmptyState
        icon={ArrowLeftRight}
        title="No hay movimientos para estos filtros"
        description="Registra entradas y salidas de stock para llevar el control del inventario."
        actionLabel="Nuevo movimiento"
        onAction={openNew}
      />
    {:else}
      <DataTable
        fillHeight
        {table}
        showSearch={false}
        emptyText="No hay movimientos que coincidan con el filtro."
        onRowClick={(movement) => modalService.open(MovementDetailModal, { movement })}
        rowActionLabel={(movement) => `Ver detalle del movimiento #${movement.id}`}
      >
        {#snippet actions(movement)}
          <div class="actions">
            {#if movement.type === "in" && !movement.cancelled_at}
              <button
                class="icon-btn"
                type="button"
                title="Editar proveedor"
                aria-label={`Editar proveedor del movimiento #${movement.id}`}
                onclick={(e) => {
                  e.stopPropagation();
                  editSupplier(movement);
                }}
              >
                <Pencil size={16} />
              </button>
            {/if}
            <button
              class="icon-btn danger"
              type="button"
              title={movement.cancelled_at ? "Movimiento anulado" : "Anular movimiento"}
              aria-label={`Anular movimiento #${movement.id}`}
              disabled={!!movement.cancelled_at}
              onclick={(e) => {
                e.stopPropagation();
                cancelMovement(movement);
              }}
            >
              <Undo2 size={16} />
            </button>
          </div>
        {/snippet}
      </DataTable>
    {/if}
  </div>

  <div class="pagination">
    <div class="footer-actions">
      <Button
        variant="secondary"
        icon={Trash}
        onclick={() => modalService.open(DeleteMovementsModal)}
      >
        Eliminar movimientos
      </Button>
      <ExportMenu
        disabled={movementsService.total === 0}
        entitySingular="movimiento"
        entityPlural="movimientos"
        direction="up"
        align="left"
        onExport={(format) => exportService.exportMovements(format, filters)}
      />
    </div>
    <div class="spacer"></div>
    <div class="pager">
      <Button
        variant="secondary"
        icon={ChevronFirst}
        ariaLabel="Primera página"
        title="Primera página"
        disabled={currentPage === 0 || movementsService.loading}
        onclick={() => goToPage(0)}
      />
      <Button
        variant="secondary"
        icon={ChevronLeft}
        ariaLabel="Página anterior"
        title="Página anterior"
        disabled={currentPage === 0 || movementsService.loading}
        onclick={() => goToPage(currentPage - 1)}
      />
      <span>
        Página {formatNumber(currentPage + 1)} de {formatNumber(lastPage + 1)} · {formatNumber(
          movementsService.total,
        )} movimiento{movementsService.total === 1 ? "" : "s"}
      </span>
      <Button
        variant="secondary"
        icon={ChevronRight}
        ariaLabel="Página siguiente"
        title="Página siguiente"
        disabled={currentPage >= lastPage || movementsService.loading}
        onclick={() => goToPage(currentPage + 1)}
      />
      <Button
        variant="secondary"
        icon={ChevronLast}
        ariaLabel="Última página"
        title="Última página"
        disabled={currentPage >= lastPage || movementsService.loading}
        onclick={() => goToPage(lastPage)}
      />
    </div>
  </div>
</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }

  .toolbar {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    margin-bottom: 1rem;
  }

  .type-filter {
    display: inline-flex;
    padding: 3px;
    gap: 2px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface-2);
  }

  .filter-btn {
    border: none;
    background: transparent;
    color: var(--text-muted);
    padding: 0.375rem 0.875rem;
    border-radius: var(--radius-xs);
    font-size: 0.84375rem;
    font-weight: 500;
    cursor: pointer;
    transition:
      background-color 0.15s var(--ease),
      color 0.15s var(--ease),
      box-shadow 0.15s var(--ease);
  }

  .filter-btn:hover:not(.active) {
    color: var(--text);
  }

  .filter-btn.active {
    background: var(--surface);
    color: var(--primary);
    font-weight: 600;
    box-shadow: var(--shadow-xs);
  }

  .filter-panel {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 0.875rem 1rem;
    margin-bottom: 1rem;
    box-shadow: var(--shadow-xs);
  }

  .filter-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
    gap: 0.75rem;
    align-items: end;
  }

  .filter-grid label {
    display: flex;
    flex-direction: column;
    gap: 0.375rem;
    font-size: 0.8125rem;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .field {
    display: block;
    width: 100%;
    height: 36px;
    padding: 0 0.75rem;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface);
    color: var(--text);
    outline: none;
    transition:
      border-color 0.15s var(--ease),
      box-shadow 0.15s var(--ease),
      background-color 0.15s var(--ease);
  }

  .field:hover:not(:disabled) {
    border-color: var(--border-strong);
  }

  .field:focus {
    border-color: var(--primary);
    box-shadow: 0 0 0 3px var(--primary-ring);
  }

  .pagination {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 0.75rem;
    margin-top: 0.875rem;
  }

  .spacer {
    flex: 1;
  }

  .pager {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    font-size: 0.8125rem;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }

  .footer-actions {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
  }

  .date-warning {
    margin-top: 0.75rem;
    padding: 0.5rem 0.75rem;
    border-radius: var(--radius-sm);
    background: var(--warning-soft);
    border: 1px solid var(--warning-border);
    color: var(--warning);
    font-size: 0.8125rem;
    font-weight: 500;
  }

  .search-field {
    display: flex;
    flex-direction: column;
    gap: 0.375rem;
  }

  .field-label {
    font-size: 0.8125rem;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .actions {
    display: inline-flex;
    align-items: center;
    gap: 0.2rem;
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

  .table-state {
    position: relative;
    flex: 1;
    min-height: 120px;
    display: flex;
    flex-direction: column;
    justify-content: center;
  }

  .state {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.75rem;
  }

  .table-state.updating {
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
</style>
