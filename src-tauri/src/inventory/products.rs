use serde::Deserialize;
use sqlx::Row;
use tauri::State;

use super::{
    ensure_positive_quantity, normalize_name, settings::check_delete_password, sqlx_error,
    sqlx_error_as, CommandError, Db, DbState,
};

#[derive(Deserialize)]
pub struct PresentationInput {
    pub(super) id: Option<i64>,
    pub(super) name: String,
    pub(super) factor: f64,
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

pub(super) async fn save_product_db(db: &Db, input: ProductInput) -> Result<i64, CommandError> {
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
        let row = sqlx::query(
            "SELECT base_presentation_id, EXISTS(SELECT 1 FROM movements WHERE product_id=products.id) AS used FROM products WHERE id=? AND archived=0",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(sqlx_error)?
        .ok_or_else(|| CommandError::new("unavailable", "El producto no está disponible."))?;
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
            .bind(&display)
            .bind(&key)
            .bind(&input.description)
            .bind(input.category_id)
            .bind(input.default_supplier_id)
            .bind(input.stock_low_threshold)
            .bind(input.stock_medium_threshold)
            .bind(ignore_alerts)
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(|e| sqlx_error_as(e, "product", "un producto"))?;
        id
    } else {
        if !ids.is_empty() {
            return Err(CommandError::new(
                "invalid_presentations",
                "Las presentaciones nuevas no deben tener identificador.",
            ));
        }
        sqlx::query("INSERT INTO products(name,name_key,description,category_id,default_supplier_id,stock_low_threshold,stock_medium_threshold,ignore_stock_alerts,base_presentation_id) VALUES(?,?,?,?,?,?,?,?, -1)")
            .bind(&display)
            .bind(&key)
            .bind(&input.description)
            .bind(input.category_id)
            .bind(input.default_supplier_id)
            .bind(input.stock_low_threshold)
            .bind(input.stock_medium_threshold)
            .bind(ignore_alerts)
            .execute(&mut *tx)
            .await
            .map_err(|e| sqlx_error_as(e, "product", "un producto"))?
            .last_insert_rowid()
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
            let old = sqlx::query(
                "SELECT factor, EXISTS(SELECT 1 FROM movements WHERE presentation_id=presentations.id) AS used FROM presentations WHERE id=? AND product_id=?",
            )
            .bind(pid)
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(sqlx_error)?
            .ok_or_else(|| {
                CommandError::new(
                    "invalid_presentations",
                    "La presentación no pertenece a este producto.",
                )
            })?;
            if old.get::<bool, _>("used") && old.get::<f64, _>("factor") != p.factor {
                return Err(CommandError::new(
                    "factor_locked",
                    "Una presentación con historial no puede cambiar de factor. Crea otra presentación.",
                ));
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
pub(super) async fn delete_product_db(
    db: &Db,
    id: i64,
    password: String,
) -> Result<(), CommandError> {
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
