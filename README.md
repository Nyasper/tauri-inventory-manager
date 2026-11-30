# Inventory Manager

Desktop stock/inventory manager built with [Tauri 2](https://tauri.app) and [Svelte 5](https://svelte.dev) (SvelteKit + runes).

Para consultar la documentación completa de uso y todas las características en español, consulta el [Manual de Usuario](MANUAL_DE_USUARIO.md).

## Features

- Products with categories and flexible presentations (units of measure with conversion factors).
- Stock movements (in/out) that adjust product stock, with suppliers.
- Sortable, filterable tables with accent-insensitive search, clearable inputs (`×` / `Escape`) and category/archived filters.
- Accent-insensitive search across products, suppliers and movements, including adjustment and cancellation reasons, plus archived product/supplier filters in movements.
- Unified CSV (UTF-8 BOM for Excel) and paginated landscape A4 PDF export across products, suppliers and filtered movements via a compact `Exportar` menu.
- Daily automatic database backups with configurable retention/rotation and one-click restore from Settings, alongside manual backup and verified restore.
- Keyboard productivity: global command palette (`Ctrl+K` / `Cmd+K`), contextual new-record shortcut (`Ctrl+N` / `Cmd+N`), cross-platform back/forward history navigation (`Alt+←/→` on Windows/Linux, `⌘+←/→` on macOS) with modal protection, Enter-key form submission, and full-text search in the in-app help manual.
- Stock status (out/low/medium/high) with configurable thresholds.
- Light/dark theme persisted in local storage.
- SQLite persistence with validated Rust commands and read-only frontend queries.
- Unique normalized product, supplier, category and presentation names.
- Archive/restore products and suppliers without losing history.
- Multiple contact lines per supplier.
- Auditable movement cancellation and inventory adjustments with mandatory reasons.
- Movement filters and database pagination (25, 50, 100 or 200 rows per page, 50 by default).
- Movement detail view from the history and the dashboard, with full notes, adjustment reasons and cancellation audit data.

## Development

```bash
bun install
bun run tauri dev
```

## Checks

```bash
bun run check      # svelte-check (types + runes)
bun run lint       # ESLint
bun run format:check
cargo fmt --check --manifest-path src-tauri/Cargo.toml
cargo clippy --all-targets --manifest-path src-tauri/Cargo.toml -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
bun run build
```

The same checks run in the `CI` workflow on every push to `main` and on pull requests.

## Release

Pushing a `v*` tag triggers the Release workflow, which builds and publishes:

- Linux: `.deb`, `.rpm` and portable `.AppImage`.
- Windows: NSIS installer and portable executable.
- macOS: universal `.dmg` (Intel + Apple Silicon).

Release notes are extracted from `CHANGELOG.md`. The workflow creates a draft
release; review the generated artifacts and publish it from the GitHub UI or
with `gh release edit <tag> --draft=false`.

Before tagging, push `main` and wait for CI to pass. Then create an annotated
tag on the final commit and push only that tag:

```bash
git tag -a vX.Y -m "Release vX.Y"
git push origin vX.Y
```

## Database and inventory rules

The application uses **inventory.db** in Tauri's application configuration directory. It does not read or migrate data from the old test **app.db**. A new installation starts without products or movements; upgrades apply schema migrations automatically and keep an `inventory.db.pre-migrate` copy before altering an existing database. Daily automatic backups are stored in a `backups/` subfolder with configurable rotation (7 by default), and manual backups can be created on demand from Settings.

Demo data is opt-in. Close the application and run `bun run seed` to populate the normal local database. The command creates the schema when needed, refuses to alter a database that already contains inventory data, and prints the exact database path. For isolated development or testing, use `bun run seed -- --db ./path/to/inventory.db`.

All writes go through Rust commands and SQLite transactions with foreign keys enabled. Names are normalized with Unicode NFC, lowercase and collapsed whitespace. For uniqueness, accents and ñ remain significant (`Café` and `Cafe` are different names); text searches, however, ignore case and accents (`cafe` finds `Café`). Names reserved by archived records cannot be reused; restore the existing record instead. Categories and presentation names are also unique (presentations within their product).

Each product has exactly one base presentation with factor 1. Editing preserves presentation IDs. Used conversion factors and the base presentation cannot change after movements exist. Retired presentations remain available to the historical records. Movement snapshots preserve names and factors at the time of registration.

Stock cannot become negative. Quantities, factors and resulting base quantities support up to six decimal places, with a maximum of 1,000,000,000. In the movement form the quantity field only accepts whole numbers unless the product already uses fractional stock or presentation factors, and thousands separators (such as `1.000`) are rejected instead of being read as decimals. Stock updates round to six decimal places to avoid floating-point residue. A product must have zero stock before archiving. Inventory adjustments require a reason. Cancellation retains the original movement, records a reason and reverses stock atomically; it is rejected if the reversal would make stock negative or the product is archived.

The Rust tests cover normalized duplicates, rollback, invalid references and quantities, simultaneous withdrawals, cancellation, historical snapshots, archiving, legacy database migrations, in-place search-index upgrades, backup/WAL restoration, decimal stock and repeated initialization. UI validation is checked with Svelte Check and the production build.
