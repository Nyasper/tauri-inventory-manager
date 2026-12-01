<script lang="ts">
  import { untrack } from "svelte";
  import type { Presentation, MovementType } from "#lib/types.js";
  import { getPresentations } from "#lib/services/db.service.js";
  import { errorMessage } from "#lib/utils/errors.js";
  import { productsService } from "#lib/services/products.service.svelte.js";
  import { movementsService } from "#lib/services/movements.service.svelte.js";
  import { suppliersService } from "#lib/services/suppliers.service.svelte.js";
  import { modalService } from "#lib/services/modal.service.svelte.js";
  import Modal from "#lib/components/ui/Modal.svelte";
  import NumberStepper from "#lib/components/ui/NumberStepper.svelte";
  import Textarea from "#lib/components/ui/Textarea.svelte";
  import Select from "#lib/components/ui/Select.svelte";
  import type { SelectOption } from "#lib/components/ui/select-option.js";
  import SearchableSelect from "#lib/components/ui/SearchableSelect.svelte";
  import Button from "#lib/components/ui/Button.svelte";
  import SupplierFormModal from "#lib/components/suppliers/SupplierFormModal.svelte";
  import { formatNumber } from "#lib/utils/format.js";
  import { Plus } from "@lucide/svelte";

  let {
    initialProductId = "",
    initialType = "in",
    initialSupplierId = "",
  }: {
    initialProductId?: string;
    initialType?: MovementType;
    initialSupplierId?: string;
  } = $props();
  let productId = $state(untrack(() => initialProductId));
  let adjustment = $state(false);
  let reason = $state("");
  let presentations = $state<Presentation[]>([]);
  let loading = $state(false);
  let presentationId = $state("");
  let movementType = $state<MovementType>(untrack(() => initialType));
  let rawQuantity = $state(1);
  let supplierId = $state(untrack(() => initialSupplierId));
  let notes = $state("");
  let saving = $state(false);
  let error = $state("");
  // Último producto para el que se aplicó el proveedor por defecto.
  let supplierProductId: number | null = null;

  // La página de proveedores no carga productos; el formulario debe poder
  // abrirse desde cualquier vista sin un selector vacío.
  if (productsService.items.length === 0 && !productsService.loading) {
    void productsService.load();
  }

  const selectedProduct = $derived(productsService.items.find((p) => p.id === Number(productId)));
  const selectedPresentation = $derived(presentations.find((p) => p.id === Number(presentationId)));

  const availableUnits = $derived(
    selectedProduct && selectedPresentation && selectedPresentation.factor > 0
      ? Math.max(
          0,
          Math.floor((selectedProduct.stock / selectedPresentation.factor + 1e-9) * 1e6) / 1e6,
        )
      : null,
  );
  const minQuantity = $derived(
    movementType === "out" && availableUnits !== null && availableUnits > 0 && availableUnits < 1
      ? availableUnits
      : 1,
  );
  const maxQuantity = $derived(
    movementType === "out" && availableUnits !== null ? availableUnits : undefined,
  );
  const clampedQuantity = $derived(Math.min(rawQuantity, maxQuantity ?? Infinity));
  // Solo se admiten cantidades fraccionarias cuando el producto ya opera con fracciones.
  const allowsFractions = $derived(
    !selectedProduct ||
      !selectedPresentation ||
      !Number.isInteger(selectedProduct.stock) ||
      !Number.isInteger(selectedPresentation.factor) ||
      (movementType === "out" && availableUnits !== null && !Number.isInteger(availableUnits)),
  );

  function setQuantity(next: number) {
    rawQuantity = Number.isFinite(next) ? Math.min(next, maxQuantity ?? Infinity) : 0;
  }

  const formSnapshot = () =>
    JSON.stringify({
      productId,
      presentationId,
      movementType,
      quantity: clampedQuantity,
      supplierId,
      notes,
      adjustment,
      reason,
    });
  let initialSnapshot = $state<string | null>(
    untrack(() => initialProductId) ? null : formSnapshot(),
  );
  let initialSnapshotSet = !untrack(() => initialProductId);
  const dirty = $derived(initialSnapshot !== null && formSnapshot() !== initialSnapshot);

  const baseQuantity = $derived(
    Math.round(
      (Number.isFinite(clampedQuantity) ? clampedQuantity : 0) *
        (selectedPresentation?.factor ?? 0) *
        1e6,
    ) / 1e6,
  );
  const projectedStock = $derived(
    Math.round(
      ((selectedProduct?.stock ?? 0) + (movementType === "in" ? baseQuantity : -baseQuantity)) *
        1e6,
    ) / 1e6,
  );

  const validation = $derived.by(() => {
    if (loading) return "";
    if (!productId) return "Selecciona un producto.";
    if (!presentationId) return "Selecciona una presentación.";
    if (!Number.isFinite(clampedQuantity) || clampedQuantity <= 0)
      return "La cantidad debe ser mayor que cero.";
    if (!allowsFractions && !Number.isInteger(clampedQuantity))
      return "La cantidad debe ser un número entero.";
    if (movementType === "out") {
      if (selectedProduct && selectedProduct.stock <= 0)
        return "Stock insuficiente: el producto no tiene stock disponible.";
      if (availableUnits !== null && availableUnits <= 0)
        return "Stock insuficiente: no hay unidades disponibles para esta presentación.";
      if (projectedStock < 0)
        return `Stock insuficiente: disponible ${selectedProduct?.stock ?? 0} ${selectedProduct?.base_presentation_name ?? ""}.`;
    }
    if (adjustment && !reason.trim()) return "Indica el motivo del ajuste.";
    return "";
  });

  const canSave = $derived(validation === "" && !saving && !loading);

  let presentationOptions = $derived(
    presentations.map((presentation) => ({
      value: String(presentation.id),
      label: `${presentation.name} (×${presentation.factor})`,
    })),
  );

  const productOptions = $derived(
    productsService.items.map((p) => ({
      value: String(p.id),
      label: p.name,
    })),
  );
  const supplierOptions = $derived([
    { value: "", label: "Sin proveedor" },
    ...suppliersService.items.map((s) => ({
      value: String(s.id),
      label: s.name,
    })),
  ]);
  const typeOptions: SelectOption[] = [
    { value: "in", label: "Entrada" },
    { value: "out", label: "Salida" },
  ];

  // Carga las presentaciones solo cuando cambia el producto. No depende del
  // tipo de movimiento ni de las colecciones, para no resetear la presentación
  // elegida por cambios ajenos.
  $effect(() => {
    const pid = productId ? Number(productId) : null;
    if (!pid) {
      untrack(() => {
        presentationId = "";
        presentations = [];
        loading = false;
      });
      return;
    }

    let cancelled = false;
    loading = true;
    // Limpia la presentación anterior mientras llegan las del nuevo producto.
    untrack(() => {
      presentationId = "";
      presentations = [];
    });
    getPresentations(pid)
      .then((rows) => {
        if (cancelled) return;
        presentations = rows;
        const base = rows.find((r) => r.factor === 1) ?? rows[0];
        presentationId = base ? String(base.id) : "";
        if (!initialSnapshotSet) {
          initialSnapshotSet = true;
          initialSnapshot = formSnapshot();
        }
      })
      .catch((e) => {
        if (cancelled) return;
        error = errorMessage(e);
        if (!initialSnapshotSet) {
          initialSnapshotSet = true;
          initialSnapshot = formSnapshot();
        }
      })
      .finally(() => {
        if (!cancelled) loading = false;
      });

    return () => {
      cancelled = true;
    };
  });

  // Aplica el proveedor por defecto del producto solo cuando cambia el producto
  // o el tipo, sin tocar presentaciones ni cantidades.
  $effect(() => {
    const pid = productId ? Number(productId) : null;
    if (!pid) {
      supplierProductId = null;
      return;
    }

    const product = productsService.items.find((p) => p.id === pid);
    if (movementType !== "in" || !product || pid === supplierProductId) return;

    if (supplierProductId === null && initialSupplierId) {
      // Conserva el proveedor explícito al abrir desde la ficha de un proveedor.
      supplierId = initialSupplierId;
      supplierProductId = pid;
      return;
    }

    // Espera a que la lista de proveedores esté disponible antes de decidir.
    if (product.default_supplier_id && (suppliersService.loading || suppliersService.error)) {
      return;
    }

    const prevSupplier = untrack(() => supplierId);
    if (
      product.default_supplier_id &&
      suppliersService.items.some((s) => s.id === product.default_supplier_id)
    ) {
      supplierId = String(product.default_supplier_id);
    } else {
      supplierId = "";
    }
    const isInitialProduct = supplierProductId === null && initialProductId === String(pid);
    supplierProductId = pid;
    // Si el proveedor por defecto se resolvió tras capturar la foto inicial sin
    // que el usuario tocara el formulario, actualiza la foto para evitar un falso "dirty".
    if (
      isInitialProduct &&
      initialSnapshotSet &&
      prevSupplier !== supplierId &&
      untrack(() => {
        const snapshotWithoutSupplier = JSON.stringify({
          ...JSON.parse(initialSnapshot ?? "{}"),
          supplierId,
        });
        return formSnapshot() === snapshotWithoutSupplier;
      })
    ) {
      initialSnapshot = formSnapshot();
    }
  });

  function openNewSupplier() {
    modalService.open(SupplierFormModal, {
      onCreated: (id: number) => {
        supplierId = String(id);
      },
    });
  }

  async function save() {
    if (saving || loading || validation) return;
    const pid = productId ? Number(productId) : null;
    const presId = presentationId ? Number(presentationId) : null;
    const qty = clampedQuantity;

    if (!pid || presId === null) return;
    if (!Number.isFinite(qty) || qty <= 0) return;

    saving = true;
    error = "";
    try {
      await movementsService.create({
        product_id: pid,
        type: movementType,
        quantity: qty,
        presentation_id: presId,
        supplier_id: movementType === "in" && supplierId ? Number(supplierId) : null,
        notes: notes.trim() || null,
        adjustment,
        reason: adjustment ? reason.trim() : null,
      });
      await productsService.load();
      modalService.close();
    } catch (e) {
      error = errorMessage(e);
    } finally {
      saving = false;
    }
  }
