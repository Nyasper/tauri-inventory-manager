# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [3.0.0] - 2026-11-30

### Added

- Displayed the current application version in the Help manual sidebar (`HelpModal`), matching Settings.
- Added a frontend unit test suite (`bun test` / `bun run test`) covering numeric quantity parsing, accent-insensitive search normalization, stock threshold resolution, date/number formatting, and help search, and wired it into both CI and Release workflows.
- Unified tabular export engine (`src-tauri/src/export/`) supporting both CSV (RFC 4180 + UTF-8 BOM for Excel) and paginated A4 landscape PDF reports with atomic writes across products, suppliers, and filtered movements (`export_products`, `export_suppliers`, `export_movements`), exposed through a reusable `ExportMenu` dropdown button.
- "Limpiar filtros" button and inverted date-range warning (`Desde > Hasta`) in the movements view, plus "Limpiar filtros" in the products view and a reusable `SearchInput` with a clear (`×`) button and `Escape`-to-clear across products, movements, suppliers (`DataTable`), and the help manual.
- Full-text content search in the in-app user manual (`HelpModal` + `help-index.ts`) with per-section match counts, matching-topic summary cards, and automatic expansion of matching FAQ items.
- Archived product and supplier filtering in the movements view via searchable selectors (`SearchableSelect`) labelled with `"Archivado"`.
- Daily automatic database backups with configurable retention (`auto_backup_enabled`, `auto_backup_keep`) stored under `<app_config_dir>/backups/`, automatic rotation, background execution on startup, and one-click restore from Settings › Avanzado (`list_auto_backups`).
- Keyboard productivity suite: global quick-search command palette (`Ctrl + K` / `Cmd + K`, also accessible from the header), contextual new-record shortcut (`Ctrl + N` / `Cmd + N`), and full `Enter`-key form submission linked via `form` attributes across all modal forms.
- Cross-platform deterministic back/forward navigation (`navigationHistory` service) with synchronized header controls, platform-aware shortcuts (`Alt + ←/→` on Windows/Linux, `⌘ + ←/→` on macOS, plus `BrowserBack`/`BrowserForward`), `replace`-safe history tracking, and `beforeNavigate` modal guards that prevent history traversal behind open modals.

### Changed

- Unified all Svelte 5 template constants to modern `{const ...}` syntax, removed unused `@sveltejs/load-config` from ESLint, pruned dead accent palette properties and unused global CSS rules (`--header-bg`, `.stock-preview`), added `:disabled` styles to `NumericInput` and `Textarea`, and added specific record names to row action `aria-label` attributes.
- Migrated the admin deletion password to salted Argon2id hashes (`argon2`) with transparent in-place upgrade from legacy plaintext passwords and constant-time comparison, and refactored `save_settings_db` into a shared upsert helper.
- Redesigned the full desktop interface (**Nova**) across both Light and Dark themes and all 7 accent palettes, adding a layered elevation token system, guaranteed dark-mode accent button contrast (`--primary-foreground`), high-contrast dual-theme SVG text cursors, soft semantic stock and movement badges, tabular numerals, a tabbed Settings modal with visual theme previews, unified filter chips, elevated `DataTable` cards, top-bar Dashboard quick actions, and crisp 1:1 SVG rendering.
- Split the monolithic Rust `inventory.rs` module into focused submodules (`inventory/{mod,db,products,catalog,movements,settings,backup,tests}.rs`) with no API changes.
- Added a partial SQLite index (`movements_empty_search`) on `movements(id) WHERE search_text = ''` to avoid full-table scans on startup once historical rows are indexed.
- Switched list services (`productsService`, `movementsService`, `suppliersService`, `categoriesService`, `ArchivedList`) to `$state.raw`, precomputed normalized product search strings, and limited the Dashboard's initial movements query to 10 items.
- Pruned unused UI icons from the category icon registry (`src/lib/icons.ts`), removed dead CSS/config/code (`input[type="number"]` rules, unreachable supplier archive branch, unused `?sort=status` parameter, redundant ESLint override), and reused `<CategoryIcon>` in `SettingsModal`.
- Unified supplier editing in `MovementDetailModal` to the inline editor, disabled "Guardar límites globales" in `SettingsModal` when unchanged, formatted counters consistently with `formatNumber`, improved `DataTable` sort button `aria-label` text in Spanish, and added `Cmd` (`metaKey`) shortcut support on macOS.

### Fixed

