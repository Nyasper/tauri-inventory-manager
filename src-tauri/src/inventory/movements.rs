use serde::Deserialize;
use sqlx::{QueryBuilder, Row, Sqlite};
use tauri::State;

use super::{
    ensure_positive_quantity, movement_search_text, refresh_movement_search_text,
    settings::check_delete_password, sqlx_error, CommandError, Db, DbState,
};

#[derive(Deserialize)]
pub struct MovementInput {
    pub(super) product_id: i64,
    #[serde(rename = "type")]
    pub(super) movement_type: String,
    pub(super) quantity: f64,
    pub(super) presentation_id: i64,
    pub(super) supplier_id: Option<i64>,
    pub(super) notes: Option<String>,
    #[serde(default)]
    pub(super) adjustment: bool,
    pub(super) reason: Option<String>,
}

#[tauri::command]
pub async fn create_movement(
    db: State<'_, DbState>,
    input: MovementInput,
) -> Result<(), CommandError> {
    let db = db.0.read().await;
    create_movement_db(&db, input).await
}

pub(super) async fn create_movement_db(db: &Db, input: MovementInput) -> Result<(), CommandError> {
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
    let notes = input
        .notes
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let reason = if input.adjustment {
        input
            .reason
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    } else {
        None
    };
    if input.adjustment && reason.is_none() {
        return Err(CommandError::new(
            "adjustment_reason_required",
            "Indica el motivo del ajuste.",
        ));
    }
    let mut tx = db.begin().await.map_err(sqlx_error)?;
    let row = sqlx::query(
        "SELECT r.factor,r.name,p.name AS product_name FROM presentations r JOIN products p ON p.id=r.product_id WHERE r.id=? AND p.id=? AND r.archived=0 AND p.archived=0",
    )
    .bind(input.presentation_id)
    .bind(input.product_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(sqlx_error)?
    .ok_or_else(|| {
        CommandError::new(
            "unavailable",
            "El producto o la presentación no están disponibles.",
        )
    })?;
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
        notes.as_deref(),
        reason.as_deref(),
        None,
    );
    if sqlx::query("UPDATE products SET stock=round(stock+?,6),updated_at=datetime('now') WHERE id=? AND round(stock+?,6)>=0 AND round(stock+?,6)<=1000000000")
        .bind(delta)
        .bind(input.product_id)
        .bind(delta)
        .bind(delta)
        .execute(&mut *tx)
        .await
        .map_err(sqlx_error)?
        .rows_affected()
        != 1
    {
        if delta > 0.0 {
            return Err(CommandError::new(
                "stock_limit_exceeded",
                "El stock resultante supera el límite máximo permitido (1.000 millones).",
            ));
        }
        return Err(CommandError::new(
            "insufficient_stock",
            "Stock insuficiente o cantidad fuera del límite permitido.",
        ));
    }
    sqlx::query("INSERT INTO movements(product_id,type,quantity,presentation_id,presentation_name,product_name,factor,base_quantity,supplier_id,supplier_name,notes,kind,reason,search_text) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?)")
        .bind(input.product_id)
        .bind(input.movement_type)
        .bind(input.quantity)
        .bind(input.presentation_id)
        .bind(row.get::<String, _>("name"))
        .bind(row.get::<String, _>("product_name"))
        .bind(factor)
        .bind(base)
        .bind(input.supplier_id)
        .bind(&supplier_name)
        .bind(notes)
        .bind(if input.adjustment { "adjustment" } else { "regular" })
        .bind(reason)
        .bind(search_text)
        .execute(&mut *tx)
        .await
        .map_err(sqlx_error)?;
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

pub(super) async fn cancel_movement_db(
    db: &Db,
    id: i64,
    reason: String,
) -> Result<(), CommandError> {
    if reason.trim().is_empty() {
        return Err(CommandError::new(
            "cancellation_reason_required",
            "Indica el motivo de la anulación.",
        ));
    }
    let mut tx = db.begin().await.map_err(sqlx_error)?;
    if sqlx::query(
        "UPDATE movements SET cancelled_at=datetime('now'),cancellation_reason=? WHERE id=? AND cancelled_at IS NULL",
    )
    .bind(reason.trim())
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(sqlx_error)?
    .rows_affected()
        != 1
    {
        return Err(CommandError::new(
            "already_cancelled",
            "El movimiento ya está anulado o no existe.",
        ));
    }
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
            .bind(delta)
            .bind(product_id)
            .bind(delta)
            .bind(delta)
            .execute(&mut *tx)
            .await
            .map_err(sqlx_error)?
            .rows_affected()
            != 1
        {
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

pub(super) async fn update_movement_supplier_db(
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

pub(super) async fn count_movements_db(
    db: &Db,
    filter: &MovementDeleteFilter,
) -> Result<i64, CommandError> {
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

pub(super) async fn delete_movements_db(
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
