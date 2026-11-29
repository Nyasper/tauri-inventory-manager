use super::document::ExportDocument;

/// Escapa un campo según RFC 4180 para archivos CSV compatibles con Excel y LibreOffice.
pub(super) fn csv_escape(value: &str) -> String {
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

fn push_csv_row<'a>(out: &mut String, fields: impl IntoIterator<Item = &'a str>) {
    for (idx, field) in fields.into_iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str(&csv_escape(field));
    }
    out.push_str("\r\n");
}

/// Renderiza un `ExportDocument` como CSV UTF-8 con BOM listo para Excel.
pub(super) fn render_csv(doc: &ExportDocument) -> Vec<u8> {
    let mut csv = String::new();
    push_csv_row(&mut csv, doc.columns.iter().map(|c| c.header));
    for row in &doc.rows {
        push_csv_row(&mut csv, row.iter().map(|cell| cell.text.as_str()));
    }
    let mut bytes = Vec::with_capacity(3 + csv.len());
    // BOM UTF-8 para que Excel abra acentos y eñes correctamente sin importar manualmente.
    bytes.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
    bytes.extend_from_slice(csv.as_bytes());
    bytes
}
