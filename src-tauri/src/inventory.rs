use serde::{Deserialize, Serialize};
use sqlx::{
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
    Connection, Pool, QueryBuilder, Row, Sqlite, SqliteConnection,
};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tauri::{async_runtime::RwLock, AppHandle, Manager, State};
use unicode_normalization::UnicodeNormalization;

use crate::queries::{MAX_PAGE_SIZE, MIN_PAGE_SIZE};

type Db = Pool<Sqlite>;
const SCHEMA: &str = include_str!("schema.sql");

/// Error serializable de los comandos: el frontend recibe `{ code, message }`
/// y decide con el código, sin depender del texto en español.
#[derive(Debug, Serialize)]
pub struct CommandError {
    pub code: &'static str,
    pub message: String,
}

impl CommandError {
    pub(crate) fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

/// Pool de conexiones conmutable: permite cerrarlo y reabrirlo al restaurar
/// la base de datos desde un archivo de respaldo.
pub struct DbState(RwLock<Db>);

impl DbState {
    pub fn new(pool: Db) -> Self {
        Self(RwLock::new(pool))
    }

    /// Acceso al pool compartido. Se usa un `RwLock` para poder cerrar y
    /// reabrir la conexión al restaurar la base de datos.
    pub(crate) fn pool(&self) -> &RwLock<Db> {
        &self.0
    }
}

pub async fn connect(path: &Path) -> Result<Db, sqlx::Error> {
    // `create_if_missing` crea el archivo pero no los directorios padres.
    // En instalaciones limpias (Fedora RPM, `~/.config/...` inexistente)
    // esto provoca `code:14 unable to open database file`.
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            std::fs::create_dir_all(parent).map_err(sqlx::Error::Io)?;
        }
    }
    // Una única conexión serializa todas las transacciones, por lo que las
    // lecturas y escrituras de stock (leer-y-luego-actualizar) no pueden
    // intercalarse entre comandos concurrentes.
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            SqliteConnectOptions::new()
                .filename(path)
                .create_if_missing(true)
                .foreign_keys(true)
                .busy_timeout(Duration::from_secs(10))
                // WAL con sincronización NORMAL reduce la latencia de cada
                // registro (un fsync por checkpoint en lugar de dos por
                // transacción) manteniendo la durabilidad ante cierres
                // ordenados. temp_store y cache_size aceleran ordenaciones
                // y páginas repetidas.
                .journal_mode(SqliteJournalMode::Wal)
                .synchronous(SqliteSynchronous::Normal)
                // temp_store = 2 (MEMORY) y 8 MB de caché.
                .pragma("temp_store", "2")
                .pragma("cache_size", "-8000"),
        )
        .await?;
    if let Err(error) = initialize(&pool, path).await {
        // Cierra el pool para liberar el archivo (imprescindible en Windows
        // antes de apartar una base dañada).
        pool.close().await;
        return Err(error);
    }
    Ok(pool)
}

const BASE_PRESENTATION_CONSTRAINTS: &str = r#"
CREATE UNIQUE INDEX IF NOT EXISTS one_active_base ON presentations(product_id) WHERE factor=1 AND archived=0;
CREATE TRIGGER IF NOT EXISTS validate_product_base BEFORE UPDATE OF base_presentation_id ON products
WHEN NOT EXISTS(SELECT 1 FROM presentations WHERE id=NEW.base_presentation_id AND product_id=NEW.id AND factor=1 AND archived=0)
BEGIN SELECT RAISE(ABORT,'La presentación base debe estar activa y tener factor 1'); END;
"#;

/// Aplica el esquema y las migraciones necesarias sobre el pool.
async fn initialize(pool: &Db, path: &Path) -> Result<(), sqlx::Error> {
    sqlx::raw_sql(SCHEMA).execute(pool).await?;
    let legacy = inspect_legacy_schema(pool).await?;
    if legacy.needs_migration() {
        // Copia previa a migrar con VACUUM INTO para capturar también transacciones del WAL.
        if path.exists() {
            let safety = with_suffix(path, ".pre-migrate");
            let _ = std::fs::remove_file(&safety);
            if let Err(e) = sqlx::query("VACUUM INTO ?")
                .bind(safety.to_string_lossy().as_ref())
                .execute(pool)
                .await
            {
                eprintln!("Pre-migration backup error: {e}");
            }
        }
        // El rebuild de tablas de SQLite exige desactivar las claves foráneas
        // fuera de cualquier transacción y comprobarlas al terminar.
        sqlx::query("PRAGMA foreign_keys=OFF").execute(pool).await?;
        migrate_legacy_schema(pool, &legacy).await?;
        sqlx::query("PRAGMA foreign_keys=ON").execute(pool).await?;
        let violations = sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(pool)
            .await?
            .len();
        if violations > 0 {
            return Err(sqlx::Error::Configuration(
                format!("La migración dejó {violations} violaciones de claves foráneas.").into(),
            ));
        }
    }

    // Índice parcial sobre movimientos pendientes de indexar: vacío en bases ya
    // saneadas (coste ~0) y evita un escaneo completo de `movements` en cada arranque.
    sqlx::query(
        "CREATE INDEX IF NOT EXISTS movements_empty_search ON movements(id) WHERE search_text = ''",
    )
    .execute(pool)
    .await?;
    sanitize_database_state(pool).await?;
    sqlx::raw_sql(BASE_PRESENTATION_CONSTRAINTS)
        .execute(pool)
        .await?;
    Ok(())
}

const MOVEMENTS_TABLE: &str = r#"
CREATE TABLE movements_new (
 id INTEGER PRIMARY KEY, product_id INTEGER REFERENCES products(id) ON DELETE SET NULL,
 type TEXT NOT NULL CHECK(type IN ('in','out')),
 quantity REAL NOT NULL CHECK(quantity>0 AND quantity<=1000000000), presentation_id INTEGER,
 presentation_name TEXT NOT NULL, product_name TEXT NOT NULL,
 factor REAL NOT NULL CHECK(factor>0 AND factor<=1000000000),
 base_quantity REAL NOT NULL CHECK(base_quantity>0 AND base_quantity<=1000000000),
 supplier_id INTEGER REFERENCES suppliers(id) ON DELETE SET NULL, supplier_name TEXT,
 notes TEXT, reason TEXT, kind TEXT NOT NULL DEFAULT 'regular' CHECK(kind IN ('regular','adjustment')),
 created_at TEXT NOT NULL DEFAULT (datetime('now')), cancelled_at TEXT, cancellation_reason TEXT,
 search_text TEXT NOT NULL DEFAULT '',
 FOREIGN KEY(product_id,presentation_id) REFERENCES presentations(product_id,id) ON DELETE SET NULL,
 CHECK(type='in' OR supplier_id IS NULL),
 CHECK(kind='regular' OR (reason IS NOT NULL AND length(trim(reason))>0)),
 CHECK((cancelled_at IS NULL AND cancellation_reason IS NULL) OR
       (cancelled_at IS NOT NULL AND cancellation_reason IS NOT NULL AND length(trim(cancellation_reason))>0))
)"#;

const MOVEMENTS_COLUMNS: &str = "id,product_id,type,quantity,presentation_id,presentation_name,product_name,factor,base_quantity,supplier_id,supplier_name,notes,reason,kind,created_at,cancelled_at,cancellation_reason";

/// Estado del esquema heredado que determina si hace falta reconstruir
/// `movements` o eliminar el catálogo de responsables.
#[derive(Default)]
struct LegacySchema {
    person_columns: bool,
    persons_table: bool,
    product_required: bool,
    supplier_set_null: bool,
    missing_default_supplier: bool,
    missing_stock_thresholds: bool,
    missing_ignore_stock_alerts: bool,
    missing_search_text: bool,
}

impl LegacySchema {
    fn needs_migration(&self) -> bool {
        self.person_columns
            || self.persons_table
            || self.product_required
            || !self.supplier_set_null
            || self.missing_default_supplier
            || self.missing_stock_thresholds
            || self.missing_ignore_stock_alerts
            || self.missing_search_text
    }
}

async fn inspect_legacy_schema(db: &Db) -> Result<LegacySchema, sqlx::Error> {
    let columns = sqlx::query("PRAGMA table_info(movements)")
        .fetch_all(db)
        .await?;
    let person_columns = columns.iter().any(|row| {
        matches!(
            row.get::<String, _>("name").as_str(),
            "responsible_person_id" | "person_name"
        )
    });
    let product_required = columns.iter().any(|row| {
        row.get::<String, _>("name") == "product_id" && row.get::<i64, _>("notnull") == 1
    });
    let persons_table: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='responsible_persons')",
    )
    .fetch_one(db)
    .await?;
    let keys = sqlx::query("PRAGMA foreign_key_list(movements)")
        .fetch_all(db)
        .await?;
    let supplier_set_null = keys.iter().any(|row| {
        row.get::<String, _>("from") == "supplier_id"
            && row.get::<String, _>("on_delete") == "SET NULL"
    });
    let prod_columns = sqlx::query("PRAGMA table_info(products)")
        .fetch_all(db)
        .await?;
    let missing_default_supplier = !prod_columns
        .iter()
        .any(|row| row.get::<String, _>("name") == "default_supplier_id");
    let missing_stock_thresholds = !prod_columns
        .iter()
        .any(|row| row.get::<String, _>("name") == "stock_low_threshold");
    let missing_ignore_stock_alerts = !prod_columns
        .iter()
        .any(|row| row.get::<String, _>("name") == "ignore_stock_alerts");
    let missing_search_text = !columns
        .iter()
        .any(|row| row.get::<String, _>("name") == "search_text");
    Ok(LegacySchema {
        person_columns,
        persons_table,
        product_required,
        supplier_set_null,
        missing_default_supplier,
        missing_stock_thresholds,
        missing_ignore_stock_alerts,
        missing_search_text,
    })
}

