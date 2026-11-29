use sqlx::{FromRow, Pool, QueryBuilder, Sqlite};

use crate::{
    inventory::CommandError,
    queries::{
        apply_movement_filters, get_settings_db, list_products_db, list_suppliers_db,
        MovementFilters, MovementRow, ProductRow,
    },
};

use super::document::{ExportCell, ExportColumn, ExportDocument, ExportTone};

type Db = Pool<Sqlite>;

fn format_number(value: f64) -> String {
    let rounded = (value * 1e6).round() / 1e6;
    if rounded == 0.0 {
        "0".to_string()
    } else {
        format!("{rounded}")
    }
}

fn product_status(
    product: &ProductRow,
    global_low: f64,
    global_medium: f64,
) -> (&'static str, ExportTone) {
    if product.ignore_stock_alerts != 0 {
        return ("Sin alertas", ExportTone::Muted);
    }
    let low = product.stock_low_threshold.unwrap_or(global_low);
    let medium = product.stock_medium_threshold.unwrap_or(global_medium);
    if product.stock <= 0.0 {
        ("Sin stock", ExportTone::Danger)
    } else if product.stock <= low {
        ("Bajo", ExportTone::Danger)
    } else if product.stock <= medium {
        ("Medio", ExportTone::Warning)
    } else {
        ("Alto", ExportTone::Success)
    }
}

pub(super) async fn build_products_document(
    db: &Db,
    archived_only: bool,
) -> Result<ExportDocument, CommandError> {
    let products = list_products_db(db, archived_only).await?;
    let settings = get_settings_db(db).await?;
    let count = products.len();

    let columns = vec![
        ExportColumn::new("ID", 34.0).right(),
        ExportColumn::new("Nombre", 150.0),
        ExportColumn::new("Descripción", 160.0),
        ExportColumn::new("Categoría", 96.0),
        ExportColumn::new("Proveedor por defecto", 116.0),
        ExportColumn::new("Stock", 58.0).right(),
        ExportColumn::new("Unidad base", 68.0),
        ExportColumn::new("Estado", 62.0),
        ExportColumn::csv_only("Límite bajo"),
        ExportColumn::csv_only("Límite medio"),
        ExportColumn::csv_only("Alertas ignoradas"),
        ExportColumn::csv_only("Archivado"),
    ];

    let rows = products
        .iter()
        .map(|p| {
            let (status_label, status_tone) = product_status(
                p,
                settings.stock_low_threshold,
                settings.stock_medium_threshold,
            );
            vec![
                ExportCell::text(p.id.to_string()),
                ExportCell::text(&p.name),
                ExportCell::text(p.description.as_deref().unwrap_or("")),
                ExportCell::text(p.category_name.as_deref().unwrap_or("")),
                ExportCell::text(p.default_supplier_name.as_deref().unwrap_or("")),
                ExportCell::text(format_number(p.stock)),
                ExportCell::text(p.base_presentation_name.as_deref().unwrap_or("")),
                ExportCell::toned(status_label, status_tone, status_tone != ExportTone::Muted),
                ExportCell::text(p.stock_low_threshold.map(format_number).unwrap_or_default()),
                ExportCell::text(
                    p.stock_medium_threshold
                        .map(format_number)
                        .unwrap_or_default(),
                ),
                ExportCell::text(if p.ignore_stock_alerts != 0 {
                    "Sí"
                } else {
                    "No"
                }),
                ExportCell::text(if p.archived != 0 { "Sí" } else { "No" }),
            ]
        })
        .collect();

    let kind_label = if archived_only {
        "Productos archivados"
    } else {
        "Productos activos"
    };

    Ok(ExportDocument {
        title: "Catálogo de Productos — Gestor de Inventario".into(),
        subtitle: format!(
            "{kind_label} · Total: {count} producto{}",
            if count == 1 { "" } else { "s" }
        ),
        empty_message: "No hay productos para exportar.".into(),
        columns,
        rows,
    })
}

