use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, State};

use crate::{
    inventory::{backup::is_live_db_file, db::with_suffix, db_path, CommandError, DbState},
    queries::MovementFilters,
};

mod csv;
mod datasets;
mod document;
mod pdf;

pub use document::ExportFormat;

use datasets::{build_movements_document, build_products_document, build_suppliers_document};
use document::ExportDocument;

fn unique_temp_path(dest: &Path) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    with_suffix(dest, &format!(".tmp.{}.{nanos}", std::process::id()))
}

/// Escribe bytes en un archivo destino de forma atómica (archivo temporal + rename).
fn write_bytes_atomic(dest: &Path, bytes: &[u8], label: &str) -> Result<(), CommandError> {
    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            return Err(CommandError::new(
                "export_folder_missing",
                "La carpeta seleccionada no existe.",
            ));
        }
    }
    let temp = unique_temp_path(dest);
    let _ = std::fs::remove_file(&temp);
    if let Err(e) = std::fs::write(&temp, bytes) {
        eprintln!("{label} export write error: {e}");
        let _ = std::fs::remove_file(&temp);
        return Err(CommandError::new(
            "export_failed",
            format!("No se pudo escribir el archivo {label}."),
        ));
    }
    if let Err(e) = std::fs::rename(&temp, dest) {
        eprintln!("{label} export rename error: {e}");
        let _ = std::fs::remove_file(&temp);
        return Err(CommandError::new(
            "export_failed",
            format!("No se pudo guardar el archivo {label}."),
        ));
    }
    Ok(())
}

/// Despacha cualquier `ExportDocument` al renderizador del formato elegido y lo escribe atómicamente.
pub(crate) fn write_document(
    doc: &ExportDocument,
    format: ExportFormat,
    dest: &Path,
) -> Result<usize, CommandError> {
    let (bytes, label) = match format {
        ExportFormat::Csv => (csv::render_csv(doc), "CSV"),
        ExportFormat::Pdf => (pdf::render_pdf(doc), "PDF"),
    };
    write_bytes_atomic(dest, &bytes, label)?;
    Ok(doc.rows.len())
}

async fn write_document_checked(
    app: &AppHandle,
    doc: ExportDocument,
    format: ExportFormat,
    dest_path: String,
) -> Result<usize, CommandError> {
    let live = db_path(app)?;
    let dest = PathBuf::from(dest_path);
    if is_live_db_file(&dest, &live) {
        return Err(CommandError::new(
            "export_same_file",
            "No puedes exportar sobre la base de datos en uso.",
        ));
    }
    tauri::async_runtime::spawn_blocking(move || write_document(&doc, format, &dest))
        .await
        .map_err(|_| CommandError::new("export_failed", "No se pudo completar la exportación."))?
}

#[tauri::command]
pub async fn export_products(
    app: AppHandle,
    state: State<'_, DbState>,
    dest_path: String,
    format: ExportFormat,
    archived_only: bool,
) -> Result<usize, CommandError> {
    let doc = {
        let pool = state.pool().read().await;
        build_products_document(&pool, archived_only).await?
    };
    write_document_checked(&app, doc, format, dest_path).await
}

#[tauri::command]
pub async fn export_movements(
    app: AppHandle,
    state: State<'_, DbState>,
    dest_path: String,
    format: ExportFormat,
    filters: MovementFilters,
) -> Result<usize, CommandError> {
    let doc = {
        let pool = state.pool().read().await;
        build_movements_document(&pool, &filters).await?
    };
    write_document_checked(&app, doc, format, dest_path).await
}

