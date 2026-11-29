mod export;
mod inventory;
mod pdf;
mod queries;
use tauri::Manager;
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            app.manage(inventory::StartupNotice::default());
            let path = inventory::db_path(app.handle()).map_err(|error| error.message)?;
            let (pool, notice) = inventory::open_with_recovery(&path)?;
            if let Some(message) = notice {
                app.state::<inventory::StartupNotice>().set(message);
            }
            app.manage(inventory::DbState::new(pool));
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let state = handle.state::<inventory::DbState>();
                let pool = state.pool().read().await;
                if let Err(e) = inventory::backup::run_auto_backup_if_due(&pool, &path).await {
                    eprintln!("Auto-backup skipped/failed: {}", e.message);
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            inventory::products::save_product,
            inventory::catalog::save_catalog,
            inventory::catalog::archive_record,
            inventory::products::delete_product,
            inventory::catalog::delete_supplier,
            inventory::movements::create_movement,
            inventory::movements::update_movement_supplier,
            inventory::movements::cancel_movement,
            inventory::movements::delete_movements,
            inventory::movements::count_movements,
            inventory::settings::change_delete_password,
            inventory::settings::save_settings,
            inventory::backup::backup_database,
            inventory::backup::restore_database,
            inventory::backup::list_auto_backups,
            inventory::db::take_startup_notice,
            queries::list_products,
            queries::list_presentations,
            queries::list_suppliers,
            queries::list_categories,
            queries::list_movements_page,
            queries::get_settings,
            queries::find_duplicate,
            export::export_products_csv,
            export::export_movements_csv,
            export::export_movements_pdf,
        ])
        .run(tauri::generate_context!())
        .expect("No se pudo iniciar la aplicación");
}
