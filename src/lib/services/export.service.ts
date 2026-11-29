import {
  exportMovements,
  exportProducts,
  exportSuppliers,
  type ExportFormat,
  type MovementFilters,
} from "#lib/services/db.service.js";
import { save } from "@tauri-apps/plugin-dialog";

export type { ExportFormat };

export interface ExportFormatMeta {
  format: ExportFormat;
  label: string;
  shortLabel: string;
  hint: string;
  extension: string;
  filterName: string;
}

export const EXPORT_FORMATS: readonly ExportFormatMeta[] = [
  {
    format: "csv",
    label: "Exportar como CSV",
    shortLabel: "CSV",
    hint: "Compatible con Excel y hojas de cálculo",
    extension: "csv",
    filterName: "Archivo CSV",
  },
  {
    format: "pdf",
    label: "Exportar como PDF",
    shortLabel: "PDF",
    hint: "Documento listo para imprimir o compartir",
    extension: "pdf",
    filterName: "Documento PDF",
  },
];

const FORMAT_META_BY_ID: Record<ExportFormat, ExportFormatMeta> = Object.fromEntries(
  EXPORT_FORMATS.map((meta) => [meta.format, meta]),
) as Record<ExportFormat, ExportFormatMeta>;

function timestampSuffix(): string {
  const now = new Date();
  const pad = (value: number) => String(value).padStart(2, "0");
  return [
    now.getFullYear(),
    pad(now.getMonth() + 1),
    pad(now.getDate()),
    "-",
    pad(now.getHours()),
    pad(now.getMinutes()),
    pad(now.getSeconds()),
  ].join("");
}

export interface ExportResult {
  path: string;
  count: number;
  format: ExportFormat;
}

class ExportService {
  private async runExport(
    format: ExportFormat,
    titleSubject: string,
    filenamePrefix: string,
    writer: (path: string, format: ExportFormat) => Promise<number>,
  ): Promise<ExportResult | null> {
    const meta = FORMAT_META_BY_ID[format];
    const path = await save({
      title: `Exportar ${titleSubject} a ${meta.shortLabel}`,
      defaultPath: `${filenamePrefix}-${timestampSuffix()}.${meta.extension}`,
      filters: [{ name: meta.filterName, extensions: [meta.extension] }],
    });
    if (!path) return null;
    const count = await writer(path, format);
    return { path, count, format };
  }

  /** Exporta el catálogo de productos (activos o archivados) en el formato indicado. */
  exportProducts(format: ExportFormat, archivedOnly = false): Promise<ExportResult | null> {
    const prefix = archivedOnly ? "productos-archivados" : "productos";
    const subject = archivedOnly ? "productos archivados" : "productos";
    return this.runExport(format, subject, prefix, (path, fmt) =>
      exportProducts(path, fmt, archivedOnly),
    );
  }

  /** Exporta los movimientos que coinciden con los filtros activos en el formato indicado. */
  exportMovements(
    format: ExportFormat,
    filters: MovementFilters = {},
  ): Promise<ExportResult | null> {
    return this.runExport(format, "movimientos", "movimientos", (path, fmt) =>
      exportMovements(path, fmt, filters),
    );
  }

  /** Exporta el directorio de proveedores (activos o archivados) en el formato indicado. */
  exportSuppliers(format: ExportFormat, archivedOnly = false): Promise<ExportResult | null> {
    const prefix = archivedOnly ? "proveedores-archivados" : "proveedores";
    const subject = archivedOnly ? "proveedores archivados" : "proveedores";
    return this.runExport(format, subject, prefix, (path, fmt) =>
      exportSuppliers(path, fmt, archivedOnly),
    );
  }
}

export const exportService = new ExportService();