/// Reconstruye `movements` (responsables, producto/proveedor opcionales) y
/// elimina el catálogo de responsables dentro de una transacción atómica.
/// Debe ejecutarse con las claves foráneas desactivadas.
async fn migrate_legacy_schema(db: &Db, legacy: &LegacySchema) -> Result<(), sqlx::Error> {
    let mut tx = db.begin().await?;
    let rebuild_movements =
        legacy.person_columns || legacy.product_required || !legacy.supplier_set_null;
    if rebuild_movements {
        sqlx::query(MOVEMENTS_TABLE).execute(&mut *tx).await?;
        sqlx::query(&format!(
            "INSERT INTO movements_new ({MOVEMENTS_COLUMNS}) SELECT {MOVEMENTS_COLUMNS} FROM movements"
        ))
        .execute(&mut *tx)
        .await?;
        sqlx::query("DROP TABLE movements")
            .execute(&mut *tx)
            .await?;
        sqlx::query("ALTER TABLE movements_new RENAME TO movements")
            .execute(&mut *tx)
            .await?;
        for index in [
            "CREATE INDEX IF NOT EXISTS movements_date ON movements(created_at DESC,id DESC)",
            "CREATE INDEX IF NOT EXISTS movements_product ON movements(product_id,created_at DESC)",
            "CREATE INDEX IF NOT EXISTS movements_supplier ON movements(supplier_id)",
            "CREATE INDEX IF NOT EXISTS movements_empty_search ON movements(id) WHERE search_text = ''",
        ] {
            sqlx::query(index).execute(&mut *tx).await?;
        }
    }
    if legacy.persons_table {
        sqlx::query("DROP TABLE IF EXISTS responsible_persons")
            .execute(&mut *tx)
            .await?;
    }
    if legacy.missing_default_supplier {
        sqlx::query("ALTER TABLE products ADD COLUMN default_supplier_id INTEGER REFERENCES suppliers(id) ON DELETE SET NULL")
            .execute(&mut *tx)
            .await?;
    }
    if legacy.missing_stock_thresholds {
        sqlx::query("ALTER TABLE products ADD COLUMN stock_low_threshold REAL")
            .execute(&mut *tx)
            .await?;
        sqlx::query("ALTER TABLE products ADD COLUMN stock_medium_threshold REAL")
            .execute(&mut *tx)
            .await?;
    }
    if legacy.missing_ignore_stock_alerts {
        sqlx::query(
            "ALTER TABLE products ADD COLUMN ignore_stock_alerts INTEGER NOT NULL DEFAULT 0",
        )
        .execute(&mut *tx)
        .await?;
    }
    // La tabla reconstruida ya incluye search_text; solo hace falta añadirlo
    // cuando se migra una base cuya tabla movements se conserva.
    if legacy.missing_search_text && !rebuild_movements {
        sqlx::query("ALTER TABLE movements ADD COLUMN search_text TEXT NOT NULL DEFAULT ''")
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Sanea inconsistencias históricas o de bases restauradas (proveedores por defecto
/// archivados, presentaciones base duplicadas o ausentes) antes de imponer índices únicos.
async fn sanitize_database_state(db: &Db) -> Result<(), sqlx::Error> {
    let mut tx = db.begin().await?;

    // 1. Limpiar default_supplier_id que apunten a proveedores inexistentes o archivados
    sqlx::query(
        "UPDATE products SET default_supplier_id = NULL
         WHERE default_supplier_id IS NOT NULL
           AND default_supplier_id NOT IN (SELECT id FROM suppliers WHERE archived = 0)",
    )
    .execute(&mut *tx)
    .await?;

    // 2. Corregir productos con múltiples presentaciones activas con factor = 1
    let duplicate_products: Vec<i64> = sqlx::query_scalar(
        "SELECT product_id FROM presentations WHERE factor = 1 AND archived = 0
         GROUP BY product_id HAVING count(*) > 1",
    )
    .fetch_all(&mut *tx)
    .await?;

    for pid in duplicate_products {
        let base_id: Option<i64> =
            sqlx::query_scalar("SELECT base_presentation_id FROM products WHERE id = ?")
                .bind(pid)
                .fetch_optional(&mut *tx)
                .await?;

        let pres_ids: Vec<i64> = sqlx::query_scalar(
            "SELECT id FROM presentations WHERE product_id = ? AND factor = 1 AND archived = 0 ORDER BY id ASC",
        )
        .bind(pid)
        .fetch_all(&mut *tx)
        .await?;

        let keep_id = match base_id {
            Some(bid) if pres_ids.contains(&bid) => bid,
            _ => pres_ids[0],
        };

        for id in pres_ids {
            if id != keep_id {
                sqlx::query("UPDATE presentations SET archived = 1 WHERE id = ?")
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
            }
        }

        sqlx::query("UPDATE products SET base_presentation_id = ? WHERE id = ?")
            .bind(keep_id)
            .bind(pid)
            .execute(&mut *tx)
            .await?;
    }

    // 3. Corregir productos sin ninguna presentación activa con factor = 1
    let missing_base_products: Vec<i64> = sqlx::query_scalar(
        "SELECT id FROM products p
         WHERE NOT EXISTS (
             SELECT 1 FROM presentations pr WHERE pr.product_id = p.id AND pr.factor = 1 AND pr.archived = 0
         )",
    )
    .fetch_all(&mut *tx)
    .await?;

    for pid in missing_base_products {
        let archived_base: Option<i64> = sqlx::query_scalar(
            "SELECT id FROM presentations WHERE product_id = ? AND factor = 1 ORDER BY id ASC LIMIT 1",
        )
        .bind(pid)
        .fetch_optional(&mut *tx)
        .await?;

        let base_id = if let Some(ab_id) = archived_base {
            sqlx::query("UPDATE presentations SET archived = 0 WHERE id = ?")
                .bind(ab_id)
                .execute(&mut *tx)
                .await?;
            ab_id
        } else {
            // Puede existir una presentación llamada «Unidad» con otro factor
            // (por ejemplo, tras editar una base a mano). El nombre debe ser
            // único por producto, así que se busca un sufijo libre en vez de
            // provocar un error de unicidad que impediría abrir la base.
            let mut suffix = 1u32;
            loop {
                let name = if suffix == 1 {
                    "Unidad".to_string()
                } else {
                    format!("Unidad {suffix}")
                };
                let key = name.to_lowercase();
                let exists: i64 = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT 1 FROM presentations WHERE product_id = ? AND name_key = ?)",
                )
                .bind(pid)
                .bind(&key)
                .fetch_one(&mut *tx)
                .await?;
                if exists == 0 {
                    let inserted = sqlx::query(
                        "INSERT INTO presentations(product_id, name, name_key, factor, archived) VALUES(?, ?, ?, 1.0, 0)",
                    )
                    .bind(pid)
                    .bind(&name)
                    .bind(&key)
                    .execute(&mut *tx)
                    .await?
                    .last_insert_rowid();
                    break inserted;
                }
                suffix += 1;
            }
        };

        sqlx::query("UPDATE products SET base_presentation_id = ? WHERE id = ?")
            .bind(base_id)
            .bind(pid)
            .execute(&mut *tx)
            .await?;
    }

    // 4. Rellenar el texto normalizado de búsqueda de los movimientos históricos
    // (bases migradas o respaldos anteriores a esta columna).
    let mut last_id = 0;
    loop {
        let rows = sqlx::query(
            "SELECT id, product_name, supplier_name, notes, reason, cancellation_reason
             FROM movements
             WHERE search_text = '' AND id > ?
             ORDER BY id
             LIMIT 500",
        )
        .bind(last_id)
        .fetch_all(&mut *tx)
        .await?;
        let Some(last) = rows.last() else { break };
        last_id = last.get::<i64, _>("id");
        for row in rows {
            let id: i64 = row.get("id");
            let search_text = movement_search_text(
                &row.get::<String, _>("product_name"),
                row.get::<Option<String>, _>("supplier_name").as_deref(),
                row.get::<Option<String>, _>("notes").as_deref(),
                row.get::<Option<String>, _>("reason").as_deref(),
                row.get::<Option<String>, _>("cancellation_reason")
                    .as_deref(),
            );
            sqlx::query("UPDATE movements SET search_text = ? WHERE id = ?")
                .bind(search_text)
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
    }

    tx.commit().await?;
    Ok(())
}

/// Loads the same SQL used by `bun run seed` so its integrity is covered by Rust tests.
#[cfg(test)]
async fn seed_demo_data(db: &Db) -> Result<(), sqlx::Error> {
    let mut tx = db.begin().await?;
    let product_count: i64 = sqlx::query_scalar("SELECT count(*) FROM products")
        .fetch_one(&mut *tx)
        .await?;
    if product_count > 0 {
        tx.rollback().await?;
        return Ok(());
    }
    sqlx::raw_sql(include_str!("seed.sql"))
        .execute(&mut *tx)
        .await?;
    tx.commit().await
}
fn sqlx_error(e: sqlx::Error) -> CommandError {
    if let Some(db) = e.as_database_error() {
        if db.is_unique_violation() {
            return duplicate_error("record", "un registro");
        }
        if db.is_foreign_key_violation() {
            return CommandError::new(
                "foreign_key",
                "El registro asociado no existe o está siendo utilizado.",
            );
        }
    }
    eprintln!("Database error: {e}");
    CommandError::new(
        "database_error",
        "No se pudo completar la operación. Revisa los datos e inténtalo nuevamente.",
    )
}

fn duplicate_error(context: &str, entity: &str) -> CommandError {
    let code = match context {
        "product" => "duplicate_product",
        "presentation" => "duplicate_presentation",
        "supplier" => "duplicate_supplier",
        "category" => "duplicate_category",
        _ => "duplicate_record",
    };
    CommandError::new(
        code,
        format!("Ya existe {entity} con ese nombre (puede estar archivado)."),
    )
}

/// Error de base de datos con la entidad esperada, para nombrar duplicados sin
/// depender del texto del mensaje de SQLite.
fn sqlx_error_as(e: sqlx::Error, context: &str, entity: &str) -> CommandError {
    if let Some(db) = e.as_database_error() {
        if db.is_unique_violation() {
            return duplicate_error(context, entity);
        }
    }
    sqlx_error(e)
}
/// Normaliza un nombre para mostrarlo y para compararlo de forma única:
/// colapsa espacios, aplica NFC y calcula su clave en minúsculas.
pub(crate) fn normalize_name(value: &str) -> Result<(String, String), CommandError> {
    let display = value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .nfc()
        .collect::<String>();
    if display.is_empty() || display.chars().count() > 200 {
        return Err(CommandError::new(
            "invalid_name",
            "El nombre debe tener entre 1 y 200 caracteres.",
        ));
    }
    let key = display.to_lowercase().nfc().collect();
    Ok((display, key))
}

/// Normaliza un texto para búsquedas: minúsculas, sin diacríticos y con los
/// espacios colapsados. Debe coincidir con `normalizeSearch` del frontend.
pub(crate) fn normalize_search_text(value: &str) -> String {
    value
        .to_lowercase()
        .nfd()
        .filter(|character| !unicode_normalization::char::is_combining_mark(*character))
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Texto normalizado que indexa los campos visibles de un movimiento.
fn movement_search_text(
    product_name: &str,
    supplier_name: Option<&str>,
    notes: Option<&str>,
    reason: Option<&str>,
    cancellation_reason: Option<&str>,
) -> String {
    let mut value = String::from(product_name);
    for part in [supplier_name, notes, reason, cancellation_reason]
        .into_iter()
        .flatten()
    {
        value.push(' ');
        value.push_str(part);
    }
    normalize_search_text(&value)
}

/// Recalcula `search_text` tras cambiar el proveedor o anular un movimiento.
async fn refresh_movement_search_text(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    id: i64,
) -> Result<(), sqlx::Error> {
    let row = sqlx::query(
        "SELECT product_name, supplier_name, notes, reason, cancellation_reason
         FROM movements WHERE id=?",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await?;
    let search_text = movement_search_text(
        &row.get::<String, _>("product_name"),
        row.get::<Option<String>, _>("supplier_name").as_deref(),
        row.get::<Option<String>, _>("notes").as_deref(),
        row.get::<Option<String>, _>("reason").as_deref(),
        row.get::<Option<String>, _>("cancellation_reason")
            .as_deref(),
    );
    sqlx::query("UPDATE movements SET search_text=? WHERE id=?")
        .bind(search_text)
        .bind(id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

fn ensure_positive_quantity(value: f64) -> Result<(), CommandError> {
    if !value.is_finite() || value <= 0.0 || value > 1e9 {
        return Err(CommandError::new(
            "invalid_quantity",
            "La cantidad y el factor deben ser positivos y como máximo 1.000 millones.",
        ));
    }
    let tol = 1e-10_f64.max(4.0 * f64::EPSILON * value);
    if value < 0.000001 || (value - (value * 1e6).round() / 1e6).abs() > tol {
        return Err(CommandError::new(
            "invalid_decimals",
            "Se admiten hasta 6 decimales en cantidades, factores y conversiones.",
        ));
    }
    Ok(())
}
#[derive(Deserialize)]
pub struct PresentationInput {
    id: Option<i64>,
    name: String,
    factor: f64,
}
#[derive(Deserialize)]
pub struct ProductInput {
    pub id: Option<i64>,
    pub name: String,
    pub description: Option<String>,
    pub category_id: Option<i64>,
    pub default_supplier_id: Option<i64>,
    pub stock_low_threshold: Option<f64>,
    pub stock_medium_threshold: Option<f64>,
    pub ignore_stock_alerts: Option<bool>,
    pub presentations: Vec<PresentationInput>,
}
#[tauri::command]
pub async fn save_product(
    db: State<'_, DbState>,
    input: ProductInput,
) -> Result<i64, CommandError> {
    let db = db.0.read().await;
    save_product_db(&db, input).await
}
async fn save_product_db(db: &Db, input: ProductInput) -> Result<i64, CommandError> {
    let (display, key) = normalize_name(&input.name)?;
    let ignore_alerts = if input.ignore_stock_alerts.unwrap_or(false) {
        1
    } else {
        0
    };
    if let (Some(low), Some(med)) = (input.stock_low_threshold, input.stock_medium_threshold) {
        if !low.is_finite() || !med.is_finite() || low < 0.0 || low >= med || med > 1_000_000_000.0
        {
            return Err(CommandError::new(
                "invalid_thresholds",
                "Los límites de stock deben cumplir: 0 ≤ bajo < medio ≤ 1.000.000.000.",
            ));
        }
    } else if input.stock_low_threshold.is_some() || input.stock_medium_threshold.is_some() {
        return Err(CommandError::new(
            "invalid_thresholds",
            "Debes definir ambos límites de stock (bajo y medio) o dejarlos vacíos para usar los globales.",
        ));
    }
    if input.presentations.is_empty()
        || input
            .presentations
            .iter()
            .filter(|p| p.factor == 1.0)
            .count()
            != 1
    {
        return Err(CommandError::new(
            "invalid_presentations",
            "Selecciona exactamente una presentación base con factor 1.",
        ));
    }
    let mut keys = std::collections::HashSet::new();
    let mut ids = std::collections::HashSet::new();
    for p in &input.presentations {
        ensure_positive_quantity(p.factor)?;
        if !keys.insert(normalize_name(&p.name)?.1) {
            return Err(CommandError::new(
                "duplicate_presentation",
                "Hay presentaciones con el mismo nombre.",
            ));
        }
        if let Some(id) = p.id {
            if !ids.insert(id) {
                return Err(CommandError::new(
                    "duplicate_presentation",
                    "Presentación repetida.",
                ));
            }
        }
    }
    let mut tx = db.begin().await.map_err(sqlx_error)?;
    if let Some(supp_id) = input.default_supplier_id {
        let count: i64 =
            sqlx::query_scalar("SELECT count(*) FROM suppliers WHERE id=? AND archived=0")
                .bind(supp_id)
                .fetch_one(&mut *tx)
                .await
                .map_err(sqlx_error)?;
        if count == 0 {
            return Err(CommandError::new(
                "unavailable",
                "El proveedor por defecto no está disponible.",
            ));
        }
    }
    let id = if let Some(id) = input.id {
        let row=sqlx::query("SELECT base_presentation_id, EXISTS(SELECT 1 FROM movements WHERE product_id=products.id) AS used FROM products WHERE id=? AND archived=0")
            .bind(id).fetch_optional(&mut *tx).await.map_err(sqlx_error)?.ok_or_else(|| CommandError::new("unavailable", "El producto no está disponible."))?;
        if row.get::<bool, _>("used") {
            let base = input
                .presentations
                .iter()
                .find(|p| p.factor == 1.0)
                .unwrap();
            if base.id != Some(row.get("base_presentation_id")) {
                return Err(CommandError::new(
                    "base_unit_locked",
                    "No se puede cambiar la unidad base de un producto con historial.",
                ));
            }
        }
        sqlx::query("UPDATE products SET name=?,name_key=?,description=?,category_id=?,default_supplier_id=?,stock_low_threshold=?,stock_medium_threshold=?,ignore_stock_alerts=?,updated_at=datetime('now') WHERE id=?")
            .bind(&display).bind(&key).bind(&input.description).bind(input.category_id).bind(input.default_supplier_id).bind(input.stock_low_threshold).bind(input.stock_medium_threshold).bind(ignore_alerts).bind(id).execute(&mut *tx).await.map_err(|e| sqlx_error_as(e, "product", "un producto"))?;
        id
    } else {
        if !ids.is_empty() {
            return Err(CommandError::new(
                "invalid_presentations",
                "Las presentaciones nuevas no deben tener identificador.",
            ));
        }
        sqlx::query("INSERT INTO products(name,name_key,description,category_id,default_supplier_id,stock_low_threshold,stock_medium_threshold,ignore_stock_alerts,base_presentation_id) VALUES(?,?,?,?,?,?,?,?, -1)")
            .bind(&display).bind(&key).bind(&input.description).bind(input.category_id).bind(input.default_supplier_id).bind(input.stock_low_threshold).bind(input.stock_medium_threshold).bind(ignore_alerts).execute(&mut *tx).await.map_err(|e| sqlx_error_as(e, "product", "un producto"))?.last_insert_rowid()
    };
    // Retire omitted presentations; historical references remain valid.
    sqlx::query("UPDATE presentations SET archived=1 WHERE product_id=?")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(sqlx_error)?;
    // Liberar temporalmente las claves de las presentaciones editadas evita
    // colisiones de unicidad al intercambiar nombres entre presentaciones.
    for p in &input.presentations {
        if let Some(pid) = p.id {
            sqlx::query("UPDATE presentations SET name_key=? WHERE id=? AND product_id=?")
                .bind(format!("__tmp_rename_{pid}"))
                .bind(pid)
                .bind(id)
                .execute(&mut *tx)
                .await
                .map_err(sqlx_error)?;
        }
    }
    let mut base = 0;
    for mut p in input.presentations {
        let (display, key) = normalize_name(&p.name)?;
        if p.id.is_none() {
            p.id = sqlx::query_scalar(
                "SELECT id FROM presentations WHERE product_id=? AND name_key=? AND archived=1",
            )
            .bind(id)
            .bind(&key)
            .fetch_optional(&mut *tx)
            .await
            .map_err(sqlx_error)?;
        }
        let pres = if let Some(pid) = p.id {
            let old=sqlx::query("SELECT factor, EXISTS(SELECT 1 FROM movements WHERE presentation_id=presentations.id) AS used FROM presentations WHERE id=? AND product_id=?")
                .bind(pid).bind(id).fetch_optional(&mut *tx).await.map_err(sqlx_error)?.ok_or_else(|| CommandError::new("invalid_presentations", "La presentación no pertenece a este producto."))?;
            if old.get::<bool, _>("used") && old.get::<f64, _>("factor") != p.factor {
                return Err(CommandError::new("factor_locked", "Una presentación con historial no puede cambiar de factor. Crea otra presentación."));
            }
            sqlx::query(
                "UPDATE presentations SET name=?,name_key=?,factor=?,archived=0 WHERE id=?",
            )
            .bind(display)
            .bind(key)
            .bind(p.factor)
            .bind(pid)
            .execute(&mut *tx)
            .await
            .map_err(|e| sqlx_error_as(e, "presentation", "una presentación de este producto"))?;
            pid
        } else {
            sqlx::query(
                "INSERT INTO presentations(product_id,name,name_key,factor) VALUES(?,?,?,?)",
            )
            .bind(id)
            .bind(display)
            .bind(key)
            .bind(p.factor)
            .execute(&mut *tx)
            .await
            .map_err(|e| sqlx_error_as(e, "presentation", "una presentación de este producto"))?
            .last_insert_rowid()
        };
        if p.factor == 1.0 {
            base = pres;
        }
    }
    sqlx::query("UPDATE products SET base_presentation_id=? WHERE id=?")
        .bind(base)
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(sqlx_error)?;
    tx.commit().await.map_err(sqlx_error)?;
    Ok(id)
}
#[derive(Deserialize)]
pub struct CatalogInput {
    #[serde(rename = "recordType")]
    record_type: String,
    id: Option<i64>,
    name: String,
    contact: Option<String>,
    notes: Option<String>,
    color: Option<String>,
    icon: Option<String>,
}
#[tauri::command]
pub async fn save_catalog(
    db: State<'_, DbState>,
    input: CatalogInput,
) -> Result<i64, CommandError> {
    let db = db.0.read().await;
    save_catalog_db(&db, input).await
}
async fn save_catalog_db(db: &Db, input: CatalogInput) -> Result<i64, CommandError> {
    let (display, key) = normalize_name(&input.name)?;
    let mut tx = db.begin().await.map_err(sqlx_error)?;
    let id = match input.record_type.as_str() {
        "supplier" => {
            if let Some(id) = input.id {
                let row = sqlx::query("SELECT archived FROM suppliers WHERE id=?")
                    .bind(id)
                    .fetch_optional(&mut *tx)
                    .await
                    .map_err(sqlx_error)?;
                let archived: i64 = match row {
                    Some(r) => r.get("archived"),
                    None => return Err(CommandError::new("not_found", "El proveedor no existe.")),
                };
                if archived == 1 {
                    return Err(CommandError::new(
                        "unavailable",
                        "No se puede modificar un proveedor archivado.",
                    ));
                }
                sqlx::query("UPDATE suppliers SET name=?,name_key=?,contact=?,notes=? WHERE id=?")
                    .bind(&display)
                    .bind(&key)
                    .bind(&input.contact)
                    .bind(&input.notes)
                    .bind(id)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| sqlx_error_as(e, "supplier", "un proveedor"))?;
                id
            } else {
                sqlx::query("INSERT INTO suppliers(name,name_key,contact,notes) VALUES(?,?,?,?)")
                    .bind(&display)
                    .bind(&key)
                    .bind(&input.contact)
                    .bind(&input.notes)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| sqlx_error_as(e, "supplier", "un proveedor"))?
                    .last_insert_rowid()
            }
        }
        "category" => {
            if let Some(id) = input.id {
                let exists: Option<i64> =
                    sqlx::query_scalar("SELECT id FROM categories WHERE id=?")
                        .bind(id)
                        .fetch_optional(&mut *tx)
                        .await
                        .map_err(sqlx_error)?;
                if exists.is_none() {
                    return Err(CommandError::new("not_found", "La categoría no existe."));
                }
                sqlx::query("UPDATE categories SET name=?,name_key=?,color=?,icon=? WHERE id=?")
                    .bind(&display)
                    .bind(&key)
                    .bind(&input.color)
                    .bind(&input.icon)
                    .bind(id)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| sqlx_error_as(e, "category", "una categoría"))?;
                id
            } else {
                sqlx::query("INSERT INTO categories(name,name_key,color,icon) VALUES(?,?,?,?)")
                    .bind(&display)
                    .bind(&key)
                    .bind(&input.color)
                    .bind(&input.icon)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| sqlx_error_as(e, "category", "una categoría"))?
                    .last_insert_rowid()
            }
        }
        _ => {
            return Err(CommandError::new(
                "invalid_kind",
                "Tipo de registro inválido.",
            ))
        }
    };
    tx.commit().await.map_err(sqlx_error)?;
    Ok(id)
}
#[tauri::command]
pub async fn archive_record(
    db: State<'_, DbState>,
    record_type: String,
    id: i64,
    restore: bool,
) -> Result<(), CommandError> {
    let db = db.0.read().await;
    archive_record_db(&db, record_type, id, restore).await
}
async fn archive_record_db(
    db: &Db,
    record_type: String,
    id: i64,
    restore: bool,
) -> Result<(), CommandError> {
    let table = match record_type.as_str() {
        "product" => "products",
        "supplier" => "suppliers",
        "category" => "categories",
        _ => {
            return Err(CommandError::new(
                "invalid_operation",
                "Operación inválida.",
            ))
        }
    };
    if record_type == "supplier" && !restore {
        let mut tx = db.begin().await.map_err(sqlx_error)?;
        let affected = sqlx::query("UPDATE suppliers SET archived=1 WHERE id=?")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(sqlx_error)?
            .rows_affected();
        if affected == 0 {
            return Err(CommandError::new("not_found", "El proveedor no existe."));
        }
        sqlx::query("UPDATE products SET default_supplier_id=NULL, updated_at=datetime('now') WHERE default_supplier_id=?")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(sqlx_error)?;
        tx.commit().await.map_err(sqlx_error)?;
        return Ok(());
    }
    let sql = match (record_type.as_str(), restore) {
        ("product", false) => "UPDATE products SET archived=1 WHERE id=? AND stock=0",
        ("product", true) => "UPDATE products SET archived=0 WHERE id=?",
        ("supplier", true) => "UPDATE suppliers SET archived=0 WHERE id=?",
        ("category", false) => "DELETE FROM categories WHERE id=?",
        _ => {
            return Err(CommandError::new(
                "invalid_operation",
                "Operación inválida.",
            ))
        }
    };
    let affected = sqlx::query(sql)
        .bind(id)
        .execute(db)
        .await
        .map_err(sqlx_error)?
        .rows_affected();
    if affected == 1 {
        return Ok(());
    }
    let exists: bool =
        sqlx::query_scalar(&format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE id=?)"))
            .bind(id)
            .fetch_one(db)
            .await
            .map_err(sqlx_error)?;
    if exists {
        Err(CommandError::new(
            "archive_requires_zero_stock",
            "El producto aún tiene stock. Registra un ajuste antes de archivarlo.",
        ))
    } else {
        Err(CommandError::new("not_found", "El registro no existe."))
    }
}
#[tauri::command]
pub async fn delete_product(
    db: State<'_, DbState>,
    id: i64,
    password: String,
) -> Result<(), CommandError> {
    let db = db.0.read().await;
    delete_product_db(&db, id, password).await
}
/// Elimina definitivamente un producto archivado. Sus movimientos se
/// conservan: las claves foráneas se limpian y el historial queda marcado como
/// "producto eliminado" gracias a los snapshots de nombre.
async fn delete_product_db(db: &Db, id: i64, password: String) -> Result<(), CommandError> {
    check_delete_password(db, &password).await?;
    let mut tx = db.begin().await.map_err(sqlx_error)?;
    let row = sqlx::query("SELECT archived, stock FROM products WHERE id=?")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(sqlx_error)?
        .ok_or_else(|| CommandError::new("not_found", "El producto no existe."))?;
    if row.get::<i64, _>("archived") != 1 {
        return Err(CommandError::new(
            "not_archived",
            "Solo se pueden eliminar definitivamente productos archivados.",
        ));
    }
    if row.get::<f64, _>("stock") != 0.0 {
        return Err(CommandError::new(
            "product_has_stock",
            "El producto aún tiene stock. Registra un ajuste antes de eliminarlo.",
        ));
    }
    sqlx::query("DELETE FROM presentations WHERE product_id=?")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(sqlx_error)?;
    sqlx::query("DELETE FROM products WHERE id=?")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(sqlx_error)?;
    tx.commit().await.map_err(sqlx_error)
}
#[tauri::command]
pub async fn delete_supplier(
    db: State<'_, DbState>,
    id: i64,
    password: String,
) -> Result<(), CommandError> {
    let db = db.0.read().await;
    delete_supplier_db(&db, id, password).await
}
/// Elimina definitivamente un proveedor archivado. Sus movimientos conservan
/// el nombre del proveedor y quedan marcados como "proveedor eliminado".
async fn delete_supplier_db(db: &Db, id: i64, password: String) -> Result<(), CommandError> {
    check_delete_password(db, &password).await?;
    let mut tx = db.begin().await.map_err(sqlx_error)?;
    let archived: i64 = sqlx::query_scalar("SELECT archived FROM suppliers WHERE id=?")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(sqlx_error)?
        .ok_or_else(|| CommandError::new("not_found", "El proveedor no existe."))?;
    if archived != 1 {
        return Err(CommandError::new(
            "not_archived",
            "Solo se pueden eliminar definitivamente proveedores archivados.",
        ));
    }
    sqlx::query("DELETE FROM suppliers WHERE id=?")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(sqlx_error)?;
    tx.commit().await.map_err(sqlx_error)
}
#[derive(Deserialize)]
pub struct MovementInput {
    product_id: i64,
    #[serde(rename = "type")]
    movement_type: String,
    quantity: f64,
    presentation_id: i64,
    supplier_id: Option<i64>,
    notes: Option<String>,
    #[serde(default)]
    adjustment: bool,
    reason: Option<String>,
}
#[tauri::command]
pub async fn create_movement(
    db: State<'_, DbState>,
    input: MovementInput,
) -> Result<(), CommandError> {
    let db = db.0.read().await;
    create_movement_db(&db, input).await
}
async fn create_movement_db(db: &Db, input: MovementInput) -> Result<(), CommandError> {
    ensure_positive_quantity(input.quantity)?;
    if !["in", "out"].contains(&input.movement_type.as_str()) {
        return Err(CommandError::new(
            "invalid_type",
            "Tipo de movimiento inválido.",
        ));
    }
    if input.movement_type == "out" && input.supplier_id.is_some() {
        return Err(CommandError::new(
            "supplier_not_allowed",
            "Una salida no admite proveedor.",
        ));
    }
    if input.adjustment && input.reason.as_deref().unwrap_or("").trim().is_empty() {
        return Err(CommandError::new(
            "adjustment_reason_required",
            "Indica el motivo del ajuste.",
        ));
    }
    let mut tx = db.begin().await.map_err(sqlx_error)?;
    let row=sqlx::query("SELECT r.factor,r.name,p.name AS product_name FROM presentations r JOIN products p ON p.id=r.product_id WHERE r.id=? AND p.id=? AND r.archived=0 AND p.archived=0")
        .bind(input.presentation_id).bind(input.product_id).fetch_optional(&mut *tx).await.map_err(sqlx_error)?.ok_or_else(|| CommandError::new("unavailable", "El producto o la presentación no están disponibles."))?;
    let factor: f64 = row.get("factor");
    let base = input.quantity * factor;
    ensure_positive_quantity(base)?;
    let base = (base * 1e6).round() / 1e6;
    let supplier_name = if let Some(id) = input.supplier_id {
        Some(
            sqlx::query_scalar::<_, String>("SELECT name FROM suppliers WHERE id=? AND archived=0")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(sqlx_error)?
                .ok_or_else(|| {
                    CommandError::new("unavailable", "El proveedor no está disponible.")
                })?,
        )
    } else {
        None
    };
    let delta = if input.movement_type == "in" {
        base
    } else {
        -base
    };
    let search_text = movement_search_text(
        &row.get::<String, _>("product_name"),
        supplier_name.as_deref(),
        input.notes.as_deref(),
        input.reason.as_deref(),
        None,
    );
    if sqlx::query("UPDATE products SET stock=round(stock+?,6),updated_at=datetime('now') WHERE id=? AND round(stock+?,6)>=0 AND round(stock+?,6)<=1000000000")
        .bind(delta).bind(input.product_id).bind(delta).bind(delta).execute(&mut *tx).await.map_err(sqlx_error)?.rows_affected()!=1 {
        return Err(CommandError::new(
            "insufficient_stock",
            "Stock insuficiente o cantidad fuera del límite permitido.",
        ));
    }
    sqlx::query("INSERT INTO movements(product_id,type,quantity,presentation_id,presentation_name,product_name,factor,base_quantity,supplier_id,supplier_name,notes,kind,reason,search_text) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?)")
        .bind(input.product_id).bind(input.movement_type).bind(input.quantity).bind(input.presentation_id)
        .bind(row.get::<String,_>("name")).bind(row.get::<String,_>("product_name")).bind(factor).bind(base)
        .bind(input.supplier_id).bind(&supplier_name).bind(input.notes)
        .bind(if input.adjustment {"adjustment"} else {"regular"}).bind(input.reason).bind(search_text)
        .execute(&mut *tx).await.map_err(sqlx_error)?;
    tx.commit().await.map_err(sqlx_error)
}
#[tauri::command]
pub async fn cancel_movement(
    db: State<'_, DbState>,
    id: i64,
    reason: String,
) -> Result<(), CommandError> {
    let db = db.0.read().await;
    cancel_movement_db(&db, id, reason).await
}
async fn cancel_movement_db(db: &Db, id: i64, reason: String) -> Result<(), CommandError> {
    if reason.trim().is_empty() {
        return Err(CommandError::new(
            "cancellation_reason_required",
            "Indica el motivo de la anulación.",
        ));
    }
    let mut tx = db.begin().await.map_err(sqlx_error)?;
    if sqlx::query("UPDATE movements SET cancelled_at=datetime('now'),cancellation_reason=? WHERE id=? AND cancelled_at IS NULL")
        .bind(reason.trim()).bind(id).execute(&mut *tx).await.map_err(sqlx_error)?.rows_affected()!=1 { return Err(CommandError::new("already_cancelled", "El movimiento ya está anulado o no existe.")); }
    refresh_movement_search_text(&mut tx, id)
        .await
        .map_err(sqlx_error)?;
    let row = sqlx::query("SELECT product_id,type,base_quantity FROM movements WHERE id=?")
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .map_err(sqlx_error)?;
    // Los movimientos de productos eliminados conservan su registro, pero ya
    // no tienen stock que revertir.
    if let Some(product_id) = row.get::<Option<i64>, _>("product_id") {
        let base: f64 = row.get("base_quantity");
        let delta = if row.get::<String, _>("type") == "in" {
            -base
        } else {
            base
        };
        if sqlx::query("UPDATE products SET stock=round(stock+?,6),updated_at=datetime('now') WHERE id=? AND archived=0 AND round(stock+?,6)>=0 AND round(stock+?,6)<=1000000000")
            .bind(delta).bind(product_id).bind(delta).bind(delta).execute(&mut *tx).await.map_err(sqlx_error)?.rows_affected()!=1 {
            return Err(CommandError::new(
                "insufficient_stock",
                "No se puede anular: stock insuficiente o producto archivado.",
            ));
        }
    }
    tx.commit().await.map_err(sqlx_error)
}
#[tauri::command]
pub async fn update_movement_supplier(
    db: State<'_, DbState>,
    id: i64,
    supplier_id: Option<i64>,
) -> Result<(), CommandError> {
    let db = db.0.read().await;
    update_movement_supplier_db(&db, id, supplier_id).await
}
pub(crate) async fn update_movement_supplier_db(
    db: &Db,
    id: i64,
    supplier_id: Option<i64>,
) -> Result<(), CommandError> {
    let mut tx = db.begin().await.map_err(sqlx_error)?;
    let row = sqlx::query(
        "SELECT type, cancelled_at, supplier_id, supplier_name FROM movements WHERE id=?",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(sqlx_error)?
    .ok_or_else(|| CommandError::new("not_found", "El movimiento no existe."))?;

    let m_type: String = row.get("type");
    let cancelled_at: Option<String> = row.get("cancelled_at");
    let current_supplier_id: Option<i64> = row.get("supplier_id");
    let current_supplier_name: Option<String> = row.get("supplier_name");

    if cancelled_at.is_some() {
        return Err(CommandError::new(
            "cancelled_movement",
            "No se puede modificar el proveedor de un movimiento anulado.",
        ));
    }

    if m_type != "in" {
        return Err(CommandError::new(
            "supplier_not_allowed",
            "Solo los movimientos de entrada pueden tener proveedor asociado.",
        ));
    }

    let supplier_name = if let Some(sid) = supplier_id {
        if Some(sid) == current_supplier_id {
            current_supplier_name
        } else {
            Some(
                sqlx::query_scalar::<_, String>(
                    "SELECT name FROM suppliers WHERE id=? AND archived=0",
                )
                .bind(sid)
                .fetch_optional(&mut *tx)
                .await
                .map_err(sqlx_error)?
                .ok_or_else(|| {
                    CommandError::new("unavailable", "El proveedor no está disponible.")
                })?,
            )
        }
    } else {
        None
    };

    sqlx::query("UPDATE movements SET supplier_id=?, supplier_name=? WHERE id=?")
        .bind(supplier_id)
        .bind(&supplier_name)
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(sqlx_error)?;
    refresh_movement_search_text(&mut tx, id)
        .await
        .map_err(sqlx_error)?;

    tx.commit().await.map_err(sqlx_error)
}
/// Contraseña en texto plano que protege las eliminaciones: movimientos en
/// lote y borrado definitivo de productos y proveedores archivados.
const DEFAULT_DELETE_PASSWORD: &str = "admin";

async fn get_delete_password(db: &Db) -> Result<String, CommandError> {
    let value =
        sqlx::query_scalar::<_, String>("SELECT value FROM settings WHERE key='delete_password'")
            .fetch_optional(db)
            .await
            .map_err(sqlx_error)?;
    Ok(value.unwrap_or_else(|| DEFAULT_DELETE_PASSWORD.into()))
}

/// Valida la contraseña de administración que protege las eliminaciones.
async fn check_delete_password(db: &Db, password: &str) -> Result<(), CommandError> {
    if password.trim() != get_delete_password(db).await? {
        return Err(CommandError::new(
            "wrong_password",
            "Contraseña incorrecta.",
        ));
    }
    Ok(())
}

/// Filtro de borrado en lote de movimientos. `from` es inclusivo y `to`
/// exclusivo, ambos en UTC (`YYYY-MM-DD HH:MM:SS`), como en `list_movements_page`.
#[derive(Deserialize)]
pub struct MovementDeleteFilter {
    pub mode: String,
    #[serde(default)]
    pub count: Option<i64>,
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub to: Option<String>,
}

/// Filtro ya validado: `limit` solo aplica a los modos por cantidad y
/// `descending` indica si el recorte empieza por los movimientos más recientes.
struct ValidatedDeleteFilter {
    limit: Option<i64>,
    descending: bool,
    from: Option<String>,
    to: Option<String>,
}

fn validate_delete_filter(
    filter: &MovementDeleteFilter,
) -> Result<ValidatedDeleteFilter, CommandError> {
    let from = filter
        .from
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let to = filter
        .to
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    match filter.mode.as_str() {
        "recent" | "oldest" => {
            let count = filter.count.unwrap_or(0);
            if !(1..=1_000_000_000).contains(&count) {
                return Err(CommandError::new(
                    "invalid_count",
                    "Indica una cantidad válida de movimientos.",
                ));
            }
            Ok(ValidatedDeleteFilter {
                limit: Some(count),
                descending: filter.mode == "recent",
                from: None,
                to: None,
            })
        }
        "from" => {
            let from = from
                .ok_or_else(|| CommandError::new("invalid_dates", "Indica la fecha de inicio."))?;
            Ok(ValidatedDeleteFilter {
                limit: None,
                descending: false,
                from: Some(from.to_string()),
                to: None,
            })
        }
        "until" => {
            let to =
                to.ok_or_else(|| CommandError::new("invalid_dates", "Indica la fecha límite."))?;
            Ok(ValidatedDeleteFilter {
                limit: None,
                descending: false,
                from: None,
                to: Some(to.to_string()),
            })
        }
        "range" => {
            let (Some(from), Some(to)) = (from, to) else {
                return Err(CommandError::new("invalid_dates", "Indica ambas fechas."));
            };
            if from >= to {
                return Err(CommandError::new(
                    "invalid_dates",
                    "La fecha inicial debe ser anterior a la final.",
                ));
            }
            Ok(ValidatedDeleteFilter {
                limit: None,
                descending: false,
                from: Some(from.to_string()),
                to: Some(to.to_string()),
            })
        }
        _ => Err(CommandError::new(
            "invalid_filter",
            "Modo de eliminación inválido.",
        )),
    }
}

/// Añade las condiciones de fecha del filtro a un `QueryBuilder` sobre `movements`.
fn apply_delete_filter(query: &mut QueryBuilder<Sqlite>, filter: &ValidatedDeleteFilter) {
    let mut separator = " WHERE ";
    if let Some(from) = &filter.from {
        query
            .push(separator)
            .push("created_at>=")
            .push_bind(from.clone());
        separator = " AND ";
    }
    if let Some(to) = &filter.to {
        query
            .push(separator)
            .push("created_at<")
            .push_bind(to.clone());
    }
}

/// Cuenta los movimientos que borraría el filtro, para previsualizarlo.
#[tauri::command]
pub async fn count_movements(
    db: State<'_, DbState>,
    filter: MovementDeleteFilter,
) -> Result<i64, CommandError> {
    let db = db.0.read().await;
    count_movements_db(&db, &filter).await
}
async fn count_movements_db(db: &Db, filter: &MovementDeleteFilter) -> Result<i64, CommandError> {
    let filter = validate_delete_filter(filter)?;
    let mut query = QueryBuilder::<Sqlite>::new("SELECT count(*) FROM movements");
    apply_delete_filter(&mut query, &filter);
    let row = query.build().fetch_one(db).await.map_err(sqlx_error)?;
    let total: i64 = row.try_get::<i64, _>(0).map_err(sqlx_error)?;
    if let Some(limit) = filter.limit {
        Ok(total.min(limit))
    } else {
        Ok(total)
    }
}

/// Borra en lote los movimientos que coincidan con el filtro (por cantidad o
/// por fechas). El stock de los productos no se modifica: el historial se
/// recorta sin revertir efectos.
#[tauri::command]
pub async fn delete_movements(
    db: State<'_, DbState>,
    filter: MovementDeleteFilter,
    password: String,
) -> Result<i64, CommandError> {
    let db = db.0.read().await;
    delete_movements_db(&db, filter, password).await
}
async fn delete_movements_db(
    db: &Db,
    filter: MovementDeleteFilter,
    password: String,
) -> Result<i64, CommandError> {
    let filter = validate_delete_filter(&filter)?;
    check_delete_password(db, &password).await?;
    let mut tx = db.begin().await.map_err(sqlx_error)?;
    let deleted = if let Some(limit) = filter.limit {
        let order = if filter.descending {
            "created_at DESC, id DESC"
        } else {
            "created_at ASC, id ASC"
        };
        sqlx::query(&format!(
            "DELETE FROM movements WHERE id IN (SELECT id FROM movements ORDER BY {order} LIMIT ?)"
        ))
        .bind(limit)
        .execute(&mut *tx)
        .await
        .map_err(sqlx_error)?
        .rows_affected()
    } else {
        let mut query = QueryBuilder::<Sqlite>::new("DELETE FROM movements");
        apply_delete_filter(&mut query, &filter);
        query
            .build()
            .execute(&mut *tx)
            .await
            .map_err(sqlx_error)?
            .rows_affected()
    };
    tx.commit().await.map_err(sqlx_error)?;
    Ok(deleted as i64)
}

#[tauri::command]
pub async fn change_delete_password(
    db: State<'_, DbState>,
    old_password: String,
    new_password: String,
) -> Result<(), CommandError> {
    let db = db.0.read().await;
    update_delete_password(&db, old_password, new_password).await
}
async fn update_delete_password(
    db: &Db,
    old_password: String,
    new_password: String,
) -> Result<(), CommandError> {
    if old_password.trim() != get_delete_password(db).await? {
        return Err(CommandError::new(
            "wrong_password",
            "La contraseña actual es incorrecta.",
        ));
    }
    let new_password = new_password.trim();
    if new_password.is_empty() || new_password.chars().count() > 200 {
        return Err(CommandError::new(
            "invalid_password",
            "La nueva contraseña debe tener entre 1 y 200 caracteres.",
        ));
    }
    sqlx::query("INSERT INTO settings(key,value) VALUES('delete_password',?) ON CONFLICT(key) DO UPDATE SET value=excluded.value")
        .bind(new_password)
        .execute(db)
        .await
        .map_err(sqlx_error)?;
    Ok(())
}

#[tauri::command]
pub async fn save_settings(
    db: State<'_, DbState>,
    low: Option<f64>,
    medium: Option<f64>,
    view: Option<String>,
    page_size: Option<i64>,
) -> Result<(), CommandError> {
    let db = db.0.read().await;
    save_settings_db(&db, low, medium, view, page_size).await
}
async fn save_settings_db(
    db: &Db,
    low: Option<f64>,
    medium: Option<f64>,
    view: Option<String>,
    page_size: Option<i64>,
) -> Result<(), CommandError> {
    let mut tx = db.begin().await.map_err(sqlx_error)?;
    if let (Some(low), Some(medium)) = (low, medium) {
        if !low.is_finite() || !medium.is_finite() || low < 0.0 || medium <= low || medium > 1e9 {
            return Err(CommandError::new(
                "invalid_thresholds",
                "Los límites deben cumplir: 0 ≤ bajo < medio ≤ 1.000 millones.",
            ));
        }
        for (key, value) in [
            ("stock_low_threshold", low),
            ("stock_medium_threshold", medium),
        ] {
            let updated = sqlx::query(
                "INSERT INTO settings(key,value) VALUES(?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            )
            .bind(key)
            .bind(value.to_string())
            .execute(&mut *tx)
            .await
            .map_err(sqlx_error)?
            .rows_affected();
            if updated != 1 {
                return Err(CommandError::new(
                    "database_error",
                    "No se pudo guardar la configuración.",
                ));
            }
        }
    } else if low.is_some() || medium.is_some() {
        return Err(CommandError::new(
            "invalid_thresholds",
            "Indica ambos límites.",
        ));
    }
    if let Some(view) = view {
        if !["dashboard", "products", "movements", "suppliers"].contains(&view.as_str()) {
            return Err(CommandError::new("invalid_view", "Vista inválida."));
        }
        let updated = sqlx::query(
            "INSERT INTO settings(key,value) VALUES('default_view',?) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        )
        .bind(view)
        .execute(&mut *tx)
        .await
        .map_err(sqlx_error)?
        .rows_affected();
        if updated != 1 {
            return Err(CommandError::new(
                "database_error",
                "No se pudo guardar la configuración.",
            ));
        }
    }
    if let Some(page_size) = page_size {
        if !(MIN_PAGE_SIZE..=MAX_PAGE_SIZE).contains(&page_size) {
            return Err(CommandError::new(
                "invalid_page_size",
                format!(
                    "Los movimientos por página deben estar entre {MIN_PAGE_SIZE} y {MAX_PAGE_SIZE}."
                ),
            ));
        }
        // Upsert: la clave no existe en bases creadas antes de esta preferencia.
        let updated = sqlx::query(
            "INSERT INTO settings(key,value) VALUES('movements_page_size',?) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        )
        .bind(page_size.to_string())
        .execute(&mut *tx)
        .await
        .map_err(sqlx_error)?
        .rows_affected();
        if updated != 1 {
            return Err(CommandError::new(
                "database_error",
                "No se pudo guardar la configuración.",
            ));
        }
    }
    tx.commit().await.map_err(sqlx_error)
}

/// Absolute path of the SQLite database file managed by the application.
pub(crate) fn db_path(app: &AppHandle) -> Result<PathBuf, CommandError> {
    let dir = app.path().app_config_dir().map_err(|e| {
        eprintln!("Config dir error: {e}");
        CommandError::new(
            "config_dir",
            "No se pudo resolver el directorio de configuración.",
        )
    })?;
    Ok(dir.join("inventory.db"))
}

/// Aparta una base de datos que no se pudo abrir, renombrándola con un sufijo
/// con fecha, y devuelve la ruta a la que se movió.
pub(crate) fn quarantine_database(path: &Path) -> Result<PathBuf, std::io::Error> {
    if !path.exists() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "No existe el fichero o el directorio",
        ));
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    let quarantined = with_suffix(path, &format!(".corrupt-{stamp}.db"));
    std::fs::rename(path, &quarantined)?;
    for suffix in ["-wal", "-shm", "-journal"] {
        let src = with_suffix(path, suffix);
        if src.exists() {
            let dest = with_suffix(&quarantined, suffix);
            let _ = std::fs::rename(src, dest);
        }
    }
    Ok(quarantined)
}

/// Solo se aparta la base cuando el error indica corrupción o formato
/// incompatible; un archivo bloqueado, inaccesible o con directorio faltante
/// no debe moverse (code 14 `CANTOPEN` con `unable to open database file`
/// es típico de directorio padre inexistente).
fn should_quarantine(error: &sqlx::Error) -> bool {
    match error {
        sqlx::Error::Database(db) => {
            if let Some(code) = db.code() {
                if let Ok(num) = code.parse::<i32>() {
                    let primary = num & 0xFF;
                    if primary == 11 || primary == 26 {
                        return true;
                    }
                }
            }
            let msg = db.message().to_ascii_lowercase();
            msg.contains("malformed")
                || msg.contains("file is not a database")
                || msg.contains("database disk image is malformed")
        }
        _ => false,
    }
}

/// Abre la base de datos; si falla por corrupción o incompatibilidad, la aparta
/// y reintenta con una base nueva. Devuelve el pool y un aviso opcional.
pub(crate) fn open_with_recovery(path: &Path) -> Result<(Db, Option<String>), String> {
    match tauri::async_runtime::block_on(connect(path)) {
        Ok(pool) => Ok((pool, None)),
        Err(error) => {
            eprintln!("Database open error: {error}");
            // Si el archivo no existe, no tiene sentido intentar cuarentenar.
            // Esto evita el `os error 2` que ocultaba el `code:14` original
            // en instalaciones limpias donde el directorio aún no existía.
            if !path.exists() || !should_quarantine(&error) {
                return Err(format!("No se pudo abrir la base de datos: {error}"));
            }
            let quarantined = quarantine_database(path)
                .map_err(|e| format!("No se pudo apartar la base de datos dañada: {e}"))?;
            let pool = tauri::async_runtime::block_on(connect(path))
                .map_err(|e| format!("No se pudo crear una base de datos nueva: {e}"))?;
            let name = quarantined
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            Ok((
                pool,
                Some(format!(
                    "La base de datos no se pudo abrir y se apartó como «{name}». Se inició con una base vacía; puedes restaurar un respaldo desde Configuración › Avanzado."
                )),
            ))
        }
    }
}

/// Aviso generado durante el arranque (por ejemplo, al recuperar una base de
/// datos corrupta) que el frontend consume una única vez.
#[derive(Default)]
pub struct StartupNotice(std::sync::Mutex<Option<String>>);

impl StartupNotice {
    pub fn set(&self, message: String) {
        if let Ok(mut guard) = self.0.lock() {
            *guard = Some(message);
        }
    }

    fn take(&self) -> Option<String> {
        self.0.lock().ok().and_then(|mut guard| guard.take())
    }
}

#[tauri::command]
pub fn take_startup_notice(state: State<'_, StartupNotice>) -> Option<String> {
    state.take()
}

/// Check that a file starts with the SQLite database header.
fn looks_like_sqlite(path: &Path) -> bool {
    use std::io::Read;
    let mut f = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(_) => return false,
    };
    let mut header = [0u8; 16];
    f.read_exact(&mut header).is_ok() && &header == b"SQLite format 3\0"
}

/// Tablas y columnas mínimas que debe tener un respaldo válido.
const BACKUP_SCHEMA: [(&str, &[&str]); 6] = [
    ("categories", &["id", "name", "name_key"]),
    ("suppliers", &["id", "name", "name_key", "archived"]),
    (
        "products",
        &[
            "id",
            "name",
            "name_key",
            "category_id",
            "base_presentation_id",
            "stock",
            "archived",
        ],
    ),
    (
        "presentations",
        &["id", "product_id", "name", "name_key", "factor", "archived"],
    ),
    (
        "movements",
        &[
            "id",
            "product_id",
            "type",
            "quantity",
            "presentation_id",
            "presentation_name",
            "product_name",
            "factor",
            "base_quantity",
            "supplier_id",
            "supplier_name",
            "notes",
            "reason",
            "kind",
            "created_at",
            "cancelled_at",
            "cancellation_reason",
        ],
    ),
    ("settings", &["key", "value"]),
];

/// Validate that `path` is a SQLite database containing this app's tables,
/// columns, consistent references and no corruption.
async fn validate_backup(path: &Path) -> Result<(), CommandError> {
    if !path.exists() {
        return Err(CommandError::new(
            "backup_not_found",
            "El archivo de respaldo no existe.",
        ));
    }
    if !looks_like_sqlite(path) {
        return Err(CommandError::new(
            "invalid_backup",
            "El archivo seleccionado no es una base de datos SQLite válida.",
        ));
    }
    let options = SqliteConnectOptions::new().filename(path).read_only(true);
    let mut conn = SqliteConnection::connect_with(&options)
        .await
        .map_err(|_| {
            CommandError::new("invalid_backup", "No se pudo abrir el archivo de respaldo.")
        })?;
    let result = inspect_backup(&mut conn).await;
    let _ = conn.close().await;
    result
}

fn damaged_backup_error() -> CommandError {
    CommandError::new(
        "invalid_backup",
        "El archivo de respaldo está dañado o no es compatible.",
    )
}

async fn inspect_backup(conn: &mut SqliteConnection) -> Result<(), CommandError> {
    let found: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM sqlite_master WHERE type='table' AND name IN (?,?,?,?,?,?)",
    )
    .bind("categories")
    .bind("suppliers")
    .bind("products")
    .bind("presentations")
    .bind("movements")
    .bind("settings")
    .fetch_one(&mut *conn)
    .await
    .map_err(|_| damaged_backup_error())?;
    if found != BACKUP_SCHEMA.len() as i64 {
        return Err(CommandError::new(
            "invalid_backup",
            "El archivo no parece un respaldo válido de Gestor de Inventario.",
        ));
    }
    for (table, required) in BACKUP_SCHEMA {
        let columns = sqlx::query(&format!("PRAGMA table_info({table})"))
            .fetch_all(&mut *conn)
            .await
            .map_err(|_| damaged_backup_error())?;
        let names: Vec<String> = columns
            .iter()
            .map(|row| row.get::<String, _>("name"))
            .collect();
        if !required
            .iter()
            .all(|column| names.iter().any(|name| name == column))
        {
            return Err(CommandError::new(
                "invalid_backup",
                "El respaldo no tiene la estructura de datos esperada.",
            ));
        }
    }
    // `integrity_check` recorre toda la base (~0,2 s por cada 100.000
    // movimientos): es aceptable porque solo se ejecuta al validar un
    // respaldo de forma explícita, no en el arranque normal.
    let integrity: String = sqlx::query_scalar("PRAGMA integrity_check")
        .fetch_one(&mut *conn)
        .await
        .map_err(|_| damaged_backup_error())?;
    if integrity != "ok" {
        return Err(CommandError::new(
            "invalid_backup",
            "El archivo de respaldo está dañado.",
        ));
    }
    let violations = sqlx::query("PRAGMA foreign_key_check")
        .fetch_all(&mut *conn)
        .await
        .map_err(|_| damaged_backup_error())?;
    if !violations.is_empty() {
        return Err(CommandError::new(
            "invalid_backup",
            "El respaldo tiene referencias inconsistentes.",
        ));
    }
    let duplicate_base: Option<i64> = sqlx::query_scalar(
        "SELECT count(*) FROM presentations WHERE archived=0 AND factor=1 GROUP BY product_id HAVING count(*)>1 LIMIT 1",
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(|_| damaged_backup_error())?;
    if duplicate_base.unwrap_or(0) > 0 {
        return Err(CommandError::new(
            "invalid_backup",
            "El archivo de respaldo contiene presentaciones base duplicadas.",
        ));
    }
    let missing_base: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM products p WHERE NOT EXISTS (SELECT 1 FROM presentations pr WHERE pr.id=p.base_presentation_id AND pr.product_id=p.id AND pr.factor=1 AND pr.archived=0)",
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(|_| damaged_backup_error())?;
    if missing_base > 0 {
        return Err(CommandError::new(
            "invalid_backup",
            "El archivo de respaldo tiene productos sin una presentación base activa válida.",
        ));
    }
    Ok(())
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut value = path.as_os_str().to_os_string();
    value.push(suffix);
    PathBuf::from(value)
}

/// Copia una base junto con su WAL pendiente. El `-shm` se reconstruye al
/// abrirla, y un `-journal` ajeno se descarta en el destino antes de copiar.
fn copy_database_with_sidecars(src: &Path, dest: &Path) -> std::io::Result<()> {
    std::fs::copy(src, dest)?;
    let wal = with_suffix(src, "-wal");
    if wal.exists() {
        std::fs::copy(wal, with_suffix(dest, "-wal"))?;
    }
    Ok(())
}

/// Create a consistent snapshot of the live database into `dest`. The snapshot
/// is written next to the destination and renamed at the end, so a failure
/// never destroys a previous backup. `live` es la base en uso: sobrescribirla
/// corrompería los datos abiertos por el pool.
async fn backup_database_db(db: &Db, dest: &Path, live: &Path) -> Result<(), CommandError> {
    if same_path(dest, live) {
        return Err(CommandError::new(
            "backup_same_file",
            "Elige un archivo distinto de la base de datos en uso.",
        ));
    }
    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            return Err(CommandError::new(
                "backup_folder_missing",
                "La carpeta seleccionada no existe.",
            ));
        }
    }
    let temp = with_suffix(dest, ".tmp");
    let _ = std::fs::remove_file(&temp);
    if let Err(e) = sqlx::query("VACUUM INTO ?")
        .bind(temp.to_string_lossy().as_ref())
        .execute(db)
        .await
    {
        eprintln!("Backup error: {e}");
        let _ = std::fs::remove_file(&temp);
        return Err(CommandError::new(
            "backup_failed",
            "No se pudo crear el respaldo.",
        ));
    }
    if let Err(e) = std::fs::rename(&temp, dest) {
        eprintln!("Backup rename error: {e}");
        let _ = std::fs::remove_file(&temp);
        return Err(CommandError::new(
            "backup_failed",
            "No se pudo sobrescribir el archivo de respaldo.",
        ));
    }
    Ok(())
}

/// Compara dos rutas aun cuando una de ellas todavía no exista.
fn same_path(a: &Path, b: &Path) -> bool {
    if let (Ok(a), Ok(b)) = (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        return a == b;
    }
    let (Ok(a), Ok(b)) = (std::path::absolute(a), std::path::absolute(b)) else {
        return false;
    };
    #[cfg(windows)]
    {
        a.to_string_lossy()
            .eq_ignore_ascii_case(&b.to_string_lossy())
    }
    #[cfg(not(windows))]
    {
        a == b
    }
}

/// Restaura la copia de seguridad previa y reabre el pool, devolviendo el error
/// indicado para informar al usuario.
async fn recover_previous_database(
    pool: &mut Db,
    dest: &Path,
    safety: &Path,
    message: CommandError,
) -> Result<(), CommandError> {
    for suffix in ["-wal", "-shm", "-journal"] {
        let _ = std::fs::remove_file(with_suffix(dest, suffix));
    }
    if let Err(e) = std::fs::copy(safety, dest) {
        eprintln!("Failed to copy safety file during recovery: {e}");
        return Err(CommandError::new(
            "restore_failed",
            "No se pudo restaurar la base de datos anterior. Reinicia la aplicación.",
        ));
    }
    match connect(dest).await {
        Ok(recovered) => {
            *pool = recovered;
            Err(message)
        }
        Err(_) => Err(CommandError::new(
            "restore_failed",
            "No se pudo restaurar la base de datos. Reinicia la aplicación.",
        )),
    }
}

/// Replace the live database at `dest` with the backup at `src`, keeping a
/// safety copy of the previous data in `safety`.
async fn restore_database_db(
    db: &RwLock<Db>,
    dest: &Path,
    src: &Path,
    safety: &Path,
) -> Result<(), CommandError> {
    if same_path(src, dest) {
        return Err(CommandError::new(
            "restore_same_file",
            "Selecciona un archivo distinto de la base de datos actual.",
        ));
    }
    if same_path(src, safety) {
        return Err(CommandError::new(
            "restore_same_file",
            "No se puede restaurar el archivo de seguridad temporal.",
        ));
    }
    validate_backup(src).await?;

    let mut pool = db.write().await;
    backup_database_db(&pool, safety, dest).await.map_err(|_| {
        CommandError::new(
            "restore_safety_failed",
            "No se pudo guardar una copia de seguridad antes de restaurar.",
        )
    })?;
    pool.close().await;

    for suffix in ["-wal", "-shm", "-journal"] {
        let _ = std::fs::remove_file(with_suffix(dest, suffix));
    }

    if let Err(e) = copy_database_with_sidecars(src, dest) {
        eprintln!("Restore copy error: {e}");
        return recover_previous_database(
            &mut pool,
            dest,
            safety,
            CommandError::new("restore_failed", "No se pudo reemplazar la base de datos."),
        )
        .await;
    }

    match connect(dest).await {
        Ok(reopened) => {
            *pool = reopened;
            Ok(())
        }
        Err(e) => {
            eprintln!("Restore error on reopen: {e}");
            recover_previous_database(
                &mut pool,
                dest,
                safety,
                CommandError::new(
                    "restore_failed",
                    "No se pudo abrir el respaldo; se restauraron los datos anteriores.",
                ),
            )
            .await
        }
    }
}

/// Create a backup file of the current database at `dest_path`.
#[tauri::command]
pub async fn backup_database(
    app: AppHandle,
    db: State<'_, DbState>,
    dest_path: String,
) -> Result<(), CommandError> {
    let live = db_path(&app)?;
    let db = db.0.read().await;
    backup_database_db(&db, Path::new(&dest_path), &live).await
}

/// Replace the live database with the backup file at `src_path`.
#[tauri::command]
pub async fn restore_database(
    app: AppHandle,
    db: State<'_, DbState>,
    src_path: String,
) -> Result<(), CommandError> {
    let dest = db_path(&app)?;
    let safety = dest
        .parent()
        .map(|dir| dir.join("pre-restore-backup.db"))
        .ok_or_else(|| {
            CommandError::new(
                "config_dir",
                "No se pudo resolver el directorio de la base de datos.",
            )
        })?;
    restore_database_db(&db.0, &dest, Path::new(&src_path), &safety).await
}

#[cfg(test)]
mod tests {
    use super::*;
    fn product(id: Option<i64>, name: &str, pres: Option<i64>) -> ProductInput {
        ProductInput {
            id,
            name: name.into(),
            description: None,
            category_id: None,
            default_supplier_id: None,
            stock_low_threshold: None,
            stock_medium_threshold: None,
            ignore_stock_alerts: None,
            presentations: vec![PresentationInput {
                id: pres,
                name: "Unidad".into(),
                factor: 1.0,
            }],
        }
    }
    fn catalog(record_type: &str, id: Option<i64>, name: &str) -> CatalogInput {
        CatalogInput {
            record_type: record_type.into(),
            id,
            name: name.into(),
            contact: None,
            notes: None,
            color: None,
            icon: None,
        }
    }
    async fn fixture(db: &Db, name: &str) -> (i64, i64) {
        let id = save_product_db(db, product(None, name, None))
            .await
            .unwrap();
        let pres = sqlx::query_scalar("SELECT base_presentation_id FROM products WHERE id=?")
            .bind(id)
            .fetch_one(db)
            .await
            .unwrap();
        (id, pres)
    }
    fn movement(pair: (i64, i64), movement_type: &str, quantity: f64) -> MovementInput {
        MovementInput {
            product_id: pair.0,
            presentation_id: pair.1,
            movement_type: movement_type.into(),
            quantity,
            supplier_id: None,
            notes: None,
            adjustment: false,
            reason: None,
        }
    }
    async fn stock(db: &Db, id: i64) -> f64 {
        sqlx::query_scalar("SELECT stock FROM products WHERE id=?")
            .bind(id)
            .fetch_one(db)
            .await
            .unwrap()
    }
    #[test]
    fn legacy_databases_drop_responsible_persons_and_keep_movements() {
        tauri::async_runtime::block_on(async {
            let dir = temp_dir("migrate-persons");
            let live = dir.join("inventory.db");
            let db = connect(&live).await.unwrap();
            let water = fixture(&db, "Agua").await;
            let mut input = movement(water, "in", 4.0);
            input.notes = Some("Compra inicial".into());
            create_movement_db(&db, input).await.unwrap();
            sqlx::raw_sql(
                "CREATE TABLE responsible_persons (
                   id INTEGER PRIMARY KEY, name TEXT NOT NULL, name_key TEXT NOT NULL UNIQUE,
                   is_default INTEGER NOT NULL DEFAULT 0, archived INTEGER NOT NULL DEFAULT 0
                 );
                 INSERT INTO responsible_persons(id,name,name_key,is_default) VALUES(1,'Ana','ana',1);
                 ALTER TABLE movements ADD COLUMN responsible_person_id INTEGER REFERENCES responsible_persons(id);
                 ALTER TABLE movements ADD COLUMN person_name TEXT;
                 UPDATE movements SET responsible_person_id=1, person_name='Ana';",
            )
            .execute(&db)
            .await
            .unwrap();
            db.close().await;

            let migrated = connect(&live).await.unwrap();
            assert!(with_suffix(&live, ".pre-migrate").exists());
            let columns = sqlx::query("PRAGMA table_info(movements)")
                .fetch_all(&migrated)
                .await
                .unwrap();
            assert!(columns.iter().all(|row| {
                !matches!(
                    row.get::<String, _>("name").as_str(),
                    "responsible_person_id" | "person_name"
                )
            }));
            let persons_table: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='responsible_persons')",
            )
            .fetch_one(&migrated)
            .await
            .unwrap();
            assert!(!persons_table);
            let (product_name, notes): (String, Option<String>) =
                sqlx::query_as("SELECT product_name,notes FROM movements WHERE id=1")
                    .fetch_one(&migrated)
                    .await
                    .unwrap();
            assert_eq!(product_name, "Agua");
            assert_eq!(notes.as_deref(), Some("Compra inicial"));
            let search_text: String =
                sqlx::query_scalar("SELECT search_text FROM movements WHERE id=1")
                    .fetch_one(&migrated)
                    .await
                    .unwrap();
            assert!(search_text.contains("agua"));
            assert!(search_text.contains("compra inicial"));
            assert_eq!(stock(&migrated, water.0).await, 4.0);
            assert!(sqlx::query("PRAGMA foreign_key_check")
                .fetch_all(&migrated)
                .await
                .unwrap()
                .is_empty());
            migrated.close().await;
            let _ = std::fs::remove_dir_all(&dir);
        });
    }
    #[test]
    fn movements_without_search_text_are_upgraded_in_place() {
        tauri::async_runtime::block_on(async {
            use crate::queries::{list_movements_page_db, MovementFilters};

            let dir = temp_dir("migrate-search-text");
            let live = dir.join("inventory.db");
            let db = connect(&live).await.unwrap();
            let water = fixture(&db, "Agua").await;
            let mut input = movement(water, "in", 3.0);
            input.notes = Some("Café molido".into());
            create_movement_db(&db, input).await.unwrap();
            sqlx::raw_sql(
                "DROP INDEX IF EXISTS movements_empty_search;
                 ALTER TABLE movements DROP COLUMN search_text;",
            )
            .execute(&db)
            .await
            .unwrap();
            db.close().await;

            let migrated = connect(&live).await.unwrap();
            let columns = sqlx::query("PRAGMA table_info(movements)")
                .fetch_all(&migrated)
                .await
                .unwrap();
            assert!(columns
                .iter()
                .any(|row| row.get::<String, _>("name") == "search_text"));
            let search_text: String =
                sqlx::query_scalar("SELECT search_text FROM movements LIMIT 1")
                    .fetch_one(&migrated)
                    .await
                    .unwrap();
            assert!(search_text.contains("cafe molido"));
            let found = list_movements_page_db(
                &migrated,
                &MovementFilters {
                    search: Some("CAFÉ".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert_eq!(found.total, 1);

            migrated.close().await;
            let _ = std::fs::remove_dir_all(&dir);
        });
    }
    #[test]
    fn unique_unicode_names_and_editing() {
        tauri::async_runtime::block_on(async {
            let db = connect(Path::new(":memory:")).await.unwrap();
            let a = fixture(&db, "  CAFÉ   Molido ").await;
            assert!(
                save_product_db(&db, product(None, "cafe\u{301} molido", None))
                    .await
                    .is_err()
            );
            save_product_db(&db, product(Some(a.0), "Café Molido", Some(a.1)))
                .await
                .unwrap();
            for record_type in ["supplier", "category"] {
                let id = save_catalog_db(&db, catalog(record_type, None, "  ÁRBOL  Norte "))
                    .await
                    .unwrap();
                assert!(
                    save_catalog_db(&db, catalog(record_type, None, "a\u{301}rbol norte"))
                        .await
                        .is_err()
                );
                save_catalog_db(&db, catalog(record_type, Some(id), "Árbol Norte"))
                    .await
                    .unwrap();
            }
            assert_ne!(
                normalize_name("año").unwrap().1,
                normalize_name("ano").unwrap().1
            );
            assert_eq!(normalize_search_text("  CAFÉ   Molido "), "cafe molido");
            assert_eq!(normalize_search_text("Jabón  de   Manos"), "jabon de manos");
            assert!(save_product_db(&db, product(None, "  ", None))
                .await
                .is_err());
        });
    }
    #[test]
    fn failed_product_save_rolls_back_and_preserves_ids() {
        tauri::async_runtime::block_on(async {
            let db = connect(Path::new(":memory:")).await.unwrap();
            let a = fixture(&db, "Agua").await;
            let mut input = product(Some(a.0), "Nombre cambiado", Some(a.1));
            input.presentations.push(PresentationInput {
                id: Some(999),
                name: "Caja".into(),
                factor: 6.0,
            });
            assert!(save_product_db(&db, input).await.is_err());
            let row = sqlx::query("SELECT name,base_presentation_id FROM products WHERE id=?")
                .bind(a.0)
                .fetch_one(&db)
                .await
                .unwrap();
            assert_eq!(row.get::<String, _>("name"), "Agua");
            assert_eq!(row.get::<i64, _>("base_presentation_id"), a.1);
            let archived: i64 = sqlx::query_scalar("SELECT archived FROM presentations WHERE id=?")
                .bind(a.1)
                .fetch_one(&db)
                .await
                .unwrap();
            assert_eq!(archived, 0);
            let mut input = product(Some(a.0), "Agua", Some(a.1));
            input.presentations.push(PresentationInput {
                id: None,
                name: "Caja".into(),
                factor: 6.0,
            });
            save_product_db(&db, input).await.unwrap();
            save_product_db(&db, product(Some(a.0), "Agua", Some(a.1)))
                .await
                .unwrap();
            assert_eq!(
                sqlx::query_scalar::<_, i64>("SELECT count(*) FROM presentations WHERE archived=1")
                    .fetch_one(&db)
                    .await
                    .unwrap(),
                1
            );
        });
    }
    #[test]
    fn invalid_movements_and_foreign_keys() {
        tauri::async_runtime::block_on(async {
            let db = connect(Path::new(":memory:")).await.unwrap();
            let a = fixture(&db, "Agua").await;
            let b = fixture(&db, "Café").await;
            for qty in [0.0, -1.0, f64::NAN, f64::INFINITY, 1e13] {
                assert!(create_movement_db(&db, movement(a, "in", qty))
                    .await
                    .is_err());
            }
            assert!(create_movement_db(&db, movement((a.0, b.1), "in", 1.0))
                .await
                .is_err());
            assert!(create_movement_db(&db, movement(a, "out", 1.0))
                .await
                .is_err());
            let mut input = movement(a, "in", 1.0);
            input.supplier_id = Some(999);
            assert!(create_movement_db(&db, input).await.is_err());
            assert!(
                sqlx::query("UPDATE products SET category_id=999 WHERE id=?")
                    .bind(a.0)
                    .execute(&db)
                    .await
                    .is_err()
            );
            assert!(sqlx::query("UPDATE products SET stock=-1 WHERE id=?")
                .bind(a.0)
                .execute(&db)
                .await
                .is_err());
            assert_eq!(stock(&db, a.0).await, 0.0);
            assert_eq!(
                sqlx::query_scalar::<_, i64>("SELECT count(*) FROM movements")
                    .fetch_one(&db)
                    .await
                    .unwrap(),
                0
            );
        });
    }
    #[test]
    fn concurrent_withdrawals_and_cancellation_are_atomic() {
        tauri::async_runtime::block_on(async {
            let db = connect(Path::new(":memory:")).await.unwrap();
            let a = fixture(&db, "Agua").await;
            create_movement_db(&db, movement(a, "in", 10.0))
                .await
                .unwrap();
            let db1 = db.clone();
            let db2 = db.clone();
            let first = tauri::async_runtime::spawn(async move {
                create_movement_db(&db1, movement(a, "out", 7.0)).await
            });
            let second = tauri::async_runtime::spawn(async move {
                create_movement_db(&db2, movement(a, "out", 7.0)).await
            });
            assert_ne!(first.await.unwrap().is_ok(), second.await.unwrap().is_ok());
            assert_eq!(stock(&db, a.0).await, 3.0);
            assert!(cancel_movement_db(&db, 1, "Error".into()).await.is_err());
            assert_eq!(
                sqlx::query_scalar::<_, i64>(
                    "SELECT count(*) FROM movements WHERE cancelled_at IS NOT NULL"
                )
                .fetch_one(&db)
                .await
                .unwrap(),
                0
            );
            cancel_movement_db(&db, 2, "Salida duplicada".into())
                .await
                .unwrap();
            assert!(cancel_movement_db(&db, 2, "Otra vez".into()).await.is_err());
            assert_eq!(stock(&db, a.0).await, 10.0);
            cancel_movement_db(&db, 1, "Compra incorrecta".into())
                .await
                .unwrap();
            assert_eq!(stock(&db, a.0).await, 0.0);
            assert_eq!(
                sqlx::query_scalar::<_, i64>("SELECT count(*) FROM movements")
                    .fetch_one(&db)
                    .await
                    .unwrap(),
                2
            );
        });
    }
    #[test]
    fn historical_snapshots_archiving_adjustments_and_base_are_preserved() {
        tauri::async_runtime::block_on(async {
            let db = connect(Path::new(":memory:")).await.unwrap();
            let a = fixture(&db, "Agua").await;
            let supplier = save_catalog_db(&db, catalog("supplier", None, "Proveedor"))
                .await
                .unwrap();
            let mut input = movement(a, "in", 5.0);
            input.supplier_id = Some(supplier);
            create_movement_db(&db, input).await.unwrap();
            save_product_db(&db, product(Some(a.0), "Agua nueva", Some(a.1)))
                .await
                .unwrap();
            save_catalog_db(&db, catalog("supplier", Some(supplier), "Proveedor nuevo"))
                .await
                .unwrap();
            archive_record_db(&db, "supplier".into(), supplier, false)
                .await
                .unwrap();
            let row = sqlx::query("SELECT product_name,supplier_name FROM movements")
                .fetch_one(&db)
                .await
                .unwrap();
            assert_eq!(row.get::<String, _>("product_name"), "Agua");
            assert_eq!(row.get::<String, _>("supplier_name"), "Proveedor");
            assert!(archive_record_db(&db, "product".into(), a.0, false)
                .await
                .is_err());
            assert!(save_product_db(&db, product(Some(a.0), "Agua", None))
                .await
                .is_err());
            let mut adjustment = movement(a, "out", 5.0);
            adjustment.adjustment = true;
            assert!(create_movement_db(&db, adjustment).await.is_err());
            let mut adjustment = movement(a, "out", 5.0);
            adjustment.adjustment = true;
            adjustment.reason = Some("Recuento físico".into());
            create_movement_db(&db, adjustment).await.unwrap();
            archive_record_db(&db, "product".into(), a.0, false)
                .await
                .unwrap();
            assert!(create_movement_db(&db, movement(a, "in", 1.0))
                .await
                .is_err());
            archive_record_db(&db, "product".into(), a.0, true)
                .await
                .unwrap();
            assert_eq!(
                sqlx::query_scalar::<_, i64>("SELECT count(*) FROM movements")
                    .fetch_one(&db)
                    .await
                    .unwrap(),
                2
            );
        });
    }
    #[test]
    fn archived_products_can_be_deleted_keeping_their_movements() {
        tauri::async_runtime::block_on(async {
            let db = connect(Path::new(":memory:")).await.unwrap();
            let a = fixture(&db, "Agua").await;
            create_movement_db(&db, movement(a, "in", 5.0))
                .await
                .unwrap();
            create_movement_db(&db, movement(a, "out", 5.0))
                .await
                .unwrap();
            // Solo se eliminan productos archivados y con la contraseña correcta.
            assert!(delete_product_db(&db, a.0, "admin".into()).await.is_err());
            archive_record_db(&db, "product".into(), a.0, false)
                .await
                .unwrap();
            assert!(delete_product_db(&db, a.0, "otra".into()).await.is_err());
            delete_product_db(&db, a.0, "admin".into()).await.unwrap();
            assert_eq!(
                sqlx::query_scalar::<_, i64>("SELECT count(*) FROM products")
                    .fetch_one(&db)
                    .await
                    .unwrap(),
                0
            );
            assert_eq!(
                sqlx::query_scalar::<_, i64>("SELECT count(*) FROM presentations")
                    .fetch_one(&db)
                    .await
                    .unwrap(),
                0
            );
            let rows = sqlx::query(
                "SELECT product_id,presentation_id,product_name FROM movements ORDER BY id",
            )
            .fetch_all(&db)
            .await
            .unwrap();
            assert_eq!(rows.len(), 2);
            for row in &rows {
                assert_eq!(row.get::<Option<i64>, _>("product_id"), None);
                assert_eq!(row.get::<Option<i64>, _>("presentation_id"), None);
                assert_eq!(row.get::<String, _>("product_name"), "Agua");
            }
            assert!(sqlx::query("PRAGMA foreign_key_check")
                .fetch_all(&db)
                .await
                .unwrap()
                .is_empty());
            // Anular un movimiento de un producto eliminado no revierte stock.
            let id: i64 = sqlx::query_scalar("SELECT id FROM movements ORDER BY id LIMIT 1")
                .fetch_one(&db)
                .await
                .unwrap();
            cancel_movement_db(&db, id, "Error de carga".into())
                .await
                .unwrap();
        });
    }
    #[test]
    fn legacy_movements_with_required_product_become_deletable() {
        tauri::async_runtime::block_on(async {
            let dir = temp_dir("migrate-deleted-products");
            let live = dir.join("inventory.db");
            let db = connect(&live).await.unwrap();
            let a = fixture(&db, "Agua").await;
            create_movement_db(&db, movement(a, "in", 2.0))
                .await
                .unwrap();
            // Reconstruye la tabla con la definición anterior, que exigía
            // producto y presentación que existieran siempre.
            sqlx::raw_sql(
                "CREATE TABLE movements_old (
                   id INTEGER PRIMARY KEY, product_id INTEGER NOT NULL REFERENCES products(id),
                   type TEXT NOT NULL, quantity REAL NOT NULL, presentation_id INTEGER NOT NULL,
                   presentation_name TEXT NOT NULL, product_name TEXT NOT NULL,
                   factor REAL NOT NULL, base_quantity REAL NOT NULL,
                   supplier_id INTEGER REFERENCES suppliers(id), supplier_name TEXT,
                   notes TEXT, reason TEXT, kind TEXT NOT NULL DEFAULT 'regular',
                   created_at TEXT NOT NULL DEFAULT (datetime('now')), cancelled_at TEXT, cancellation_reason TEXT,
                   FOREIGN KEY(product_id,presentation_id) REFERENCES presentations(product_id,id)
                 );
                 INSERT INTO movements_old
                   (id,product_id,type,quantity,presentation_id,presentation_name,product_name,factor,base_quantity,kind,created_at)
                 SELECT id,product_id,type,quantity,presentation_id,presentation_name,product_name,factor,base_quantity,kind,created_at FROM movements;
                 DROP TABLE movements;
                 ALTER TABLE movements_old RENAME TO movements;",
            )
            .execute(&db)
            .await
            .unwrap();
            db.close().await;

            let migrated = connect(&live).await.unwrap();
            let columns = sqlx::query("PRAGMA table_info(movements)")
                .fetch_all(&migrated)
                .await
                .unwrap();
            assert!(columns.iter().any(|row| {
                row.get::<String, _>("name") == "product_id" && row.get::<i64, _>("notnull") == 0
            }));
            let keys = sqlx::query("PRAGMA foreign_key_list(movements)")
                .fetch_all(&migrated)
                .await
                .unwrap();
            assert!(keys.iter().any(|row| {
                row.get::<String, _>("from") == "supplier_id"
                    && row.get::<String, _>("on_delete") == "SET NULL"
            }));
            create_movement_db(&migrated, movement(a, "out", 2.0))
                .await
                .unwrap();
            archive_record_db(&migrated, "product".into(), a.0, false)
                .await
                .unwrap();
            delete_product_db(&migrated, a.0, "admin".into())
                .await
                .unwrap();
            let (product_id, name): (Option<i64>, String) =
                sqlx::query_as("SELECT product_id,product_name FROM movements LIMIT 1")
                    .fetch_one(&migrated)
                    .await
                    .unwrap();
            assert_eq!(product_id, None);
            assert_eq!(name, "Agua");
            assert!(sqlx::query("PRAGMA foreign_key_check")
                .fetch_all(&migrated)
                .await
                .unwrap()
                .is_empty());
            migrated.close().await;
            let _ = std::fs::remove_dir_all(&dir);
        });
    }
    #[test]
    fn archived_suppliers_can_be_deleted_keeping_their_movements() {
        tauri::async_runtime::block_on(async {
            let db = connect(Path::new(":memory:")).await.unwrap();
            let a = fixture(&db, "Agua").await;
            let supplier = save_catalog_db(&db, catalog("supplier", None, "Proveedor"))
                .await
                .unwrap();
            let mut input = movement(a, "in", 3.0);
            input.supplier_id = Some(supplier);
            create_movement_db(&db, input).await.unwrap();
            // Solo se eliminan proveedores archivados y con la contraseña correcta.
            assert!(delete_supplier_db(&db, supplier, "admin".into())
                .await
                .is_err());
            archive_record_db(&db, "supplier".into(), supplier, false)
                .await
                .unwrap();
            assert!(delete_supplier_db(&db, supplier, "otra".into())
                .await
                .is_err());
            delete_supplier_db(&db, supplier, "admin".into())
                .await
                .unwrap();
            assert_eq!(
                sqlx::query_scalar::<_, i64>("SELECT count(*) FROM suppliers")
                    .fetch_one(&db)
                    .await
                    .unwrap(),
                0
            );
            let (supplier_id, name): (Option<i64>, Option<String>) =
                sqlx::query_as("SELECT supplier_id,supplier_name FROM movements LIMIT 1")
                    .fetch_one(&db)
                    .await
                    .unwrap();
            assert_eq!(supplier_id, None);
            assert_eq!(name.as_deref(), Some("Proveedor"));
            assert!(sqlx::query("PRAGMA foreign_key_check")
                .fetch_all(&db)
                .await
                .unwrap()
                .is_empty());
        });
    }
    #[test]
    fn fractional_stock_reaches_exact_zero() {
        tauri::async_runtime::block_on(async {
            let db = connect(Path::new(":memory:")).await.unwrap();
            let a = fixture(&db, "Granel").await;
            create_movement_db(&db, movement(a, "in", 0.3))
                .await
                .unwrap();
            create_movement_db(&db, movement(a, "out", 0.1))
                .await
                .unwrap();
            create_movement_db(&db, movement(a, "out", 0.2))
                .await
                .unwrap();
            assert_eq!(stock(&db, a.0).await, 0.0);
            assert!(create_movement_db(&db, movement(a, "in", 0.0000001))
                .await
                .is_err());
            archive_record_db(&db, "product".into(), a.0, false)
                .await
                .unwrap();
        });
    }
    fn delete_filter(mode: &str) -> MovementDeleteFilter {
        MovementDeleteFilter {
            mode: mode.into(),
            count: None,
            from: None,
            to: None,
        }
    }
    fn delete_filter_count(mode: &str, count: i64) -> MovementDeleteFilter {
        MovementDeleteFilter {
            mode: mode.into(),
            count: Some(count),
            from: None,
            to: None,
        }
    }
    fn delete_filter_range(
        mode: &str,
        from: Option<&str>,
        to: Option<&str>,
    ) -> MovementDeleteFilter {
        MovementDeleteFilter {
            mode: mode.into(),
            count: None,
            from: from.map(str::to_string),
            to: to.map(str::to_string),
        }
    }
    #[test]
    fn deleting_movements_requires_password_and_keeps_stock() {
        tauri::async_runtime::block_on(async {
            let db = connect(Path::new(":memory:")).await.unwrap();
            let water = fixture(&db, "Agua").await;
            for quantity in [1.0, 2.0, 3.0] {
                create_movement_db(&db, movement(water, "in", quantity))
                    .await
                    .unwrap();
            }
            let coffee = fixture(&db, "Café").await;
            create_movement_db(&db, movement(coffee, "in", 5.0))
                .await
                .unwrap();
            cancel_movement_db(&db, 1, "Compra duplicada".into())
                .await
                .unwrap();

            assert!(
                delete_movements_db(&db, delete_filter_count("recent", 1), "clave".into())
                    .await
                    .is_err()
            );
            assert!(
                delete_movements_db(&db, delete_filter_count("invalid", 1), "admin".into())
                    .await
                    .is_err()
            );
            assert!(
                delete_movements_db(&db, delete_filter_count("recent", 0), "admin".into())
                    .await
                    .is_err()
            );

            assert_eq!(
                delete_movements_db(&db, delete_filter_count("recent", 1), "admin".into())
                    .await
                    .unwrap(),
                1
            );
            let ids: Vec<i64> = sqlx::query_scalar("SELECT id FROM movements ORDER BY id")
                .fetch_all(&db)
                .await
                .unwrap();
            assert_eq!(ids, vec![1, 2, 3]);

            // Cancelled movements are included and stock is never modified.
            assert_eq!(stock(&db, water.0).await, 5.0);
            assert_eq!(stock(&db, coffee.0).await, 5.0);

            assert_eq!(
                delete_movements_db(&db, delete_filter_count("oldest", 10), "admin".into())
                    .await
                    .unwrap(),
                3
            );
            assert_eq!(
                sqlx::query_scalar::<_, i64>("SELECT count(*) FROM movements")
                    .fetch_one(&db)
                    .await
                    .unwrap(),
                0
            );
            assert_eq!(stock(&db, water.0).await, 5.0);
            assert_eq!(
                delete_movements_db(&db, delete_filter_count("recent", 1), "admin".into())
                    .await
                    .unwrap(),
                0
            );
        });
    }

    #[test]
    fn delete_movements_by_date_range_previews_and_deletes() {
        tauri::async_runtime::block_on(async {
            let db = connect(Path::new(":memory:")).await.unwrap();
            let water = fixture(&db, "Agua").await;
            for _ in 0..5 {
                create_movement_db(&db, movement(water, "in", 1.0))
                    .await
                    .unwrap();
            }
            for (id, day) in [
                (1, "2026-01-01"),
                (2, "2026-01-02"),
                (3, "2026-01-03"),
                (4, "2026-01-04"),
                (5, "2026-01-05"),
            ] {
                sqlx::query("UPDATE movements SET created_at=? WHERE id=?")
                    .bind(format!("{day} 10:00:00"))
                    .bind(id)
                    .execute(&db)
                    .await
                    .unwrap();
            }

            let onward = delete_filter_range("from", Some("2026-01-03 00:00:00"), None);
            assert_eq!(count_movements_db(&db, &onward).await.unwrap(), 3);
            let backward = delete_filter_range("until", None, Some("2026-01-03 00:00:00"));
            assert_eq!(count_movements_db(&db, &backward).await.unwrap(), 2);
            let interval = delete_filter_range(
                "range",
                Some("2026-01-02 00:00:00"),
                Some("2026-01-05 00:00:00"),
            );
            assert_eq!(count_movements_db(&db, &interval).await.unwrap(), 3);

            assert!(count_movements_db(&db, &delete_filter("from"))
                .await
                .is_err());
            assert!(count_movements_db(&db, &delete_filter("until"))
                .await
                .is_err());
            assert!(count_movements_db(&db, &delete_filter("range"))
                .await
                .is_err());
            let inverted = delete_filter_range(
                "range",
                Some("2026-01-05 00:00:00"),
                Some("2026-01-02 00:00:00"),
            );
            assert!(count_movements_db(&db, &inverted).await.is_err());

            assert_eq!(
                delete_movements_db(&db, interval, "admin".into())
                    .await
                    .unwrap(),
                3
            );
            let remaining: Vec<i64> = sqlx::query_scalar("SELECT id FROM movements ORDER BY id")
                .fetch_all(&db)
                .await
                .unwrap();
            assert_eq!(remaining, vec![1, 5]);
        });
    }

    #[test]
    fn delete_password_can_be_changed_with_the_current_one() {
        tauri::async_runtime::block_on(async {
            let db = connect(Path::new(":memory:")).await.unwrap();
            assert_eq!(get_delete_password(&db).await.unwrap(), "admin");
            assert!(update_delete_password(&db, "otra".into(), "nueva".into())
                .await
                .is_err());
            assert!(update_delete_password(&db, "admin".into(), "   ".into())
                .await
                .is_err());
            update_delete_password(&db, "admin".into(), "  nueva  ".into())
                .await
                .unwrap();
            assert_eq!(get_delete_password(&db).await.unwrap(), "nueva");

            let water = fixture(&db, "Agua").await;
            create_movement_db(&db, movement(water, "in", 1.0))
                .await
                .unwrap();
            assert!(
                delete_movements_db(&db, delete_filter_count("recent", 1), "admin".into())
                    .await
                    .is_err()
            );
            assert_eq!(
                delete_movements_db(&db, delete_filter_count("recent", 1), "nueva".into())
                    .await
                    .unwrap(),
                1
            );
        });
    }

    #[test]
    fn repeated_initialization_is_idempotent() {
        tauri::async_runtime::block_on(async {
            let db = connect(Path::new(":memory:")).await.unwrap();
            fixture(&db, "Agua").await;
            sqlx::query("UPDATE settings SET value='8' WHERE key='stock_low_threshold'")
                .execute(&db)
                .await
                .unwrap();
            sqlx::raw_sql(SCHEMA).execute(&db).await.unwrap();
            sqlx::raw_sql(SCHEMA).execute(&db).await.unwrap();
            assert_eq!(
                sqlx::query_scalar::<_, i64>("SELECT count(*) FROM products")
                    .fetch_one(&db)
                    .await
                    .unwrap(),
                1
            );
            assert_eq!(
                sqlx::query_scalar::<_, String>(
                    "SELECT value FROM settings WHERE key='stock_low_threshold'"
                )
                .fetch_one(&db)
                .await
                .unwrap(),
                "8"
            );
            assert!(sqlx::query("PRAGMA foreign_key_check")
                .fetch_all(&db)
                .await
                .unwrap()
                .is_empty());
        });
    }
    #[test]
    fn demo_seed_is_coherent_and_idempotent() {
        tauri::async_runtime::block_on(async {
            let db = connect(Path::new(":memory:")).await.unwrap();
            seed_demo_data(&db).await.unwrap();
            let first_products: i64 = sqlx::query_scalar("SELECT count(*) FROM products")
                .fetch_one(&db)
                .await
                .unwrap();
            let first_movements: i64 = sqlx::query_scalar("SELECT count(*) FROM movements")
                .fetch_one(&db)
                .await
                .unwrap();
            assert_eq!(first_products, 26);
            assert_eq!(first_movements, 52);
            assert!(sqlx::query("PRAGMA foreign_key_check")
                .fetch_all(&db)
                .await
                .unwrap()
                .is_empty());
            assert_eq!(
                sqlx::query_scalar::<_, i64>("SELECT count(*) FROM products WHERE stock > 0")
                    .fetch_one(&db)
                    .await
                    .unwrap(),
                25
            );
            seed_demo_data(&db).await.unwrap();
            assert_eq!(
                sqlx::query_scalar::<_, i64>("SELECT count(*) FROM products")
                    .fetch_one(&db)
                    .await
                    .unwrap(),
                first_products
            );
            assert_eq!(
                sqlx::query_scalar::<_, i64>("SELECT count(*) FROM movements")
                    .fetch_one(&db)
                    .await
                    .unwrap(),
                first_movements
            );
        });
    }
    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("inventory-tests-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
    #[test]
    fn file_databases_use_wal_and_memory_temp_store() {
        tauri::async_runtime::block_on(async {
            let dir = temp_dir("pragmas");
            let db = connect(&dir.join("inventory.db")).await.unwrap();
            let journal: String = sqlx::query_scalar("PRAGMA journal_mode")
                .fetch_one(&db)
                .await
                .unwrap();
            assert_eq!(journal, "wal");
            let synchronous: i64 = sqlx::query_scalar("PRAGMA synchronous")
                .fetch_one(&db)
                .await
                .unwrap();
            assert_eq!(synchronous, 1);
            let temp_store: i64 = sqlx::query_scalar("PRAGMA temp_store")
                .fetch_one(&db)
                .await
                .unwrap();
            assert_eq!(temp_store, 2);
            db.close().await;
            let _ = std::fs::remove_dir_all(&dir);
        });
    }
    #[test]
    fn connect_creates_missing_parent_directories() {
        tauri::async_runtime::block_on(async {
            let base = temp_dir("missing-parent");
            let nested = base.join("a").join("b").join("inventory.db");
            assert!(!nested.parent().unwrap().exists());
            let db = connect(&nested).await.unwrap();
            assert!(nested.exists());
            db.close().await;
            let _ = std::fs::remove_dir_all(&base);
        });
    }
    #[test]
    fn open_with_recovery_does_not_quarantine_missing_file() {
        let dir = temp_dir("no-quarantine-missing");
        let missing = dir.join("no-existe.db");
        assert!(!missing.exists());
        let recovery = open_with_recovery(&missing);
        assert!(
            recovery.is_ok(),
            "missing dir/file should be created, not quarantined: {:?}",
            recovery.err()
        );
        if let Ok((pool, _)) = recovery {
            tauri::async_runtime::block_on(pool.close());
        }
        assert!(missing.exists());
        let second = open_with_recovery(&missing).unwrap();
        tauri::async_runtime::block_on(second.0.close());
        let _ = std::fs::remove_dir_all(&dir);
        assert!(!should_quarantine(&sqlx::Error::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "test"
        ))));
    }
    #[test]
    fn backup_and_restore_roundtrip_preserves_data() {
        tauri::async_runtime::block_on(async {
            let dir = temp_dir("roundtrip");
            let live = dir.join("inventory.db");
            let backup = dir.join("backup.db");
            let safety = dir.join("safety.db");

            let db = connect(&live).await.unwrap();
            let agua = fixture(&db, "Agua").await;
            create_movement_db(&db, movement(agua, "in", 10.0))
                .await
                .unwrap();
            let state = RwLock::new(db);

            backup_database_db(&*state.read().await, &backup, &live)
                .await
                .unwrap();

            {
                let current = state.read().await;
                let cafe = fixture(&current, "Café").await;
                create_movement_db(&current, movement(cafe, "in", 5.0))
                    .await
                    .unwrap();
            }

            restore_database_db(&state, &live, &backup, &safety)
                .await
                .unwrap();

            let pool = state.read().await;
            let names: Vec<String> = sqlx::query_scalar("SELECT name FROM products ORDER BY name")
                .fetch_all(&*pool)
                .await
                .unwrap();
            assert_eq!(names, vec!["Agua".to_string()]);
            assert_eq!(stock(&pool, agua.0).await, 10.0);
            assert!(sqlx::query("PRAGMA foreign_key_check")
                .fetch_all(&*pool)
                .await
                .unwrap()
                .is_empty());
            drop(pool);

            assert!(safety.exists());
            let safety_db = connect(&safety).await.unwrap();
            let safety_count: i64 = sqlx::query_scalar("SELECT count(*) FROM products")
                .fetch_one(&safety_db)
                .await
                .unwrap();
            assert_eq!(safety_count, 2);
            safety_db.close().await;

            drop(state);
            let _ = std::fs::remove_dir_all(&dir);
        });
    }
    #[test]
    fn restore_copies_pending_wal_entries() {
        tauri::async_runtime::block_on(async {
            let dir = temp_dir("restore-wal");
            let raw = dir.join("raw.db");
            let picked = dir.join("picked.db");
            let live = dir.join("inventory.db");
            let safety = dir.join("safety.db");

            // Base de origen con una transacción que todavía vive en el WAL.
            let raw_pool = connect(&raw).await.unwrap();
            // Una transacción de lectura sobre el WAL impide que un checkpoint
            // lo mueva o lo elimine entre las dos copias.
            let mut holder = SqliteConnection::connect_with(
                &SqliteConnectOptions::new().filename(&raw).read_only(true),
            )
            .await
            .unwrap();
            let cafe = fixture(&raw_pool, "Café").await;
            create_movement_db(&raw_pool, movement(cafe, "in", 7.0))
                .await
                .unwrap();
            let mut snapshot = holder.begin().await.unwrap();
            let snapshot_stock: f64 = sqlx::query_scalar("SELECT stock FROM products WHERE id=?")
                .bind(cafe.0)
                .fetch_one(&mut *snapshot)
                .await
                .unwrap();
            assert_eq!(snapshot_stock, 7.0);

            let raw_wal = with_suffix(&raw, "-wal");
            assert!(raw_wal.exists());
            assert!(std::fs::metadata(&raw_wal).unwrap().len() > 0);

            // Simula una copia manual del par .db + -wal.
            std::fs::copy(&raw, &picked).unwrap();
            std::fs::copy(&raw_wal, with_suffix(&picked, "-wal")).unwrap();
            assert!(with_suffix(&picked, "-wal").exists());
            snapshot.rollback().await.unwrap();
            holder.close().await.unwrap();
            raw_pool.close().await;

            // La validación del respaldo no debe consumir el WAL de origen.
            validate_backup(&picked).await.unwrap();
            assert!(with_suffix(&picked, "-wal").exists());

            let live_pool = connect(&live).await.unwrap();
            fixture(&live_pool, "Agua").await;
            let state = RwLock::new(live_pool);

            restore_database_db(&state, &live, &picked, &safety)
                .await
                .unwrap();

            let pool = state.read().await;
            let names: Vec<String> = sqlx::query_scalar("SELECT name FROM products ORDER BY name")
                .fetch_all(&*pool)
                .await
                .unwrap();
            assert_eq!(names, vec!["Café".to_string()]);
            assert_eq!(stock(&pool, cafe.0).await, 7.0);
            drop(pool);

            drop(state);
            let _ = std::fs::remove_dir_all(&dir);
        });
    }
    #[test]
    fn restore_rejects_invalid_files_and_keeps_data() {
        tauri::async_runtime::block_on(async {
            let dir = temp_dir("invalid");
            let live = dir.join("inventory.db");
            let backup = dir.join("backup.db");
            let safety = dir.join("safety.db");

            let db = connect(&live).await.unwrap();
            fixture(&db, "Agua").await;
            let state = RwLock::new(db);

            std::fs::write(&backup, b"no es sqlite").unwrap();
            let error = restore_database_db(&state, &live, &backup, &safety)
                .await
                .unwrap_err();
            assert_eq!(error.code, "invalid_backup");
            let error = restore_database_db(&state, &live, &live, &safety)
                .await
                .unwrap_err();
            assert_eq!(error.code, "restore_same_file");

            let other = dir.join("other.db");
            let options = SqliteConnectOptions::new()
                .filename(&other)
                .create_if_missing(true);
            let mut conn = SqliteConnection::connect_with(&options).await.unwrap();
            sqlx::raw_sql("CREATE TABLE foo(id INTEGER);")
                .execute(&mut conn)
                .await
                .unwrap();
            conn.close().await.unwrap();
            let error = restore_database_db(&state, &live, &other, &safety)
                .await
                .unwrap_err();
            assert_eq!(error.code, "invalid_backup");
            assert!(!safety.exists());

            let pool = state.read().await;
            let count: i64 = sqlx::query_scalar("SELECT count(*) FROM products")
                .fetch_one(&*pool)
                .await
                .unwrap();
            assert_eq!(count, 1);
            drop(pool);
            drop(state);
            let _ = std::fs::remove_dir_all(&dir);
        });
    }
    #[test]
    fn queries_list_products_with_joined_catalog_data() {
        tauri::async_runtime::block_on(async {
            use crate::queries::list_products_db;

            let db = connect(Path::new(":memory:")).await.unwrap();
            let category = save_catalog_db(&db, catalog("category", None, "Bebidas"))
                .await
                .unwrap();
            let mut input = product(None, "Agua", None);
            input.category_id = Some(category);
            let id = save_product_db(&db, input).await.unwrap();

            let rows = list_products_db(&db, false).await.unwrap();
            let row = rows.iter().find(|row| row.id == id).unwrap();
            assert_eq!(row.base_presentation_name.as_deref(), Some("Unidad"));
            assert_eq!(row.category_name.as_deref(), Some("Bebidas"));
            assert_eq!(row.archived, 0);
            assert!(list_products_db(&db, true).await.unwrap().is_empty());
        });
    }
    #[test]
    fn queries_filter_search_dates_status_and_pagination() {
        tauri::async_runtime::block_on(async {
            use crate::queries::{list_movements_page_db, MovementFilters, DEFAULT_PAGE_SIZE};

            let db = connect(Path::new(":memory:")).await.unwrap();
            let water = fixture(&db, "Agua").await;
            let coffee = fixture(&db, "Café").await;

            let mut plain = movement(water, "in", 10.0);
            plain.notes = Some("sin guion".into());
            create_movement_db(&db, plain).await.unwrap();

            let mut underscore = movement(coffee, "in", 1.0);
            underscore.notes = Some("a_b".into());
            create_movement_db(&db, underscore).await.unwrap();

            let escaped = list_movements_page_db(
                &db,
                &MovementFilters {
                    search: Some("_".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert_eq!(escaped.total, 1);
            assert_eq!(escaped.items[0].notes.as_deref(), Some("a_b"));

            let found = list_movements_page_db(
                &db,
                &MovementFilters {
                    search: Some("café".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert_eq!(found.total, 1);
            assert_eq!(found.items[0].product_id, Some(coffee.0));

            for term in ["CAFÉ", "cafe", "  CAFÉ  "] {
                let normalized = list_movements_page_db(
                    &db,
                    &MovementFilters {
                        search: Some(term.into()),
                        ..Default::default()
                    },
                )
                .await
                .unwrap();
                assert_eq!(normalized.total, 1, "search term {term:?}");
                assert_eq!(normalized.items[0].product_id, Some(coffee.0));
            }

            let by_product = list_movements_page_db(
                &db,
                &MovementFilters {
                    product: Some(water.0),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert_eq!(by_product.total, 1);

            let by_type = list_movements_page_db(
                &db,
                &MovementFilters {
                    movement_type: Some("out".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert_eq!(by_type.total, 0);

            create_movement_db(&db, movement(water, "out", 1.0))
                .await
                .unwrap();
            let outgoing = list_movements_page_db(
                &db,
                &MovementFilters {
                    movement_type: Some("out".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert_eq!(outgoing.total, 1);

            let cancelled = list_movements_page_db(
                &db,
                &MovementFilters {
                    status: Some("cancelled".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert_eq!(cancelled.total, 0);

            cancel_movement_db(&db, 3, "Error de carga".into())
                .await
                .unwrap();
            let cancelled = list_movements_page_db(
                &db,
                &MovementFilters {
                    status: Some("cancelled".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert_eq!(cancelled.total, 1);
            assert!(cancelled.items[0].cancelled_at.is_some());

            // Se añaden DEFAULT_PAGE_SIZE + 3 movimientos: la primera página debe
            // llenarse completa y la segunda conservar los 6 restantes.
            for _ in 0..DEFAULT_PAGE_SIZE + 3 {
                create_movement_db(&db, movement(water, "in", 1.0))
                    .await
                    .unwrap();
            }
            let expected_total = DEFAULT_PAGE_SIZE + 6;
            let first = list_movements_page_db(&db, &MovementFilters::default())
                .await
                .unwrap();
            assert_eq!(first.total, expected_total);
            assert_eq!(first.items.len(), DEFAULT_PAGE_SIZE as usize);
            let second = list_movements_page_db(
                &db,
                &MovementFilters {
                    page: Some(1),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert_eq!(second.total, expected_total);
            assert_eq!(second.items.len(), 6);
        });
    }
    #[test]
    fn queries_find_duplicates_and_read_settings() {
        tauri::async_runtime::block_on(async {
            use crate::queries::{find_duplicate_db, get_settings_db};

            let db = connect(Path::new(":memory:")).await.unwrap();
            let water = fixture(&db, "Agua").await;

            let found = find_duplicate_db(&db, "product", "  agua ", None)
                .await
                .unwrap();
            assert_eq!(found.map(|row| row.id), Some(water.0));
            assert!(find_duplicate_db(&db, "product", "agua", Some(water.0))
                .await
                .unwrap()
                .is_none());

            let supplier = save_catalog_db(&db, catalog("supplier", None, "Proveedor"))
                .await
                .unwrap();
            archive_record_db(&db, "supplier".into(), supplier, false)
                .await
                .unwrap();
            let archived = find_duplicate_db(&db, "supplier", "proveedor", None)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(archived.archived, 1);
            assert!(find_duplicate_db(&db, "unknown", "Proveedor", None)
                .await
                .is_err());

            let defaults = get_settings_db(&db).await.unwrap();
            assert_eq!(defaults.stock_low_threshold, 5.0);
            assert_eq!(defaults.stock_medium_threshold, 20.0);
            assert_eq!(defaults.default_view, "dashboard");
            assert_eq!(defaults.movements_page_size, 50);

            sqlx::query("UPDATE settings SET value='8' WHERE key='stock_low_threshold'")
                .execute(&db)
                .await
                .unwrap();
            sqlx::query("UPDATE settings SET value='inventada' WHERE key='default_view'")
                .execute(&db)
                .await
                .unwrap();
            sqlx::query("UPDATE settings SET value='999' WHERE key='movements_page_size'")
                .execute(&db)
                .await
                .unwrap();
            let updated = get_settings_db(&db).await.unwrap();
            assert_eq!(updated.stock_low_threshold, 8.0);
            assert_eq!(updated.default_view, "dashboard");
            assert_eq!(updated.movements_page_size, 50);
        });
    }
    #[test]
    fn command_errors_expose_stable_codes() {
        tauri::async_runtime::block_on(async {
            let db = connect(Path::new(":memory:")).await.unwrap();
            let water = fixture(&db, "Agua").await;

            let duplicate = save_product_db(&db, product(None, "Agua", None))
                .await
                .unwrap_err();
            assert_eq!(duplicate.code, "duplicate_product");

            let invalid_name = save_product_db(&db, product(None, "   ", None))
                .await
                .unwrap_err();
            assert_eq!(invalid_name.code, "invalid_name");

            let invalid_quantity = create_movement_db(&db, movement(water, "in", 0.0))
                .await
                .unwrap_err();
            assert_eq!(invalid_quantity.code, "invalid_quantity");

            let mut with_supplier = movement(water, "out", 1.0);
            with_supplier.supplier_id = Some(1);
            let supplier = create_movement_db(&db, with_supplier).await.unwrap_err();
            assert_eq!(supplier.code, "supplier_not_allowed");

            let wrong_password =
                delete_movements_db(&db, delete_filter_count("recent", 1), "nope".into())
                    .await
                    .unwrap_err();
            assert_eq!(wrong_password.code, "wrong_password");

            create_movement_db(&db, movement(water, "in", 5.0))
                .await
                .unwrap();
            let archive = archive_record_db(&db, "product".into(), water.0, false)
                .await
                .unwrap_err();
            assert_eq!(archive.code, "archive_requires_zero_stock");

            let missing = archive_record_db(&db, "product".into(), 999, false)
                .await
                .unwrap_err();
            assert_eq!(missing.code, "not_found");

            let bad_kind = archive_record_db(&db, "person".into(), 1, false)
                .await
                .unwrap_err();
            assert_eq!(bad_kind.code, "invalid_operation");

            let invalid_mode = MovementDeleteFilter {
                mode: "nope".into(),
                count: None,
                from: None,
                to: None,
            };
            assert_eq!(
                count_movements_db(&db, &invalid_mode)
                    .await
                    .unwrap_err()
                    .code,
                "invalid_filter"
            );

            let invalid_view = save_settings_db(&db, None, None, Some("inventada".into()), None)
                .await
                .unwrap_err();
            assert_eq!(invalid_view.code, "invalid_view");

            let invalid_thresholds = save_settings_db(&db, Some(10.0), Some(5.0), None, None)
                .await
                .unwrap_err();
            assert_eq!(invalid_thresholds.code, "invalid_thresholds");

            let invalid_page_size = save_settings_db(&db, None, None, None, Some(5))
                .await
                .unwrap_err();
            assert_eq!(invalid_page_size.code, "invalid_page_size");
        });
    }
    #[test]
    fn movement_page_out_of_range_reports_real_total() {
        tauri::async_runtime::block_on(async {
            use crate::queries::{list_movements_page_db, MovementFilters};

            let db = connect(Path::new(":memory:")).await.unwrap();
            let water = fixture(&db, "Agua").await;
            for _ in 0..3 {
                create_movement_db(&db, movement(water, "in", 1.0))
                    .await
                    .unwrap();
            }

            let page = list_movements_page_db(
                &db,
                &MovementFilters {
                    page: Some(9),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert!(page.items.is_empty());
            assert_eq!(page.total, 3);
        });
    }
    #[test]
    fn movement_page_size_from_filter_is_respected() {
        tauri::async_runtime::block_on(async {
            use crate::queries::{list_movements_page_db, MovementFilters, MIN_PAGE_SIZE};

            let db = connect(Path::new(":memory:")).await.unwrap();
            let water = fixture(&db, "Agua").await;
            for _ in 0..25 {
                create_movement_db(&db, movement(water, "in", 1.0))
                    .await
                    .unwrap();
            }

            let first = list_movements_page_db(
                &db,
                &MovementFilters {
                    page_size: Some(10),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert_eq!(first.total, 25);
            assert_eq!(first.items.len(), 10);

            let third = list_movements_page_db(
                &db,
                &MovementFilters {
                    page_size: Some(10),
                    page: Some(2),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert_eq!(third.total, 25);
            assert_eq!(third.items.len(), 5);

            // Un tamaño fuera del rango permitido se acota al mínimo.
            let clamped = list_movements_page_db(
                &db,
                &MovementFilters {
                    page_size: Some(1),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert_eq!(clamped.items.len(), MIN_PAGE_SIZE as usize);
        });
    }
    #[test]
    fn search_escapes_percent_and_backslash() {
        tauri::async_runtime::block_on(async {
            use crate::queries::{escape_like, list_movements_page_db, MovementFilters};

            assert_eq!(escape_like("100%_\\"), "100\\%\\_\\\\");
            assert_eq!(escape_like("plain"), "plain");

            let db = connect(Path::new(":memory:")).await.unwrap();
            let water = fixture(&db, "Agua").await;
            let mut first = movement(water, "in", 1.0);
            first.notes = Some("descuento 100%".into());
            create_movement_db(&db, first).await.unwrap();
            let mut second = movement(water, "in", 1.0);
            second.notes = Some("sin descuento".into());
            create_movement_db(&db, second).await.unwrap();

            let found = list_movements_page_db(
                &db,
                &MovementFilters {
                    search: Some("%".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert_eq!(found.total, 1);
            assert_eq!(found.items[0].notes.as_deref(), Some("descuento 100%"));
        });
    }
    #[test]
    fn search_covers_reasons_and_backfills_migrated_text() {
        tauri::async_runtime::block_on(async {
            use crate::queries::{list_movements_page_db, MovementFilters};

            let db = connect(Path::new(":memory:")).await.unwrap();
            let water = fixture(&db, "Agua").await;

            let mut adjusted = movement(water, "in", 2.0);
            adjusted.adjustment = true;
            adjusted.reason = Some("Merma por rotura".into());
            adjusted.notes = Some("Revisión de almacén".into());
            create_movement_db(&db, adjusted).await.unwrap();

            for term in ["rotura", "ROTURA", "revision"] {
                let page = list_movements_page_db(
                    &db,
                    &MovementFilters {
                        search: Some(term.into()),
                        ..Default::default()
                    },
                )
                .await
                .unwrap();
                assert_eq!(page.total, 1, "search term {term:?}");
            }

            // Simula una base anterior a search_text y comprueba el relleno.
            sqlx::query("UPDATE movements SET search_text=''")
                .execute(&db)
                .await
                .unwrap();
            sanitize_database_state(&db).await.unwrap();
            let page = list_movements_page_db(
                &db,
                &MovementFilters {
                    search: Some("ROTURA".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert_eq!(page.total, 1);

            // Anular añade el motivo de anulación al texto de búsqueda.
            let id: i64 = sqlx::query_scalar("SELECT id FROM movements LIMIT 1")
                .fetch_one(&db)
                .await
                .unwrap();
            cancel_movement_db(&db, id, "Anulación por error".into())
                .await
                .unwrap();
            let page = list_movements_page_db(
                &db,
                &MovementFilters {
                    search: Some("ANULACION".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert_eq!(page.total, 1);
        });
    }
    #[test]
    fn save_settings_persists_valid_values() {
        tauri::async_runtime::block_on(async {
            use crate::queries::get_settings_db;

            let db = connect(Path::new(":memory:")).await.unwrap();
            save_settings_db(&db, Some(3.0), Some(9.0), None, None)
                .await
                .unwrap();
            save_settings_db(&db, None, None, Some("products".into()), None)
                .await
                .unwrap();
            save_settings_db(&db, None, None, None, Some(200))
                .await
                .unwrap();

            let settings = get_settings_db(&db).await.unwrap();
            assert_eq!(settings.stock_low_threshold, 3.0);
            assert_eq!(settings.stock_medium_threshold, 9.0);
            assert_eq!(settings.default_view, "products");
            assert_eq!(settings.movements_page_size, 200);
        });
    }
    #[test]
    fn backup_failure_keeps_previous_file_and_cleans_temp() {
        tauri::async_runtime::block_on(async {
            let dir = temp_dir("backup-failure");
            let live = dir.join("inventory.db");
            let db = connect(&live).await.unwrap();
            fixture(&db, "Agua").await;

            let dest = dir.join("dest-as-directory");
            std::fs::create_dir(&dest).unwrap();
            let error = backup_database_db(&db, &dest, &live).await.unwrap_err();
            assert_eq!(error.code, "backup_failed");
            assert!(dest.is_dir());
            assert!(!with_suffix(&dest, ".tmp").exists());

            let missing = dir.join("missing").join("backup.db");
            let error = backup_database_db(&db, &missing, &live).await.unwrap_err();
            assert_eq!(error.code, "backup_folder_missing");

            db.close().await;
            let _ = std::fs::remove_dir_all(&dir);
        });
    }
    #[test]
    fn backup_rejects_live_database_path() {
        tauri::async_runtime::block_on(async {
            let dir = temp_dir("backup-live");
            let live = dir.join("inventory.db");
            let db = connect(&live).await.unwrap();
            fixture(&db, "Agua").await;

            let error = backup_database_db(&db, &live, &live).await.unwrap_err();
            assert_eq!(error.code, "backup_same_file");
            assert_eq!(
                sqlx::query_scalar::<_, i64>("SELECT count(*) FROM products")
                    .fetch_one(&db)
                    .await
                    .unwrap(),
                1
            );

            db.close().await;
            let _ = std::fs::remove_dir_all(&dir);
        });
    }
    #[test]
    fn save_catalog_update_missing_record_is_rejected() {
        tauri::async_runtime::block_on(async {
            let db = connect(Path::new(":memory:")).await.unwrap();

            let supplier = save_catalog_db(&db, catalog("supplier", Some(999), "Fantasma"))
                .await
                .unwrap_err();
            assert_eq!(supplier.code, "not_found");
            let category = save_catalog_db(&db, catalog("category", Some(999), "Fantasma"))
                .await
                .unwrap_err();
            assert_eq!(category.code, "not_found");

            assert_eq!(
                sqlx::query_scalar::<_, i64>("SELECT count(*) FROM suppliers")
                    .fetch_one(&db)
                    .await
                    .unwrap(),
                0
            );
            assert_eq!(
                sqlx::query_scalar::<_, i64>("SELECT count(*) FROM categories")
                    .fetch_one(&db)
                    .await
                    .unwrap(),
                0
            );
        });
    }
    #[test]
    fn validate_backup_rejects_wrong_schema() {
        tauri::async_runtime::block_on(async {
            let dir = temp_dir("backup-schema");
            let path = dir.join("wrong.db");
            let options = SqliteConnectOptions::new()
                .filename(&path)
                .create_if_missing(true);
            let mut conn = SqliteConnection::connect_with(&options).await.unwrap();
            sqlx::raw_sql(
                "CREATE TABLE categories(id INTEGER);
                 CREATE TABLE suppliers(id INTEGER);
                 CREATE TABLE products(id INTEGER);
                 CREATE TABLE presentations(id INTEGER);
                 CREATE TABLE movements(id INTEGER);
                 CREATE TABLE settings(key TEXT, value TEXT);",
            )
            .execute(&mut conn)
            .await
            .unwrap();
            conn.close().await.unwrap();

            let error = validate_backup(&path).await.unwrap_err();
            assert_eq!(error.code, "invalid_backup");
            let _ = std::fs::remove_dir_all(&dir);
        });
    }
    #[test]
    fn validate_backup_rejects_foreign_key_violations() {
        tauri::async_runtime::block_on(async {
            let dir = temp_dir("backup-fk");
            let path = dir.join("orphan.db");
            let db = connect(&path).await.unwrap();
            db.close().await;

            let options = SqliteConnectOptions::new().filename(&path);
            let mut conn = SqliteConnection::connect_with(&options).await.unwrap();
            sqlx::query("PRAGMA foreign_keys=OFF")
                .execute(&mut conn)
                .await
                .unwrap();
            sqlx::query(
                "INSERT INTO movements(product_id,type,quantity,presentation_id,presentation_name,product_name,factor,base_quantity)
                 VALUES(999,'in',1,999,'X','X',1,1)",
            )
            .execute(&mut conn)
            .await
            .unwrap();
            conn.close().await.unwrap();

            let error = validate_backup(&path).await.unwrap_err();
            assert_eq!(error.code, "invalid_backup");
            let _ = std::fs::remove_dir_all(&dir);
        });
    }
    #[test]
    fn corrupt_database_is_quarantined_and_recreated() {
        let dir = temp_dir("quarantine");
        let live = dir.join("inventory.db");
        std::fs::write(&live, b"esto no es sqlite").unwrap();

        tauri::async_runtime::block_on(async {
            assert!(connect(&live).await.is_err());
        });

        let (db, notice) = open_with_recovery(&live).unwrap();
        let notice = notice.expect("debe avisar de la recuperación");
        assert!(notice.contains("corrupt"));
        assert!(std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(Result::ok)
            .any(|entry| entry.file_name().to_string_lossy().contains(".corrupt-")));

        tauri::async_runtime::block_on(async {
            fixture(&db, "Agua").await;
            db.close().await;
        });
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn movement_page_index_is_clamped_without_overflow() {
        tauri::async_runtime::block_on(async {
            use crate::queries::{list_movements_page_db, MovementFilters};

            let db = connect(Path::new(":memory:")).await.unwrap();
            let water = fixture(&db, "Agua").await;
            for _ in 0..3 {
                create_movement_db(&db, movement(water, "in", 1.0))
                    .await
                    .unwrap();
            }
            let page = list_movements_page_db(
                &db,
                &MovementFilters {
                    page: Some(i64::MAX),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert!(page.items.is_empty());
            assert_eq!(page.total, 3);
        });
    }

    #[test]
    fn registered_movement_supplier_can_be_added_updated_and_cleared() {
        tauri::async_runtime::block_on(async {
            use crate::queries::{list_movements_page_db, MovementFilters};

            let db = connect(Path::new(":memory:")).await.unwrap();
            let a = fixture(&db, "Agua").await;
            let supplier_1 = save_catalog_db(&db, catalog("supplier", None, "Proveedor 1"))
                .await
                .unwrap();
            let supplier_2 = save_catalog_db(&db, catalog("supplier", None, "Proveedor 2"))
                .await
                .unwrap();

            // Crear movimiento sin proveedor
            let input = movement(a, "in", 3.0);
            create_movement_db(&db, input).await.unwrap();

            let mov_id: i64 = sqlx::query_scalar("SELECT id FROM movements WHERE type='in'")
                .fetch_one(&db)
                .await
                .unwrap();

            // Asignar proveedor 1
            update_movement_supplier_db(&db, mov_id, Some(supplier_1))
                .await
                .unwrap();
            let (sid, sname): (Option<i64>, Option<String>) =
                sqlx::query_as("SELECT supplier_id, supplier_name FROM movements WHERE id=?")
                    .bind(mov_id)
                    .fetch_one(&db)
                    .await
                    .unwrap();
            assert_eq!(sid, Some(supplier_1));
            assert_eq!(sname.as_deref(), Some("Proveedor 1"));

            let assigned = list_movements_page_db(
                &db,
                &MovementFilters {
                    search: Some("PROVEEDOR 1".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert_eq!(assigned.total, 1);

            // Cambiar a proveedor 2
            update_movement_supplier_db(&db, mov_id, Some(supplier_2))
                .await
                .unwrap();
            let (sid, sname): (Option<i64>, Option<String>) =
                sqlx::query_as("SELECT supplier_id, supplier_name FROM movements WHERE id=?")
                    .bind(mov_id)
                    .fetch_one(&db)
                    .await
                    .unwrap();
            assert_eq!(sid, Some(supplier_2));
            assert_eq!(sname.as_deref(), Some("Proveedor 2"));

            let previous = list_movements_page_db(
                &db,
                &MovementFilters {
                    search: Some("PROVEEDOR 1".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert_eq!(previous.total, 0);
            let replaced = list_movements_page_db(
                &db,
                &MovementFilters {
                    search: Some("PROVEEDOR 2".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert_eq!(replaced.total, 1);

            // Quitar proveedor
            update_movement_supplier_db(&db, mov_id, None)
                .await
                .unwrap();
            let (sid, sname): (Option<i64>, Option<String>) =
                sqlx::query_as("SELECT supplier_id, supplier_name FROM movements WHERE id=?")
                    .bind(mov_id)
                    .fetch_one(&db)
                    .await
                    .unwrap();
            assert_eq!(sid, None);
            assert_eq!(sname, None);

            let cleared = list_movements_page_db(
                &db,
                &MovementFilters {
                    search: Some("PROVEEDOR 2".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert_eq!(cleared.total, 0);

            // Rechaza movimientos anulados
            cancel_movement_db(&db, mov_id, "anulación".into())
                .await
                .unwrap();
            assert_eq!(
                update_movement_supplier_db(&db, mov_id, Some(supplier_1))
                    .await
                    .unwrap_err()
                    .code,
                "cancelled_movement"
            );

            // Rechaza movimientos de salida
            let in_for_out = movement(a, "in", 2.0);
            create_movement_db(&db, in_for_out).await.unwrap();
            let out_input = movement(a, "out", 1.0);
            create_movement_db(&db, out_input).await.unwrap();
            let out_id: i64 = sqlx::query_scalar("SELECT id FROM movements WHERE type='out'")
                .fetch_one(&db)
                .await
                .unwrap();
            assert_eq!(
                update_movement_supplier_db(&db, out_id, Some(supplier_1))
                    .await
                    .unwrap_err()
                    .code,
                "supplier_not_allowed"
            );
        });
    }

    #[test]
    fn product_default_supplier_can_be_saved_updated_and_migrated() {
        tauri::async_runtime::block_on(async {
            use crate::queries::list_products_db;

            let db = connect(Path::new(":memory:")).await.unwrap();
            let supplier = save_catalog_db(&db, catalog("supplier", None, "Distribuidora"))
                .await
                .unwrap();

            // Guardar producto con proveedor por defecto
            let mut prod = product(None, "Yerba", None);
            prod.default_supplier_id = Some(supplier);
            let prod_id = save_product_db(&db, prod).await.unwrap();

            let rows = list_products_db(&db, false).await.unwrap();
            let found = rows.into_iter().find(|p| p.id == prod_id).unwrap();
            assert_eq!(found.default_supplier_id, Some(supplier));
            assert_eq!(
                found.default_supplier_name.as_deref(),
                Some("Distribuidora")
            );

            // Actualizar a None (quitar proveedor por defecto)
            let mut update_prod = product(Some(prod_id), "Yerba", None);
            update_prod.default_supplier_id = None;
            save_product_db(&db, update_prod).await.unwrap();

            let rows = list_products_db(&db, false).await.unwrap();
            let found = rows.into_iter().find(|p| p.id == prod_id).unwrap();
            assert_eq!(found.default_supplier_id, None);
            assert_eq!(found.default_supplier_name, None);

            // Rechaza proveedor inexistente
            let mut invalid = product(None, "Café", None);
            invalid.default_supplier_id = Some(9999);
            assert_eq!(
                save_product_db(&db, invalid).await.unwrap_err().code,
                "unavailable"
            );

            // Rechaza proveedor archivado
            archive_record_db(&db, "supplier".into(), supplier, false)
                .await
                .unwrap();
            let mut archived_supp = product(None, "Té", None);
            archived_supp.default_supplier_id = Some(supplier);
            assert_eq!(
                save_product_db(&db, archived_supp).await.unwrap_err().code,
                "unavailable"
            );
        });
    }

    #[test]
    fn product_stock_thresholds_can_be_configured_updated_and_migrated() {
        tauri::async_runtime::block_on(async {
            use crate::queries::list_products_db;

            let db = connect(Path::new(":memory:")).await.unwrap();

            // 1. Guardar producto con umbrales personalizados
            let mut prod = product(None, "Arroz", None);
            prod.stock_low_threshold = Some(3.0);
            prod.stock_medium_threshold = Some(12.0);
            prod.ignore_stock_alerts = Some(true);
            let prod_id = save_product_db(&db, prod).await.unwrap();

            let rows = list_products_db(&db, false).await.unwrap();
            let found = rows.into_iter().find(|p| p.id == prod_id).unwrap();
            assert_eq!(found.stock_low_threshold, Some(3.0));
            assert_eq!(found.stock_medium_threshold, Some(12.0));
            assert_eq!(found.ignore_stock_alerts, 1);

            // 2. Modificar umbrales
            let mut update_prod = product(Some(prod_id), "Arroz", None);
            update_prod.stock_low_threshold = Some(6.0);
            update_prod.stock_medium_threshold = Some(24.0);
            update_prod.ignore_stock_alerts = Some(false);
            save_product_db(&db, update_prod).await.unwrap();

            let rows = list_products_db(&db, false).await.unwrap();
            let found = rows.into_iter().find(|p| p.id == prod_id).unwrap();
            assert_eq!(found.stock_low_threshold, Some(6.0));
            assert_eq!(found.stock_medium_threshold, Some(24.0));
            assert_eq!(found.ignore_stock_alerts, 0);

            // 3. Volver a umbrales globales (None, None)
            let mut reset_prod = product(Some(prod_id), "Arroz", None);
            reset_prod.stock_low_threshold = None;
            reset_prod.stock_medium_threshold = None;
            save_product_db(&db, reset_prod).await.unwrap();

            let rows = list_products_db(&db, false).await.unwrap();
            let found = rows.into_iter().find(|p| p.id == prod_id).unwrap();
            assert_eq!(found.stock_low_threshold, None);
            assert_eq!(found.stock_medium_threshold, None);

            // 4. Rechazar bajo >= medio
            let mut invalid_range = product(None, "Fideos", None);
            invalid_range.stock_low_threshold = Some(15.0);
            invalid_range.stock_medium_threshold = Some(10.0);
            assert_eq!(
                save_product_db(&db, invalid_range).await.unwrap_err().code,
                "invalid_thresholds"
            );

            // 5. Rechazar bajo negativo
            let mut invalid_negative = product(None, "Sal", None);
            invalid_negative.stock_low_threshold = Some(-1.0);
            invalid_negative.stock_medium_threshold = Some(10.0);
            assert_eq!(
                save_product_db(&db, invalid_negative)
                    .await
                    .unwrap_err()
                    .code,
                "invalid_thresholds"
            );

            // 6. Rechazar definir sólo uno de los dos límites
            let mut only_low = product(None, "Azúcar", None);
            only_low.stock_low_threshold = Some(5.0);
            assert_eq!(
                save_product_db(&db, only_low).await.unwrap_err().code,
                "invalid_thresholds"
            );

            // 7. Migración desde base de datos heredada sin columnas de umbrales
            let dir = temp_dir("migrate-legacy-thresholds");
            std::fs::create_dir_all(&dir).unwrap();
            let file = dir.join("inventory.db");
            let legacy_sql = r#"
                CREATE TABLE products (
                    id INTEGER PRIMARY KEY, name TEXT NOT NULL, name_key TEXT NOT NULL UNIQUE,
                    description TEXT, category_id INTEGER, default_supplier_id INTEGER,
                    base_presentation_id INTEGER NOT NULL, stock REAL NOT NULL DEFAULT 0,
                    archived INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL DEFAULT (datetime('now')),
                    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
                );
                CREATE TABLE presentations (
                    id INTEGER PRIMARY KEY, product_id INTEGER NOT NULL REFERENCES products(id),
                    name TEXT NOT NULL, name_key TEXT NOT NULL, factor REAL NOT NULL,
                    archived INTEGER NOT NULL DEFAULT 0,
                    UNIQUE(product_id, id)
                );
                CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT NOT NULL, name_key TEXT NOT NULL UNIQUE, color TEXT, icon TEXT);
                CREATE TABLE suppliers (id INTEGER PRIMARY KEY, name TEXT NOT NULL, name_key TEXT NOT NULL UNIQUE, contact TEXT, notes TEXT, archived INTEGER NOT NULL DEFAULT 0);
                CREATE TABLE movements (
                    id INTEGER PRIMARY KEY, product_id INTEGER REFERENCES products(id), type TEXT NOT NULL,
                    quantity REAL NOT NULL, presentation_id INTEGER, presentation_name TEXT NOT NULL,
                    product_name TEXT NOT NULL, factor REAL NOT NULL, base_quantity REAL NOT NULL,
                    supplier_id INTEGER REFERENCES suppliers(id), supplier_name TEXT, notes TEXT,
                    reason TEXT, kind TEXT NOT NULL DEFAULT 'regular', created_at TEXT NOT NULL DEFAULT (datetime('now')),
                    cancelled_at TEXT, cancellation_reason TEXT
                );
                CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                INSERT INTO products(id, name, name_key, base_presentation_id, stock) VALUES(1, 'Harina', 'harina', 1, 10);
                INSERT INTO presentations(id, product_id, name, name_key, factor) VALUES(1, 1, 'Kilo', 'kilo', 1.0);
            "#;
            {
                let options = SqliteConnectOptions::new()
                    .filename(&file)
                    .create_if_missing(true);
                let raw = SqlitePoolOptions::new()
                    .connect_with(options)
                    .await
                    .unwrap();
                sqlx::raw_sql(legacy_sql).execute(&raw).await.unwrap();
                raw.close().await;
            }
            // Abrir con connect migra automáticamente
            let migrated = connect(&file).await.unwrap();
            let rows = list_products_db(&migrated, false).await.unwrap();
            let harina = rows.into_iter().find(|p| p.id == 1).unwrap();
            assert_eq!(harina.name, "Harina");
            assert_eq!(harina.stock_low_threshold, None);
            assert_eq!(harina.stock_medium_threshold, None);
            assert_eq!(harina.ignore_stock_alerts, 0);
        });
    }

    #[test]
    fn archiving_supplier_clears_product_default_supplier() {
        tauri::async_runtime::block_on(async {
            use crate::queries::list_products_db;

            let db = connect(Path::new(":memory:")).await.unwrap();
            let supplier = save_catalog_db(&db, catalog("supplier", None, "Proveedor Principal"))
                .await
                .unwrap();

            let mut prod = product(None, "Azúcar", None);
            prod.default_supplier_id = Some(supplier);
            let prod_id = save_product_db(&db, prod).await.unwrap();

            // Verificar que inicialmente tiene el proveedor asignado
            let rows = list_products_db(&db, false).await.unwrap();
            let found = rows.into_iter().find(|p| p.id == prod_id).unwrap();
            assert_eq!(found.default_supplier_id, Some(supplier));

            // Archivar el proveedor
            archive_record_db(&db, "supplier".into(), supplier, false)
                .await
                .unwrap();

            // Verificar que el producto quedó sin proveedor por defecto
            let rows = list_products_db(&db, false).await.unwrap();
            let found = rows.into_iter().find(|p| p.id == prod_id).unwrap();
            assert_eq!(found.default_supplier_id, None);
            assert_eq!(found.default_supplier_name, None);

            // El producto se puede editar normalmente sin error de proveedor no disponible
            let update_prod = product(Some(prod_id), "Azúcar Blanco", None);
            save_product_db(&db, update_prod).await.unwrap();
        });
    }

    #[test]
    fn count_movements_respects_recent_and_oldest_limit() {
        tauri::async_runtime::block_on(async {
            let db = connect(Path::new(":memory:")).await.unwrap();
            let water = fixture(&db, "Agua").await;

            for _ in 0..10 {
                create_movement_db(&db, movement(water, "in", 1.0))
                    .await
                    .unwrap();
            }

            let recent_filter = MovementDeleteFilter {
                mode: "recent".into(),
                count: Some(3),
                from: None,
                to: None,
            };
            let count_recent = count_movements_db(&db, &recent_filter).await.unwrap();
            assert_eq!(count_recent, 3);

            let oldest_filter = MovementDeleteFilter {
                mode: "oldest".into(),
                count: Some(5),
                from: None,
                to: None,
            };
            let count_oldest = count_movements_db(&db, &oldest_filter).await.unwrap();
            assert_eq!(count_oldest, 5);

            let excess_filter = MovementDeleteFilter {
                mode: "recent".into(),
                count: Some(50),
                from: None,
                to: None,
            };
            let count_excess = count_movements_db(&db, &excess_filter).await.unwrap();
            assert_eq!(count_excess, 10);
        });
    }

    #[test]
    fn restore_rejects_safety_backup_path() {
        tauri::async_runtime::block_on(async {
            let dir = temp_dir("restore-safety-path");
            let dest = dir.join("inventory.db");
            let db = connect(&dest).await.unwrap();
            fixture(&db, "Agua").await;
            let safety = dir.join("pre-restore-backup.db");
            std::fs::write(&safety, b"dummy").unwrap();

            let rw = RwLock::new(db);
            let err = restore_database_db(&rw, &dest, &safety, &safety)
                .await
                .unwrap_err();
            assert_eq!(err.code, "restore_same_file");
            let pool = rw.into_inner();
            pool.close().await;
            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    #[test]
    fn duplicate_factor_1_presentations_are_repaired_on_startup() {
        let dir = temp_dir("repair-duplicate-bases");
        let file = dir.join("inventory.db");

        // Crear base con producto que tiene dos presentaciones activas con factor = 1
        let raw_sql = r#"
            CREATE TABLE products (
                id INTEGER PRIMARY KEY, name TEXT NOT NULL, name_key TEXT NOT NULL UNIQUE,
                description TEXT, category_id INTEGER, default_supplier_id INTEGER,
                base_presentation_id INTEGER NOT NULL, stock REAL NOT NULL DEFAULT 0,
                stock_low_threshold REAL, stock_medium_threshold REAL, ignore_stock_alerts INTEGER NOT NULL DEFAULT 0,
                archived INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            CREATE TABLE presentations (
                id INTEGER PRIMARY KEY, product_id INTEGER NOT NULL REFERENCES products(id),
                name TEXT NOT NULL, name_key TEXT NOT NULL, factor REAL NOT NULL,
                archived INTEGER NOT NULL DEFAULT 0,
                UNIQUE(product_id, id)
            );
            CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT NOT NULL, name_key TEXT NOT NULL UNIQUE, color TEXT, icon TEXT);
            CREATE TABLE suppliers (id INTEGER PRIMARY KEY, name TEXT NOT NULL, name_key TEXT NOT NULL UNIQUE, contact TEXT, notes TEXT, archived INTEGER NOT NULL DEFAULT 0);
            CREATE TABLE movements (
                id INTEGER PRIMARY KEY, product_id INTEGER REFERENCES products(id), type TEXT NOT NULL,
                quantity REAL NOT NULL, presentation_id INTEGER, presentation_name TEXT NOT NULL,
                product_name TEXT NOT NULL, factor REAL NOT NULL, base_quantity REAL NOT NULL,
                supplier_id INTEGER REFERENCES suppliers(id), supplier_name TEXT, notes TEXT,
                reason TEXT, kind TEXT NOT NULL DEFAULT 'regular', created_at TEXT NOT NULL DEFAULT (datetime('now')),
                cancelled_at TEXT, cancellation_reason TEXT
            );
            CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
            INSERT INTO products(id, name, name_key, base_presentation_id, stock) VALUES(1, 'Aceite', 'aceite', 1, 5);
            INSERT INTO presentations(id, product_id, name, name_key, factor, archived) VALUES(1, 1, 'Litro', 'litro', 1.0, 0);
            INSERT INTO presentations(id, product_id, name, name_key, factor, archived) VALUES(2, 1, 'Botella 1L', 'botella 1l', 1.0, 0);
        "#;
        tauri::async_runtime::block_on(async {
            let options = SqliteConnectOptions::new()
                .filename(&file)
                .create_if_missing(true);
            let raw = SqlitePoolOptions::new()
                .connect_with(options)
                .await
                .unwrap();
            sqlx::raw_sql(raw_sql).execute(&raw).await.unwrap();
            raw.close().await;
        });

        // connect / open_with_recovery debe sanear las duplicadas sin fallar y sin activar cuarentena
        let (db, notice) = open_with_recovery(&file).unwrap();
        assert!(notice.is_none());

        tauri::async_runtime::block_on(async {
            let active_bases: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM presentations WHERE product_id = 1 AND factor = 1 AND archived = 0"
            )
            .fetch_one(&db)
            .await
            .unwrap();
            assert_eq!(active_bases, 1);

            db.close().await;
            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    #[test]
    fn startup_repairs_missing_base_when_unidad_name_is_taken() {
        tauri::async_runtime::block_on(async {
            let db = connect(Path::new(":memory:")).await.unwrap();
            let (product_id, _) = fixture(&db, "Aceite").await;
            // La única presentación se archiva y deja de ser factor 1, de modo
            // que el saneamiento debe crear una base nueva sin chocar con el
            // nombre «Unidad» ya ocupado por esta fila.
            sqlx::query(
                "UPDATE presentations SET factor = 10.0, archived = 1 WHERE product_id = ?",
            )
            .bind(product_id)
            .execute(&db)
            .await
            .unwrap();

            sanitize_database_state(&db).await.unwrap();

            let row = sqlx::query(
                "SELECT p.base_presentation_id, pr.name FROM products p
                 JOIN presentations pr ON pr.id = p.base_presentation_id
                 WHERE p.id = ? AND pr.factor = 1 AND pr.archived = 0",
            )
            .bind(product_id)
            .fetch_one(&db)
            .await
            .unwrap();
            let base_id: i64 = row.get(0);
            let base_name: String = row.get(1);
            assert!(base_id > 0);
            assert_eq!(base_name, "Unidad 2");

            let active_bases: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM presentations WHERE product_id = ? AND factor = 1 AND archived = 0",
            )
            .bind(product_id)
            .fetch_one(&db)
            .await
            .unwrap();
            assert_eq!(active_bases, 1);

            db.close().await;
        });
    }

    #[test]
    fn get_settings_resets_inverted_thresholds() {
        tauri::async_runtime::block_on(async {
            use crate::queries::get_settings_db;

            let db = connect(Path::new(":memory:")).await.unwrap();
            sqlx::query("UPDATE settings SET value='30' WHERE key='stock_low_threshold'")
                .execute(&db)
                .await
                .unwrap();
            sqlx::query("UPDATE settings SET value='10' WHERE key='stock_medium_threshold'")
                .execute(&db)
                .await
                .unwrap();

            let settings = get_settings_db(&db).await.unwrap();
            assert_eq!(settings.stock_low_threshold, 5.0);
            assert_eq!(settings.stock_medium_threshold, 20.0);
        });
    }

    #[test]
    fn save_product_allows_swapping_presentation_names() {
        tauri::async_runtime::block_on(async {
            let db = connect(Path::new(":memory:")).await.unwrap();
            let mut initial = product(None, "Botella", None);
            initial.presentations.push(PresentationInput {
                id: None,
                name: "Pack".into(),
                factor: 6.0,
            });
            let pid = save_product_db(&db, initial).await.unwrap();
            let rows: Vec<(i64, String, f64)> = sqlx::query_as(
                "SELECT id, name, factor FROM presentations WHERE product_id=? AND archived=0 ORDER BY factor ASC",
            )
            .bind(pid)
            .fetch_all(&db)
            .await
            .unwrap();
            assert_eq!(rows.len(), 2);

            let mut swapped = product(Some(pid), "Botella", Some(rows[0].0));
            swapped.presentations = vec![
                PresentationInput {
                    id: Some(rows[0].0),
                    name: "Pack".into(),
                    factor: 1.0,
                },
                PresentationInput {
                    id: Some(rows[1].0),
                    name: "Unidad".into(),
                    factor: 6.0,
                },
            ];
            save_product_db(&db, swapped).await.unwrap();

            let updated: Vec<(i64, String)> = sqlx::query_as(
                "SELECT id, name FROM presentations WHERE product_id=? AND archived=0 ORDER BY factor ASC",
            )
            .bind(pid)
            .fetch_all(&db)
            .await
            .unwrap();
            assert_eq!(updated[0].1, "Pack");
            assert_eq!(updated[1].1, "Unidad");
        });
    }

    #[test]
    fn ensure_positive_quantity_handles_large_decimals() {
        assert!(ensure_positive_quantity(999_999_999.123456).is_ok());
        assert!(ensure_positive_quantity(0.000001).is_ok());
        assert!(ensure_positive_quantity(1.0000001).is_err());
    }

    #[test]
    fn save_settings_upserts_missing_rows() {
        tauri::async_runtime::block_on(async {
            use crate::queries::get_settings_db;

            let db = connect(Path::new(":memory:")).await.unwrap();
            sqlx::query(
                "DELETE FROM settings WHERE key IN ('stock_low_threshold','stock_medium_threshold','default_view')",
            )
            .execute(&db)
            .await
            .unwrap();

            save_settings_db(&db, Some(3.0), Some(15.0), Some("products".into()), None)
                .await
                .unwrap();

            let settings = get_settings_db(&db).await.unwrap();
            assert_eq!(settings.stock_low_threshold, 3.0);
            assert_eq!(settings.stock_medium_threshold, 15.0);
            assert_eq!(settings.default_view, "products");
        });
    }
}