- Updated outdated in-app Help copy (`HelpModal` and `help-index.ts`) to match the Nova UI (top Dashboard quick actions, `Respaldos y seguridad` settings section, and `Archivados` filter toggle), and hardened `.github/workflows/release.yml` and `scripts/extract-changelog.mjs` to enforce manifest version parity, fail fast on missing changelog sections, and run frontend + Rust checks before building release artifacts.
- Hardened frontend state and services: added a monotonic request counter to `settingsService`, counted overlapping `navigationHistory.replace()` calls, added `feedbackService.dismiss()`, validated positive integer query IDs in `toMovementQuery`, switched `iconNameFor` to `Object.hasOwn`, fixed `ArchivedList` stale URL rollback and toggle-off cancellation, prevented duplicate Help/Settings/Palette modals from shortcuts, allowed `Alt + ←/→` when checkboxes have focus, and reloaded movements after `settingsService.load()` on backup restore.
- Neutralized CSV formula injection (`=`, `+`, `@`, non-numeric `-`) in `csv_escape`, blocked exports and backups from overwriting the live database or its `-wal`/`-shm`/`pre-restore-backup.db` sidecars, used unique temp suffixes, and released the `DbState` read lock before rendering/writing export files on a blocking thread.
- Replaced the hand-rolled supplier contacts JSON parser in `export/datasets.rs` with `serde_json`, fixed empty `reason` shadowing `notes` in movement exports, normalized blank `reason`/`notes` on movement creation, distinguished `stock_limit_exceeded` from `insufficient_stock`, refreshed `products.updated_at` on archive/restore, and repaired mismatched `base_presentation_id` rows during database sanitization.
- Fixed broken 2-column CSS grids in `AdminPasswordModal`, `DeleteMovementsModal`, and `SettingsModal` caused by multi-root form primitives, and added consistent modal footers with Cancel actions.
- Scoped `.field`, `.filter-grid`, and `.pagination` to the movements view to fix a global CSS collision in `EditMovementSupplierModal`, and prevented long labels in `SearchableSelect` from overlapping the clear (`×`) button.
- Keyed modal close guards by modal ID in `modalService` with an in-flight lock on `requestClose()` to eliminate guard desync during fade-out transitions and duplicate confirm dialogs; updated `Modal` focus handling to skip disabled inputs and include `<summary>` elements in the Tab trap; bound `CategoryEditor`'s saving state and draft dirty check in `SettingsModal`.
- Fixed dark-mode WCAG AA contrast on danger buttons (`--danger-bg`) and `MovementDetailModal`'s inline save button (`--primary-foreground`).
- Scoped `:global(.chevron)`, `:global(.search-icon)`, and `:global(.check-icon)` selectors in `Select` and `SearchableSelect` so `Select`'s absolute positioning no longer leaks into `SearchableSelect`.
- Fixed a Svelte 5 `$effect` dependency conflict and uncleared `setTimeout` in `SearchableSelect` that reset keyboard highlight while typing.
- Kept `DataTable` mounted during background reloads on the products and suppliers pages (displaying an "Actualizando…" indicator instead of resetting pagination and scroll).
- Fixed `save_settings_db` to upsert all settings keys (`INSERT ... ON CONFLICT DO UPDATE`), preventing failures on restored or migrated databases missing default rows.
- Fixed `ensure_positive_quantity` floating-point tolerance so valid 6-decimal quantities near the 1,000,000,000 upper bound are no longer falsely rejected.
- Allowed swapping names between existing presentations in a single `save_product` edit without triggering `UNIQUE(product_id, name_key)` collisions.
- Guarded `MovementDetailModal` with `hasUnsavedChanges` / `isBusy` during inline supplier editing, propagated `saving` busy state in `CategoryFormModal`, and prevented a false unsaved-changes prompt in `MovementFormModal` when `suppliersService` resolves after `getPresentations`.
- Replaced the nonexistent `"monitor"` category icon in `seed.sql` with `"laptop"`, added missing toolbar spacing on the suppliers page, and corrected outdated icon/count descriptions in `HelpModal`.

## [2.2.0] - 2026-10-25

This release also includes the fixes from 2.0.1 and 2.1.0, which were not published as separate GitHub releases.

### Changed

- Movement search now ignores case and accents (for example, "CAFE" finds "Café") and also matches the adjustment or cancellation reason shown in the table.
- The search boxes on the products and suppliers lists ignore accents as well, matching the behavior of the selector dropdowns.
- `SearchableSelect` dropdowns are now positioned against the viewport and open upwards when there is not enough room below, so they are no longer clipped by a modal's scrollable body.
- Updated the frontend toolchain dependencies (Lucide Svelte, Tauri CLI and Vite) and aligned the Tauri Rust crates with the corresponding npm packages (Tauri 2.12 and dialog plugin 2.8).
- Resolved a development-only `source-map-js` advisory reported by `bun audit`.

### Fixed

