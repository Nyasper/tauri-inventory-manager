<script lang="ts">
  import { backupService } from "#lib/services/backup.service.js";
  import { untrack } from "svelte";
  import Modal from "#lib/components/ui/Modal.svelte";
  import NumericInput from "#lib/components/ui/NumericInput.svelte";
  import Select from "#lib/components/ui/Select.svelte";
  import type { SelectOption } from "#lib/components/ui/select-option.js";
  import Button from "#lib/components/ui/Button.svelte";
  import CategoryIcon from "#lib/components/ui/CategoryIcon.svelte";
  import CategoryEditor from "#lib/components/categories/CategoryEditor.svelte";
  import AdminPasswordModal from "#lib/components/settings/AdminPasswordModal.svelte";
  import { ICONS, type IconName } from "#lib/icons.js";
  import { Plus, Pencil, Trash, DatabaseBackup, Upload, KeyRound } from "@lucide/svelte";
  import { settingsService } from "#lib/services/settings.service.svelte.js";
  import { getAppVersion } from "#lib/services/version.js";
  import { categoriesService } from "#lib/services/categories.service.svelte.js";
  import { productsService } from "#lib/services/products.service.svelte.js";
  import { movementsService } from "#lib/services/movements.service.svelte.js";
  import { suppliersService } from "#lib/services/suppliers.service.svelte.js";
  import { feedbackService } from "#lib/services/feedback.service.svelte.js";
  import { listAutoBackups } from "#lib/services/db.service.js";
  import { formatDateTime } from "#lib/utils/format.js";
  import { errorMessage } from "#lib/utils/errors.js";
  import { modalService } from "#lib/services/modal.service.svelte.js";
  import { appDataService } from "#lib/services/app-data.service.svelte.js";
  import type { AutoBackupEntry, DefaultView } from "#lib/types.js";
  import { accentService, ACCENTS } from "#lib/services/accent.service.svelte.js";
  import { CATEGORY_COLORS, newCategoryDraft, type CategoryDraft } from "#lib/category-draft.js";

  let lowThreshold = $state<number | null>(settingsService.settings.stock_low_threshold);
  let mediumThreshold = $state<number | null>(settingsService.settings.stock_medium_threshold);
  let defaultViewInput = $state(settingsService.settings.default_view);
  let pageSizeInput = $state(String(settingsService.settings.movements_page_size));
  let autoBackupEnabled = $state(settingsService.settings.auto_backup_enabled);
  let autoBackupKeep = $state(String(settingsService.settings.auto_backup_keep));
  let autoBackups = $state.raw<AutoBackupEntry[]>([]);
  let editingCategory = $state<CategoryDraft | null>(null);
  let busy = $state(false);

  const autoBackupKeepOptions: SelectOption[] = [
    { value: "3", label: "3 respaldos" },
    { value: "7", label: "7 respaldos" },
    { value: "14", label: "14 respaldos" },
    { value: "30", label: "30 respaldos" },
  ];

  function refreshAutoBackups() {
    void listAutoBackups()
      .then((entries) => {
        autoBackups = entries;
      })
      .catch(() => {
        autoBackups = [];
      });
  }

  refreshAutoBackups();

  function formatBytes(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  }

  const appVersion = getAppVersion();

  const thresholdsDirty = $derived(
    lowThreshold !== settingsService.settings.stock_low_threshold ||
      mediumThreshold !== settingsService.settings.stock_medium_threshold,
  );

  const dirty = $derived(thresholdsDirty || editingCategory !== null);

  const thresholdsValid = $derived(
    lowThreshold !== null &&
      mediumThreshold !== null &&
      Number.isFinite(lowThreshold) &&
      Number.isFinite(mediumThreshold) &&
      lowThreshold >= 0 &&
      lowThreshold < mediumThreshold &&
      mediumThreshold <= 1_000_000_000,
  );

  const viewOptions: SelectOption[] = [
    { value: "dashboard", label: "Dashboard" },
    { value: "products", label: "Productos" },
    { value: "movements", label: "Movimientos" },
    { value: "suppliers", label: "Proveedores" },
  ];

  const pageSizeOptions: SelectOption[] = [
    { value: "25", label: "25 movimientos" },
    { value: "50", label: "50 movimientos" },
    { value: "100", label: "100 movimientos" },
    { value: "200", label: "200 movimientos" },
  ];

  const selectedAccentLabel = $derived(
    ACCENTS.find((a) => a.id === accentService.accent)?.label ?? "",
  );

  function syncSettingsInputs() {
    const next = snapshotSettings();
    lowThreshold = next.lowThreshold;
    mediumThreshold = next.mediumThreshold;
    defaultViewInput = next.defaultView;
    pageSizeInput = next.pageSize;
    autoBackupEnabled = next.autoBackupEnabled;
    autoBackupKeep = next.autoBackupKeep;
    lastSynced = next;
  }

  interface SettingsSnapshot {
    lowThreshold: number;
    mediumThreshold: number;
    defaultView: DefaultView;
    pageSize: string;
    autoBackupEnabled: boolean;
    autoBackupKeep: string;
  }

  function snapshotSettings(): SettingsSnapshot {
    const settings = settingsService.settings;
    return {
      lowThreshold: settings.stock_low_threshold,
      mediumThreshold: settings.stock_medium_threshold,
      defaultView: settings.default_view,
      pageSize: String(settings.movements_page_size),
      autoBackupEnabled: settings.auto_backup_enabled,
      autoBackupKeep: String(settings.auto_backup_keep),
    };
  }

  // Valores que se copiaron por última vez desde el store. Permite distinguir
  // una carga tardía de los ajustes de una edición en curso del usuario.
  let lastSynced = untrack(snapshotSettings);

  // Si `settingsService.load()` termina después de abrir el modal, adopta los
  // valores reales salvo que el usuario ya haya modificado algún campo.
  $effect(() => {
    const next = snapshotSettings();
    untrack(() => {
      const untouched =
        lowThreshold === lastSynced.lowThreshold &&
        mediumThreshold === lastSynced.mediumThreshold &&
        defaultViewInput === lastSynced.defaultView &&
        pageSizeInput === lastSynced.pageSize &&
        autoBackupEnabled === lastSynced.autoBackupEnabled &&
        autoBackupKeep === lastSynced.autoBackupKeep;
      lastSynced = next;
      if (!untouched) return;
      lowThreshold = next.lowThreshold;
      mediumThreshold = next.mediumThreshold;
      defaultViewInput = next.defaultView;
      pageSizeInput = next.pageSize;
      autoBackupEnabled = next.autoBackupEnabled;
      autoBackupKeep = next.autoBackupKeep;
    });
  });

  async function saveAutoBackupSettings(enabled: boolean, keep: number) {
    try {
      await settingsService.saveAutoBackup(enabled, keep);
    } catch (e) {
      feedbackService.error(errorMessage(e));
      await settingsService.load().catch(() => {});
      syncSettingsInputs();
    }
  }

  async function saveDefaultView(event: Event) {
    const view = (event.currentTarget as HTMLSelectElement).value as DefaultView;
    try {
      await settingsService.saveDefaultView(view);
    } catch (e) {
      feedbackService.error(errorMessage(e));
      await settingsService.load().catch(() => {});
      syncSettingsInputs();
    }
  }

  async function savePageSize(event: Event) {
    const size = Number((event.currentTarget as HTMLSelectElement).value);
    try {
      await settingsService.savePageSize(size);
    } catch (e) {
      feedbackService.error(errorMessage(e));
      await settingsService.load().catch(() => {});
      syncSettingsInputs();
    }
  }

  async function saveThresholds() {
    if (lowThreshold === null || mediumThreshold === null || !thresholdsValid) return;
    const low = lowThreshold;
    const medium = mediumThreshold;
    try {
      await settingsService.saveThresholds(low, medium);
    } catch (e) {
      feedbackService.error(errorMessage(e));
      await settingsService.load().catch(() => {});
      syncSettingsInputs();
    }
  }

  function startNewCategory() {
    editingCategory = newCategoryDraft();
  }

  function startEditCategory(id: number, name: string, color: string | null, icon: string | null) {
    editingCategory = {
      id,
      name,
      color: color ?? CATEGORY_COLORS[0],
      icon: icon && icon in ICONS ? (icon as IconName) : null,
    };
  }

  async function handleCategorySaved() {
    editingCategory = null;
    await productsService.load();
  }

  async function archiveCategory(id: number, name: string) {
    const ok = await modalService.confirm(
      `¿Eliminar la categoría "${name}"? Los productos asociados quedarán sin categoría.`,
      "Eliminar categoría",
    );
    if (ok) {
      await categoriesService.archive(id);
      await productsService.load();
    }
  }

  async function createBackup() {
    if (busy) return;
    busy = true;
    try {
      const path = await backupService.backup();
      if (path) feedbackService.success("Respaldo creado correctamente.");
    } catch (e) {
      feedbackService.error(errorMessage(e));
    } finally {
      busy = false;
    }
  }

  async function restoreBackupFromPath(path: string, label?: string) {
    if (busy) return;
    const message = label
      ? `Se reemplazarán todos los datos actuales por el respaldo «${label}». Esta acción no se puede deshacer.`
      : "Se reemplazarán todos los datos actuales por los del respaldo seleccionado. Esta acción no se puede deshacer.";
    const ok = await modalService.confirm(message, "Restaurar respaldo");
    if (!ok) return;
    busy = true;
    try {
      await backupService.restore(path);
      // Cierra los formularios abiertos debajo de Configuración: sus ids
      // pertenecen a la base anterior y ya no son válidos.
      modalService.closeBelowTop();
      await Promise.all([
        settingsService.load(),
        categoriesService.load(),
        suppliersService.load(),
        productsService.load(),
        movementsService.load(),
      ]);
      syncSettingsInputs();
      refreshAutoBackups();
      appDataService.notifyChanged();
      feedbackService.success("Base de datos restaurada correctamente.");
    } catch (e) {
      feedbackService.error(errorMessage(e));
    } finally {
      busy = false;
    }
  }

  async function restoreBackup() {
    if (busy) return;
    let path: string | null;
    try {
      path = await backupService.pickRestoreFile();
    } catch (e) {
      feedbackService.error(errorMessage(e));
      return;
    }
    if (!path) return;
    await restoreBackupFromPath(path);
  }
