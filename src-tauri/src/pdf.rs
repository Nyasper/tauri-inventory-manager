use std::fmt::Write as _;

use crate::queries::MovementRow;

/// Dimensiones A4 horizontal (landscape) en puntos tipográficos (1 pt = 1/72 in).
const PAGE_WIDTH: f64 = 841.89;
const PAGE_HEIGHT: f64 = 595.28;
const MARGIN_X: f64 = 32.0;
const MARGIN_TOP: f64 = 36.0;
const MARGIN_BOTTOM: f64 = 36.0;
const HEADER_HEIGHT: f64 = 20.0;
const ROW_HEIGHT: f64 = 17.0;

struct Column {
    title: &'static str,
    width: f64,
    align_right: bool,
}

/// Suma de anchos = 777.89 pt (A4 landscape 841.89 - 2 * 32.0).
const COLUMNS: [Column; 10] = [
    Column {
        title: "ID",
        width: 34.0,
        align_right: true,
    },
    Column {
        title: "Fecha (UTC)",
        width: 96.0,
        align_right: false,
    },
    Column {
        title: "Tipo",
        width: 48.0,
        align_right: false,
    },
    Column {
        title: "Producto",
        width: 128.0,
        align_right: false,
    },
    Column {
        title: "Presentación",
        width: 78.0,
        align_right: false,
    },
    Column {
        title: "Cant.",
        width: 48.0,
        align_right: true,
    },
    Column {
        title: "Base",
        width: 48.0,
        align_right: true,
    },
    Column {
        title: "Proveedor",
        width: 102.0,
        align_right: false,
    },
    Column {
        title: "Estado",
        width: 50.0,
        align_right: false,
    },
    Column {
        title: "Motivo / Notas",
        width: 145.89,
        align_right: false,
    },
];

/// Convierte un carácter Unicode a su byte WinAnsi (Windows-1252) para fuentes Type1 estándar.
fn to_win_ansi_byte(ch: char) -> u8 {
    match ch as u32 {
        0x20..=0x7E => ch as u8,
        0xA0..=0xFF => ch as u8,
        0x20AC => 0x80, // €
        0x201A => 0x82, // ‚
        0x201E => 0x84, // „
        0x2026 => 0x85, // …
        0x2018 => 0x91, // ‘
        0x2019 => 0x92, // ’
        0x201C => 0x93, // “
        0x201D => 0x94, // ”
        0x2022 => 0x95, // •
        0x2013 => 0x96, // –
        0x2014 => 0x97, // —
        _ => b'?',
    }
}

/// Escapa una cadena en formato literal PDF `( ... )` usando codificación WinAnsi.
fn pdf_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('(');
    for ch in text.chars() {
        let byte = to_win_ansi_byte(ch);
        match byte {
            b'(' | b')' | b'\\' => {
                out.push('\\');
                out.push(byte as char);
            }
            0x20..=0x7E => out.push(byte as char),
            _ => {
                let _ = write!(out, "\\{:03o}", byte);
            }
        }
    }
    out.push(')');
    out
}

/// Estima el ancho de una cadena en puntos para Helvetica a `font_size` pt.
fn approx_text_width(text: &str, font_size: f64) -> f64 {
    let mut units = 0.0;
    for ch in text.chars() {
        units += match ch {
            'i' | 'l' | 'I' | '.' | ',' | ':' | ';' | '!' | '|' | '\'' | ' ' => 0.28,
            'f' | 'j' | 'r' | 't' | '-' | '(' | ')' | '/' => 0.34,
            'm' | 'w' | 'M' | 'W' | '—' | '…' => 0.82,
            'A'..='Z' | 'Á' | 'É' | 'Í' | 'Ó' | 'Ú' | 'Ñ' => 0.66,
            _ => 0.54,
        };
    }
    units * font_size
}

/// Limpia saltos de línea y recorta el texto con `…` para que quepa en `max_width` pt.
fn fit_text(raw: &str, max_width: f64, font_size: f64) -> String {
    let cleaned: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if approx_text_width(&cleaned, font_size) <= max_width {
        return cleaned;
    }
    let ellipsis = "…";
    let ellipsis_w = approx_text_width(ellipsis, font_size);
    let budget = (max_width - ellipsis_w).max(0.0);
    let mut result = String::new();
    let mut width = 0.0;
    for ch in cleaned.chars() {
        let mut buf = [0u8; 4];
        let cw = approx_text_width(ch.encode_utf8(&mut buf), font_size);
        if width + cw > budget {
            break;
        }
        result.push(ch);
        width += cw;
    }
    result.push('…');
    result
}

fn format_number(value: f64) -> String {
    let rounded = (value * 1e6).round() / 1e6;
    if rounded == 0.0 {
        "0".to_string()
    } else {
        format!("{rounded}")
    }
}