- Opening "Registrar entrada" from a supplier no longer shows an empty product selector when the products list had not been loaded yet, such as after starting the app directly in the suppliers view.
- Restoring a backup now closes any other open modals, preventing a stale form from saving identifiers that belong to the previous database.
- Deleting a category while the product form is open now clears the stale category selection instead of failing with a foreign-key error on save.
- Restoring a database that still has pending WAL entries now copies the `-wal` sidecar, so a manually copied `inventory.db` does not lose its most recent transactions. Stale `-journal` files are also removed (or quarantined with the damaged database).
- Renaming a supplier now reloads the products list, keeping embedded default-supplier names in sync.
- The in-app help search now ignores accents, so "configuracion" finds "Configuración".
- The help text no longer claims that `Ctrl + O` closes a form with unsaved changes; the shortcut opens or closes Settings.

## [2.1.0] - 2026-10-25

### Changed

- The "Ver todos" button on the products and suppliers lists now only clears the `id` parameter, preserving the rest of the URL (search, category, stock and archived filters) instead of navigating to a bare route.
- A movement whose assigned supplier is no longer active keeps it visible in the detail view's supplier selector, labelled with "(no disponible)", so opening the editor no longer implies the supplier would be removed.

### Fixed

- Quantity and numeric steppers no longer use `type="number"`, which silently discarded decimal commas and saved `0`; the field now keeps the typed text and validates it explicitly.
- The maximum units offered for a presentation is now rounded down, so the allowed quantity can never exceed the product's real stock.
- Batch movement deletion accepts a start and end date on the same day again; only a start date after the end date is rejected.
- The header no longer advertises a phantom forward action while the Tauri webview exposes no forward history.
- Restoring a backup now invalidates the global data version, so open archived lists in the products and suppliers pages reload instead of showing pre-restore rows.
- The products and suppliers lists now report the error and loading state of the view actually on screen, so a failure in the archived list no longer leaves a stale banner in the active list and vice versa.
- The movements page returns to the first page when the total count drops to zero, instead of staying on an empty page after deleting every matching movement.
- Clicking a low-stock product on the dashboard now opens the products page with that product selected instead of the unfiltered list.
- Redirecting to the configured default view now replaces the history entry, so the back button no longer returns to the root URL and immediately redirects again.
- Editing a movement's supplier inline now passes the current local supplier to the editor, preventing a stale `movement` prop from reverting the selection.

## [2.0.1] - 2026-10-24

### Changed

- The movement quantity field now accepts whole numbers by default. Decimal quantities remain available only when the product already works with fractions (fractional stock, presentation factor or available units), preserving the ability to withdraw an exact fractional remainder.
- Stock threshold fields and the batch-deletion count now parse their text explicitly instead of relying on `Number()` and `type="number"`, so values such as `1.000` are rejected with an explanation and an empty threshold can no longer be saved silently as `0`.
- Global stock threshold validation now matches the backend (`0 ≤ low < medium ≤ 1.000.000.000`), and the settings inputs keep their own draft state instead of writing through `$derived` values.
- The product and movement filters backed by URL parameters now use regular state that stays in sync with the address bar, so clearing a filter updates the URL instead of reappearing after a reload.

### Fixed

- Changing the movement type or reloading products/suppliers while `MovementFormModal` is open no longer resets the selected presentation to the base unit, which could silently change the meaning of the entered quantity by the presentation factor.
- Editing a product without touching anything no longer warns about unsaved changes when the supplier list resolves after the form snapshot; the default supplier is now normalized after both loads finish and before the initial snapshot is taken.
- `SettingsModal` now adopts settings that finish loading after the modal opens, while still preserving fields the user has already edited.
- Editing a movement's supplier no longer mutates the `movement` prop; the detail view updates its own local copy and survives the store replacing its objects after a reload.
- Numeric inputs now discard a stale draft when their value changes externally instead of displaying outdated text, and clearing the presentation factor shows an error instead of silently committing the minimum value.
- `ArchivedList` no longer creates an `$effect` in its constructor, uses `goto` with the non-deprecated `replace` option, preserves the URL hash, and rolls the checkbox back if navigation fails. The products and movements URL-backed filters also roll back their writable derived state when navigation fails.
- `HelpModal` selects the first visible section when the search filter hides the active one, keeping the content panel in sync with the navigation list.
- The categories store now exposes `loading` and `error`, catches load failures instead of leaking unhandled rejections, and surfaces the error in `SettingsModal`.
- Added request sequencing to the products, suppliers and categories stores so an older in-flight response can no longer overwrite a newer list.
- Normalized the movement quantity and presentation factor inputs on blur so the displayed text always matches the stored value, and explicitly rejected thousands separators such as `1.000` in whole-number mode with an explanatory message instead of silently storing `1`.
- Typed values below the minimum or without valid decimals are now rejected instead of being saved as-is.
- A product's default supplier is no longer cleared when the supplier list fails to load.
- Startup sanitization now picks a free presentation name instead of preventing the database from opening when an archived presentation is already named `Unidad` with a different factor, and product threshold validation rejects non-finite values.