</script>

<Modal
  title="Configuración"
  onClose={() => modalService.close()}
  hasUnsavedChanges={dirty}
  isBusy={busy}
  width="md"
>
  <div class="settings">
    <section>
      <h3>Límites globales de stock</h3>
      <p class="hint">
        Define los límites globales por defecto para clasificar el estado de stock. Los productos
        que no tengan límites individuales configurados usarán estos valores.
      </p>
      <div class="thresholds">
        <div>
          <NumericInput
            label="Límite bajo global"
            bind:value={lowThreshold}
            min={0}
            max={1_000_000_000}
          />
        </div>
        <div>
          <NumericInput
            label="Límite medio global"
            bind:value={mediumThreshold}
            min={0}
            max={1_000_000_000}
          />
        </div>
      </div>
      <div class="section-action">
        <Button size="sm" disabled={!thresholdsValid || !thresholdsDirty} onclick={saveThresholds}>
          Guardar límites globales
        </Button>
      </div>
      {#if !thresholdsValid}
        <p class="validation" role="status">
          Los límites globales deben cumplir: 0 ≤ bajo &lt; medio ≤ 1.000.000.000.
        </p>
      {/if}
    </section>

    <section>
      <h3>Color de acento</h3>
      <p class="hint">Personaliza el color de énfasis de toda la aplicación.</p>
      <div class="accents">
        {#each ACCENTS as accent (accent.id)}
          <button
            type="button"
            class={["swatch", { active: accentService.accent === accent.id }]}
            style="--swatch: {accent.light.primary}"
            aria-label={accent.label}
            title={accent.label}
            onclick={() => accentService.setAccent(accent.id)}
          ></button>
        {/each}
      </div>
      <p class="selected-accent">Seleccionado: {selectedAccentLabel}</p>
    </section>

    <section>
      <h3>Vista por defecto</h3>
      <p class="hint">Vista que se muestra al abrir la aplicación.</p>
      <Select bind:value={defaultViewInput} options={viewOptions} onchange={saveDefaultView} />
    </section>

    <section>
      <h3>Movimientos por página</h3>
      <p class="hint">Cantidad de movimientos que se muestran en cada página del historial.</p>
      <Select bind:value={pageSizeInput} options={pageSizeOptions} onchange={savePageSize} />
    </section>

    <section>
      <h3>Categorías</h3>
      <p class="hint">Los productos muestran el icono y el color de su categoría.</p>

      {#if editingCategory}
        <div class="cat-editor">
          <CategoryEditor
            bind:draft={editingCategory}
            onSaved={handleCategorySaved}
            onCancel={() => (editingCategory = null)}
          />
        </div>
      {:else}
        <div class="section-action">
          <Button size="sm" variant="secondary" icon={Plus} onclick={startNewCategory}>
            Nueva categoría
          </Button>
        </div>
      {/if}

      {#if categoriesService.error}
        <p class="cat-error" role="alert">{categoriesService.error}</p>
      {:else if categoriesService.loading}
        <p class="empty-note" role="status">Cargando categorías…</p>
      {:else if categoriesService.items.length === 0}
        <p class="empty-note">Sin categorías configuradas.</p>
      {:else}
        <ul class="cats">
          {#each categoriesService.items as category (category.id)}
            <li class="cat">
              <CategoryIcon icon={category.icon} color={category.color} size={30} />
              <span class="cat-name" title={category.name}>{category.name}</span>
              <div class="cat-actions">
                <button
                  class="icon-btn"
                  type="button"
                  title="Editar categoría"
                  aria-label="Editar categoría"
                  onclick={() =>
                    startEditCategory(category.id, category.name, category.color, category.icon)}
                >
                  <Pencil size={16} />
                </button>
                <button
                  class="icon-btn"
                  type="button"
                  title="Eliminar categoría"
                  aria-label="Eliminar categoría"
                  onclick={() => archiveCategory(category.id, category.name)}
                >
                  <Trash size={16} />
                </button>
              </div>
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    <section>
      <h3>Avanzado</h3>
      <p class="hint">
        Crea una copia de seguridad de la base de datos o restáurala desde un archivo. También
        puedes cambiar la contraseña de administrador, que protege la eliminación de movimientos,
        productos y proveedores.
      </p>
      <div class="backup-actions">
        <Button
          size="sm"
          variant="secondary"
          icon={DatabaseBackup}
          disabled={busy}
          onclick={createBackup}
        >
          Crear respaldo
        </Button>
        <Button size="sm" variant="secondary" icon={Upload} disabled={busy} onclick={restoreBackup}>
          Restaurar respaldo
        </Button>
        <Button
          size="sm"
          variant="secondary"
          icon={KeyRound}
          disabled={busy}
          onclick={() => modalService.open(AdminPasswordModal)}
        >
          Cambiar contraseña de administrador
        </Button>
      </div>
      {#if busy}
        <p class="hint backup-busy">Procesando…</p>
      {/if}

      <div class="auto-backup">
        <label class="checkbox-label">
          <input
            type="checkbox"
            checked={autoBackupEnabled}
            onchange={(e) => {
              const checked = e.currentTarget.checked;
              autoBackupEnabled = checked;
              void saveAutoBackupSettings(checked, Number(autoBackupKeep));
            }}
          />
          <span>Respaldo automático diario al iniciar</span>
        </label>
        <div class="auto-backup-keep">
          <Select
            label="Conservar últimos"
            value={autoBackupKeep}
            disabled={!autoBackupEnabled}
            options={autoBackupKeepOptions}
            onchange={(e) => {
              const val = (e.currentTarget as HTMLSelectElement).value;
              autoBackupKeep = val;
              void saveAutoBackupSettings(autoBackupEnabled, Number(val));
            }}
          />
        </div>
        {#if autoBackups.length > 0}
          <div class="auto-backup-list">
            <span class="auto-backup-heading">Respaldos automáticos recientes</span>
            <ul>
              {#each autoBackups as entry (entry.filename)}
                <li>
                  <span class="auto-backup-meta">
                    <strong>{formatDateTime(entry.created_at) || entry.filename}</strong>
                    <span class="auto-backup-size">{formatBytes(entry.size_bytes)}</span>
                  </span>
                  <Button
                    size="sm"
                    variant="secondary"
                    disabled={busy}
                    onclick={() => restoreBackupFromPath(entry.path, entry.filename)}
                  >
                    Restaurar
                  </Button>
                </li>
              {/each}
            </ul>
          </div>
        {/if}
      </div>
    </section>

    {#await appVersion then version}
      {#if version}
        <p class="app-version">Gestor de Inventario v{version}</p>
      {/if}
    {/await}
  </div>
</Modal>

<style>
  .settings {
    display: flex;
    flex-direction: column;
  }

  .settings section {
    padding: 0.875rem 0;
  }

  .settings section:first-child {
    padding-top: 0;
  }

  .settings section:last-child {
    padding-bottom: 0;
  }

  .settings section + section {
    border-top: 1px solid var(--border);
  }

  h3 {
    font-size: 0.9375rem;
    margin-bottom: 0.25rem;
  }

  .hint {
    color: var(--text-muted);
    font-size: 0.8125rem;
    margin-bottom: 0.75rem;
  }

  .thresholds {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.75rem;
  }

  .section-action {
    margin-top: 0.75rem;
    margin-bottom: 0.4rem;
    display: flex;
    justify-content: flex-end;
  }

  .backup-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }

  .backup-busy {
    margin-top: 0.5rem;
    margin-bottom: 0;
  }

  .auto-backup {
    margin-top: 0.875rem;
    padding-top: 0.875rem;
    border-top: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: 0.625rem;
  }

  .checkbox-label {
    display: inline-flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.875rem;
    font-weight: 500;
    cursor: pointer;
    user-select: none;
  }

  .auto-backup-keep {
    max-width: 220px;
  }

  .auto-backup-list {
    display: flex;
    flex-direction: column;
    gap: 0.375rem;
    margin-top: 0.25rem;
  }

  .auto-backup-heading {
    font-size: 0.75rem;
    font-weight: 600;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.03em;
  }

  .auto-backup-list ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.375rem;
    max-height: 160px;
    overflow-y: auto;
  }

  .auto-backup-list li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    padding: 0.375rem 0.5rem;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface-2);
    font-size: 0.8125rem;
  }

  .auto-backup-meta {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .auto-backup-size {
    font-size: 0.75rem;
    color: var(--text-muted);
  }

  .accents {
    display: flex;
    flex-wrap: wrap;
    gap: 0.625rem;
  }

  .swatch {
    width: 32px;
    height: 32px;
    padding: 0;
    border-radius: 50%;
    border: 2px solid var(--surface);
    background: var(--swatch);
    box-shadow: 0 0 0 1px var(--border);
    cursor: pointer;
    transition:
      transform 0.12s,
      box-shadow 0.12s;
  }

  .swatch:hover {
    transform: scale(1.1);
  }

  .swatch.active {
    box-shadow: 0 0 0 2px var(--primary);
  }

  .selected-accent {
    margin-top: 0.5rem;
    color: var(--text-muted);
    font-size: 0.8125rem;
  }

  .cat-editor {
    padding: 0.875rem;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface-2);
    margin-bottom: 0.75rem;
  }

  .cats {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.375rem;
  }

  .cat {
    display: flex;
    align-items: center;
    gap: 0.625rem;
    padding: 0.375rem 0.5rem;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface);
  }

  .cat-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 500;
  }

  .cat-actions {
    display: flex;
    gap: 0.125rem;
  }

  .empty-note {
    color: var(--text-muted);
    font-size: 0.8125rem;
  }

  .cat-error {
    color: var(--danger);
    font-size: 0.8125rem;
  }

  .icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
  }

  .icon-btn:hover {
    background: var(--surface-2);
    color: var(--text);
  }

  .validation {
    margin-top: 0.5rem;
    color: var(--warning);
    font-size: 0.8125rem;
  }

  .app-version {
    padding-top: 0.875rem;
    border-top: 1px solid var(--border);
    text-align: center;
    color: var(--text-muted);
    font-size: 0.75rem;
  }
</style>
