<script lang="ts">
  import { goto } from "$app/navigation";
  import type { Component } from "svelte";
  import type { LucideProps } from "@lucide/svelte";
  import type { Product } from "#lib/types.js";
  import { productsService } from "#lib/services/products.service.svelte.js";
  import { movementsService } from "#lib/services/movements.service.svelte.js";
  import { suppliersService } from "#lib/services/suppliers.service.svelte.js";
  import { settingsService } from "#lib/services/settings.service.svelte.js";
  import { modalService } from "#lib/services/modal.service.svelte.js";
  import { resolveProductStockStatus } from "#lib/utils/stock.js";
  import { formatNumber, formatDateTime } from "#lib/utils/format.js";
  import ProductFormModal from "#lib/components/products/ProductFormModal.svelte";
  import MovementFormModal from "#lib/components/movements/MovementFormModal.svelte";
  import MovementDetailModal from "#lib/components/movements/MovementDetailModal.svelte";
  import SupplierFormModal from "#lib/components/suppliers/SupplierFormModal.svelte";
  import MovementTypeCell from "#lib/components/movements/MovementTypeCell.svelte";
  import StockBadge from "#lib/components/ui/StockBadge.svelte";
  import Badge from "#lib/components/ui/Badge.svelte";
  import Button from "#lib/components/ui/Button.svelte";
  import CategoryIcon from "#lib/components/ui/CategoryIcon.svelte";
  import {
    Box,
    TriangleAlert,
    Activity,
    Truck,
    Plus,
    ArrowLeftRight,
    ArrowUpRight,
    CircleCheck,
  } from "@lucide/svelte";

  const PANEL_ITEM_LIMIT = 10;

  productsService.load();
  movementsService.load({ pageSize: PANEL_ITEM_LIMIT });

  function getProductStockStatus(product: Product) {
    return resolveProductStockStatus(
      product,
      settingsService.settings.stock_low_threshold,
      settingsService.settings.stock_medium_threshold,
    );
  }

  const lowStockProducts = $derived(
    productsService.items
      .filter((product) => {
        if (product.ignore_stock_alerts) return false;
        const status = getProductStockStatus(product);
        return status === "low" || status === "out";
      })
      .sort((a, b) => a.stock - b.stock),
  );

  const lowStockPreview = $derived(lowStockProducts.slice(0, PANEL_ITEM_LIMIT));

  const recentMovements = $derived(movementsService.items.slice(0, PANEL_ITEM_LIMIT));

  const isLoading = $derived(
    productsService.loading || movementsService.loading || suppliersService.loading,
  );
  const hasError = $derived(
    Boolean(productsService.error || movementsService.error || suppliersService.error),
  );

  const stats = $derived([
    {
      label: "Productos activos",
      value: formatNumber(productsService.items.length),
      icon: Box as Component<LucideProps>,
      tone: "primary",
      href: "/products",
    },
    {
      label: "Stock bajo / agotado",
      value: formatNumber(lowStockProducts.length),
      icon: (lowStockProducts.length > 0 ? TriangleAlert : CircleCheck) as Component<LucideProps>,
      tone: lowStockProducts.length > 0 ? "danger" : "success",
      href: "/products?stock=low",
    },
    {
      label: "Movimientos",
      value: formatNumber(movementsService.total),
      icon: Activity as Component<LucideProps>,
      tone: "primary",
      href: "/movements",
    },
    {
      label: "Proveedores",
      value: formatNumber(suppliersService.items.length),
      icon: Truck as Component<LucideProps>,
      tone: "primary",
      href: "/suppliers",
    },
  ]);

  function openNewProduct() {
    modalService.open(ProductFormModal);
  }

  function openNewMovement() {
    modalService.open(MovementFormModal);
  }

  function openNewSupplier() {
    modalService.open(SupplierFormModal);
  }

  function retryLoad() {
    productsService.load();
    movementsService.load({ pageSize: PANEL_ITEM_LIMIT });
    suppliersService.load();
  }
