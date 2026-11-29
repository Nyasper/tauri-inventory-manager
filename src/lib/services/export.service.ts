import {
  exportMovementsCsv,
  exportProductsCsv,
  type MovementFilters,
} from "#lib/services/db.service.js";
import { save } from "@tauri-apps/plugin-dialog";

const CSV_FILE_FILTERS = [{ name: "Archivo CSV", extensions: ["csv"] }];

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

export interface CsvExportResult {
  path: string;
  count: number;
}

class ExportService {
  /** Exporta el catálogo de productos (activos o archivados) a un archivo CSV. */
  async exportProducts(archivedOnly = false): Promise<CsvExportResult | null> {
    const suffix = archivedOnly ? "productos-archivados" : "productos";
    const path = await save({
      title: "Exportar productos a CSV",
      defaultPath: `${suffix}-${timestampSuffix()}.csv`,
      filters: CSV_FILE_FILTERS,
    });
    if (!path) return null;
    const count = await exportProductsCsv(path, archivedOnly);
    return { path, count };
  }

  /** Exporta los movimientos que coinciden con los filtros activos a un archivo CSV. */
  async exportMovements(filters: MovementFilters = {}): Promise<CsvExportResult | null> {
    const path = await save({
      title: "Exportar movimientos a CSV",
      defaultPath: `movimientos-${timestampSuffix()}.csv`,
      filters: CSV_FILE_FILTERS,
    });
    if (!path) return null;
    const count = await exportMovementsCsv(path, filters);
    return { path, count };
  }
}

export const exportService = new ExportService();