fn draw_table_header(stream: &mut String, y_top: f64) {
    let total_width: f64 = COLUMNS.iter().map(|c| c.width).sum();
    let y_bottom = y_top - HEADER_HEIGHT;

    // Fondo de cabecera
    let _ = writeln!(
        stream,
        "0.93 0.94 0.96 rg {MARGIN_X:.2} {y_bottom:.2} {total_width:.2} {HEADER_HEIGHT:.2} re f"
    );
    // Línea inferior de cabecera
    let _ = writeln!(
        stream,
        "0.75 0.78 0.82 RG 0.75 w {MARGIN_X:.2} {y_bottom:.2} m {:.2} {y_bottom:.2} l S",
        MARGIN_X + total_width
    );

    let font_size = 8.0;
    let text_y = y_bottom + 6.5;
    let mut x = MARGIN_X;
    let _ = writeln!(stream, "0.15 0.18 0.22 rg");
    for col in &COLUMNS {
        let label = fit_text(col.title, col.width - 8.0, font_size);
        let text_x = if col.align_right {
            x + col.width - 4.0 - approx_text_width(&label, font_size)
        } else {
            x + 4.0
        };
        let _ = writeln!(
            stream,
            "BT /F2 {font_size:.1} Tf {text_x:.2} {text_y:.2} Td {} Tj ET",
            pdf_string(&label)
        );
        x += col.width;
    }
}

fn draw_movement_row(stream: &mut String, row: &MovementRow, y_top: f64, shaded: bool) {
    let total_width: f64 = COLUMNS.iter().map(|c| c.width).sum();
    let y_bottom = y_top - ROW_HEIGHT;

    if shaded {
        let _ = writeln!(
            stream,
            "0.975 0.98 0.99 rg {MARGIN_X:.2} {y_bottom:.2} {total_width:.2} {ROW_HEIGHT:.2} re f"
        );
    }
    let _ = writeln!(
        stream,
        "0.88 0.90 0.92 RG 0.4 w {MARGIN_X:.2} {y_bottom:.2} m {:.2} {y_bottom:.2} l S",
        MARGIN_X + total_width
    );

    let m_type = if row.movement_type == "in" {
        "Entrada"
    } else {
        "Salida"
    };
    let status = if row.cancelled_at.is_some() {
        "Anulado"
    } else if row.kind == "adjustment" {
        "Ajuste"
    } else {
        "Vigente"
    };
    let note = row
        .cancellation_reason
        .as_deref()
        .or(row.reason.as_deref())
        .or(row.notes.as_deref())
        .unwrap_or("—");
    let supplier = row.supplier_name.as_deref().unwrap_or("—");

    let values = [
        row.id.to_string(),
        row.created_at.clone(),
        m_type.to_string(),
        row.product_name.clone(),
        row.presentation_name.clone(),
        format_number(row.quantity),
        format_number(row.base_quantity),
        supplier.to_string(),
        status.to_string(),
        note.to_string(),
    ];

    let font_size = 7.8;
    let text_y = y_bottom + 5.2;
    let mut x = MARGIN_X;
    for (idx, (col, raw_val)) in COLUMNS.iter().zip(values.iter()).enumerate() {
        let text = fit_text(raw_val, col.width - 8.0, font_size);
        let text_x = if col.align_right {
            x + col.width - 4.0 - approx_text_width(&text, font_size)
        } else {
            x + 4.0
        };
        let (color, font) = match idx {
            2 if row.movement_type == "in" => ("0.08 0.48 0.24 rg", "/F2"),
            2 => ("0.72 0.14 0.14 rg", "/F2"),
            8 if row.cancelled_at.is_some() => ("0.72 0.14 0.14 rg", "/F2"),
            8 if row.kind == "adjustment" => ("0.65 0.38 0.04 rg", "/F2"),
            _ if row.cancelled_at.is_some() => ("0.48 0.51 0.56 rg", "/F1"),
            _ => ("0.12 0.14 0.18 rg", "/F1"),
        };
        let _ = writeln!(
            stream,
            "{color} BT {font} {font_size:.1} Tf {text_x:.2} {text_y:.2} Td {} Tj ET",
            pdf_string(&text)
        );
        x += col.width;
    }
}

