import { SvelteURL } from "svelte/reactivity";
import { page } from "$app/state";
import { navigationHistory } from "#lib/services/navigation-history.service.svelte.js";
import { errorMessage } from "#lib/utils/errors.js";

/**
 * Mantiene la lista de registros archivados. Se activa con `?archived=1` y se
 * recarga al activar la casilla "Archivados".
 *
 * La clase no crea efectos propios: cada página llama a `applyUrlState` desde
 * su `$effect` para reflejar la URL, de modo que la instancia también puede
 * usarse fuera de un componente sin lanzar `effect_orphan`.
 */
export class ArchivedList<T> {
  items = $state.raw<T[]>([]);
  loading = $state(false);
  error = $state("");
  #showingArchived = $state(false);
  #request = 0;
  #load: (archivedOnly: boolean) => Promise<T[]>;

  constructor(load: (archivedOnly: boolean) => Promise<T[]>) {
    this.#load = load;
  }

  get showingArchived(): boolean {
    return this.#showingArchived;
  }

  set showingArchived(value: boolean) {
    this.#setShowingArchived(value);
    this.#syncUrl(value);
  }

  /** Sincroniza el estado con el parámetro `archived` de la URL actual. */
  applyUrlState(active: boolean): void {
    this.#setShowingArchived(active);
  }

  /** Recarga la lista solo si la vista de archivados está activa. */
  refreshIfActive(): void {
    if (this.#showingArchived) void this.reload();
  }

  #setShowingArchived(value: boolean): void {
    if (this.#showingArchived === value) return;
    this.#showingArchived = value;
    if (value) {
      void this.reload();
    } else {
      this.#request += 1;
      this.loading = false;
    }
  }

  #syncUrl(value: boolean): void {
    const url = page.url;
    if ((url.searchParams.get("archived") === "1") === value) return;
    const next = new SvelteURL(url.href);
    if (value) next.searchParams.set("archived", "1");
    else next.searchParams.delete("archived");
    void navigationHistory.replace(next, { reset: false }).catch(() => {
      // Revierte la casilla según la URL real actual si la navegación falla.
      this.#showingArchived = page.url.searchParams.get("archived") === "1";
    });
  }

  async reload(): Promise<void> {
    const request = ++this.#request;
    this.loading = true;
    this.error = "";
    try {
      const items = await this.#load(true);
      if (request !== this.#request) return;
      this.items = items;
    } catch (cause) {
      if (request !== this.#request) return;
      this.error = errorMessage(cause);
    } finally {
      if (request === this.#request) this.loading = false;
    }
  }
}
