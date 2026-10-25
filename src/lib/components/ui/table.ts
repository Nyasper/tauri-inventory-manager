import {
  createTableHook,
  tableFeatures,
  rowSortingFeature,
  createSortedRowModel,
  sortFns,
  columnFilteringFeature,
  globalFilteringFeature,
  createFilteredRowModel,
  filterFn_includesString,
  constructFilterFn,
  rowPaginationFeature,
  createPaginatedRowModel,
} from "@tanstack/svelte-table";
import type { RowData, SvelteTable } from "@tanstack/svelte-table";
import { normalizeSearch } from "#lib/utils/search.js";

export interface AppColumnMeta {
  align?: "left" | "center" | "right";
  width?: string;
}

/**
 * Igual que `includesString`, pero pliega mayúsculas y diacríticos para que
 * "cafe" encuentre "Café". Se usa como filtro global en las tablas con buscador.
 */
const filterFn_includesStringNormalized = constructFilterFn({
  filter: (dataValue, filterValue) =>
    typeof dataValue === "string" &&
    typeof filterValue === "string" &&
    dataValue.includes(filterValue),
  autoRemove: (value) => value === undefined || value === null || value === "",
  resolveFilterValue: (value) => normalizeSearch(String(value)),
  resolveDataValue: (value) => (value == null ? undefined : normalizeSearch(String(value))),
});

const features = tableFeatures({
  rowSortingFeature,
  sortedRowModel: createSortedRowModel(),
  sortFns,
  columnFilteringFeature,
  globalFilteringFeature,
  filteredRowModel: createFilteredRowModel(),
  filterFns: {
    includesString: filterFn_includesString,
    includesStringNormalized: filterFn_includesStringNormalized,
  },
  rowPaginationFeature,
  paginatedRowModel: createPaginatedRowModel(),
  columnMeta: {} as AppColumnMeta,
});

export const { createAppTable, createAppColumnHelper } = createTableHook({
  features,
});

type AppFeatures = typeof features;

/** Tipo de la instancia creada por `createAppTable`, para tipar componentes. */
export type AppTable<TData extends RowData> = SvelteTable<AppFeatures, TData>;
