import type { Product } from "#lib/types.js";
import { errorMessage } from "#lib/utils/errors.js";
import {
  archiveProduct,
  deleteProduct,
  getProducts,
  restoreProduct,
  saveProduct,
  type ProductInput,
} from "#lib/services/db.service.js";

class ProductsService {
  items = $state.raw<Product[]>([]);
  loading = $state(false);
  error = $state("");
  private request = 0;

  async load(): Promise<void> {
    const request = ++this.request;
    this.loading = true;
    this.error = "";
    try {
      const items = await getProducts();
      if (request !== this.request) return;
      this.items = items;
    } catch (e) {
      if (request === this.request) this.error = errorMessage(e);
    } finally {
      if (request === this.request) this.loading = false;
    }
  }

  async save(input: ProductInput): Promise<void> {
    await saveProduct(input);
    await this.load();
  }

  async archive(id: number): Promise<void> {
    await archiveProduct(id);
    await this.load();
  }

  async restore(id: number): Promise<void> {
    await restoreProduct(id);
    await this.load();
  }

  async deletePermanently(id: number, password: string): Promise<void> {
    await deleteProduct(id, password);
    await this.load();
  }
}

export const productsService = new ProductsService();