</script>

<div class="dashboard">
  <section class="quick-bar" aria-label="Acciones rápidas">
    <div class="quick-copy">
      <h2 class="quick-title">Resumen general</h2>
      <p class="quick-sub">Estado del inventario y actividad reciente</p>
    </div>
    <div class="actions">
      <Button icon={ArrowLeftRight} onclick={openNewMovement}>Registrar movimiento</Button>
      <Button variant="secondary" icon={Plus} onclick={openNewProduct}>Nuevo producto</Button>
      <Button variant="secondary" icon={Truck} onclick={openNewSupplier}>Nuevo proveedor</Button>
    </div>
  </section>

  {#if hasError}
    <div class="error-banner" role="alert">
      <p>No se pudo cargar el inventario.</p>
      <Button size="sm" variant="secondary" onclick={retryLoad}>Reintentar</Button>
    </div>
  {/if}

  <section class="stats" aria-label="Indicadores principales">
    {#each stats as stat (stat.label)}
      {const Icon = stat.icon}
      <button class="stat-card tone-{stat.tone}" type="button" onclick={() => goto(stat.href)}>
        <span class="stat-icon">
          <Icon size={20} />
        </span>
        <span class="stat-body">
          <span class="stat-label">{stat.label}</span>
          {#if isLoading && productsService.items.length === 0 && movementsService.total === 0}
            <span class="skeleton stat-skeleton"></span>
          {:else}
            <span class="stat-value tabular-nums">{stat.value}</span>
          {/if}
        </span>
        <span class="stat-arrow" aria-hidden="true">
          <ArrowUpRight size={16} />
        </span>
      </button>
    {/each}
  </section>

  <div class="columns">
    <section class="panel">
      <div class="panel-head">
        <div class="panel-title-wrap">
          <h2>Stock por agotarse</h2>
          {#if lowStockProducts.length > 0}
            <span class="count-pill danger tabular-nums">
              {formatNumber(lowStockProducts.length)}
            </span>
          {/if}
        </div>
        <button class="link" type="button" onclick={() => goto("/products?stock=low")}>
          Ver todos
        </button>
      </div>

      {#if productsService.loading && productsService.items.length === 0}
        <div class="skeleton-rows" role="status" aria-label="Cargando productos">
          <div class="skeleton skeleton-row"></div>
          <div class="skeleton skeleton-row"></div>
          <div class="skeleton skeleton-row"></div>
          <div class="skeleton skeleton-row"></div>
        </div>
      {:else if lowStockPreview.length === 0 && !productsService.error}
        <div class="empty-panel">
          <span class="empty-panel-icon success"><CircleCheck size={20} /></span>
          <p class="empty-note">Todo en orden: no hay productos con stock bajo.</p>
        </div>
      {:else}
        <div class="rows">
          {#each lowStockPreview as product (product.id)}
            <button class="row" type="button" onclick={() => goto(`/products?id=${product.id}`)}>
              <span class="row-icon" title={product.category_name ?? "Sin categoría"}>
                <CategoryIcon
                  icon={product.category_icon}
                  color={product.category_color}
                  size={30}
                />
              </span>
              <span class="row-name" title={product.name}>{product.name}</span>
              <span class="row-meta">
                <span class="row-stock tabular-nums">
                  {formatNumber(product.stock)}
                  <span class="row-unit">{product.base_presentation_name}</span>
                </span>
                <StockBadge
                  status={getProductStockStatus(product)}
                  title={product.stock_low_threshold != null &&
                  product.stock_medium_threshold != null
                    ? `Límites personalizados: Bajo ≤ ${product.stock_low_threshold}, Medio ≤ ${product.stock_medium_threshold}`
                    : `Límites globales: Bajo ≤ ${settingsService.settings.stock_low_threshold}, Medio ≤ ${settingsService.settings.stock_medium_threshold}`}
                />
              </span>
            </button>
          {/each}
        </div>
      {/if}
    </section>

    <section class="panel">
      <div class="panel-head">
        <div class="panel-title-wrap">
          <h2>Movimientos recientes</h2>
          {#if movementsService.total > 0}
            <span class="count-pill tabular-nums">{formatNumber(movementsService.total)}</span>
          {/if}
        </div>
        <button class="link" type="button" onclick={() => goto("/movements")}>Ver todos</button>
      </div>

      {#if movementsService.loading && movementsService.items.length === 0}
        <div class="skeleton-rows" role="status" aria-label="Cargando movimientos">
          <div class="skeleton skeleton-row"></div>
          <div class="skeleton skeleton-row"></div>
          <div class="skeleton skeleton-row"></div>
          <div class="skeleton skeleton-row"></div>
        </div>
      {:else if recentMovements.length === 0 && !movementsService.error}
        <div class="empty-panel">
          <span class="empty-panel-icon"><Activity size={20} /></span>
          <p class="empty-note">Todavía no hay movimientos registrados.</p>
        </div>
      {:else}
        <div class="rows">
          {#each recentMovements as movement (movement.id)}
            <button
              class={["row", { cancelled: Boolean(movement.cancelled_at) }]}
              type="button"
              onclick={() => modalService.open(MovementDetailModal, { movement })}
            >
              <MovementTypeCell type={movement.type} />
              {#if movement.cancelled_at}
                <Badge
                  background="var(--surface-2)"
                  textColor="var(--text-muted)"
                  borderColor="var(--border)"
                >
                  Anulado
                </Badge>
              {/if}
              <span class="row-name" title={movement.product_name ?? "—"}>
                {movement.product_name ?? "—"}
              </span>
              <span class="row-meta">
                <span class="row-stock tabular-nums">
                  {formatNumber(movement.quantity)}
                  <span class="row-unit">{movement.presentation_name}</span>
                </span>
                <span class="row-date tabular-nums">{formatDateTime(movement.created_at)}</span>
              </span>
            </button>
          {/each}
        </div>
      {/if}
    </section>
  </div>
</div>

<style>
  .dashboard {
    display: flex;
    flex-direction: column;
    gap: 1.375rem;
  }

  .quick-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    flex-wrap: wrap;
  }

  .quick-copy {
    display: flex;
    flex-direction: column;
    gap: 0.125rem;
  }

  .quick-title {
    font-size: 1.0625rem;
    font-weight: 600;
  }

  .quick-sub {
    font-size: 0.8125rem;
    color: var(--text-muted);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }

  .error-banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    padding: 0.75rem 1rem;
    border-radius: var(--radius);
    background: var(--danger-soft);
    border: 1px solid var(--danger-border);
    color: var(--danger);
    font-size: 0.875rem;
    font-weight: 500;
  }

  .stats {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(210px, 1fr));
    gap: 0.875rem;
  }

  .stat-card {
    position: relative;
    display: flex;
    align-items: center;
    gap: 0.875rem;
    padding: 1.125rem 1.25rem;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
    box-shadow: var(--shadow-sm);
    cursor: pointer;
    text-align: left;
    transition:
      border-color 0.16s var(--ease),
      box-shadow 0.16s var(--ease),
      transform 0.16s var(--ease);
  }

  .stat-card:hover {
    border-color: var(--border-strong);
    box-shadow: var(--shadow-md);
    transform: translateY(-1px);
  }

  .stat-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 44px;
    height: 44px;
    border-radius: var(--radius-sm);
    background: var(--primary-soft);
    color: var(--primary);
    border: 1px solid var(--primary-border);
    flex-shrink: 0;
  }

  .tone-danger .stat-icon {
    background: var(--danger-soft);
    color: var(--danger);
    border-color: var(--danger-border);
  }

  .tone-success .stat-icon {
    background: var(--success-soft);
    color: var(--success);
    border-color: var(--success-border);
  }

  .stat-body {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    min-width: 0;
    flex: 1;
  }

  .stat-label {
    font-size: 0.78125rem;
    font-weight: 500;
    color: var(--text-muted);
  }

  .stat-value {
    font-size: 1.5rem;
    font-weight: 700;
    line-height: 1.15;
    letter-spacing: -0.025em;
    color: var(--text);
  }

  .stat-skeleton {
    width: 56px;
    height: 26px;
    margin-top: 2px;
  }

  .stat-arrow {
    position: absolute;
    top: 0.75rem;
    right: 0.75rem;
    color: var(--text-muted);
    opacity: 0;
    transform: translate(-2px, 2px);
    transition:
      opacity 0.15s var(--ease),
      transform 0.15s var(--ease);
  }

  .stat-card:hover .stat-arrow {
    opacity: 0.8;
    transform: translate(0, 0);
  }

  .columns {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 1rem;
  }

  @media (max-width: 1050px) {
    .columns {
      grid-template-columns: 1fr;
    }
  }

  .panel {
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    box-shadow: var(--shadow-sm);
    padding: 1.125rem 1.25rem;
    display: flex;
    flex-direction: column;
  }

  .panel-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    padding-bottom: 0.875rem;
    margin-bottom: 0.5rem;
    border-bottom: 1px solid var(--border-subtle);
  }

  .panel-title-wrap {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    min-width: 0;
  }

  .panel-head h2 {
    font-size: 0.96875rem;
    font-weight: 600;
  }

  .count-pill {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 0.1rem 0.45rem;
    border-radius: 999px;
    background: var(--surface-2);
    border: 1px solid var(--border);
    color: var(--text-muted);
    font-size: 0.71875rem;
    font-weight: 600;
  }

  .count-pill.danger {
    background: var(--danger-soft);
    border-color: var(--danger-border);
    color: var(--danger);
  }

  .link {
    border: none;
    background: transparent;
    color: var(--primary);
    font-size: 0.8125rem;
    font-weight: 500;
    cursor: pointer;
    padding: 0.2rem 0.45rem;
    border-radius: var(--radius-xs);
    transition: background-color 0.15s var(--ease);
  }

  .link:hover {
    background: var(--primary-soft);
  }

  .rows {
    margin: 0 -0.5rem;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.125rem;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 0.65rem;
    padding: 0.525rem 0.5rem;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: inherit;
    font: inherit;
    width: 100%;
    text-align: left;
    cursor: pointer;
    transition: background-color 0.12s var(--ease);
  }

  .row:hover {
    background: var(--surface-hover);
  }

  .row:hover .row-name {
    color: var(--primary);
  }

  .row.cancelled {
    opacity: 0.65;
  }

  .row-icon {
    display: inline-flex;
    flex-shrink: 0;
  }

  .row-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 0.875rem;
    font-weight: 500;
    transition: color 0.12s var(--ease);
  }

  .row-meta {
    display: flex;
    align-items: center;
    gap: 0.625rem;
    flex-shrink: 0;
  }

  .row-stock {
    font-size: 0.84375rem;
    font-weight: 600;
  }

  .row-unit {
    font-weight: 400;
    color: var(--text-muted);
    font-size: 0.8125rem;
  }

  .row-date {
    font-size: 0.75rem;
    color: var(--text-muted);
  }

  .empty-panel {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.5rem;
    padding: 2.25rem 1rem;
    text-align: center;
  }

  .empty-panel-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 40px;
    height: 40px;
    border-radius: 999px;
    background: var(--surface-2);
    color: var(--text-muted);
    border: 1px solid var(--border);
  }

  .empty-panel-icon.success {
    background: var(--success-soft);
    color: var(--success);
    border-color: var(--success-border);
  }

  .empty-note {
    color: var(--text-muted);
    font-size: 0.84375rem;
  }

  .skeleton-rows {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    padding: 0.5rem 0;
  }

  .skeleton-row {
    height: 38px;
    width: 100%;
  }
</style>
