use std::borrow::Cow;

use super::document::ExportDocument;

/// Neutraliza fórmulas de hoja de cálculo (CSV formula injection) prefijando
/// con `'` valores que comienzan con `=`, `+`, `@`, `\t`, `\r` o `-` no numérico.
fn sanitize_csv_formula(value: &str) -> Cow<'_, str> {
    let Some(first) = value.chars().next() else {
        return Cow::Borrowed(value);
    };
    let is_numeric_negative = first == '-'
        && value.len() > 1
        && value[1..]
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == ',');
    if matches!(first, '=' | '+' | '@' | '\t' | '\r') || (first == '-' && !is_numeric_negative) {
        let mut safe = String::with_capacity(value.len() + 1);
        safe.push('\'');
        safe.push_str(value);
        Cow::Owned(safe)
    } else {
        Cow::Borrowed(value)
    }
}

/// Escapa un campo según RFC 4180 para archivos CSV compatibles con Excel y LibreOffice.
pub(super) fn csv_escape(value: &str) -> String {
    let value = sanitize_csv_formula(value);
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
        value.into_owned()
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
