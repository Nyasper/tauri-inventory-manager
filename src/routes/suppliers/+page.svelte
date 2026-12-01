<script lang="ts">
  import { page } from "$app/state";
  import { navigationHistory } from "#lib/services/navigation-history.service.svelte.js";
  import { untrack } from "svelte";
  import { getSuppliers } from "#lib/services/db.service.js";
  import { suppliersService } from "#lib/services/suppliers.service.svelte.js";
  import type { Supplier } from "#lib/types.js";
  import { modalService } from "#lib/services/modal.service.svelte.js";
  import { createAppTable, createAppColumnHelper } from "#lib/components/ui/table.js";
  import { ArchivedList } from "#lib/utils/archived.svelte.js";
  import { appDataService } from "#lib/services/app-data.service.svelte.js";
  import DataTable from "#lib/components/ui/DataTable.svelte";
  import SupplierFormModal from "#lib/components/suppliers/SupplierFormModal.svelte";
  import MovementFormModal from "#lib/components/movements/MovementFormModal.svelte";
  import DeleteRecordModal from "#lib/components/ui/DeleteRecordModal.svelte";
  import Button from "#lib/components/ui/Button.svelte";
  import SearchInput from "#lib/components/ui/SearchInput.svelte";
  import ExportMenu from "#lib/components/ui/ExportMenu.svelte";
  import { exportService } from "#lib/services/export.service.js";
  import { Plus, Truck, Pencil, Trash, Archive, Undo2 } from "@lucide/svelte";
  import EmptyState from "#lib/components/ui/EmptyState.svelte";

  suppliersService.load();
  const targetId = $derived(page.url.searchParams.get("id"));
  const archivedList = new ArchivedList<Supplier>(getSuppliers);
  const visibleSuppliers = $derived(
    (archivedList.showingArchived ? archivedList.items : suppliersService.items).filter(
      (supplier) => !targetId || supplier.id === Number(targetId),
    ),
  );
  const activeError = $derived(
    archivedList.showingArchived ? archivedList.error : suppliersService.error,
  );
  const activeLoading = $derived(
    archivedList.showingArchived ? archivedList.loading : suppliersService.loading,
  );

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

  function clearTarget() {
    const url = new URL(page.url.href);
    url.searchParams.delete("id");
    void navigationHistory.replace(url, { shallow: true }).catch(() => {});
  }

  async function restore(supplier: Supplier) {
    await suppliersService.restore(supplier.id);
    await archivedList.reload();
  }

  const columnHelper = createAppColumnHelper<Supplier>();

  const columns = columnHelper.columns([
    columnHelper.accessor("name", {
      header: () => "Nombre",
      cell: (info) => info.getValue<string>(),
    }),
    columnHelper.accessor((supplier) => supplier.contacts.join(" · "), {
      id: "contacts",
      header: () => "Contacto",
      cell: (info) => info.getValue<string>() || "—",
    }),
    columnHelper.accessor("notes", {
      header: () => "Notas",
      cell: (info) => info.getValue<string>() ?? "—",
    }),
  ]);

  const table = createAppTable({
    columns,
    get data() {
      return visibleSuppliers;
    },
    globalFilterFn: "includesStringNormalized",
    manualPagination: true,
  });

  function openNew() {
    modalService.open(SupplierFormModal);
  }

  function openEdit(supplier: Supplier) {
    modalService.open(SupplierFormModal, { supplier });
  }

  async function archiveSupplier(supplier: Supplier) {
    const ok = await modalService.confirm(
      `¿Archivar el proveedor "${supplier.name}"?`,
      "Archivar proveedor",
    );
    if (ok) await suppliersService.archive(supplier.id);
  }

  function deletePermanently(supplier: Supplier) {
    modalService.open(DeleteRecordModal, {
      recordType: "supplier",
      name: supplier.name,
      onConfirm: async (password: string) => {
        await suppliersService.deletePermanently(supplier.id, password);
        await archivedList.reload();
      },
    });
  }
</script>

<div class="toolbar">
  <div class="search">
    <SearchInput
      placeholder="Buscar proveedores..."
      ariaLabel="Buscar proveedores"
      value={table.atoms.globalFilter.get() ?? ""}
      oninput={(value) => table.setGlobalFilter(value)}
    />
  </div>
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
  <div class="spacer"></div>
  <ExportMenu
    disabled={visibleSuppliers.length === 0}
    entitySingular="proveedor"
    entityPlural="proveedores"
    onExport={(format) => exportService.exportSuppliers(format, archivedList.showingArchived)}
  />
  <Button icon={Plus} onclick={openNew}>Nuevo proveedor</Button>
</div>

<div class={["suppliers-state", { updating: activeLoading }]}>
  {#if activeLoading && visibleSuppliers.length > 0}
    <span class="updating-label" role="status">Actualizando…</span>
  {/if}
  {#if activeError}<p role="alert" class="error">{activeError}</p>
    <Button
      onclick={() =>
        archivedList.showingArchived ? archivedList.reload() : suppliersService.load()}
    >
      Reintentar
    </Button>
  {:else if activeLoading && visibleSuppliers.length === 0}<p role="status">
      Cargando proveedores…
    </p>
  {:else if visibleSuppliers.length === 0}
    {#if archivedList.showingArchived}
      <EmptyState
        icon={Archive}
        title="No hay proveedores archivados"
        description="Los proveedores que archives aparecerán aquí."
      />
    {:else}
      <EmptyState
        icon={Truck}
        title="No hay proveedores"
        description="Añade proveedores para asociarlos a las entradas de stock."
        actionLabel="Nuevo proveedor"
        onAction={openNew}
      />
    {/if}
  {:else}
    <DataTable
      {table}
      showSearch={false}
      onRowClick={openEdit}
      rowClickable={(supplier) => !supplier.isArchived}
      rowActionLabel={(supplier) => `Editar ${supplier.name}`}
    >
      {#snippet actions(supplier)}
        {#if supplier.isArchived}
          <div class="actions">
            <button
              class="icon-btn"
              type="button"
              title="Restaurar"
              aria-label={`Restaurar ${supplier.name}`}
              onclick={() => restore(supplier)}
            >
              <Undo2 size={16} />
            </button>
            <button
              class="icon-btn danger"
              type="button"
              title="Eliminar definitivamente"
              aria-label={`Eliminar definitivamente ${supplier.name}`}
              onclick={() => deletePermanently(supplier)}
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
              aria-label={`Registrar entrada de ${supplier.name}`}
              onclick={() =>
                modalService.open(MovementFormModal, {
                  initialSupplierId: String(supplier.id),
                })}
            >
              <Plus size={16} />
            </button>
            <button
              class="icon-btn"
              type="button"
              title="Editar"
              aria-label={`Editar ${supplier.name}`}
              onclick={() => openEdit(supplier)}
            >
              <Pencil size={16} />
            </button>
            <button
              class="icon-btn danger"
              type="button"
              title="Archivar"
              aria-label={`Archivar ${supplier.name}`}
              onclick={() => archiveSupplier(supplier)}
            >
              <Archive size={16} />
            </button>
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

  .suppliers-state {
    position: relative;
  }

  .suppliers-state.updating {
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

  .spacer {
    flex: 1;
  }

  .actions {
    display: flex;
    gap: 0.15rem;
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

  .icon-btn:hover {
    background: var(--surface-2);
    color: var(--text);
  }

  .icon-btn.danger:hover {
    background: var(--danger-soft);
    color: var(--danger);
  }
</style>
