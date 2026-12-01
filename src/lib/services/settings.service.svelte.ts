import type { AppSettings, DefaultView } from "#lib/types.js";
import {
  getSettings,
  saveSettingsAutoBackup,
  saveSettingsDefaultView,
  saveSettingsPageSize,
  saveSettingsThresholds,
} from "#lib/services/db.service.js";

class SettingsService {
  settings = $state<AppSettings>({
    stock_low_threshold: 5,
    stock_medium_threshold: 20,
    default_view: "dashboard",
    movements_page_size: 50,
    auto_backup_enabled: true,
    auto_backup_keep: 7,
  });

  private request = 0;

  async load(): Promise<void> {
    const id = ++this.request;
    const loaded = await getSettings();
    if (id !== this.request) return;
    this.settings = loaded;
  }

  async saveThresholds(lowThreshold: number, mediumThreshold: number): Promise<void> {
    this.request++;
    await saveSettingsThresholds(lowThreshold, mediumThreshold);
    this.settings.stock_low_threshold = lowThreshold;
    this.settings.stock_medium_threshold = mediumThreshold;
  }

  async saveDefaultView(view: DefaultView): Promise<void> {
    this.request++;
    await saveSettingsDefaultView(view);
    this.settings.default_view = view;
  }

  async savePageSize(pageSize: number): Promise<void> {
    this.request++;
    await saveSettingsPageSize(pageSize);
    this.settings.movements_page_size = pageSize;
  }

  async saveAutoBackup(enabled: boolean, keep: number): Promise<void> {
    this.request++;
    await saveSettingsAutoBackup(enabled, keep);
    this.settings.auto_backup_enabled = enabled;
    this.settings.auto_backup_keep = keep;
  }
}

export const settingsService = new SettingsService();
