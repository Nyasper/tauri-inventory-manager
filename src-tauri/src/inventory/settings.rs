use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use tauri::State;

use crate::queries::{MAX_AUTO_BACKUP_KEEP, MAX_PAGE_SIZE, MIN_AUTO_BACKUP_KEEP, MIN_PAGE_SIZE};

use super::{sqlx_error, CommandError, Db, DbState};

/// Contraseña inicial que protege las eliminaciones: movimientos en lote y
/// borrado definitivo de productos y proveedores archivados. Se migra de forma
/// transparente a un hash Argon2id en la primera verificación o cambio.
const DEFAULT_DELETE_PASSWORD: &str = "admin";

fn hash_password(password: &str) -> Result<String, CommandError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|_| CommandError::new("database_error", "No se pudo proteger la contraseña."))
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

async fn upsert_setting_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    key: &str,
    value: &str,
) -> Result<(), CommandError> {
    let updated = sqlx::query(
        "INSERT INTO settings(key,value) VALUES(?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
    )
    .bind(key)
    .bind(value)
    .execute(&mut **tx)
    .await
    .map_err(sqlx_error)?
    .rows_affected();
    if updated != 1 {
        return Err(CommandError::new(
            "database_error",
            "No se pudo guardar la configuración.",
        ));
    }
    Ok(())
}

pub(super) async fn get_delete_password(db: &Db) -> Result<String, CommandError> {
    let value =
        sqlx::query_scalar::<_, String>("SELECT value FROM settings WHERE key='delete_password'")
            .fetch_optional(db)
            .await
            .map_err(sqlx_error)?;
    Ok(value.unwrap_or_else(|| DEFAULT_DELETE_PASSWORD.into()))
}

async fn verify_delete_password(db: &Db, password: &str) -> Result<bool, CommandError> {
    let candidate = password.trim();
    let stored = get_delete_password(db).await?;
    if stored.starts_with("$argon2") {
        let Ok(parsed) = PasswordHash::new(&stored) else {
            return Ok(false);
        };
        return Ok(Argon2::default()
            .verify_password(candidate.as_bytes(), &parsed)
            .is_ok());
    }
    // Migración transparente desde contraseñas legadas en texto plano.
    if constant_time_eq(candidate.as_bytes(), stored.as_bytes()) {
        if let Ok(hashed) = hash_password(candidate) {
            let _ = sqlx::query(
                "INSERT INTO settings(key,value) VALUES('delete_password',?) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            )
            .bind(&hashed)
            .execute(db)
            .await;
        }
        return Ok(true);
    }
    Ok(false)
}

/// Valida la contraseña de administración que protege las eliminaciones.
pub(super) async fn check_delete_password(db: &Db, password: &str) -> Result<(), CommandError> {
    if !verify_delete_password(db, password).await? {
        return Err(CommandError::new(
            "wrong_password",
            "Contraseña incorrecta.",
        ));
    }
    Ok(())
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

pub(super) async fn update_delete_password(
    db: &Db,
    old_password: String,
    new_password: String,
) -> Result<(), CommandError> {
    if !verify_delete_password(db, &old_password).await? {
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
    let hashed = hash_password(new_password)?;
    sqlx::query("INSERT INTO settings(key,value) VALUES('delete_password',?) ON CONFLICT(key) DO UPDATE SET value=excluded.value")
        .bind(hashed)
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
    auto_backup_enabled: Option<bool>,
    auto_backup_keep: Option<i64>,
) -> Result<(), CommandError> {
    let db = db.0.read().await;
    save_settings_db(
        &db,
        low,
        medium,
        view,
        page_size,
        auto_backup_enabled,
        auto_backup_keep,
    )
    .await
}

pub(super) async fn save_settings_db(
    db: &Db,
    low: Option<f64>,
    medium: Option<f64>,
    view: Option<String>,
    page_size: Option<i64>,
    auto_backup_enabled: Option<bool>,
    auto_backup_keep: Option<i64>,
) -> Result<(), CommandError> {
    let mut tx = db.begin().await.map_err(sqlx_error)?;
    if let (Some(low), Some(medium)) = (low, medium) {
        if !low.is_finite() || !medium.is_finite() || low < 0.0 || medium <= low || medium > 1e9 {
            return Err(CommandError::new(
                "invalid_thresholds",
                "Los límites deben cumplir: 0 ≤ bajo < medio ≤ 1.000 millones.",
            ));
        }
        upsert_setting_tx(&mut tx, "stock_low_threshold", &low.to_string()).await?;
        upsert_setting_tx(&mut tx, "stock_medium_threshold", &medium.to_string()).await?;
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
        upsert_setting_tx(&mut tx, "default_view", &view).await?;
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
        upsert_setting_tx(&mut tx, "movements_page_size", &page_size.to_string()).await?;
    }
    if let Some(enabled) = auto_backup_enabled {
        upsert_setting_tx(
            &mut tx,
            "auto_backup_enabled",
            if enabled { "1" } else { "0" },
        )
        .await?;
    }
    if let Some(keep) = auto_backup_keep {
        if !(MIN_AUTO_BACKUP_KEEP..=MAX_AUTO_BACKUP_KEEP).contains(&keep) {
            return Err(CommandError::new(
                "invalid_auto_backup_keep",
                format!(
                    "Los respaldos automáticos a conservar deben estar entre {MIN_AUTO_BACKUP_KEEP} y {MAX_AUTO_BACKUP_KEEP}."
                ),
            ));
        }
        upsert_setting_tx(&mut tx, "auto_backup_keep", &keep.to_string()).await?;
    }
    tx.commit().await.map_err(sqlx_error)
}