## [2.0.0] - 2026-10-20

### Changed

- Preserved `-wal` and `-shm` journal files when quarantining damaged databases, using millisecond timestamps and preserving the `.db` extension (`.corrupt-<timestamp>.db`) so quarantined files are selectable from the database restoration dialog.
- Explicitly prohibited selecting the temporary safety backup (`pre-restore-backup.db`) as the restore source file to prevent self-overwriting.
- Inbound movement supplier editing now preserves the existing supplier even if it has since been archived, and catalog edits prevent modifying archived suppliers.
- Enabled fractional step and decimal input in `NumberStepper` and presentation factor fields to support precise unit measurements.
- Upgraded project dependencies, notably migrating to SvelteKit 3 (`@sveltejs/kit` v3.1, `svelte` v5.57, `vite` v8.3 with Rolldown, TypeScript 6): migrated configuration into `vite.config.js`, replaced `$lib` with native `#lib` subpath imports, updated `tsconfig.json` to extend `$app/tsconfig`, and adapted navigation and state APIs (`goto({ reset: false })`, `ReadonlyURLSearchParams`).
- Improved naming of internal components, services, functions, and variables to better describe their purpose (for example, icon and selection components, navigation utilities, and category drafts), with no functional or user interface changes.
- Renamed general threshold settings to "Límites globales de stock" in `SettingsModal`, the in-app help modal (`HelpModal`), and the user manual (`MANUAL_DE_USUARIO.md`), clarifying their role as default values inherited by products without custom thresholds.
- New presentations in `ProductFormModal` now default to a conversion factor of 10.
- Removed the outdated `--lang en` seed option and its references to a nonexistent English demo dataset from the seed script and documentation.

### Added

- Single-instance application lock via `tauri-plugin-single-instance`: prevents concurrent processes from accessing or corrupting the same SQLite database, bringing the existing application window to the foreground if a second instance is launched.
- Automatic database repair and sanitization on startup: automatically fixes legacy databases with duplicate or missing active presentations with conversion factor 1 and unsets invalid `default_supplier_id` references before enforcing unique constraints.
- Staging-phase verification for database restoration: backup files are staged and verified for consistency and integrity before closing the active database pool or touching live data.
- Option to ignore stock alerts per product: allows disabling replenishment alerts for on-demand or permanently low-stock items (`ignore_stock_alerts`), excluding them from the Dashboard low-stock panel and displaying them with the "Sin alertas" badge in the products table.
- Configurable stock thresholds per individual product: each product can optionally define its own thresholds (`stock_low_threshold` and `stock_medium_threshold`), backed by an automatic non-destructive SQLite migration on startup; if not customized, they automatically inherit the system global thresholds.
- Informative tooltips on stock status badges (`StockBadge`), indicating whether the classification is based on custom thresholds or the default global thresholds.
- Default supplier per product: products can now define an optional default supplier (`default_supplier_id`) via `SearchableSelect` in `ProductFormModal`, backed by a non-destructive automatic SQLite schema migration on startup; creating an inbound movement for the product automatically pre-selects its default supplier in `MovementFormModal` while preserving full manual editing.
- Navigation history controls: Back and Forward buttons added next to the view title in the top layout header (`Header.svelte`) with history state detection.
- `SearchableSelect` component: dedicated searchable select / combobox primitive in `src/lib/components/ui/SearchableSelect.svelte` with text filtering, accent-tolerant search, keyboard navigation and option highlighting; applied to product and supplier selections in `MovementFormModal`, categories in `ProductFormModal`, and inline supplier editing in `MovementDetailModal`.
- Edit and assign suppliers on registered movements: `update_movement_supplier` command in Rust and dedicated `EditMovementSupplierModal` accessible directly from the movements table actions as well as `MovementDetailModal` allowing users to assign, change, or clear the supplier on active inbound movements.

### Fixed