/// Genera un documento PDF 1.4 válido en memoria con la tabla de movimientos.
pub(crate) fn render_movements_pdf(movements: &[MovementRow], subtitle: &str) -> Vec<u8> {
    let mut pages: Vec<String> = Vec::new();
    let mut current = String::new();

    // Cabecera del documento (solo primera página)
    let title_y = PAGE_HEIGHT - MARGIN_TOP - 12.0;
    let _ = writeln!(
        current,
        "0.10 0.12 0.16 rg BT /F2 14.0 Tf {MARGIN_X:.2} {title_y:.2} Td {} Tj ET",
        pdf_string("Historial de Movimientos — Gestor de Inventario")
    );
    let sub_y = title_y - 16.0;
    let _ = writeln!(
        current,
        "0.38 0.42 0.48 rg BT /F1 9.0 Tf {MARGIN_X:.2} {sub_y:.2} Td {} Tj ET",
        pdf_string(&fit_text(subtitle, PAGE_WIDTH - 2.0 * MARGIN_X, 9.0))
    );

    let mut y = sub_y - 14.0;
    draw_table_header(&mut current, y);
    y -= HEADER_HEIGHT;

    let min_y = MARGIN_BOTTOM + 16.0;
    let mut row_in_page = 0usize;

    if movements.is_empty() {
        let _ = writeln!(
            current,
            "0.40 0.44 0.50 rg BT /F1 9.5 Tf {MARGIN_X:.2} {:.2} Td {} Tj ET",
            y - 18.0,
            pdf_string("No hay movimientos que coincidan con los filtros seleccionados.")
        );
    } else {
        for movement in movements {
            if y - ROW_HEIGHT < min_y {
                pages.push(current);
                current = String::new();
                y = PAGE_HEIGHT - MARGIN_TOP;
                draw_table_header(&mut current, y);
                y -= HEADER_HEIGHT;
                row_in_page = 0;
            }
            draw_movement_row(&mut current, movement, y, row_in_page % 2 == 1);
            y -= ROW_HEIGHT;
            row_in_page += 1;
        }
    }
    pages.push(current);

    let total_pages = pages.len();
    for (idx, stream) in pages.iter_mut().enumerate() {
        let footer = format!("Página {} de {}", idx + 1, total_pages);
        let footer_w = approx_text_width(&footer, 8.0);
        let footer_x = PAGE_WIDTH - MARGIN_X - footer_w;
        let footer_y = MARGIN_BOTTOM - 12.0;
        let _ = writeln!(
            stream,
            "0.45 0.48 0.54 rg BT /F1 8.0 Tf {footer_x:.2} {footer_y:.2} Td {} Tj ET",
            pdf_string(&footer)
        );
    }

    assemble_pdf(&pages)
}

/// Ensambla los objetos PDF 1.4, la tabla `xref` con offsets exactos y el `trailer`.
fn assemble_pdf(page_streams: &[String]) -> Vec<u8> {
    // Objetos fijos:
    // 1: Catalog
    // 2: Pages
    // 3: Font F1 (Helvetica / WinAnsiEncoding)
    // 4: Font F2 (Helvetica-Bold / WinAnsiEncoding)
    // Por cada página i (0..n):
    //   page_obj = 5 + i * 2
    //   content_obj = 6 + i * 2
    let mut pdf = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    let mut offsets: Vec<usize> = vec![0]; // índice 0 reservado para objeto libre

    let mut push_obj = |body: &[u8]| {
        offsets.push(pdf.len());
        let id = offsets.len() - 1;
        let _ = writeln!(&mut pdf_str_writer(&mut pdf), "{id} 0 obj");
        pdf.extend_from_slice(body);
        pdf.extend_from_slice(b"\nendobj\n");
    };

    // 1: Catalog
    push_obj(b"<< /Type /Catalog /Pages 2 0 R >>");

    // 2: Pages
    let mut kids = String::new();
    for i in 0..page_streams.len() {
        let page_id = 5 + i * 2;
        let _ = write!(kids, "{page_id} 0 R ");
    }
    let pages_obj = format!(
        "<< /Type /Pages /Kids [ {kids}] /Count {} >>",
        page_streams.len()
    );
    push_obj(pages_obj.as_bytes());

    // 3 & 4: Fonts
    push_obj(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>");
    push_obj(
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>",
    );

    // Páginas y streams
    for (i, stream) in page_streams.iter().enumerate() {
        let content_id = 6 + i * 2;
        let page_obj = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_WIDTH:.2} {PAGE_HEIGHT:.2}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {content_id} 0 R >>"
        );
        push_obj(page_obj.as_bytes());

        let bytes = stream.as_bytes();
        let mut content = Vec::with_capacity(bytes.len() + 64);
        let header = format!("<< /Length {} >>\nstream\n", bytes.len());
        content.extend_from_slice(header.as_bytes());
        content.extend_from_slice(bytes);
        content.extend_from_slice(b"endstream");
        push_obj(&content);
    }

    let xref_offset = pdf.len();
    let count = offsets.len();
    let mut trailer = String::new();
    let _ = writeln!(trailer, "xref\n0 {count}");
    let _ = writeln!(trailer, "0000000000 65535 f ");
    for offset in offsets.iter().skip(1) {
        let _ = writeln!(trailer, "{offset:010} 00000 n ");
    }
    let _ = writeln!(
        trailer,
        "trailer\n<< /Size {count} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF"
    );
    pdf.extend_from_slice(trailer.as_bytes());
    pdf
}

struct VecWriter<'a>(&'a mut Vec<u8>);

fn pdf_str_writer(buf: &mut Vec<u8>) -> VecWriter<'_> {
    VecWriter(buf)
}

impl std::fmt::Write for VecWriter<'_> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.0.extend_from_slice(s.as_bytes());
        Ok(())
    }
}
