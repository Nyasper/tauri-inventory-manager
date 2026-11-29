import type { Category } from "#lib/types.js";
import { errorMessage } from "#lib/utils/errors.js";
import { archiveCategory, getCategories, saveCategory } from "#lib/services/db.service.js";

class CategoriesService {
  items = $state.raw<Category[]>([]);
  loading = $state(false);
  error = $state("");
  private request = 0;

  async load(): Promise<void> {
    const request = ++this.request;
    this.loading = true;
    this.error = "";
    try {
      const items = await getCategories();
      if (request !== this.request) return;
      this.items = items;
    } catch (e) {
      if (request === this.request) this.error = errorMessage(e);
    } finally {
      if (request === this.request) this.loading = false;
    }
  }

  async create(name: string, color: string | null, icon: string | null): Promise<number> {
    const id = await saveCategory(null, name, color, icon);
    await this.load();
    return id;
  }

  async update(id: number, name: string, color: string | null, icon: string | null): Promise<void> {
    await saveCategory(id, name, color, icon);
    await this.load();
  }

  async archive(id: number): Promise<void> {
    await archiveCategory(id);
    await this.load();
  }
}

export const categoriesService = new CategoriesService();
