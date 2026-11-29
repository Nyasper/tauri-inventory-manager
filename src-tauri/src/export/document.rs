use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Csv,
    Pdf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportAlign {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportTone {
    Default,
    Muted,
    Success,
    Danger,
    Warning,
}

#[derive(Debug, Clone)]
pub struct ExportColumn {
    pub header: &'static str,
    pub pdf_width: f64,
    pub align: ExportAlign,
    pub pdf_visible: bool,
}

impl ExportColumn {
    pub const fn new(header: &'static str, pdf_width: f64) -> Self {
        Self {
            header,
            pdf_width,
            align: ExportAlign::Left,
            pdf_visible: true,
        }
    }

    pub const fn right(mut self) -> Self {
        self.align = ExportAlign::Right;
        self
    }

    pub const fn csv_only(header: &'static str) -> Self {
        Self {
            header,
            pdf_width: 0.0,
            align: ExportAlign::Left,
            pdf_visible: false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExportCell {
    pub text: String,
    pub tone: ExportTone,
    pub bold: bool,
}

impl ExportCell {
    pub fn text(value: impl Into<String>) -> Self {
        Self {
            text: value.into(),
            tone: ExportTone::Default,
            bold: false,
        }
    }

    pub fn muted(value: impl Into<String>) -> Self {
        Self {
            text: value.into(),
            tone: ExportTone::Muted,
            bold: false,
        }
    }

    pub fn toned(value: impl Into<String>, tone: ExportTone, bold: bool) -> Self {
        Self {
            text: value.into(),
            tone,
            bold,
        }
    }
}

/// Representación tabular agnóstica del formato de salida (CSV, PDF, etc.).
pub struct ExportDocument {
    pub title: String,
    pub subtitle: String,
    pub empty_message: String,
    pub columns: Vec<ExportColumn>,
    pub rows: Vec<Vec<ExportCell>>,
}
