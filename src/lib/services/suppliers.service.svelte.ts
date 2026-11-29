import type { Supplier } from "#lib/types.js";
import { errorMessage } from "#lib/utils/errors.js";
import { productsService } from "#lib/services/products.service.svelte.js";
import {
  archiveSupplier,
  deleteSupplier,
  getSuppliers,
  restoreSupplier,
  saveSupplier,
  type SupplierInput,
} from "#lib/services/db.service.js";

class SuppliersService {
  items = $state.raw<Supplier[]>([]);
  loading = $state(false);
  error = $state("");
  private request = 0;

  async load(): Promise<void> {
    const request = ++this.request;
    this.loading = true;
    this.error = "";
    try {
      const items = await getSuppliers();
      if (request !== this.request) return;
      this.items = items;
    } catch (e) {
      if (request === this.request) this.error = errorMessage(e);
    } finally {
      if (request === this.request) this.loading = false;
    }
  }

  async create(data: SupplierInput): Promise<number> {
    const id = await saveSupplier(null, data);
    await this.load();
    return id;
  }

  async update(data: SupplierInput & { id: number }): Promise<void> {
    await saveSupplier(data.id, data);
    await this.load();
    await productsService.load();
  }

  async archive(id: number): Promise<void> {
    await archiveSupplier(id);
    await this.load();
    await productsService.load();
  }

  async restore(id: number): Promise<void> {
    await restoreSupplier(id);
    await this.load();
    await productsService.load();
  }

  async deletePermanently(id: number, password: string): Promise<void> {
    await deleteSupplier(id, password);
    await this.load();
    await productsService.load();
  }
}

export const suppliersService = new SuppliersService();
