/**
 * Normaliza un texto para búsquedas: minúsculas, sin diacríticos y con los
 * espacios colapsados. El backend aplica la misma normalización al texto
 * almacenado en `movements.search_text`, de modo que buscar "cafe" encuentra
 * "Café" tanto en las listas como en el historial de movimientos.
 */
export function normalizeSearch(value: string): string {
  return value.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().replace(/\s+/g, " ").trim();
}