fn parse_contacts_display(raw: Option<&str>) -> String {
    let Some(value) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return String::new();
    };
    if value.starts_with('[') && value.ends_with(']') {
        let inner = &value[1..value.len() - 1];
        let mut items = Vec::new();
        let mut current = String::new();
        let mut in_quotes = false;
        let mut escaped = false;
        for ch in inner.chars() {
            if escaped {
                current.push(ch);
                escaped = false;
                continue;
            }
            match ch {
                '\\' if in_quotes => escaped = true,
                '"' => in_quotes = !in_quotes,
                ',' if !in_quotes => {
                    let trimmed = current.trim();
                    if !trimmed.is_empty() {
                        items.push(trimmed.to_string());
                    }
                    current.clear();
                }
                _ if in_quotes => current.push(ch),
                _ => {}
            }
        }
        let trimmed = current.trim();
        if !trimmed.is_empty() {
            items.push(trimmed.to_string());
        }
        if !items.is_empty() {
            return items.join(" · ");
        }
    }
    value.to_string()
}

pub(super) async fn build_suppliers_document(
    db: &Db,
    archived_only: bool,
) -> Result<ExportDocument, CommandError> {
    let suppliers = list_suppliers_db(db, archived_only).await?;
    let count = suppliers.len();

    let columns = vec![
        ExportColumn::new("ID", 40.0).right(),
        ExportColumn::new("Nombre", 190.0),
        ExportColumn::new("Contacto", 240.0),
        ExportColumn::new("Notas", 260.0),
        ExportColumn::csv_only("Archivado"),
    ];

    let rows = suppliers
        .iter()
        .map(|s| {
            vec![
                ExportCell::text(s.id.to_string()),
                ExportCell::text(&s.name),
                ExportCell::text(parse_contacts_display(s.contact.as_deref())),
                ExportCell::text(s.notes.as_deref().unwrap_or("")),
                ExportCell::text(if s.archived != 0 { "Sí" } else { "No" }),
            ]
        })
        .collect();

    let kind_label = if archived_only {
        "Proveedores archivados"
    } else {
        "Proveedores activos"
    };

    Ok(ExportDocument {
        title: "Catálogo de Proveedores — Gestor de Inventario".into(),
        subtitle: format!(
            "{kind_label} · Total: {count} proveedor{}",
            if count == 1 { "" } else { "es" }
        ),
        empty_message: "No hay proveedores para exportar.".into(),
        columns,
        rows,
    })
}

fn summarize_movement_filters(filters: &MovementFilters, count: usize) -> String {
    let mut parts = vec![format!(
        "Total: {count} movimiento{}",
        if count == 1 { "" } else { "s" }
    )];
    match filters.movement_type.as_deref() {
        Some("in") => parts.push("Tipo: Entradas".into()),
        Some("out") => parts.push("Tipo: Salidas".into()),
        _ => {}
    }
    match filters.status.as_deref() {
        Some("active") => parts.push("Estado: Vigentes".into()),
        Some("cancelled") => parts.push("Estado: Anulados".into()),
        _ => {}
    }
    if let Some(search) = filters
        .search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        parts.push(format!("Búsqueda: «{search}»"));
    }
    if filters.from.is_some() || filters.to.is_some() {
        parts.push("Filtrado por fechas".into());
    }
    parts.join(" · ")
}