</script>

<Modal
  title="Nuevo movimiento"
  onClose={() => modalService.close()}
  hasUnsavedChanges={dirty}
  isBusy={saving}
  width="md"
>
  <form
    id="movement-form"
    class="form"
    onsubmit={(e) => {
      e.preventDefault();
      void save();
    }}
  >
    <SearchableSelect
      label="Producto"
      bind:value={productId}
      options={productOptions}
      placeholder="Selecciona un producto"
      searchPlaceholder="Buscar producto..."
    />

    {#if productsService.loading && productsService.items.length === 0}
      <p class="loading-note" role="status">Cargando productos…</p>
    {:else if productsService.error}
      <div class="load-error">
        <p class="error" role="alert">{productsService.error}</p>
        <Button variant="secondary" size="sm" onclick={() => productsService.load()}>
          Reintentar
        </Button>
      </div>
    {/if}

    {#if loading}<p role="status">Cargando presentaciones…</p>{/if}

    <Select
      label="Presentación"
      bind:value={presentationId}
      options={presentationOptions}
      placeholder="Selecciona una presentación"
    />

    <NumberStepper
      label="Cantidad"
      bind:value={() => clampedQuantity, setQuantity}
      min={minQuantity}
      max={maxQuantity}
      step="any"
      integer={!allowsFractions}
      showBoundaryButtons
    />

    {#if selectedProduct && selectedPresentation}
      <div class={["stock-preview", { invalid: projectedStock < 0 }]} aria-live="polite">
        <div class="preview-step">
          <span class="preview-label">Stock actual</span>
          <strong class="preview-val tabular-nums">
            {formatNumber(selectedProduct.stock)}
            <span>{selectedProduct.base_presentation_name}</span>
          </strong>
        </div>
        <div class="preview-step">
          <span class="preview-label">Operación</span>
          <span class="preview-delta tabular-nums">
            {movementType === "in" ? "+" : "−"}{formatNumber(
              Number.isFinite(baseQuantity) ? baseQuantity : 0,
            )}
            <small>
              ({formatNumber(Number.isFinite(clampedQuantity) ? clampedQuantity : 0)} × {formatNumber(
                selectedPresentation.factor,
              )})
            </small>
          </span>
        </div>
        <div class="preview-step">
          <span class="preview-label">Resultante</span>
          <strong class={["preview-val tabular-nums", { error: projectedStock < 0 }]}>
            {Number.isFinite(projectedStock) ? formatNumber(projectedStock) : "—"}
            <span>{selectedProduct.base_presentation_name}</span>
          </strong>
        </div>
      </div>
    {/if}

    {#if validation && !saving}
      <p class="validation" role="alert">{validation}</p>
    {/if}

    <Select label="Tipo" bind:value={movementType} options={typeOptions} />

    <label class="check-row">
      <input type="checkbox" bind:checked={adjustment} />
      <span>Ajuste de inventario (requiere motivo)</span>
    </label>
    {#if adjustment}<Textarea label="Motivo del ajuste" bind:value={reason} />{/if}

    {#if movementType === "in"}
      <div class="field-row">
        <div class="field-select">
          <SearchableSelect
            label="Proveedor"
            bind:value={supplierId}
            options={supplierOptions}
            placeholder="Selecciona un proveedor"
            searchPlaceholder="Buscar proveedor..."
            clearable
          />
        </div>
        <Button variant="secondary" icon={Plus} onclick={openNewSupplier}>Nuevo</Button>
      </div>
    {/if}

    <Textarea label="Notas" bind:value={notes} placeholder="Observaciones del movimiento" />

    {#if error}
      <p class="error" role="alert">{error}</p>
    {/if}
  </form>

  {#snippet footer()}
    <Button variant="secondary" disabled={saving} onclick={() => modalService.requestClose()}>
      Cancelar
    </Button>
    <Button type="submit" form="movement-form" disabled={!canSave}>
      {saving ? "Registrando…" : "Registrar"}
    </Button>
  {/snippet}
</Modal>

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: 0.9rem;
  }

  .stock-preview {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 0.75rem;
    padding: 0.875rem 1rem;
    border-radius: var(--radius);
    background: var(--primary-soft);
    border: 1px solid var(--primary-border);
  }

  .stock-preview.invalid {
    background: var(--danger-soft);
    border-color: var(--danger-border);
  }

  .preview-step {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    min-width: 0;
  }

  .preview-label {
    font-size: 0.6875rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--text-muted);
  }

  .preview-val {
    font-size: 0.9375rem;
    font-weight: 600;
    color: var(--text);
  }

  .preview-val span {
    font-weight: 400;
    font-size: 0.8125rem;
    color: var(--text-muted);
  }

  .preview-delta {
    font-size: 0.875rem;
    font-weight: 600;
    color: var(--primary);
  }

  .stock-preview.invalid .preview-delta {
    color: var(--danger);
  }

  .preview-delta small {
    font-weight: 400;
    color: var(--text-muted);
  }

  .check-row {
    display: inline-flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.875rem;
    font-weight: 500;
    color: var(--text-secondary);
    cursor: pointer;
    user-select: none;
  }

  .check-row input {
    accent-color: var(--primary);
    width: 15px;
    height: 15px;
    cursor: pointer;
  }

  .field-row {
    display: flex;
    align-items: end;
    gap: 0.5rem;
  }

  .field-select {
    flex: 1;
    min-width: 0;
  }

  .error {
    color: var(--danger);
    font-size: 0.8125rem;
  }

  .loading-note {
    color: var(--text-muted);
    font-size: 0.8125rem;
  }

  .load-error {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
  }

  .validation {
    padding: 0.5rem 0.75rem;
    border-radius: var(--radius-sm);
    background: var(--warning-soft);
    border: 1px solid var(--warning-border);
    color: var(--warning);
    font-size: 0.8125rem;
    font-weight: 500;
  }
</style>