#[tauri::command]
pub async fn export_suppliers(
    app: AppHandle,
    state: State<'_, DbState>,
    dest_path: String,
    format: ExportFormat,
    archived_only: bool,
) -> Result<usize, CommandError> {
    let doc = {
        let pool = state.pool().read().await;
        build_suppliers_document(&pool, archived_only).await?
    };
    write_document_checked(&app, doc, format, dest_path).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::db::connect;

    #[test]
    fn csv_escape_handles_commas_quotes_and_newlines() {
        assert_eq!(csv::csv_escape("Café"), "Café");
        assert_eq!(csv::csv_escape("Agua, 500ml"), "\"Agua, 500ml\"");
        assert_eq!(
            csv::csv_escape("Caja \"grande\""),
            "\"Caja \"\"grande\"\"\""
        );
        assert_eq!(csv::csv_escape("Línea 1\nLínea 2"), "\"Línea 1\nLínea 2\"");
        assert_eq!(csv::csv_escape("=SUM(A1:A2)"), "'=SUM(A1:A2)");
        assert_eq!(csv::csv_escape("+1+1"), "'+1+1");
        assert_eq!(csv::csv_escape("@cmd"), "'@cmd");
        assert_eq!(csv::csv_escape("-cmd"), "'-cmd");
        assert_eq!(csv::csv_escape("-12.5"), "-12.5");
    }

    #[test]
    fn unified_export_writes_csv_and_pdf_for_products_suppliers_and_movements() {
        tauri::async_runtime::block_on(async {
            let dir = std::env::temp_dir().join(format!(
                "inventory-export-wrapper-test-{}",
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            let db = connect(Path::new(":memory:")).await.unwrap();
            let mut tx = db.begin().await.unwrap();
            sqlx::raw_sql(include_str!("../seed.sql"))
                .execute(&mut *tx)
                .await
                .unwrap();
            tx.commit().await.unwrap();

            // Productos: CSV + PDF
            let prod_doc = build_products_document(&db, false).await.unwrap();
            let prod_csv = dir.join("productos.csv");
            let prod_pdf = dir.join("productos.pdf");
            assert_eq!(
                write_document(&prod_doc, ExportFormat::Csv, &prod_csv).unwrap(),
                26
            );
            assert_eq!(
                write_document(&prod_doc, ExportFormat::Pdf, &prod_pdf).unwrap(),
                26
            );
            let raw_prod_csv = std::fs::read(&prod_csv).unwrap();
            assert!(raw_prod_csv.starts_with(&[0xEF, 0xBB, 0xBF]));
            assert!(String::from_utf8(raw_prod_csv[3..].to_vec())
                .unwrap()
                .contains("Café Molido 250g"));
            let raw_prod_pdf = std::fs::read(&prod_pdf).unwrap();
            assert!(raw_prod_pdf.starts_with(b"%PDF-1.4\n"));
            assert!(String::from_utf8_lossy(&raw_prod_pdf).contains("%%EOF"));

            // Proveedores: CSV + PDF
            let supp_doc = build_suppliers_document(&db, false).await.unwrap();
            let supp_csv = dir.join("proveedores.csv");
            let supp_pdf = dir.join("proveedores.pdf");
            assert_eq!(
                write_document(&supp_doc, ExportFormat::Csv, &supp_csv).unwrap(),
                10
            );
            assert_eq!(
                write_document(&supp_doc, ExportFormat::Pdf, &supp_pdf).unwrap(),
                10
            );
            let raw_supp_csv = std::fs::read(&supp_csv).unwrap();
            assert!(String::from_utf8(raw_supp_csv[3..].to_vec())
                .unwrap()
                .contains("Distribuidora Norte"));
            assert!(std::fs::read(&supp_pdf).unwrap().starts_with(b"%PDF-1.4\n"));

            // Movimientos: CSV filtrado + PDF multipágina
            let mov_in_doc = build_movements_document(
                &db,
                &MovementFilters {
                    movement_type: Some("in".into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            let mov_csv = dir.join("movimientos.csv");
            assert!(write_document(&mov_in_doc, ExportFormat::Csv, &mov_csv).unwrap() > 0);
            let mov_csv_text =
                String::from_utf8(std::fs::read(&mov_csv).unwrap()[3..].to_vec()).unwrap();
            assert!(mov_csv_text.contains("Entrada"));
            assert!(!mov_csv_text.contains(",Salida,"));

            let mov_all_doc = build_movements_document(&db, &MovementFilters::default())
                .await
                .unwrap();
            let mov_pdf = dir.join("movimientos.pdf");
            assert_eq!(
                write_document(&mov_all_doc, ExportFormat::Pdf, &mov_pdf).unwrap(),
                52
            );
            let mov_pdf_text =
                String::from_utf8_lossy(&std::fs::read(&mov_pdf).unwrap()).into_owned();
            assert!(mov_pdf_text.starts_with("%PDF-1.4\n"));
            assert!(mov_pdf_text.contains("xref\n"));
            assert!(mov_pdf_text.contains("/Count 2"));
            assert!(mov_pdf_text.contains("%%EOF"));

            let _ = std::fs::remove_dir_all(&dir);
        });
    }
}