pub(super) async fn build_movements_document(
    db: &Db,
    filters: &MovementFilters,
) -> Result<ExportDocument, CommandError> {
    let mut query = QueryBuilder::<Sqlite>::new(
        "SELECT id, product_id, type AS movement_type, quantity, presentation_id,
                presentation_name, product_name, factor, base_quantity, supplier_id,
                supplier_name, notes, reason, kind,
                created_at, cancelled_at, cancellation_reason
         FROM movements",
    );
    apply_movement_filters(&mut query, filters);
    query.push(" ORDER BY created_at DESC, id DESC");

    let raw_rows = query.build().fetch_all(db).await.map_err(|e| {
        eprintln!("Movements export query error: {e}");
        CommandError::new(
            "export_failed",
            "No se pudieron consultar los movimientos para exportar.",
        )
    })?;

    let mut movements = Vec::with_capacity(raw_rows.len());
    for row in &raw_rows {
        movements.push(MovementRow::from_row(row).map_err(|e| {
            eprintln!("Movement export decode error: {e}");
            CommandError::new(
                "export_failed",
                "No se pudieron leer los movimientos para exportar.",
            )
        })?);
    }

    let columns = vec![
        ExportColumn::new("ID", 34.0).right(),
        ExportColumn::new("Fecha (UTC)", 96.0),
        ExportColumn::new("Tipo", 48.0),
        ExportColumn::csv_only("Clase"),
        ExportColumn::new("Producto", 128.0),
        ExportColumn::new("Presentación", 78.0),
        ExportColumn::new("Cant.", 48.0).right(),
        ExportColumn::csv_only("Factor"),
        ExportColumn::new("Base", 48.0).right(),
        ExportColumn::new("Proveedor", 102.0),
        ExportColumn::new("Estado", 50.0),
        ExportColumn::new("Motivo / Notas", 145.89),
        ExportColumn::csv_only("Motivo"),
        ExportColumn::csv_only("Notas"),
        ExportColumn::csv_only("Anulado el (UTC)"),
        ExportColumn::csv_only("Motivo anulación"),
    ];

    let rows = movements
        .iter()
        .map(|m| {
            let is_cancelled = m.cancelled_at.is_some();
            let base_tone = if is_cancelled {
                ExportTone::Muted
            } else {
                ExportTone::Default
            };
            let cell = |value: String| ExportCell::toned(value, base_tone, false);

            let (type_label, type_tone) = if m.movement_type == "in" {
                ("Entrada", ExportTone::Success)
            } else {
                ("Salida", ExportTone::Danger)
            };
            let kind_label = if m.kind == "adjustment" {
                "Ajuste"
            } else {
                "Regular"
            };
            let (status_label, status_tone, status_bold) = if is_cancelled {
                ("Anulado", ExportTone::Danger, true)
            } else if m.kind == "adjustment" {
                ("Ajuste", ExportTone::Warning, true)
            } else {
                ("Vigente", ExportTone::Default, false)
            };
            let summary_note = m
                .cancellation_reason
                .as_deref()
                .or(m.reason.as_deref())
                .or(m.notes.as_deref())
                .unwrap_or("");

            vec![
                cell(m.id.to_string()),
                cell(m.created_at.clone()),
                ExportCell::toned(type_label, type_tone, true),
                ExportCell::text(kind_label),
                cell(m.product_name.clone()),
                cell(m.presentation_name.clone()),
                cell(format_number(m.quantity)),
                ExportCell::text(format_number(m.factor)),
                cell(format_number(m.base_quantity)),
                cell(m.supplier_name.clone().unwrap_or_default()),
                ExportCell::toned(status_label, status_tone, status_bold),
                ExportCell::toned(summary_note, base_tone, false),
                ExportCell::muted(m.reason.clone().unwrap_or_default()),
                ExportCell::muted(m.notes.clone().unwrap_or_default()),
                ExportCell::muted(m.cancelled_at.clone().unwrap_or_default()),
                ExportCell::muted(m.cancellation_reason.clone().unwrap_or_default()),
            ]
        })
        .collect();

    let count = movements.len();
    Ok(ExportDocument {
        title: "Historial de Movimientos — Gestor de Inventario".into(),
        subtitle: summarize_movement_filters(filters, count),
        empty_message: "No hay movimientos que coincidan con los filtros seleccionados.".into(),
        columns,
        rows,
    })
}
