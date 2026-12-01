use sqlx::{
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
    Row,
};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tauri::{AppHandle, Manager, State};

use super::{movement_search_text, CommandError, Db};

pub(super) const SCHEMA: &str = include_str!("../schema.sql");

const BASE_PRESENTATION_CONSTRAINTS: &str = r#"
CREATE UNIQUE INDEX IF NOT EXISTS one_active_base ON presentations(product_id) WHERE factor=1 AND archived=0;
CREATE TRIGGER IF NOT EXISTS validate_product_base BEFORE UPDATE OF base_presentation_id ON products
WHEN NOT EXISTS(SELECT 1 FROM presentations WHERE id=NEW.base_presentation_id AND product_id=NEW.id AND factor=1 AND archived=0)
BEGIN SELECT RAISE(ABORT,'La presentación base debe estar activa y tener factor 1'); END;
"#;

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

pub(crate) fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut value = path.as_os_str().to_os_string();
    value.push(suffix);
    PathBuf::from(value)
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
pub(super) async fn sanitize_database_state(db: &Db) -> Result<(), sqlx::Error> {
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
            _ => match pres_ids.first().copied() {
                Some(first) => first,
                None => continue,
            },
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

    // 3b. Corregir productos cuya `base_presentation_id` no coincide con su
    // única presentación activa con factor = 1.
    sqlx::query(
        "UPDATE products
         SET base_presentation_id = (
             SELECT pr.id FROM presentations pr
             WHERE pr.product_id = products.id AND pr.factor = 1 AND pr.archived = 0
             ORDER BY pr.id ASC
             LIMIT 1
         )
         WHERE base_presentation_id IS NULL
            OR NOT EXISTS (
                SELECT 1 FROM presentations pr
                WHERE pr.id = products.base_presentation_id
                  AND pr.product_id = products.id
                  AND pr.factor = 1
                  AND pr.archived = 0
            )",
    )
    .execute(&mut *tx)
    .await?;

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
pub(super) async fn seed_demo_data(db: &Db) -> Result<(), sqlx::Error> {
    let mut tx = db.begin().await?;
    let product_count: i64 = sqlx::query_scalar("SELECT count(*) FROM products")
        .fetch_one(&mut *tx)
        .await?;
    if product_count > 0 {
        tx.rollback().await?;
        return Ok(());
    }
    sqlx::raw_sql(include_str!("../seed.sql"))
        .execute(&mut *tx)
        .await?;
    tx.commit().await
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
pub(super) fn should_quarantine(error: &sqlx::Error) -> bool {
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