- Prevented healthy databases from being quarantined during startup by restricting `should_quarantine` strictly to genuine SQLite database corruption codes (`SQLITE_CORRUPT` and `SQLITE_NOTADB`).
- Pre-migration backups now use consistent `VACUUM INTO` snapshots (including WAL frames) prior to schema changes, and migration steps execute atomically within a transaction.
- Archiving a supplier now automatically clears `products.default_supplier_id` in a single transaction, preventing subsequent product edits and inbound movements from failing with unavailable supplier errors.
- Corrected batch movements deletion preview in `DeleteMovementsModal` to respect the configured limit in `recent` and `oldest` modes, and displayed error messages if the preview count fails instead of freezing indefinitely.
- Fixed fractional stock withdrawal locking in `MovementFormModal` and `NumberStepper`, allowing items with fractional remaining stock (e.g., 0.5) to be withdrawn and reduced to exact zero so they can be archived or deleted.
- Safeguarded `recover_previous_database` during failed restores by removing residual `-wal`/`-shm` files and verifying the file copy result before reopening the database.
- Cross-validated global stock thresholds on read in `get_settings_db`, falling back to safe defaults if manually edited with `low >= medium`.
- Prevented `SearchableSelect` from closing parent modals on `Escape`: keydown events are now stopped when the dropdown is open so `Escape` exclusively closes the select dropdown and restores focus to the trigger button.
- Preserved the selected supplier when opening the inbound movement form from a supplier and choosing the first product.
- Stopped reapplying a product's default supplier after the user clears it, and prevented saving the movement form while its presentations are loading.
- Removed duplicated keyboard handling in `SearchableSelect` so navigation keys and `Enter`/`Escape` are processed only once.
- Restored the previous database and reopened the connection when copying the backup fails during a restore.
- Cleared stale duplicate-name errors in the product and supplier forms as soon as the name is edited.

## [1.0.0] - 2026-09-16

### Added

- Movement detail view: clicking a movement in the history or in the dashboard's recent list opens a full card with type and state, product, presentation and conversion factor, quantity and its base equivalent, supplier, date, adjustment reason, complete notes and cancellation details, with actions to view the product history and to cancel the movement while it is active.
- Prettier and ESLint setup with `lint`, `format` and `format:check` scripts.
- `CI` workflow running formatting, lint, type checks, frontend build, Rust formatting, Clippy and tests on pushes to `main` and pull requests.
- Configurable movements per page (25, 50, 100 or 200) from Settings › "Movimientos por página"; the preference is saved immediately in the database and the movements view honors it.

### Changed

- Backend command errors now travel as structured `{ code, message }` values; the frontend reacts to stable codes (for example to detect duplicate names) instead of matching Spanish message text.
- Backups are written to a temporary file next to the destination and renamed only on success, so a failed backup no longer removes a previous backup file.
- Modernized the Svelte components: declaration tags (`{const}`) replace the legacy `{@const}`, clsx-style class attributes replace `class:` directives, the modal focus lifecycle uses an `{@attach}` attachment, and the archived-list URL helper uses the reactive `SvelteURL`.
- Settings thresholds, the default view, the product stock filter and the movement product filter now derive their value from the stored settings or the URL instead of being synchronized with `$effect`; the movement-form quantity is clamped with a function binding and the movements page keeps its page in derived state, so changing a filter no longer triggers an extra fetch.
- Presentation and supplier contact rows use stable keys instead of the array index.
- Right-click is now allowed inside text inputs and textareas (copy/paste), while the global context menu stays disabled everywhere else.
- Select and textarea primitives accept a `disabled` prop, and data tables accept a `rowClickable` predicate to disable row clicks per record.
- Movement pagination now uses icon buttons (first, previous, next and last page) with the page indicator showing the total number of pages, and lists 50 rows per page (up from 25).
- Supplier rows can be clicked to open the edit form, like product rows; archived rows keep their explicit actions.
- The application layout is marked `inert` while a modal is open, so the background cannot be focused or clicked.
- `cargo fmt`, `cargo clippy -- -D warnings` and `cargo test` are now the documented Rust checks.
- Project metadata (description/authors) is no longer placeholder text.
- `Intl` number and date formatters are created once instead of on every cell render, and the dashboard computes each product's stock status a single time.
- Data tables mark column headers with `scope` and `aria-sort`, use the visible column name for sort buttons and announce the row action to screen readers.
- The dashboard's cancelled marker uses the standard badge style, and the movement detail shows "unidades base" when the product no longer exists.
- The movements view counts the total with an indexed query instead of the `count(*) OVER ()` window function, which forced SQLite to materialize and sort the whole history; with 100,000 movements the page went from ~45 ms to ~0.2 ms.
- The database connection uses WAL journaling with `synchronous=NORMAL`, an in-memory temporary store and an 8 MB cache, reducing the latency of every movement write and speeding up sorts.
- The products table paginates on the client (50 rows per page) with a page footer; search, filters and sorting still apply to the whole catalog before paginating.
- The dashboard no longer loads the suppliers list twice (the layout already loads it on startup).
- Release builds enable `lto`, `codegen-units=1` and symbol stripping.

### Fixed

