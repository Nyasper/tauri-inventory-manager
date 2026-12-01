use serde::Serialize;
use sqlx::{sqlite::SqliteConnectOptions, Connection, Row, SqliteConnection};
use std::path::{Path, PathBuf};
use tauri::{async_runtime::RwLock, AppHandle, State};

use crate::queries::get_settings_db;

use super::{
    db::{connect, db_path, with_suffix},
    CommandError, Db, DbState,
};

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
pub(super) async fn validate_backup(path: &Path) -> Result<(), CommandError> {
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

/// Comprueba si `candidate` apunta a la base de datos activa o a alguno de sus
/// archivos auxiliares (`-wal`, `-shm`, `pre-restore-backup.db`).
pub(crate) fn is_live_db_file(candidate: &Path, live: &Path) -> bool {
    same_path(candidate, live)
        || same_path(candidate, &with_suffix(live, "-wal"))
        || same_path(candidate, &with_suffix(live, "-shm"))
        || same_path(candidate, &live.with_file_name("pre-restore-backup.db"))
}

/// Create a consistent snapshot of the live database into `dest`. The snapshot
/// is written next to the destination and renamed at the end, so a failure
/// never destroys a previous backup. `live` es la base en uso: sobrescribirla
/// corrompería los datos abiertos por el pool.
pub(super) async fn backup_database_db(
    db: &Db,
    dest: &Path,
    live: &Path,
) -> Result<(), CommandError> {
    if is_live_db_file(dest, live) {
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
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temp = with_suffix(dest, &format!(".tmp.{}.{nanos}", std::process::id()));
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
    // Eliminar también `dest` antes de copiar garantiza un inodo nuevo en
    // Linux/macOS y evita colisiones de locks POSIX tras `pool.close()`.
    for suffix in ["", "-wal", "-shm", "-journal"] {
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
pub(super) async fn restore_database_db(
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

    // Eliminar también `dest` antes de copiar garantiza un inodo nuevo en
    // Linux/macOS y evita colisiones de locks POSIX tras `pool.close()`.
    for suffix in ["", "-wal", "-shm", "-journal"] {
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

#[derive(Serialize)]
pub struct AutoBackupEntry {
    pub filename: String,
    pub path: String,
    pub size_bytes: u64,
    pub created_at: String,
}

/// Directorio donde se guardan los respaldos automáticos junto a la base viva.
pub(crate) fn auto_backups_dir(live_db: &Path) -> PathBuf {
    live_db
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("backups")
}

fn is_auto_backup_file(name: &str) -> bool {
    name.starts_with("auto-") && name.ends_with(".db")
}

/// Convierte `auto-YYYYMMDD-HHMMSS.db` en `YYYY-MM-DD HH:MM:SS` (UTC).
fn parse_auto_backup_timestamp(name: &str) -> String {
    let stem = name
        .strip_prefix("auto-")
        .and_then(|s| s.strip_suffix(".db"))
        .unwrap_or("");
    if stem.len() >= 15 && stem.as_bytes()[8] == b'-' {
        let d = &stem[0..8];
        let t = &stem[9..15];
        if d.bytes().all(|b| b.is_ascii_digit()) && t.bytes().all(|b| b.is_ascii_digit()) {
            return format!(
                "{}-{}-{} {}:{}:{}",
                &d[0..4],
                &d[4..6],
                &d[6..8],
                &t[0..2],
                &t[2..4],
                &t[4..6]
            );
        }
    }
    String::new()
}

fn rotate_auto_backups(dir: &Path, keep: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(String, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            if is_auto_backup_file(&name) && entry.path().is_file() {
                Some((name, entry.path()))
            } else {
                None
            }
        })
        .collect();
    // Orden descendente por nombre (más reciente primero).
    files.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, path) in files.into_iter().skip(keep) {
        let _ = std::fs::remove_file(path);
    }
}

pub(crate) fn list_auto_backups_in_dir(dir: &Path) -> Vec<AutoBackupEntry> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut items: Vec<AutoBackupEntry> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if !path.is_file() {
                return None;
            }
            let filename = entry.file_name().to_string_lossy().into_owned();
            if !is_auto_backup_file(&filename) {
                return None;
            }
            let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
            let created_at = parse_auto_backup_timestamp(&filename);
            Some(AutoBackupEntry {
                filename,
                path: path.to_string_lossy().into_owned(),
                size_bytes,
                created_at,
            })
        })
        .collect();
    items.sort_by(|a, b| b.filename.cmp(&a.filename));
    items
}

/// Ejecuta un respaldo automático diario si está habilitado y aún no existe uno
/// para el día UTC actual, rotando los archivos antiguos según `auto_backup_keep`.
pub(crate) async fn run_auto_backup_if_due(db: &Db, live: &Path) -> Result<bool, CommandError> {
    let settings = get_settings_db(db).await?;
    if !settings.auto_backup_enabled {
        return Ok(false);
    }
    let dir = auto_backups_dir(live);
    if !dir.exists() {
        std::fs::create_dir_all(&dir).map_err(|e| {
            eprintln!("Auto-backup dir error: {e}");
            CommandError::new(
                "backup_failed",
                "No se pudo crear la carpeta de respaldos automáticos.",
            )
        })?;
    }
    let (today, stamp): (String, String) =
        sqlx::query_as("SELECT strftime('%Y%m%d', 'now'), strftime('%Y%m%d-%H%M%S', 'now')")
            .fetch_one(db)
            .await
            .map_err(|e| {
                eprintln!("Auto-backup timestamp error: {e}");
                CommandError::new(
                    "backup_failed",
                    "No se pudo calcular la fecha del respaldo automático.",
                )
            })?;
    let today_prefix = format!("auto-{today}-");
    let already_exists = list_auto_backups_in_dir(&dir)
        .iter()
        .any(|entry| entry.filename.starts_with(&today_prefix));
    let keep = settings.auto_backup_keep.max(1) as usize;
    if already_exists {
        rotate_auto_backups(&dir, keep);
        return Ok(false);
    }
    let dest = dir.join(format!("auto-{stamp}.db"));
    backup_database_db(db, &dest, live).await?;
    rotate_auto_backups(&dir, keep);
    Ok(true)
}

#[tauri::command]
pub async fn list_auto_backups(app: AppHandle) -> Result<Vec<AutoBackupEntry>, CommandError> {
    let live = db_path(&app)?;
    Ok(list_auto_backups_in_dir(&auto_backups_dir(&live)))
}
