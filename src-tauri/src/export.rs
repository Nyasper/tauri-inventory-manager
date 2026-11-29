use sqlx::{FromRow, Pool, QueryBuilder, Sqlite};
use std::path::Path;
use tauri::State;

use crate::{
    inventory::{db::with_suffix, CommandError, DbState},
    queries::{
        apply_movement_filters, get_settings_db, list_products_db, MovementFilters, MovementRow,
        ProductRow,
    },
};

type Db = Pool<Sqlite>;

/// Escapa un campo según RFC 4180 para archivos CSV compatibles con Excel y LibreOffice.
fn csv_escape(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        let mut escaped = String::with_capacity(value.len() + 2);
        escaped.push('"');
        for ch in value.chars() {
            if ch == '"' {
                escaped.push('"');
            }
            escaped.push(ch);
        }
        escaped.push('"');
        escaped
    } else {
        value.to_string()
    }
}

fn push_csv_row(out: &mut String, fields: &[String]) {
    for (idx, field) in fields.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str(&csv_escape(field));
    }
    out.push_str("\r\n");
}

fn format_number(value: f64) -> String {
    let rounded = (value * 1e6).round() / 1e6;
    if rounded == 0.0 {
        "0".to_string()
    } else {
        format!("{rounded}")
    }
}

fn product_status_label(product: &ProductRow, global_low: f64, global_medium: f64) -> &'static str {
    if product.ignore_stock_alerts != 0 {
        return "Sin alertas";
    }
    let low = product.stock_low_threshold.unwrap_or(global_low);
    let medium = product.stock_medium_threshold.unwrap_or(global_medium);
    if product.stock <= 0.0 {
        "Sin stock"
    } else if product.stock <= low {
        "Bajo"
    } else if product.stock <= medium {
        "Medio"
    } else {
        "Alto"
    }
}

/// Escribe el contenido CSV con BOM UTF-8 de forma atómica (archivo temporal + rename).
fn write_csv_atomic(dest: &Path, content: &str) -> Result<(), CommandError> {
    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            return Err(CommandError::new(
                "export_folder_missing",
                "La carpeta seleccionada no existe.",
            ));
        }
    }
    let temp = with_suffix(dest, ".tmp");
    let _ = std::fs::remove_file(&temp);
    let mut bytes = Vec::with_capacity(3 + content.len());
    // BOM UTF-8 para que Excel abra acentos y eñes correctamente sin importar manualmente.
    bytes.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
    bytes.extend_from_slice(content.as_bytes());
    if let Err(e) = std::fs::write(&temp, bytes) {
        eprintln!("CSV export write error: {e}");
        let _ = std::fs::remove_file(&temp);
        return Err(CommandError::new(
            "export_failed",
            "No se pudo escribir el archivo CSV.",
        ));
    }
    if let Err(e) = std::fs::rename(&temp, dest) {
        eprintln!("CSV export rename error: {e}");
        let _ = std::fs::remove_file(&temp);
        return Err(CommandError::new(
            "export_failed",
            "No se pudo guardar el archivo CSV.",
        ));
    }
    Ok(())
}

pub(crate) async fn export_products_csv_db(
    db: &Db,
    dest: &Path,
    archived_only: bool,
) -> Result<usize, CommandError> {
    let products = list_products_db(db, archived_only).await?;
    let settings = get_settings_db(db).await?;

    let mut csv = String::new();
    push_csv_row(
        &mut csv,
        &[
            "ID".into(),
            "Nombre".into(),
            "Descripción".into(),
            "Categoría".into(),
            "Proveedor por defecto".into(),
            "Stock".into(),
            "Unidad base".into(),
            "Estado".into(),
            "Límite bajo".into(),
            "Límite medio".into(),
            "Alertas ignoradas".into(),
            "Archivado".into(),
        ],
    );

    for product in &products {
        let status = product_status_label(
            product,
            settings.stock_low_threshold,
            settings.stock_medium_threshold,
        );
        push_csv_row(
            &mut csv,
            &[
                product.id.to_string(),
                product.name.clone(),
                product.description.clone().unwrap_or_default(),
                product.category_name.clone().unwrap_or_default(),
                product.default_supplier_name.clone().unwrap_or_default(),
                format_number(product.stock),
                product.base_presentation_name.clone().unwrap_or_default(),
                status.into(),
                product
                    .stock_low_threshold
                    .map(format_number)
                    .unwrap_or_default(),
                product
                    .stock_medium_threshold
                    .map(format_number)
                    .unwrap_or_default(),
                if product.ignore_stock_alerts != 0 {
                    "Sí".into()
                } else {
                    "No".into()
                },
                if product.archived != 0 {
                    "Sí".into()
                } else {
                    "No".into()
                },
            ],
        );
    }

    write_csv_atomic(dest, &csv)?;
    Ok(products.len())
}

