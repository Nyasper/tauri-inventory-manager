use serde::Deserialize;
use sqlx::Row;
use tauri::State;

use super::{
    normalize_name, settings::check_delete_password, sqlx_error, sqlx_error_as, CommandError, Db,
    DbState,
};

#[derive(Deserialize)]
pub struct CatalogInput {
    #[serde(rename = "recordType")]
    pub(super) record_type: String,
    pub(super) id: Option<i64>,
    pub(super) name: String,
    pub(super) contact: Option<String>,
    pub(super) notes: Option<String>,
    pub(super) color: Option<String>,
    pub(super) icon: Option<String>,
}

#[tauri::command]
pub async fn save_catalog(
    db: State<'_, DbState>,
    input: CatalogInput,
) -> Result<i64, CommandError> {
    let db = db.0.read().await;
    save_catalog_db(&db, input).await
}

pub(super) async fn save_catalog_db(db: &Db, input: CatalogInput) -> Result<i64, CommandError> {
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

pub(super) async fn archive_record_db(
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
        ("product", false) => {
            "UPDATE products SET archived=1, updated_at=datetime('now') WHERE id=? AND stock=0"
        }
        ("product", true) => {
            "UPDATE products SET archived=0, updated_at=datetime('now') WHERE id=?"
        }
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
pub(super) async fn delete_supplier_db(
    db: &Db,
    id: i64,
    password: String,
) -> Result<(), CommandError> {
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
