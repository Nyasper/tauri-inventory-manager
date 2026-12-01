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
  import {
    Plus,
    Pencil,
    Trash,
    DatabaseBackup,
    Upload,
    KeyRound,
    Palette,
    SlidersHorizontal,
    Tags,
    Shield,
    Sun,
    Moon,
    Check,
  } from "@lucide/svelte";
  import { settingsService } from "#lib/services/settings.service.svelte.js";
  import { themeService } from "#lib/services/theme.service.svelte.js";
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

  type SettingsTab = "appearance" | "general" | "categories" | "security";

  const TABS = [
    { id: "appearance" as const, label: "Apariencia", icon: Palette },
    { id: "general" as const, label: "General", icon: SlidersHorizontal },
    { id: "categories" as const, label: "Categorías", icon: Tags },
    { id: "security" as const, label: "Respaldos y seguridad", icon: Shield },
  ];

  let activeTab = $state<SettingsTab>("appearance");

  let lowThreshold = $state<number | null>(settingsService.settings.stock_low_threshold);
  let mediumThreshold = $state<number | null>(settingsService.settings.stock_medium_threshold);
  let defaultViewInput = $state(settingsService.settings.default_view);
  let pageSizeInput = $state(String(settingsService.settings.movements_page_size));
  let autoBackupEnabled = $state(settingsService.settings.auto_backup_enabled);
  let autoBackupKeep = $state(String(settingsService.settings.auto_backup_keep));
  let autoBackups = $state.raw<AutoBackupEntry[]>([]);
  let editingCategory = $state<CategoryDraft | null>(null);
  let initialCategorySnapshot = $state<string | null>(null);
  let savingCategory = $state(false);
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

  const categoryDirty = $derived(
    editingCategory !== null && JSON.stringify(editingCategory) !== initialCategorySnapshot,
  );

  const dirty = $derived(thresholdsDirty || categoryDirty);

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

  function setTheme(target: "light" | "dark") {
    if ((target === "dark") !== themeService.isDark) {
      themeService.toggle();
    }
  }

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

  let lastSynced = untrack(snapshotSettings);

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
    const draft = newCategoryDraft();
    editingCategory = draft;
    initialCategorySnapshot = JSON.stringify(draft);
  }

  function startEditCategory(id: number, name: string, color: string | null, icon: string | null) {
    const draft: CategoryDraft = {
      id,
      name,
      color: color ?? CATEGORY_COLORS[0],
      icon: icon && icon in ICONS ? (icon as IconName) : null,
    };
    editingCategory = draft;
    initialCategorySnapshot = JSON.stringify(draft);
  }

  async function handleCategorySaved() {
    editingCategory = null;
    initialCategorySnapshot = null;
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
      modalService.closeBelowTop();
      await settingsService.load();
      await Promise.all([
        categoriesService.load(),
        suppliersService.load(),
        productsService.load(),
        movementsService.load({ pageSize: settingsService.settings.movements_page_size, page: 0 }),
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
  isBusy={busy || savingCategory}
  width="lg"
>
  <div class="settings-layout">
    <nav class="settings-nav" aria-label="Secciones de configuración">
      {#each TABS as tab (tab.id)}
        {const Icon = tab.icon}
        <button
          type="button"
          class={["tab-btn", { active: activeTab === tab.id }]}
          aria-current={activeTab === tab.id ? "page" : undefined}
          onclick={() => (activeTab = tab.id)}
        >
          <Icon size={16} />
          <span>{tab.label}</span>
        </button>
      {/each}

      <div class="nav-spacer"></div>
      {#await appVersion then version}
        {#if version}
          <p class="app-version">v{version}</p>
        {/if}
      {/await}
    </nav>

    <div class="settings-body">
      {#if activeTab === "appearance"}
        <section class="card">
          <h3>Tema de la interfaz</h3>
          <p class="hint">Elige entre el modo claro o el modo oscuro para trabajar más cómodo.</p>
          <div class="theme-grid">
            <button
              type="button"
              class={["theme-card", { active: !themeService.isDark }]}
              aria-pressed={!themeService.isDark}
              onclick={() => setTheme("light")}
            >
              <span class="theme-preview light-preview" aria-hidden="true">
                <span class="tp-rail"></span>
                <span class="tp-main">
                  <span class="tp-bar"></span>
                  <span class="tp-card"></span>
                </span>
              </span>
              <span class="theme-meta">
                <Sun size={16} />
                <span>Claro</span>
                {#if !themeService.isDark}
                  <span class="theme-check"><Check size={12} /></span>
                {/if}
              </span>
            </button>

            <button
              type="button"
              class={["theme-card", { active: themeService.isDark }]}
              aria-pressed={themeService.isDark}
              onclick={() => setTheme("dark")}
            >
              <span class="theme-preview dark-preview" aria-hidden="true">
                <span class="tp-rail"></span>
                <span class="tp-main">
                  <span class="tp-bar"></span>
                  <span class="tp-card"></span>
                </span>
              </span>
              <span class="theme-meta">
                <Moon size={16} />
                <span>Oscuro</span>
                {#if themeService.isDark}
                  <span class="theme-check"><Check size={12} /></span>
                {/if}
              </span>
            </button>
          </div>
        </section>

        <section class="card">
          <h3>Color de acento</h3>
          <p class="hint">Personaliza el color principal de botones, estados activos y foco.</p>
          <div class="accents">
            {#each ACCENTS as accent (accent.id)}
              {const swatchColor = themeService.isDark ? accent.dark.primary : accent.light.primary}
              <button
                type="button"
                class={["swatch", { active: accentService.accent === accent.id }]}
                style="--swatch: {swatchColor}"
                aria-label={accent.label}
                aria-pressed={accentService.accent === accent.id}
                title={accent.label}
                onclick={() => accentService.setAccent(accent.id)}
              >
                {#if accentService.accent === accent.id}
                  <Check size={16} />
                {/if}
              </button>
            {/each}
          </div>
          <p class="selected-accent">Seleccionado: <strong>{selectedAccentLabel}</strong></p>
        </section>
      {:else if activeTab === "general"}
        <section class="card">
          <h3>Límites globales de stock</h3>
          <p class="hint">
            Define los límites globales por defecto para clasificar el estado de stock. Los
            productos sin límites individuales usarán estos valores.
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
            <Button
              size="sm"
              disabled={!thresholdsValid || !thresholdsDirty}
              onclick={saveThresholds}
            >
              Guardar límites globales
            </Button>
          </div>
          {#if !thresholdsValid}
            <p class="validation" role="status">
              Los límites globales deben cumplir: 0 ≤ bajo &lt; medio ≤ 1.000.000.000.
            </p>
          {/if}
        </section>

        <section class="card">
          <h3>Preferencias de navegación</h3>
          <p class="hint">Configura la vista inicial y la paginación del historial.</p>
          <div class="thresholds">
            <div>
              <Select
                label="Vista por defecto"
                bind:value={defaultViewInput}
                options={viewOptions}
                onchange={saveDefaultView}
              />
            </div>
            <div>
              <Select
                label="Movimientos por página"
                bind:value={pageSizeInput}
                options={pageSizeOptions}
                onchange={savePageSize}
              />
            </div>
          </div>
        </section>
      {:else if activeTab === "categories"}
        <section class="card">
          <div class="card-head">
            <div>
              <h3>Categorías</h3>
              <p class="hint">Los productos muestran el icono y el color de su categoría.</p>
            </div>
            {#if !editingCategory}
              <Button size="sm" variant="secondary" icon={Plus} onclick={startNewCategory}>
                Nueva categoría
              </Button>
            {/if}
          </div>

          {#if editingCategory}
            <div class="cat-editor">
              <CategoryEditor
                bind:draft={editingCategory}
                bind:saving={savingCategory}
                onSaved={handleCategorySaved}
                onCancel={() => {
                  editingCategory = null;
                  initialCategorySnapshot = null;
                }}
              />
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
                        startEditCategory(
                          category.id,
                          category.name,
                          category.color,
                          category.icon,
                        )}
                    >
                      <Pencil size={15} />
                    </button>
                    <button
                      class="icon-btn danger"
                      type="button"
                      title="Eliminar categoría"
                      aria-label="Eliminar categoría"
                      onclick={() => archiveCategory(category.id, category.name)}
                    >
                      <Trash size={15} />
                    </button>
                  </div>
                </li>
              {/each}
            </ul>
          {/if}
        </section>
      {:else if activeTab === "security"}
        <section class="card">
          <h3>Copias de seguridad y administrador</h3>
          <p class="hint">
            Crea una copia de seguridad de la base de datos o restáurala desde un archivo. También
            puedes cambiar la contraseña de administrador, que protege las eliminaciones
            definitivas.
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
            <Button
              size="sm"
              variant="secondary"
              icon={Upload}
              disabled={busy}
              onclick={restoreBackup}
            >
              Restaurar respaldo
            </Button>
            <Button
              size="sm"
              variant="secondary"
              icon={KeyRound}
              disabled={busy}
              onclick={() => modalService.open(AdminPasswordModal)}
            >
              Cambiar contraseña
            </Button>
          </div>
          {#if busy}
            <p class="hint backup-busy">Procesando…</p>
          {/if}
        </section>

        <section class="card">
          <h3>Respaldos automáticos</h3>
          <p class="hint">Guarda automáticamente una copia diaria al iniciar la aplicación.</p>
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
                        <strong class="tabular-nums">
                          {formatDateTime(entry.created_at) || entry.filename}
                        </strong>
                        <span class="auto-backup-size tabular-nums">
                          {formatBytes(entry.size_bytes)}
                        </span>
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
      {/if}
    </div>
  </div>
</Modal>

<style>
  .settings-layout {
    display: grid;
    grid-template-columns: 196px minmax(0, 1fr);
    gap: 1.25rem;
    min-height: 410px;
  }

  .settings-nav {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    padding-right: 1rem;
    border-right: 1px solid var(--border);
  }

  .tab-btn {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    width: 100%;
    padding: 0.55rem 0.7rem;
    border: none;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--text-muted);
    font-size: 0.84375rem;
    font-weight: 500;
    text-align: left;
    cursor: pointer;
    transition:
      background-color 0.15s var(--ease),
      color 0.15s var(--ease);
  }

  .tab-btn:hover {
    background: var(--surface-2);
    color: var(--text);
  }

  .tab-btn.active {
    background: var(--primary-soft);
    color: var(--primary);
    font-weight: 600;
  }

  .nav-spacer {
    flex: 1;
  }

  .app-version {
    padding: 0.5rem 0.7rem 0;
    color: var(--text-muted);
    font-size: 0.75rem;
    font-variant-numeric: tabular-nums;
  }

  .settings-body {
    display: flex;
    flex-direction: column;
    gap: 1rem;
    min-width: 0;
  }

  .card {
    padding: 1rem 1.125rem;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
  }

  .card-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 0.75rem;
    margin-bottom: 0.5rem;
  }

  h3 {
    font-size: 0.9375rem;
    font-weight: 600;
    margin-bottom: 0.2rem;
  }

  .hint {
    color: var(--text-muted);
    font-size: 0.8125rem;
    margin-bottom: 0.875rem;
    line-height: 1.45;
  }

  .card-head .hint {
    margin-bottom: 0;
  }

  /* Visual theme picker */
  .theme-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0.75rem;
  }

  .theme-card {
    display: flex;
    flex-direction: column;
    gap: 0.55rem;
    padding: 0.625rem;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface-2);
    color: var(--text);
    cursor: pointer;
    text-align: left;
    transition:
      border-color 0.15s var(--ease),
      box-shadow 0.15s var(--ease),
      background-color 0.15s var(--ease);
  }

  .theme-card:hover {
    border-color: var(--border-strong);
  }

  .theme-card.active {
    border-color: var(--primary);
    box-shadow: 0 0 0 2px var(--primary-ring);
    background: var(--primary-soft);
  }

  .theme-preview {
    display: flex;
    height: 62px;
    border-radius: var(--radius-xs);
    overflow: hidden;
    border: 1px solid var(--border);
  }

  .light-preview {
    background: #f4f6f9;
  }
  .light-preview .tp-rail {
    width: 28%;
    background: #e9edf4;
    border-right: 1px solid rgba(15, 23, 42, 0.08);
  }
  .light-preview .tp-main {
    flex: 1;
    padding: 8px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .light-preview .tp-bar {
    height: 8px;
    width: 55%;
    border-radius: 4px;
    background: #d5dce6;
  }
  .light-preview .tp-card {
    flex: 1;
    border-radius: 5px;
    background: #ffffff;
    border: 1px solid rgba(15, 23, 42, 0.08);
  }

  .dark-preview {
    background: #0d1017;
  }
  .dark-preview .tp-rail {
    width: 28%;
    background: #090c12;
    border-right: 1px solid rgba(255, 255, 255, 0.08);
  }
  .dark-preview .tp-main {
    flex: 1;
    padding: 8px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .dark-preview .tp-bar {
    height: 8px;
    width: 55%;
    border-radius: 4px;
    background: #242d3e;
  }
  .dark-preview .tp-card {
    flex: 1;
    border-radius: 5px;
    background: #141923;
    border: 1px solid rgba(255, 255, 255, 0.08);
  }

  .theme-meta {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    font-size: 0.84375rem;
    font-weight: 600;
  }

  .theme-check {
    margin-left: auto;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 18px;
    height: 18px;
    border-radius: 999px;
    background: var(--primary);
    color: var(--primary-foreground);
  }

  .thresholds {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.75rem;
  }

  .section-action {
    margin-top: 0.875rem;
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
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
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

  .checkbox-label input {
    accent-color: var(--primary);
    width: 15px;
    height: 15px;
    cursor: pointer;
  }

  .auto-backup-keep {
    max-width: 220px;
  }

  .auto-backup-list {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    margin-top: 0.25rem;
  }

  .auto-backup-heading {
    font-size: 0.71875rem;
    font-weight: 600;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }

  .auto-backup-list ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.375rem;
    max-height: 170px;
    overflow-y: auto;
  }

  .auto-backup-list li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    padding: 0.45rem 0.625rem;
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
    gap: 0.65rem;
  }

  .swatch {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 34px;
    height: 34px;
    padding: 0;
    border-radius: 999px;
    border: 2px solid var(--surface);
    background: var(--swatch);
    color: var(--primary-foreground);
    box-shadow: 0 0 0 1px var(--border);
    cursor: pointer;
    transition:
      transform 0.14s var(--ease),
      box-shadow 0.14s var(--ease);
  }

  .swatch:hover {
    transform: scale(1.08);
  }

  .swatch.active {
    box-shadow: 0 0 0 2px var(--primary);
  }

  .selected-accent {
    margin-top: 0.65rem;
    color: var(--text-muted);
    font-size: 0.8125rem;
  }

  .selected-accent strong {
    color: var(--text);
  }

  .cat-editor {
    padding: 0.875rem;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface-2);
    margin: 0.75rem 0;
  }

  .cats {
    list-style: none;
    margin: 0.75rem 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.375rem;
    max-height: 290px;
    overflow-y: auto;
  }

  .cat {
    display: flex;
    align-items: center;
    gap: 0.65rem;
    padding: 0.425rem 0.6rem;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    background: var(--surface-2);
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
    gap: 0.15rem;
  }

  .empty-note {
    color: var(--text-muted);
    font-size: 0.8125rem;
    margin-top: 0.75rem;
  }

  .cat-error {
    color: var(--danger);
    font-size: 0.8125rem;
    margin-top: 0.5rem;
  }

  .icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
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
    background: var(--surface-3);
    color: var(--text);
  }

  .icon-btn.danger:hover {
    background: var(--danger-soft);
    color: var(--danger);
  }

  .validation {
    margin-top: 0.625rem;
    padding: 0.45rem 0.65rem;
    border-radius: var(--radius-xs);
    background: var(--warning-soft);
    border: 1px solid var(--warning-border);
    color: var(--warning);
    font-size: 0.8125rem;
  }

  @media (max-width: 680px) {
    .settings-layout {
      grid-template-columns: 1fr;
    }

    .settings-nav {
      flex-direction: row;
      flex-wrap: wrap;
      border-right: none;
      border-bottom: 1px solid var(--border);
      padding-right: 0;
      padding-bottom: 0.75rem;
    }

    .tab-btn {
      width: auto;
    }

    .nav-spacer,
    .app-version {
      display: none;
    }
  }
</style>