- Clearing the movement quantity field no longer keeps a hidden value: the field resets to `0` and saving is blocked until a valid quantity is entered.
- Movements pagination falls back to the last valid page after movements are deleted or a backup with fewer records is restored.
- Category edits and deletions refresh the products list, and the products filter drops a category that no longer exists.
- Changing the administrator password closes the modal after a successful update.
- Saving the default view reports failures, reverts the select to the stored value and no longer depends on event listener ordering; backup dialogs also report errors instead of failing silently.
- Movement pagination reports the real total when the requested page is out of range instead of zero.
- Saving settings verifies that the stored rows were updated instead of reporting success silently.
- Archiving a product with stock and archiving/restoring a missing record now return distinct, clearer errors.
- The stock preview panel in the movement form uses its shared `stock-preview` style again.
- Modal autofocus moved to the first field in the modal body instead of the header close button.
- Clicking a row in the archived products list no longer restores the product; restoring now requires the explicit "Restaurar" action.
- The batch-deletion modal no longer treats a numerically unchanged count as an unsaved change.
- The user manual and the in-app help now list the real database path per operating system (under the application identifier) instead of outdated locations.
- Backups can no longer overwrite the database in use: the destination is compared against the live file before writing.
- Updating a supplier or category whose id no longer exists now fails with `not_found` instead of silently inserting a record with that id.
- Backup validation now checks required columns, `PRAGMA integrity_check` and `PRAGMA foreign_key_check`; a restore whose data has broken references rolls back to the previous database.
- Legacy databases are migrated with foreign keys disabled, a `pre-migrate` safety copy and a post-migration `foreign_key_check`.
- The movements page index is clamped so an absurd page number cannot overflow the query offset.
- If the database cannot be opened, it is moved aside as `inventory.db.corrupt-<timestamp>`, the app starts with a fresh database and notifies the user.
- Duplicate-name errors are mapped from the expected entity at each call site instead of parsing SQLite message text.
- Saving stock thresholds is blocked by its button state and reports failures through the standard feedback instead of throwing an unhandled error.
- A failed settings load at startup is reported without leaving the default-view redirect pending.
- The user manual and the in-app help again describe the configurable page size and the icon pagination controls (they had regressed to 25 rows and text buttons).
- Programmatic modal closes (`closeAll` or by id) now resolve any pending `confirm()` promise with `false` instead of leaving its `await` hanging forever, and `closeAll` also clears the close-guard stack.
- The window no longer freezes after a few minutes of use when it is covered or backgrounded: Windows WebView2 disables native window occlusion detection, occluded-window backgrounding and renderer backgrounding, which could unload the web view while it was idle.
- First launch on Linux no longer crashes with `unable to open database file` (code 14): the database directory is now created if missing and a missing file is not treated as corruption to be quarantined.

### Removed

- Dead code flagged by the new linting: unused icon and type imports, the unused `Product.presentations` field, an inert CSS class and an unused table prop.
- Unused payload fields (`Product.created_at`, `updated_at`, `base_presentation_id`, `Presentation.product_id`), the `products_category` index, the unused `--shadow` CSS variable and lint-flagged unused exports; `productsService.load` no longer accepts an unused argument.
- Unused `tauri-plugin-opener` dependency, plugin registration and capability.
- Leftover `protocol-asset` feature, asset protocol scope and CSP entries from the removed image feature.
- Unused `core:path:default` capability and unused `--stock-low`/`--stock-medium`/`--stock-high` CSS variables.

## [0.12.0] - 2026-09-15

### Added

- Permanent deletion of archived suppliers from the "Archivados" view; their movements keep the supplier name snapshot with a "Proveedor eliminado" badge.
- Batch movement deletion now supports date criteria: from a date onward, up to a date (backwards) or between two dates, alongside the existing most-recent/most-oldest count modes.
- Live preview in the batch-deletion modal showing how many movements match the selected filter before deleting, with the button disabled when there are none.
- The current application version is shown at the end of the Settings modal, read dynamically from the executable.
- Confirmation dialog when closing a modal with unsaved changes (overlay click, X, Escape, Cancel/Back or `Ctrl + O`).

### Changed

- Permanent deletion of products and suppliers now requires the administration password, the same one that protects batch movement deletion, and shows an inline error when it is wrong.
- Movement type badges (Entrada / Salida) now share a uniform minimum width in tables and the dashboard.
- In the products and suppliers tables, the archive action now uses an archive icon instead of a trash can, and the restore action in the archived views is now an undo icon button instead of a text button.
- The archived views of products and suppliers now show a dedicated empty-state message ("No hay productos/proveedores archivados") instead of the regular empty-list message.
- The "Anular movimiento" action in the movements view now uses an undo icon instead of a trash can.
- The "Eliminar movimientos" batch-deletion button moved from Settings › Advanced to the bottom of the movements view (next to the pagination controls).
- The administration password that protects movement deletion can now only be changed from Settings › Advanced via the new "Cambiar contraseña de administrador" button, and it was removed from the delete-movements modal.
- Closing modals is now centralized through a close guard in `modal.service`, so every close path (buttons, keys and shortcuts) respects in-progress operations and unsaved changes.

### Fixed

- Batch movement deletion now performs a single transactional statement instead of deleting rows one by one.

