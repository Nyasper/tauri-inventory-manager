use serde::Serialize;
use sqlx::{Pool, Row, Sqlite};
use tauri::async_runtime::RwLock;
use unicode_normalization::UnicodeNormalization;

pub mod backup;
pub mod catalog;
pub mod db;
pub mod movements;
pub mod products;
pub mod settings;

#[cfg(test)]
mod tests;

pub use db::StartupNotice;
pub(crate) use db::{db_path, open_with_recovery};

pub(crate) type Db = Pool<Sqlite>;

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

pub(super) fn sqlx_error(e: sqlx::Error) -> CommandError {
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

pub(super) fn duplicate_error(context: &str, entity: &str) -> CommandError {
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
pub(super) fn sqlx_error_as(e: sqlx::Error, context: &str, entity: &str) -> CommandError {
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
pub(super) fn movement_search_text(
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
pub(super) async fn refresh_movement_search_text(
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

pub(super) fn ensure_positive_quantity(value: f64) -> Result<(), CommandError> {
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