pub(crate) async fn export_movements_csv_db(
    db: &Db,
    dest: &Path,
    filters: &MovementFilters,
) -> Result<usize, CommandError> {
    let mut query = QueryBuilder::<Sqlite>::new(
        "SELECT id, product_id, type AS movement_type, quantity, presentation_id,
                presentation_name, product_name, factor, base_quantity, supplier_id,
                supplier_name, notes, reason, kind,
                created_at, cancelled_at, cancellation_reason
         FROM movements",
    );
    apply_movement_filters(&mut query, filters);
    query.push(" ORDER BY created_at DESC, id DESC");

    let rows = query.build().fetch_all(db).await.map_err(|e| {
        eprintln!("CSV movements query error: {e}");
        CommandError::new(
            "export_failed",
            "No se pudieron consultar los movimientos para exportar.",
        )
    })?;

    let mut csv = String::new();
    push_csv_row(
        &mut csv,
        &[
            "ID".into(),
            "Fecha (UTC)".into(),
            "Tipo".into(),
            "Clase".into(),
            "Producto".into(),
            "Presentación".into(),
            "Cantidad".into(),
            "Factor".into(),
            "Cantidad base".into(),
            "Proveedor".into(),
            "Estado".into(),
            "Motivo".into(),
            "Notas".into(),
            "Anulado el (UTC)".into(),
            "Motivo anulación".into(),
        ],
    );

    for row in &rows {
        let m = MovementRow::from_row(row).map_err(|e| {
            eprintln!("CSV movement decode error: {e}");
            CommandError::new(
                "export_failed",
                "No se pudieron leer los movimientos para exportar.",
            )
        })?;
        let m_type = if m.movement_type == "in" {
            "Entrada"
        } else {
            "Salida"
        };
        let kind = if m.kind == "adjustment" {
            "Ajuste"
        } else {
            "Regular"
        };
        let status = if m.cancelled_at.is_some() {
            "Anulado"
        } else if m.kind == "adjustment" {
            "Ajuste"
        } else {
            "Vigente"
        };
        push_csv_row(
            &mut csv,
            &[
                m.id.to_string(),
                m.created_at,
                m_type.into(),
                kind.into(),
                m.product_name,
                m.presentation_name,
                format_number(m.quantity),
                format_number(m.factor),
                format_number(m.base_quantity),
                m.supplier_name.unwrap_or_default(),
                status.into(),
                m.reason.unwrap_or_default(),
                m.notes.unwrap_or_default(),
                m.cancelled_at.unwrap_or_default(),
                m.cancellation_reason.unwrap_or_default(),
            ],
        );
    }

    write_csv_atomic(dest, &csv)?;
    Ok(rows.len())
}

#[tauri::command]
pub async fn export_products_csv(
    state: State<'_, DbState>,
    dest_path: String,
    archived_only: bool,
) -> Result<usize, CommandError> {
    let pool = state.pool().read().await;
    export_products_csv_db(&pool, Path::new(&dest_path), archived_only).await
}

#[tauri::command]
pub async fn export_movements_csv(
    state: State<'_, DbState>,
    dest_path: String,
    filters: MovementFilters,
) -> Result<usize, CommandError> {
    let pool = state.pool().read().await;
    export_movements_csv_db(&pool, Path::new(&dest_path), &filters).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::db::connect;

    #[test]
    fn csv_escape_handles_commas_quotes_and_newlines() {
        assert_eq!(csv_escape("Café"), "Café");
        assert_eq!(csv_escape("Agua, 500ml"), "\"Agua, 500ml\"");
        assert_eq!(csv_escape("Caja \"grande\""), "\"Caja \"\"grande\"\"\"");
        assert_eq!(csv_escape("Línea 1\nLínea 2"), "\"Línea 1\nLínea 2\"");
    }

    #[test]
    fn export_products_and_movements_csv_writes_utf8_bom_and_rows() {
        tauri::async_runtime::block_on(async {
            let dir = std::env::temp_dir().join(format!(
                "inventory-csv-test-{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            let db = connect(Path::new(":memory:")).await.unwrap();
            let mut tx = db.begin().await.unwrap();
            sqlx::raw_sql(include_str!("seed.sql"))
                .execute(&mut *tx)
                .await
                .unwrap();
            tx.commit().await.unwrap();

            let prod_path = dir.join("productos.csv");
            let prod_count = export_products_csv_db(&db, &prod_path, false)
                .await
                .unwrap();
            assert_eq!(prod_count, 26);
            let raw = std::fs::read(&prod_path).unwrap();
            assert!(raw.starts_with(&[0xEF, 0xBB, 0xBF]));
            let text = String::from_utf8(raw[3..].to_vec()).unwrap();
            assert!(text.contains("Café Molido 250g"));
            assert!(text.contains("ID,Nombre,Descripción"));

            let mov_path = dir.join("movimientos.csv");
            let mov_count = export_movements_csv_db(
                &db,
                &mov_path,
                &MovementFilters {
                    movement_type: Some("in".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert!(mov_count > 0);
            let mov_raw = std::fs::read(&mov_path).unwrap();
            assert!(mov_raw.starts_with(&[0xEF, 0xBB, 0xBF]));
            let mov_text = String::from_utf8(mov_raw[3..].to_vec()).unwrap();
            assert!(mov_text.contains("Entrada"));
            assert!(!mov_text.contains(",Salida,"));

            let _ = std::fs::remove_dir_all(&dir);
        });
    }
}