## [0.11.0] - 2026-09-14

### Added

- Permanent deletion of archived products from the "Archivados" view; their movements are preserved and marked as "Producto eliminado", and existing databases migrate automatically to allow it.
- Batch movement deletion from Settings › Advanced, choosing between the N most recent or the N oldest movements. The operation requires a password stored in the database (initially `admin`), which can be changed from the same modal by entering the current password and the new one twice.
- "Sin categoría" option in the product category filter to list only products without a category.
- Quick "−" action in the product table to register an outbound movement with the product preselected.
- Quick "+" action in the supplier table to register an inbound movement with the supplier preselected.
- Centralized keyboard shortcuts in `keybindings.service` (`F1` help, `Ctrl+O` settings, `Ctrl+T` light/dark toggle, `Ctrl+1-4` view navigation), documented in the help modal and user manual.
- Category icons in each row of the dashboard low-stock panel.

### Changed

- Settings moved from the header to the sidebar footer as an "Ajustes" button next to "Ayuda"; the header now only keeps the theme toggle, and the help modal and user manual were updated accordingly.
- Renamed the "Franjas de stock" / "Umbral" wording to "Límites de stock" across the interface, help modal, error messages and user manual.
- The movement form now asks for product, presentation and quantity before type and inventory adjustment.
- Product row actions: the history button is labeled "Ver movimientos", and the blocked archive tooltip now reads "Eliminar producto (el stock debe ser 0)".
- Missing tooltips added to the remaining icon-only action buttons (supplier, movement, category and product-presentation rows).
- Settings modal sections are separated by dividers instead of uniform spacing.
- Application icon replaced with the new box icon (executable, installers and favicon), and the old clean-icon assets were removed.
- Sidebar brand now shows the box icon in the accent color with a transparent background and reads "Inventario", and the visible product name changed to "Gestor de Inventario" (window title, document title, header, help modal and backup error). The bundle product name is unchanged.
- Dashboard low-stock and recent-movements panels now show up to 10 items instead of 5.
- Movements of permanently deleted products are preserved: the history keeps the product name snapshot and shows a "Producto eliminado" badge, no longer links back to the product, and cancelling them does not affect stock. Existing databases migrate automatically on startup.

### Fixed

- The "Archivados" checkbox in the products and suppliers views now actually filters and syncs with the `?archived=1` URL parameter.
- The global right-click context menu is disabled again, after the handler was lost in an earlier layout refactor.

## [0.10.0] - 2026-09-14

### Removed

- The responsible persons feature: catalog and default responsible, the required "Responsable" field in stock movements, the responsible column and filter in the movements view, the archived-responsibles section in settings, the inline creation from the movement form, and the `list_persons` command. Existing databases are migrated on startup: `movements` is rebuilt without `responsible_person_id`/`person_name` and the `responsible_persons` table is dropped.

### Changed

- User manual, in-app help, README and tests updated to reflect the removal.

## [0.9.0] - 2026-09-13

### Added

- Dashboard as the default landing view, with summary cards (products, low/out-of-stock, movements, suppliers), a low-stock panel sorted from out to low, recent movements including the responsible person, and quick actions to create products, movements and suppliers.
- Reusable sortable data table (TanStack Table) with global search and sortable columns, applied to the product, movement and supplier lists.
- Movement filters by type (in/out), product, supplier, responsible person, date range and status (active/cancelled), with database pagination (25 rows per page).
- Category management with color and Lucide icon selection; products now inherit the icon of their category.
- Auditable movement cancellation: the original record is kept, a mandatory reason is stored and stock is reversed atomically.
- Inventory adjustments (movements marked as "adjustment") that require a reason.
- Archive and restore for products, suppliers and responsible persons without losing history; archived records can be listed and restored, and their names stay reserved.
- Multiple contact lines per supplier.
- Duplicate-name hints in the product and supplier forms.
- Configurable default view (dashboard, products, movements or suppliers).
- Custom number stepper with bounded buttons and quick minimum/maximum values for quantity fields.
- Opt-in demo data through `bun run seed`, which creates the schema when needed, refuses to alter a database that already contains inventory data and accepts a custom `--db` path.
- Toast notifications for successful database operations and unhandled errors.
- Database backup and restore from a new "Advanced" section in the settings modal, with an automatic safety copy before restoring.
- User manual (`MANUAL_DE_USUARIO.md`) covering installation, features and workflows, linked from the README.
- Interactive in-app user guide modal (`HelpModal.svelte`), opened with the F1 key or the help button at the bottom of the sidebar.
- Rust test suite covering normalized duplicates, rollback, invalid references and quantities, simultaneous withdrawals, cancellation, historical snapshots, archiving, default responsible persons, decimal stock and repeated initialization.
- Rust read commands (`list_products`, `list_presentations`, `list_suppliers`, `list_categories`, `list_persons`, `page_movements`, `get_settings`, `find_duplicate`) so every query runs through the same SQLx pool as the writes.
- Tests for the read commands covering joined catalog data, literal search escaping, filters, pagination totals, duplicate lookup and settings fallbacks.

### Changed

- All database access runs through validated Rust commands inside SQLite transactions with foreign keys enabled; the webview no longer opens its own database connection.
- Replaced versioned SQL migrations with idempotent initialization from `schema.sql`, using a fresh `inventory.db` (the old `app.db` is neither migrated nor copied).
- Names are normalized (Unicode NFC, lowercase, collapsed whitespace) and unique for products, suppliers, categories and presentations (within their product).
- Numeric rules: quantities, factors and stock support up to six decimal places with a maximum of 1,000,000,000, and stock can never become negative.
- Historical integrity: base presentations and conversion factors used by movements become immutable, products must have zero stock before archiving, and movements keep snapshots of names and factors.
- Modals use smooth fade transitions and confirmation dialogs are themed Svelte dialogs instead of native ones.
- Impossible actions are disabled with live validation (overselling, archiving products with stock, empty or duplicate fields, etc.).
- Number inputs step by whole units; default spinner styling was replaced by the custom stepper.
- Routes restructured: the dashboard lives at `/`, products moved to `/products`, and navigation was updated accordingly.
- Default preferences are light theme, blue accent and dashboard view when nothing is stored.
- Custom product and supplier images were replaced by Lucide icons and category-based product icons across the interface.
- The product list and dashboard share stock-based sorting, and movement listings show the responsible person.
- The global right-click context menu and browser autocomplete suggestions are disabled.
- Demo data is now opt-in instead of being seeded automatically on startup.
- The sidebar is narrower (196px, 168px on small windows) to save horizontal space.
- Data tables show an "Acciones" header in the actions column and align headers with their column content, with centered columns where appropriate.
- The product list shows the category icon next to the category name (the separate icon column was removed) and truncates long text with ellipsis.
- Database access consolidated on a single SQLx connection pool: the Tauri SQL plugin and its frontend connection are gone.
- Movement and product searches escape `LIKE` wildcards (`%`, `_`) so text matches literally, and pagination resolves the total with `count(*) OVER ()` in one query.
- Duplicate-name lookup now runs in Rust and reuses the same normalization applied on insert.
- The `invoke` helper takes an optional success message instead of hardcoding toast text per command.
- `DataTable` is typed with Svelte generics and TanStack `columnMeta`, and the movements filter options come from the shared stores.
- Archived lists share a new `ArchivedList` helper that protects against stale responses.
- The help modal search box now filters the section list.

### Removed

- Products grid view and all related code (only the list view remains).
- Product "code" field from the interface and the database; the autoincremental id is the only identifier.
- Custom product/supplier images (URL or local file), the image utilities and the generic icon wrapper component.
- Versioned database migrations.
- `@tauri-apps/plugin-sql` dependency, its `sql:default`/`sql:allow-select` capabilities and its preload configuration.
- Unused `serde_json` dependency and the redundant write-lock query previously used to serialize transactions.

### Fixed

- Startup panic `migration 3 was previously applied but has been modified`.
- Error toast close button wrapping onto a new line.
- Category filter alignment in the product toolbar, and layout of supplier and stock-threshold inputs.
- Number inputs incrementing by large decimal values.
- Seed data inconsistencies and minor UI spacing issues.
- `DataTable` called `getVisibleLeafColumns()` without the column visibility feature enabled, which would have thrown when rendering an empty table.
- The help modal search box accepted input but never filtered anything.
- Duplicate hints could drift from the backend normalization because the name key was recomputed in the frontend.
- The demo seed test expectations (26 products, 52 movements) now match the seeded data.

### Security

- Content Security Policy enabled (previously disabled) with a dedicated development variant for Vite HMR.
- Removed SQL plugin capabilities so the webview can no longer run SQL on its own.

## [0.1.0] - 2026-08-26

### Added

- Inventory manager with products, categories and flexible presentations (units of measure with conversion factors).
- Stock movements (in/out) that adjust product stock, with suppliers and responsible persons.
- Product list and grid views with search and category filtering.
- Stock status classification (out/low/medium/high) with configurable thresholds.
- Light and dark theme, persisted in local storage.
- Accent color selection with predefined palettes.
- SQLite persistence via the Tauri SQL plugin with automatic migrations.
- Settings modal for stock thresholds and responsible persons.
- Supplier management view.
- Product images from URL or local file (copied to the app data directory).
- Custom application icon on the executable and in the interface.
- GitHub Actions release workflow: `.deb`/`.rpm` for Linux, NSIS installer and portable binary for Windows.
