use super::*;
use super::{backup::*, catalog::*, db::*, movements::*, products::*, settings::*};
use sqlx::{
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
    Connection, Row, SqliteConnection,
};
use std::path::{Path, PathBuf};
use tauri::async_runtime::RwLock;
fn product(id: Option<i64>, name: &str, pres: Option<i64>) -> ProductInput {
    ProductInput {
        id,
        name: name.into(),
        description: None,
        category_id: None,
        default_supplier_id: None,
        stock_low_threshold: None,
        stock_medium_threshold: None,
        ignore_stock_alerts: None,
        presentations: vec![PresentationInput {
            id: pres,
            name: "Unidad".into(),
            factor: 1.0,
        }],
    }
}
fn catalog(record_type: &str, id: Option<i64>, name: &str) -> CatalogInput {
    CatalogInput {
        record_type: record_type.into(),
        id,
        name: name.into(),
        contact: None,
        notes: None,
        color: None,
        icon: None,
    }
}
async fn fixture(db: &Db, name: &str) -> (i64, i64) {
    let id = save_product_db(db, product(None, name, None))
        .await
        .unwrap();
    let pres = sqlx::query_scalar("SELECT base_presentation_id FROM products WHERE id=?")
        .bind(id)
        .fetch_one(db)
        .await
        .unwrap();
    (id, pres)
}
fn movement(pair: (i64, i64), movement_type: &str, quantity: f64) -> MovementInput {
    MovementInput {
        product_id: pair.0,
        presentation_id: pair.1,
        movement_type: movement_type.into(),
        quantity,
        supplier_id: None,
        notes: None,
        adjustment: false,
        reason: None,
    }
}
async fn stock(db: &Db, id: i64) -> f64 {
    sqlx::query_scalar("SELECT stock FROM products WHERE id=?")
        .bind(id)
        .fetch_one(db)
        .await
        .unwrap()
}
#[test]
fn legacy_databases_drop_responsible_persons_and_keep_movements() {
    tauri::async_runtime::block_on(async {
        let dir = temp_dir("migrate-persons");
        let live = dir.join("inventory.db");
        let db = connect(&live).await.unwrap();
        let water = fixture(&db, "Agua").await;
        let mut input = movement(water, "in", 4.0);
        input.notes = Some("Compra inicial".into());
        create_movement_db(&db, input).await.unwrap();
        sqlx::raw_sql(
            "CREATE TABLE responsible_persons (
               id INTEGER PRIMARY KEY, name TEXT NOT NULL, name_key TEXT NOT NULL UNIQUE,
               is_default INTEGER NOT NULL DEFAULT 0, archived INTEGER NOT NULL DEFAULT 0
             );
             INSERT INTO responsible_persons(id,name,name_key,is_default) VALUES(1,'Ana','ana',1);
             ALTER TABLE movements ADD COLUMN responsible_person_id INTEGER REFERENCES responsible_persons(id);
             ALTER TABLE movements ADD COLUMN person_name TEXT;
             UPDATE movements SET responsible_person_id=1, person_name='Ana';",
        )
        .execute(&db)
        .await
        .unwrap();
        db.close().await;

        let migrated = connect(&live).await.unwrap();
        assert!(with_suffix(&live, ".pre-migrate").exists());
        let columns = sqlx::query("PRAGMA table_info(movements)")
            .fetch_all(&migrated)
            .await
            .unwrap();
        assert!(columns.iter().all(|row| {
            !matches!(
                row.get::<String, _>("name").as_str(),
                "responsible_person_id" | "person_name"
            )
        }));
        let persons_table: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='responsible_persons')",
        )
        .fetch_one(&migrated)
        .await
        .unwrap();
        assert!(!persons_table);
        let (product_name, notes): (String, Option<String>) =
            sqlx::query_as("SELECT product_name,notes FROM movements WHERE id=1")
                .fetch_one(&migrated)
                .await
                .unwrap();
        assert_eq!(product_name, "Agua");
        assert_eq!(notes.as_deref(), Some("Compra inicial"));
        let search_text: String =
            sqlx::query_scalar("SELECT search_text FROM movements WHERE id=1")
                .fetch_one(&migrated)
                .await
                .unwrap();
        assert!(search_text.contains("agua"));
        assert!(search_text.contains("compra inicial"));
        assert_eq!(stock(&migrated, water.0).await, 4.0);
        assert!(sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(&migrated)
            .await
            .unwrap()
            .is_empty());
        migrated.close().await;
        let _ = std::fs::remove_dir_all(&dir);
    });
}
#[test]
fn movements_without_search_text_are_upgraded_in_place() {
    tauri::async_runtime::block_on(async {
        use crate::queries::{list_movements_page_db, MovementFilters};

        let dir = temp_dir("migrate-search-text");
        let live = dir.join("inventory.db");
        let db = connect(&live).await.unwrap();
        let water = fixture(&db, "Agua").await;
        let mut input = movement(water, "in", 3.0);
        input.notes = Some("Café molido".into());
        create_movement_db(&db, input).await.unwrap();
        sqlx::raw_sql(
            "DROP INDEX IF EXISTS movements_empty_search;
             ALTER TABLE movements DROP COLUMN search_text;",
        )
        .execute(&db)
        .await
        .unwrap();
        db.close().await;

        let migrated = connect(&live).await.unwrap();
        let columns = sqlx::query("PRAGMA table_info(movements)")
            .fetch_all(&migrated)
            .await
            .unwrap();
        assert!(columns
            .iter()
            .any(|row| row.get::<String, _>("name") == "search_text"));
        let search_text: String = sqlx::query_scalar("SELECT search_text FROM movements LIMIT 1")
            .fetch_one(&migrated)
            .await
            .unwrap();
        assert!(search_text.contains("cafe molido"));
        let found = list_movements_page_db(
            &migrated,
            &MovementFilters {
                search: Some("CAFÉ".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(found.total, 1);

        migrated.close().await;
        let _ = std::fs::remove_dir_all(&dir);
    });
}
#[test]
fn unique_unicode_names_and_editing() {
    tauri::async_runtime::block_on(async {
        let db = connect(Path::new(":memory:")).await.unwrap();
        let a = fixture(&db, "  CAFÉ   Molido ").await;
        assert!(
            save_product_db(&db, product(None, "cafe\u{301} molido", None))
                .await
                .is_err()
        );
        save_product_db(&db, product(Some(a.0), "Café Molido", Some(a.1)))
            .await
            .unwrap();
        for record_type in ["supplier", "category"] {
            let id = save_catalog_db(&db, catalog(record_type, None, "  ÁRBOL  Norte "))
                .await
                .unwrap();
            assert!(
                save_catalog_db(&db, catalog(record_type, None, "a\u{301}rbol norte"))
                    .await
                    .is_err()
            );
            save_catalog_db(&db, catalog(record_type, Some(id), "Árbol Norte"))
                .await
                .unwrap();
        }
        assert_ne!(
            normalize_name("año").unwrap().1,
            normalize_name("ano").unwrap().1
        );
        assert_eq!(normalize_search_text("  CAFÉ   Molido "), "cafe molido");
        assert_eq!(normalize_search_text("Jabón  de   Manos"), "jabon de manos");
        assert!(save_product_db(&db, product(None, "  ", None))
            .await
            .is_err());
    });
}
#[test]
fn failed_product_save_rolls_back_and_preserves_ids() {
    tauri::async_runtime::block_on(async {
        let db = connect(Path::new(":memory:")).await.unwrap();
        let a = fixture(&db, "Agua").await;
        let mut input = product(Some(a.0), "Nombre cambiado", Some(a.1));
        input.presentations.push(PresentationInput {
            id: Some(999),
            name: "Caja".into(),
            factor: 6.0,
        });
        assert!(save_product_db(&db, input).await.is_err());
        let row = sqlx::query("SELECT name,base_presentation_id FROM products WHERE id=?")
            .bind(a.0)
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(row.get::<String, _>("name"), "Agua");
        assert_eq!(row.get::<i64, _>("base_presentation_id"), a.1);
        let archived: i64 = sqlx::query_scalar("SELECT archived FROM presentations WHERE id=?")
            .bind(a.1)
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(archived, 0);
        let mut input = product(Some(a.0), "Agua", Some(a.1));
        input.presentations.push(PresentationInput {
            id: None,
            name: "Caja".into(),
            factor: 6.0,
        });
        save_product_db(&db, input).await.unwrap();
        save_product_db(&db, product(Some(a.0), "Agua", Some(a.1)))
            .await
            .unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM presentations WHERE archived=1")
                .fetch_one(&db)
                .await
                .unwrap(),
            1
        );
    });
}
#[test]
fn invalid_movements_and_foreign_keys() {
    tauri::async_runtime::block_on(async {
        let db = connect(Path::new(":memory:")).await.unwrap();
        let a = fixture(&db, "Agua").await;
        let b = fixture(&db, "Café").await;
        for qty in [0.0, -1.0, f64::NAN, f64::INFINITY, 1e13] {
            assert!(create_movement_db(&db, movement(a, "in", qty))
                .await
                .is_err());
        }
        assert!(create_movement_db(&db, movement((a.0, b.1), "in", 1.0))
            .await
            .is_err());
        assert!(create_movement_db(&db, movement(a, "out", 1.0))
            .await
            .is_err());
        let mut input = movement(a, "in", 1.0);
        input.supplier_id = Some(999);
        assert!(create_movement_db(&db, input).await.is_err());
        assert!(
            sqlx::query("UPDATE products SET category_id=999 WHERE id=?")
                .bind(a.0)
                .execute(&db)
                .await
                .is_err()
        );
        assert!(sqlx::query("UPDATE products SET stock=-1 WHERE id=?")
            .bind(a.0)
            .execute(&db)
            .await
            .is_err());
        assert_eq!(stock(&db, a.0).await, 0.0);
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM movements")
                .fetch_one(&db)
                .await
                .unwrap(),
            0
        );
    });
}
#[test]
fn concurrent_withdrawals_and_cancellation_are_atomic() {
    tauri::async_runtime::block_on(async {
        let db = connect(Path::new(":memory:")).await.unwrap();
        let a = fixture(&db, "Agua").await;
        create_movement_db(&db, movement(a, "in", 10.0))
            .await
            .unwrap();
        let db1 = db.clone();
        let db2 = db.clone();
        let first = tauri::async_runtime::spawn(async move {
            create_movement_db(&db1, movement(a, "out", 7.0)).await
        });
        let second = tauri::async_runtime::spawn(async move {
            create_movement_db(&db2, movement(a, "out", 7.0)).await
        });
        assert_ne!(first.await.unwrap().is_ok(), second.await.unwrap().is_ok());
        assert_eq!(stock(&db, a.0).await, 3.0);
        assert!(cancel_movement_db(&db, 1, "Error".into()).await.is_err());
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM movements WHERE cancelled_at IS NOT NULL"
            )
            .fetch_one(&db)
            .await
            .unwrap(),
            0
        );
        cancel_movement_db(&db, 2, "Salida duplicada".into())
            .await
            .unwrap();
        assert!(cancel_movement_db(&db, 2, "Otra vez".into()).await.is_err());
        assert_eq!(stock(&db, a.0).await, 10.0);
        cancel_movement_db(&db, 1, "Compra incorrecta".into())
            .await
            .unwrap();
        assert_eq!(stock(&db, a.0).await, 0.0);
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM movements")
                .fetch_one(&db)
                .await
                .unwrap(),
            2
        );
    });
}
#[test]
fn historical_snapshots_archiving_adjustments_and_base_are_preserved() {
    tauri::async_runtime::block_on(async {
        let db = connect(Path::new(":memory:")).await.unwrap();
        let a = fixture(&db, "Agua").await;
        let supplier = save_catalog_db(&db, catalog("supplier", None, "Proveedor"))
            .await
            .unwrap();
        let mut input = movement(a, "in", 5.0);
        input.supplier_id = Some(supplier);
        create_movement_db(&db, input).await.unwrap();
        save_product_db(&db, product(Some(a.0), "Agua nueva", Some(a.1)))
            .await
            .unwrap();
        save_catalog_db(&db, catalog("supplier", Some(supplier), "Proveedor nuevo"))
            .await
            .unwrap();
        archive_record_db(&db, "supplier".into(), supplier, false)
            .await
            .unwrap();
        let row = sqlx::query("SELECT product_name,supplier_name FROM movements")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(row.get::<String, _>("product_name"), "Agua");
        assert_eq!(row.get::<String, _>("supplier_name"), "Proveedor");
        assert!(archive_record_db(&db, "product".into(), a.0, false)
            .await
            .is_err());
        assert!(save_product_db(&db, product(Some(a.0), "Agua", None))
            .await
            .is_err());
        let mut adjustment = movement(a, "out", 5.0);
        adjustment.adjustment = true;
        assert!(create_movement_db(&db, adjustment).await.is_err());
        let mut adjustment = movement(a, "out", 5.0);
        adjustment.adjustment = true;
        adjustment.reason = Some("Recuento físico".into());
        create_movement_db(&db, adjustment).await.unwrap();
        archive_record_db(&db, "product".into(), a.0, false)
            .await
            .unwrap();
        assert!(create_movement_db(&db, movement(a, "in", 1.0))
            .await
            .is_err());
        archive_record_db(&db, "product".into(), a.0, true)
            .await
            .unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM movements")
                .fetch_one(&db)
                .await
                .unwrap(),
            2
        );
    });
}
#[test]
fn archived_products_can_be_deleted_keeping_their_movements() {
    tauri::async_runtime::block_on(async {
        let db = connect(Path::new(":memory:")).await.unwrap();
        let a = fixture(&db, "Agua").await;
        create_movement_db(&db, movement(a, "in", 5.0))
            .await
            .unwrap();
        create_movement_db(&db, movement(a, "out", 5.0))
            .await
            .unwrap();
        // Solo se eliminan productos archivados y con la contraseña correcta.
        assert!(delete_product_db(&db, a.0, "admin".into()).await.is_err());
        archive_record_db(&db, "product".into(), a.0, false)
            .await
            .unwrap();
        assert!(delete_product_db(&db, a.0, "otra".into()).await.is_err());
        delete_product_db(&db, a.0, "admin".into()).await.unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM products")
                .fetch_one(&db)
                .await
                .unwrap(),
            0
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM presentations")
                .fetch_one(&db)
                .await
                .unwrap(),
            0
        );
        let rows = sqlx::query(
            "SELECT product_id,presentation_id,product_name FROM movements ORDER BY id",
        )
        .fetch_all(&db)
        .await
        .unwrap();
        assert_eq!(rows.len(), 2);
        for row in &rows {
            assert_eq!(row.get::<Option<i64>, _>("product_id"), None);
            assert_eq!(row.get::<Option<i64>, _>("presentation_id"), None);
            assert_eq!(row.get::<String, _>("product_name"), "Agua");
        }
        assert!(sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(&db)
            .await
            .unwrap()
            .is_empty());
        // Anular un movimiento de un producto eliminado no revierte stock.
        let id: i64 = sqlx::query_scalar("SELECT id FROM movements ORDER BY id LIMIT 1")
            .fetch_one(&db)
            .await
            .unwrap();
        cancel_movement_db(&db, id, "Error de carga".into())
            .await
            .unwrap();
    });
}
#[test]
fn legacy_movements_with_required_product_become_deletable() {
    tauri::async_runtime::block_on(async {
        let dir = temp_dir("migrate-deleted-products");
        let live = dir.join("inventory.db");
        let db = connect(&live).await.unwrap();
        let a = fixture(&db, "Agua").await;
        create_movement_db(&db, movement(a, "in", 2.0))
            .await
            .unwrap();
        // Reconstruye la tabla con la definición anterior, que exigía
        // producto y presentación que existieran siempre.
        sqlx::raw_sql(
            "CREATE TABLE movements_old (
               id INTEGER PRIMARY KEY, product_id INTEGER NOT NULL REFERENCES products(id),
               type TEXT NOT NULL, quantity REAL NOT NULL, presentation_id INTEGER NOT NULL,
               presentation_name TEXT NOT NULL, product_name TEXT NOT NULL,
               factor REAL NOT NULL, base_quantity REAL NOT NULL,
               supplier_id INTEGER REFERENCES suppliers(id), supplier_name TEXT,
               notes TEXT, reason TEXT, kind TEXT NOT NULL DEFAULT 'regular',
               created_at TEXT NOT NULL DEFAULT (datetime('now')), cancelled_at TEXT, cancellation_reason TEXT,
               FOREIGN KEY(product_id,presentation_id) REFERENCES presentations(product_id,id)
             );
             INSERT INTO movements_old
               (id,product_id,type,quantity,presentation_id,presentation_name,product_name,factor,base_quantity,kind,created_at)
             SELECT id,product_id,type,quantity,presentation_id,presentation_name,product_name,factor,base_quantity,kind,created_at FROM movements;
             DROP TABLE movements;
             ALTER TABLE movements_old RENAME TO movements;",
        )
        .execute(&db)
        .await
        .unwrap();
        db.close().await;

        let migrated = connect(&live).await.unwrap();
        let columns = sqlx::query("PRAGMA table_info(movements)")
            .fetch_all(&migrated)
            .await
            .unwrap();
        assert!(columns.iter().any(|row| {
            row.get::<String, _>("name") == "product_id" && row.get::<i64, _>("notnull") == 0
        }));
        let keys = sqlx::query("PRAGMA foreign_key_list(movements)")
            .fetch_all(&migrated)
            .await
            .unwrap();
        assert!(keys.iter().any(|row| {
            row.get::<String, _>("from") == "supplier_id"
                && row.get::<String, _>("on_delete") == "SET NULL"
        }));
        create_movement_db(&migrated, movement(a, "out", 2.0))
            .await
            .unwrap();
        archive_record_db(&migrated, "product".into(), a.0, false)
            .await
            .unwrap();
        delete_product_db(&migrated, a.0, "admin".into())
            .await
            .unwrap();
        let (product_id, name): (Option<i64>, String) =
            sqlx::query_as("SELECT product_id,product_name FROM movements LIMIT 1")
                .fetch_one(&migrated)
                .await
                .unwrap();
        assert_eq!(product_id, None);
        assert_eq!(name, "Agua");
        assert!(sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(&migrated)
            .await
            .unwrap()
            .is_empty());
        migrated.close().await;
        let _ = std::fs::remove_dir_all(&dir);
    });
}
#[test]
fn archived_suppliers_can_be_deleted_keeping_their_movements() {
    tauri::async_runtime::block_on(async {
        let db = connect(Path::new(":memory:")).await.unwrap();
        let a = fixture(&db, "Agua").await;
        let supplier = save_catalog_db(&db, catalog("supplier", None, "Proveedor"))
            .await
            .unwrap();
        let mut input = movement(a, "in", 3.0);
        input.supplier_id = Some(supplier);
        create_movement_db(&db, input).await.unwrap();
        // Solo se eliminan proveedores archivados y con la contraseña correcta.
        assert!(delete_supplier_db(&db, supplier, "admin".into())
            .await
            .is_err());
        archive_record_db(&db, "supplier".into(), supplier, false)
            .await
            .unwrap();
        assert!(delete_supplier_db(&db, supplier, "otra".into())
            .await
            .is_err());
        delete_supplier_db(&db, supplier, "admin".into())
            .await
            .unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM suppliers")
                .fetch_one(&db)
                .await
                .unwrap(),
            0
        );
        let (supplier_id, name): (Option<i64>, Option<String>) =
            sqlx::query_as("SELECT supplier_id,supplier_name FROM movements LIMIT 1")
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(supplier_id, None);
        assert_eq!(name.as_deref(), Some("Proveedor"));
        assert!(sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(&db)
            .await
            .unwrap()
            .is_empty());
    });
}
#[test]
fn fractional_stock_reaches_exact_zero() {
    tauri::async_runtime::block_on(async {
        let db = connect(Path::new(":memory:")).await.unwrap();
        let a = fixture(&db, "Granel").await;
        create_movement_db(&db, movement(a, "in", 0.3))
            .await
            .unwrap();
        create_movement_db(&db, movement(a, "out", 0.1))
            .await
            .unwrap();
        create_movement_db(&db, movement(a, "out", 0.2))
            .await
            .unwrap();
        assert_eq!(stock(&db, a.0).await, 0.0);
        assert!(create_movement_db(&db, movement(a, "in", 0.0000001))
            .await
            .is_err());
        archive_record_db(&db, "product".into(), a.0, false)
            .await
            .unwrap();
    });
}
fn delete_filter(mode: &str) -> MovementDeleteFilter {
    MovementDeleteFilter {
        mode: mode.into(),
        count: None,
        from: None,
        to: None,
    }
}
fn delete_filter_count(mode: &str, count: i64) -> MovementDeleteFilter {
    MovementDeleteFilter {
        mode: mode.into(),
        count: Some(count),
        from: None,
        to: None,
    }
}
fn delete_filter_range(mode: &str, from: Option<&str>, to: Option<&str>) -> MovementDeleteFilter {
    MovementDeleteFilter {
        mode: mode.into(),
        count: None,
        from: from.map(str::to_string),
        to: to.map(str::to_string),
    }
}
#[test]
fn deleting_movements_requires_password_and_keeps_stock() {
    tauri::async_runtime::block_on(async {
        let db = connect(Path::new(":memory:")).await.unwrap();
        let water = fixture(&db, "Agua").await;
        for quantity in [1.0, 2.0, 3.0] {
            create_movement_db(&db, movement(water, "in", quantity))
                .await
                .unwrap();
        }
        let coffee = fixture(&db, "Café").await;
        create_movement_db(&db, movement(coffee, "in", 5.0))
            .await
            .unwrap();
        cancel_movement_db(&db, 1, "Compra duplicada".into())
            .await
            .unwrap();

        assert!(
            delete_movements_db(&db, delete_filter_count("recent", 1), "clave".into())
                .await
                .is_err()
        );
        assert!(
            delete_movements_db(&db, delete_filter_count("invalid", 1), "admin".into())
                .await
                .is_err()
        );
        assert!(
            delete_movements_db(&db, delete_filter_count("recent", 0), "admin".into())
                .await
                .is_err()
        );

        assert_eq!(
            delete_movements_db(&db, delete_filter_count("recent", 1), "admin".into())
                .await
                .unwrap(),
            1
        );
        let ids: Vec<i64> = sqlx::query_scalar("SELECT id FROM movements ORDER BY id")
            .fetch_all(&db)
            .await
            .unwrap();
        assert_eq!(ids, vec![1, 2, 3]);

        // Cancelled movements are included and stock is never modified.
        assert_eq!(stock(&db, water.0).await, 5.0);
        assert_eq!(stock(&db, coffee.0).await, 5.0);

        assert_eq!(
            delete_movements_db(&db, delete_filter_count("oldest", 10), "admin".into())
                .await
                .unwrap(),
            3
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM movements")
                .fetch_one(&db)
                .await
                .unwrap(),
            0
        );
        assert_eq!(stock(&db, water.0).await, 5.0);
        assert_eq!(
            delete_movements_db(&db, delete_filter_count("recent", 1), "admin".into())
                .await
                .unwrap(),
            0
        );
    });
}

#[test]
fn delete_movements_by_date_range_previews_and_deletes() {
    tauri::async_runtime::block_on(async {
        let db = connect(Path::new(":memory:")).await.unwrap();
        let water = fixture(&db, "Agua").await;
        for _ in 0..5 {
            create_movement_db(&db, movement(water, "in", 1.0))
                .await
                .unwrap();
        }
        for (id, day) in [
            (1, "2026-01-01"),
            (2, "2026-01-02"),
            (3, "2026-01-03"),
            (4, "2026-01-04"),
            (5, "2026-01-05"),
        ] {
            sqlx::query("UPDATE movements SET created_at=? WHERE id=?")
                .bind(format!("{day} 10:00:00"))
                .bind(id)
                .execute(&db)
                .await
                .unwrap();
        }

        let onward = delete_filter_range("from", Some("2026-01-03 00:00:00"), None);
        assert_eq!(count_movements_db(&db, &onward).await.unwrap(), 3);
        let backward = delete_filter_range("until", None, Some("2026-01-03 00:00:00"));
        assert_eq!(count_movements_db(&db, &backward).await.unwrap(), 2);
        let interval = delete_filter_range(
            "range",
            Some("2026-01-02 00:00:00"),
            Some("2026-01-05 00:00:00"),
        );
        assert_eq!(count_movements_db(&db, &interval).await.unwrap(), 3);

        assert!(count_movements_db(&db, &delete_filter("from"))
            .await
            .is_err());
        assert!(count_movements_db(&db, &delete_filter("until"))
            .await
            .is_err());
        assert!(count_movements_db(&db, &delete_filter("range"))
            .await
            .is_err());
        let inverted = delete_filter_range(
            "range",
            Some("2026-01-05 00:00:00"),
            Some("2026-01-02 00:00:00"),
        );
        assert!(count_movements_db(&db, &inverted).await.is_err());

        assert_eq!(
            delete_movements_db(&db, interval, "admin".into())
                .await
                .unwrap(),
            3
        );
        let remaining: Vec<i64> = sqlx::query_scalar("SELECT id FROM movements ORDER BY id")
            .fetch_all(&db)
            .await
            .unwrap();
        assert_eq!(remaining, vec![1, 5]);
    });
}

#[test]
fn delete_password_can_be_changed_with_the_current_one() {
    tauri::async_runtime::block_on(async {
        let db = connect(Path::new(":memory:")).await.unwrap();
        assert_eq!(get_delete_password(&db).await.unwrap(), "admin");
        assert!(update_delete_password(&db, "otra".into(), "nueva".into())
            .await
            .is_err());
        assert!(update_delete_password(&db, "admin".into(), "   ".into())
            .await
            .is_err());
        update_delete_password(&db, "admin".into(), "  nueva  ".into())
            .await
            .unwrap();
        let stored = get_delete_password(&db).await.unwrap();
        assert!(
            stored.starts_with("$argon2id$"),
            "expected Argon2id hash, got {stored}"
        );
        assert_ne!(stored, "nueva");

        let water = fixture(&db, "Agua").await;
        create_movement_db(&db, movement(water, "in", 1.0))
            .await
            .unwrap();
        assert!(
            delete_movements_db(&db, delete_filter_count("recent", 1), "admin".into())
                .await
                .is_err()
        );
        assert_eq!(
            delete_movements_db(&db, delete_filter_count("recent", 1), "nueva".into())
                .await
                .unwrap(),
            1
        );
    });
}

#[test]
fn repeated_initialization_is_idempotent() {
    tauri::async_runtime::block_on(async {
        let db = connect(Path::new(":memory:")).await.unwrap();
        fixture(&db, "Agua").await;
        sqlx::query("UPDATE settings SET value='8' WHERE key='stock_low_threshold'")
            .execute(&db)
            .await
            .unwrap();
        sqlx::raw_sql(SCHEMA).execute(&db).await.unwrap();
        sqlx::raw_sql(SCHEMA).execute(&db).await.unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM products")
                .fetch_one(&db)
                .await
                .unwrap(),
            1
        );
        assert_eq!(
            sqlx::query_scalar::<_, String>(
                "SELECT value FROM settings WHERE key='stock_low_threshold'"
            )
            .fetch_one(&db)
            .await
            .unwrap(),
            "8"
        );
        assert!(sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(&db)
            .await
            .unwrap()
            .is_empty());
    });
}
#[test]
fn demo_seed_is_coherent_and_idempotent() {
    tauri::async_runtime::block_on(async {
        let db = connect(Path::new(":memory:")).await.unwrap();
        seed_demo_data(&db).await.unwrap();
        let first_products: i64 = sqlx::query_scalar("SELECT count(*) FROM products")
            .fetch_one(&db)
            .await
            .unwrap();
        let first_movements: i64 = sqlx::query_scalar("SELECT count(*) FROM movements")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(first_products, 26);
        assert_eq!(first_movements, 52);
        assert!(sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(&db)
            .await
            .unwrap()
            .is_empty());
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM products WHERE stock > 0")
                .fetch_one(&db)
                .await
                .unwrap(),
            25
        );
        seed_demo_data(&db).await.unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM products")
                .fetch_one(&db)
                .await
                .unwrap(),
            first_products
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM movements")
                .fetch_one(&db)
                .await
                .unwrap(),
            first_movements
        );
    });
}
fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("inventory-tests-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
#[test]
fn file_databases_use_wal_and_memory_temp_store() {
    tauri::async_runtime::block_on(async {
        let dir = temp_dir("pragmas");
        let db = connect(&dir.join("inventory.db")).await.unwrap();
        let journal: String = sqlx::query_scalar("PRAGMA journal_mode")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(journal, "wal");
        let synchronous: i64 = sqlx::query_scalar("PRAGMA synchronous")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(synchronous, 1);
        let temp_store: i64 = sqlx::query_scalar("PRAGMA temp_store")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(temp_store, 2);
        db.close().await;
        let _ = std::fs::remove_dir_all(&dir);
    });
}
#[test]
fn connect_creates_missing_parent_directories() {
    tauri::async_runtime::block_on(async {
        let base = temp_dir("missing-parent");
        let nested = base.join("a").join("b").join("inventory.db");
        assert!(!nested.parent().unwrap().exists());
        let db = connect(&nested).await.unwrap();
        assert!(nested.exists());
        db.close().await;
        let _ = std::fs::remove_dir_all(&base);
    });
}
#[test]
fn open_with_recovery_does_not_quarantine_missing_file() {
    let dir = temp_dir("no-quarantine-missing");
    let missing = dir.join("no-existe.db");
    assert!(!missing.exists());
    let recovery = open_with_recovery(&missing);
    assert!(
        recovery.is_ok(),
        "missing dir/file should be created, not quarantined: {:?}",
        recovery.err()
    );
    if let Ok((pool, _)) = recovery {
        tauri::async_runtime::block_on(pool.close());
    }
    assert!(missing.exists());
    let second = open_with_recovery(&missing).unwrap();
    tauri::async_runtime::block_on(second.0.close());
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!should_quarantine(&sqlx::Error::Io(std::io::Error::new(
        std::io::ErrorKind::NotFound,
        "test"
    ))));
}
#[test]
fn backup_and_restore_roundtrip_preserves_data() {
    tauri::async_runtime::block_on(async {
        let dir = temp_dir("roundtrip");
        let live = dir.join("inventory.db");
        let backup = dir.join("backup.db");
        let safety = dir.join("safety.db");

        let db = connect(&live).await.unwrap();
        let agua = fixture(&db, "Agua").await;
        create_movement_db(&db, movement(agua, "in", 10.0))
            .await
            .unwrap();
        let state = RwLock::new(db);

        backup_database_db(&*state.read().await, &backup, &live)
            .await
            .unwrap();

        {
            let current = state.read().await;
            let cafe = fixture(&current, "Café").await;
            create_movement_db(&current, movement(cafe, "in", 5.0))
                .await
                .unwrap();
        }

        restore_database_db(&state, &live, &backup, &safety)
            .await
            .unwrap();

        let pool = state.read().await;
        let names: Vec<String> = sqlx::query_scalar("SELECT name FROM products ORDER BY name")
            .fetch_all(&*pool)
            .await
            .unwrap();
        assert_eq!(names, vec!["Agua".to_string()]);
        assert_eq!(stock(&pool, agua.0).await, 10.0);
        assert!(sqlx::query("PRAGMA foreign_key_check")
            .fetch_all(&*pool)
            .await
            .unwrap()
            .is_empty());
        drop(pool);

        assert!(safety.exists());
        let safety_db = connect(&safety).await.unwrap();
        let safety_count: i64 = sqlx::query_scalar("SELECT count(*) FROM products")
            .fetch_one(&safety_db)
            .await
            .unwrap();
        assert_eq!(safety_count, 2);
        safety_db.close().await;

        drop(state);
        let _ = std::fs::remove_dir_all(&dir);
    });
}
#[test]
fn restore_copies_pending_wal_entries() {
    tauri::async_runtime::block_on(async {
        let dir = temp_dir("restore-wal");
        let raw = dir.join("raw.db");
        let picked = dir.join("picked.db");
        let live = dir.join("inventory.db");
        let safety = dir.join("safety.db");

        // Base de origen con una transacción que todavía vive en el WAL.
        let raw_pool = connect(&raw).await.unwrap();
        sqlx::query("PRAGMA wal_autocheckpoint = 0")
            .execute(&raw_pool)
            .await
            .unwrap();
        // Una transacción de lectura sobre el WAL impide que un checkpoint
        // lo mueva o lo elimine entre las dos copias.
        let mut holder = SqliteConnection::connect_with(
            &SqliteConnectOptions::new().filename(&raw).read_only(true),
        )
        .await
        .unwrap();
        let cafe = fixture(&raw_pool, "Café").await;
        create_movement_db(&raw_pool, movement(cafe, "in", 7.0))
            .await
            .unwrap();
        let mut snapshot = holder.begin().await.unwrap();
        let snapshot_stock: f64 = sqlx::query_scalar("SELECT stock FROM products WHERE id=?")
            .bind(cafe.0)
            .fetch_one(&mut *snapshot)
            .await
            .unwrap();
        assert_eq!(snapshot_stock, 7.0);

        let raw_wal = with_suffix(&raw, "-wal");
        assert!(raw_wal.exists());
        assert!(std::fs::metadata(&raw_wal).unwrap().len() > 0);

        // Simula una copia manual del par .db + -wal.
        std::fs::copy(&raw, &picked).unwrap();
        std::fs::copy(&raw_wal, with_suffix(&picked, "-wal")).unwrap();
        assert!(with_suffix(&picked, "-wal").exists());
        snapshot.rollback().await.unwrap();
        holder.close().await.unwrap();
        raw_pool.close().await;

        // La validación del respaldo no debe consumir el WAL de origen.
        validate_backup(&picked).await.unwrap();
        assert!(with_suffix(&picked, "-wal").exists());

        let live_pool = connect(&live).await.unwrap();
        fixture(&live_pool, "Agua").await;
        let state = RwLock::new(live_pool);

        restore_database_db(&state, &live, &picked, &safety)
            .await
            .unwrap();

        let pool = state.read().await;
        let names: Vec<String> = sqlx::query_scalar("SELECT name FROM products ORDER BY name")
            .fetch_all(&*pool)
            .await
            .unwrap();
        assert_eq!(names, vec!["Café".to_string()]);
        assert_eq!(stock(&pool, cafe.0).await, 7.0);
        drop(pool);

        drop(state);
        let _ = std::fs::remove_dir_all(&dir);
    });
}
#[test]
fn restore_rejects_invalid_files_and_keeps_data() {
    tauri::async_runtime::block_on(async {
        let dir = temp_dir("invalid");
        let live = dir.join("inventory.db");
        let backup = dir.join("backup.db");
        let safety = dir.join("safety.db");

        let db = connect(&live).await.unwrap();
        fixture(&db, "Agua").await;
        let state = RwLock::new(db);

        std::fs::write(&backup, b"no es sqlite").unwrap();
        let error = restore_database_db(&state, &live, &backup, &safety)
            .await
            .unwrap_err();
        assert_eq!(error.code, "invalid_backup");
        let error = restore_database_db(&state, &live, &live, &safety)
            .await
            .unwrap_err();
        assert_eq!(error.code, "restore_same_file");

        let other = dir.join("other.db");
        let options = SqliteConnectOptions::new()
            .filename(&other)
            .create_if_missing(true);
        let mut conn = SqliteConnection::connect_with(&options).await.unwrap();
        sqlx::raw_sql("CREATE TABLE foo(id INTEGER);")
            .execute(&mut conn)
            .await
            .unwrap();
        conn.close().await.unwrap();
        let error = restore_database_db(&state, &live, &other, &safety)
            .await
            .unwrap_err();
        assert_eq!(error.code, "invalid_backup");
        assert!(!safety.exists());

        let pool = state.read().await;
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM products")
            .fetch_one(&*pool)
            .await
            .unwrap();
        assert_eq!(count, 1);
        drop(pool);
        drop(state);
        let _ = std::fs::remove_dir_all(&dir);
    });
}
#[test]
fn queries_list_products_with_joined_catalog_data() {
    tauri::async_runtime::block_on(async {
        use crate::queries::list_products_db;

        let db = connect(Path::new(":memory:")).await.unwrap();
        let category = save_catalog_db(&db, catalog("category", None, "Bebidas"))
            .await
            .unwrap();
        let mut input = product(None, "Agua", None);
        input.category_id = Some(category);
        let id = save_product_db(&db, input).await.unwrap();

        let rows = list_products_db(&db, false).await.unwrap();
        let row = rows.iter().find(|row| row.id == id).unwrap();
        assert_eq!(row.base_presentation_name.as_deref(), Some("Unidad"));
        assert_eq!(row.category_name.as_deref(), Some("Bebidas"));
        assert_eq!(row.archived, 0);
        assert!(list_products_db(&db, true).await.unwrap().is_empty());
    });
}
#[test]
fn queries_filter_search_dates_status_and_pagination() {
    tauri::async_runtime::block_on(async {
        use crate::queries::{list_movements_page_db, MovementFilters, DEFAULT_PAGE_SIZE};

        let db = connect(Path::new(":memory:")).await.unwrap();
        let water = fixture(&db, "Agua").await;
        let coffee = fixture(&db, "Café").await;

        let mut plain = movement(water, "in", 10.0);
        plain.notes = Some("sin guion".into());
        create_movement_db(&db, plain).await.unwrap();

        let mut underscore = movement(coffee, "in", 1.0);
        underscore.notes = Some("a_b".into());
        create_movement_db(&db, underscore).await.unwrap();

        let escaped = list_movements_page_db(
            &db,
            &MovementFilters {
                search: Some("_".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(escaped.total, 1);
        assert_eq!(escaped.items[0].notes.as_deref(), Some("a_b"));

        let found = list_movements_page_db(
            &db,
            &MovementFilters {
                search: Some("café".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(found.total, 1);
        assert_eq!(found.items[0].product_id, Some(coffee.0));

        for term in ["CAFÉ", "cafe", "  CAFÉ  "] {
            let normalized = list_movements_page_db(
                &db,
                &MovementFilters {
                    search: Some(term.into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert_eq!(normalized.total, 1, "search term {term:?}");
            assert_eq!(normalized.items[0].product_id, Some(coffee.0));
        }

        let by_product = list_movements_page_db(
            &db,
            &MovementFilters {
                product: Some(water.0),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(by_product.total, 1);

        let by_type = list_movements_page_db(
            &db,
            &MovementFilters {
                movement_type: Some("out".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(by_type.total, 0);

        create_movement_db(&db, movement(water, "out", 1.0))
            .await
            .unwrap();
        let outgoing = list_movements_page_db(
            &db,
            &MovementFilters {
                movement_type: Some("out".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(outgoing.total, 1);

        let cancelled = list_movements_page_db(
            &db,
            &MovementFilters {
                status: Some("cancelled".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(cancelled.total, 0);

        cancel_movement_db(&db, 3, "Error de carga".into())
            .await
            .unwrap();
        let cancelled = list_movements_page_db(
            &db,
            &MovementFilters {
                status: Some("cancelled".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(cancelled.total, 1);
        assert!(cancelled.items[0].cancelled_at.is_some());

        // Se añaden DEFAULT_PAGE_SIZE + 3 movimientos: la primera página debe
        // llenarse completa y la segunda conservar los 6 restantes.
        for _ in 0..DEFAULT_PAGE_SIZE + 3 {
            create_movement_db(&db, movement(water, "in", 1.0))
                .await
                .unwrap();
        }
        let expected_total = DEFAULT_PAGE_SIZE + 6;
        let first = list_movements_page_db(&db, &MovementFilters::default())
            .await
            .unwrap();
        assert_eq!(first.total, expected_total);
        assert_eq!(first.items.len(), DEFAULT_PAGE_SIZE as usize);
        let second = list_movements_page_db(
            &db,
            &MovementFilters {
                page: Some(1),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(second.total, expected_total);
        assert_eq!(second.items.len(), 6);
    });
}
#[test]
fn queries_find_duplicates_and_read_settings() {
    tauri::async_runtime::block_on(async {
        use crate::queries::{find_duplicate_db, get_settings_db};

        let db = connect(Path::new(":memory:")).await.unwrap();
        let water = fixture(&db, "Agua").await;

        let found = find_duplicate_db(&db, "product", "  agua ", None)
            .await
            .unwrap();
        assert_eq!(found.map(|row| row.id), Some(water.0));
        assert!(find_duplicate_db(&db, "product", "agua", Some(water.0))
            .await
            .unwrap()
            .is_none());

        let supplier = save_catalog_db(&db, catalog("supplier", None, "Proveedor"))
            .await
            .unwrap();
        archive_record_db(&db, "supplier".into(), supplier, false)
            .await
            .unwrap();
        let archived = find_duplicate_db(&db, "supplier", "proveedor", None)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(archived.archived, 1);
        assert!(find_duplicate_db(&db, "unknown", "Proveedor", None)
            .await
            .is_err());

        let defaults = get_settings_db(&db).await.unwrap();
        assert_eq!(defaults.stock_low_threshold, 5.0);
        assert_eq!(defaults.stock_medium_threshold, 20.0);
        assert_eq!(defaults.default_view, "dashboard");
        assert_eq!(defaults.movements_page_size, 50);

        sqlx::query("UPDATE settings SET value='8' WHERE key='stock_low_threshold'")
            .execute(&db)
            .await
            .unwrap();
        sqlx::query("UPDATE settings SET value='inventada' WHERE key='default_view'")
            .execute(&db)
            .await
            .unwrap();
        sqlx::query("UPDATE settings SET value='999' WHERE key='movements_page_size'")
            .execute(&db)
            .await
            .unwrap();
        let updated = get_settings_db(&db).await.unwrap();
        assert_eq!(updated.stock_low_threshold, 8.0);
        assert_eq!(updated.default_view, "dashboard");
        assert_eq!(updated.movements_page_size, 50);
    });
}
#[test]
fn command_errors_expose_stable_codes() {
    tauri::async_runtime::block_on(async {
        let db = connect(Path::new(":memory:")).await.unwrap();
        let water = fixture(&db, "Agua").await;

        let duplicate = save_product_db(&db, product(None, "Agua", None))
            .await
            .unwrap_err();
        assert_eq!(duplicate.code, "duplicate_product");

        let invalid_name = save_product_db(&db, product(None, "   ", None))
            .await
            .unwrap_err();
        assert_eq!(invalid_name.code, "invalid_name");

        let invalid_quantity = create_movement_db(&db, movement(water, "in", 0.0))
            .await
            .unwrap_err();
        assert_eq!(invalid_quantity.code, "invalid_quantity");

        let mut with_supplier = movement(water, "out", 1.0);
        with_supplier.supplier_id = Some(1);
        let supplier = create_movement_db(&db, with_supplier).await.unwrap_err();
        assert_eq!(supplier.code, "supplier_not_allowed");

        let wrong_password =
            delete_movements_db(&db, delete_filter_count("recent", 1), "nope".into())
                .await
                .unwrap_err();
        assert_eq!(wrong_password.code, "wrong_password");

        create_movement_db(&db, movement(water, "in", 5.0))
            .await
            .unwrap();
        let archive = archive_record_db(&db, "product".into(), water.0, false)
            .await
            .unwrap_err();
        assert_eq!(archive.code, "archive_requires_zero_stock");

        let missing = archive_record_db(&db, "product".into(), 999, false)
            .await
            .unwrap_err();
        assert_eq!(missing.code, "not_found");

        let bad_kind = archive_record_db(&db, "person".into(), 1, false)
            .await
            .unwrap_err();
        assert_eq!(bad_kind.code, "invalid_operation");

        let invalid_mode = MovementDeleteFilter {
            mode: "nope".into(),
            count: None,
            from: None,
            to: None,
        };
        assert_eq!(
            count_movements_db(&db, &invalid_mode)
                .await
                .unwrap_err()
                .code,
            "invalid_filter"
        );

        let invalid_view =
            save_settings_db(&db, None, None, Some("inventada".into()), None, None, None)
                .await
                .unwrap_err();
        assert_eq!(invalid_view.code, "invalid_view");

        let invalid_thresholds =
            save_settings_db(&db, Some(10.0), Some(5.0), None, None, None, None)
                .await
                .unwrap_err();
        assert_eq!(invalid_thresholds.code, "invalid_thresholds");

        let invalid_page_size = save_settings_db(&db, None, None, None, Some(5), None, None)
            .await
            .unwrap_err();
        assert_eq!(invalid_page_size.code, "invalid_page_size");
    });
}
#[test]
fn movement_page_out_of_range_reports_real_total() {
    tauri::async_runtime::block_on(async {
        use crate::queries::{list_movements_page_db, MovementFilters};

        let db = connect(Path::new(":memory:")).await.unwrap();
        let water = fixture(&db, "Agua").await;
        for _ in 0..3 {
            create_movement_db(&db, movement(water, "in", 1.0))
                .await
                .unwrap();
        }

        let page = list_movements_page_db(
            &db,
            &MovementFilters {
                page: Some(9),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert!(page.items.is_empty());
        assert_eq!(page.total, 3);
    });
}
#[test]
fn movement_page_size_from_filter_is_respected() {
    tauri::async_runtime::block_on(async {
        use crate::queries::{list_movements_page_db, MovementFilters, MIN_PAGE_SIZE};

        let db = connect(Path::new(":memory:")).await.unwrap();
        let water = fixture(&db, "Agua").await;
        for _ in 0..25 {
            create_movement_db(&db, movement(water, "in", 1.0))
                .await
                .unwrap();
        }

        let first = list_movements_page_db(
            &db,
            &MovementFilters {
                page_size: Some(10),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(first.total, 25);
        assert_eq!(first.items.len(), 10);

        let third = list_movements_page_db(
            &db,
            &MovementFilters {
                page_size: Some(10),
                page: Some(2),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(third.total, 25);
        assert_eq!(third.items.len(), 5);

        // Un tamaño fuera del rango permitido se acota al mínimo.
        let clamped = list_movements_page_db(
            &db,
            &MovementFilters {
                page_size: Some(1),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(clamped.items.len(), MIN_PAGE_SIZE as usize);
    });
}
#[test]
fn search_escapes_percent_and_backslash() {
    tauri::async_runtime::block_on(async {
        use crate::queries::{escape_like, list_movements_page_db, MovementFilters};

        assert_eq!(escape_like("100%_\\"), "100\\%\\_\\\\");
        assert_eq!(escape_like("plain"), "plain");

        let db = connect(Path::new(":memory:")).await.unwrap();
        let water = fixture(&db, "Agua").await;
        let mut first = movement(water, "in", 1.0);
        first.notes = Some("descuento 100%".into());
        create_movement_db(&db, first).await.unwrap();
        let mut second = movement(water, "in", 1.0);
        second.notes = Some("sin descuento".into());
        create_movement_db(&db, second).await.unwrap();

        let found = list_movements_page_db(
            &db,
            &MovementFilters {
                search: Some("%".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(found.total, 1);
        assert_eq!(found.items[0].notes.as_deref(), Some("descuento 100%"));
    });
}
#[test]
fn search_covers_reasons_and_backfills_migrated_text() {
    tauri::async_runtime::block_on(async {
        use crate::queries::{list_movements_page_db, MovementFilters};

        let db = connect(Path::new(":memory:")).await.unwrap();
        let water = fixture(&db, "Agua").await;

        let mut adjusted = movement(water, "in", 2.0);
        adjusted.adjustment = true;
        adjusted.reason = Some("Merma por rotura".into());
        adjusted.notes = Some("Revisión de almacén".into());
        create_movement_db(&db, adjusted).await.unwrap();

        for term in ["rotura", "ROTURA", "revision"] {
            let page = list_movements_page_db(
                &db,
                &MovementFilters {
                    search: Some(term.into()),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
            assert_eq!(page.total, 1, "search term {term:?}");
        }

        // Simula una base anterior a search_text y comprueba el relleno.
        sqlx::query("UPDATE movements SET search_text=''")
            .execute(&db)
            .await
            .unwrap();
        sanitize_database_state(&db).await.unwrap();
        let page = list_movements_page_db(
            &db,
            &MovementFilters {
                search: Some("ROTURA".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(page.total, 1);

        // Anular añade el motivo de anulación al texto de búsqueda.
        let id: i64 = sqlx::query_scalar("SELECT id FROM movements LIMIT 1")
            .fetch_one(&db)
            .await
            .unwrap();
        cancel_movement_db(&db, id, "Anulación por error".into())
            .await
            .unwrap();
        let page = list_movements_page_db(
            &db,
            &MovementFilters {
                search: Some("ANULACION".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(page.total, 1);
    });
}
#[test]
fn save_settings_persists_valid_values() {
    tauri::async_runtime::block_on(async {
        use crate::queries::get_settings_db;

        let db = connect(Path::new(":memory:")).await.unwrap();
        save_settings_db(&db, Some(3.0), Some(9.0), None, None, None, None)
            .await
            .unwrap();
        save_settings_db(&db, None, None, Some("products".into()), None, None, None)
            .await
            .unwrap();
        save_settings_db(&db, None, None, None, Some(200), None, None)
            .await
            .unwrap();

        let settings = get_settings_db(&db).await.unwrap();
        assert_eq!(settings.stock_low_threshold, 3.0);
        assert_eq!(settings.stock_medium_threshold, 9.0);
        assert_eq!(settings.default_view, "products");
        assert_eq!(settings.movements_page_size, 200);
    });
}
#[test]
fn backup_failure_keeps_previous_file_and_cleans_temp() {
    tauri::async_runtime::block_on(async {
        let dir = temp_dir("backup-failure");
        let live = dir.join("inventory.db");
        let db = connect(&live).await.unwrap();
        fixture(&db, "Agua").await;

        let dest = dir.join("dest-as-directory");
        std::fs::create_dir(&dest).unwrap();
        let error = backup_database_db(&db, &dest, &live).await.unwrap_err();
        assert_eq!(error.code, "backup_failed");
        assert!(dest.is_dir());
        assert!(!with_suffix(&dest, ".tmp").exists());

        let missing = dir.join("missing").join("backup.db");
        let error = backup_database_db(&db, &missing, &live).await.unwrap_err();
        assert_eq!(error.code, "backup_folder_missing");

        db.close().await;
        let _ = std::fs::remove_dir_all(&dir);
    });
}
#[test]
fn backup_rejects_live_database_path() {
    tauri::async_runtime::block_on(async {
        let dir = temp_dir("backup-live");
        let live = dir.join("inventory.db");
        let db = connect(&live).await.unwrap();
        fixture(&db, "Agua").await;

        let error = backup_database_db(&db, &live, &live).await.unwrap_err();
        assert_eq!(error.code, "backup_same_file");
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM products")
                .fetch_one(&db)
                .await
                .unwrap(),
            1
        );

        db.close().await;
        let _ = std::fs::remove_dir_all(&dir);
    });
}
#[test]
fn save_catalog_update_missing_record_is_rejected() {
    tauri::async_runtime::block_on(async {
        let db = connect(Path::new(":memory:")).await.unwrap();

        let supplier = save_catalog_db(&db, catalog("supplier", Some(999), "Fantasma"))
            .await
            .unwrap_err();
        assert_eq!(supplier.code, "not_found");
        let category = save_catalog_db(&db, catalog("category", Some(999), "Fantasma"))
            .await
            .unwrap_err();
        assert_eq!(category.code, "not_found");

        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM suppliers")
                .fetch_one(&db)
                .await
                .unwrap(),
            0
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM categories")
                .fetch_one(&db)
                .await
                .unwrap(),
            0
        );
    });
}
#[test]
fn validate_backup_rejects_wrong_schema() {
    tauri::async_runtime::block_on(async {
        let dir = temp_dir("backup-schema");
        let path = dir.join("wrong.db");
        let options = SqliteConnectOptions::new()
            .filename(&path)
            .create_if_missing(true);
        let mut conn = SqliteConnection::connect_with(&options).await.unwrap();
        sqlx::raw_sql(
            "CREATE TABLE categories(id INTEGER);
             CREATE TABLE suppliers(id INTEGER);
             CREATE TABLE products(id INTEGER);
             CREATE TABLE presentations(id INTEGER);
             CREATE TABLE movements(id INTEGER);
             CREATE TABLE settings(key TEXT, value TEXT);",
        )
        .execute(&mut conn)
        .await
        .unwrap();
        conn.close().await.unwrap();

        let error = validate_backup(&path).await.unwrap_err();
        assert_eq!(error.code, "invalid_backup");
        let _ = std::fs::remove_dir_all(&dir);
    });
}
#[test]
fn validate_backup_rejects_foreign_key_violations() {
    tauri::async_runtime::block_on(async {
        let dir = temp_dir("backup-fk");
        let path = dir.join("orphan.db");
        let db = connect(&path).await.unwrap();
        db.close().await;

        let options = SqliteConnectOptions::new().filename(&path);
        let mut conn = SqliteConnection::connect_with(&options).await.unwrap();
        sqlx::query("PRAGMA foreign_keys=OFF")
            .execute(&mut conn)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO movements(product_id,type,quantity,presentation_id,presentation_name,product_name,factor,base_quantity)
             VALUES(999,'in',1,999,'X','X',1,1)",
        )
        .execute(&mut conn)
        .await
        .unwrap();
        conn.close().await.unwrap();

        let error = validate_backup(&path).await.unwrap_err();
        assert_eq!(error.code, "invalid_backup");
        let _ = std::fs::remove_dir_all(&dir);
    });
}
#[test]
fn corrupt_database_is_quarantined_and_recreated() {
    let dir = temp_dir("quarantine");
    let live = dir.join("inventory.db");
    std::fs::write(&live, b"esto no es sqlite").unwrap();

    tauri::async_runtime::block_on(async {
        assert!(connect(&live).await.is_err());
    });

    let (db, notice) = open_with_recovery(&live).unwrap();
    let notice = notice.expect("debe avisar de la recuperación");
    assert!(notice.contains("corrupt"));
    assert!(std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(Result::ok)
        .any(|entry| entry.file_name().to_string_lossy().contains(".corrupt-")));

    tauri::async_runtime::block_on(async {
        fixture(&db, "Agua").await;
        db.close().await;
    });
    let _ = std::fs::remove_dir_all(&dir);
}
#[test]
fn movement_page_index_is_clamped_without_overflow() {
    tauri::async_runtime::block_on(async {
        use crate::queries::{list_movements_page_db, MovementFilters};

        let db = connect(Path::new(":memory:")).await.unwrap();
        let water = fixture(&db, "Agua").await;
        for _ in 0..3 {
            create_movement_db(&db, movement(water, "in", 1.0))
                .await
                .unwrap();
        }
        let page = list_movements_page_db(
            &db,
            &MovementFilters {
                page: Some(i64::MAX),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert!(page.items.is_empty());
        assert_eq!(page.total, 3);
    });
}

#[test]
fn registered_movement_supplier_can_be_added_updated_and_cleared() {
    tauri::async_runtime::block_on(async {
        use crate::queries::{list_movements_page_db, MovementFilters};

        let db = connect(Path::new(":memory:")).await.unwrap();
        let a = fixture(&db, "Agua").await;
        let supplier_1 = save_catalog_db(&db, catalog("supplier", None, "Proveedor 1"))
            .await
            .unwrap();
        let supplier_2 = save_catalog_db(&db, catalog("supplier", None, "Proveedor 2"))
            .await
            .unwrap();

        // Crear movimiento sin proveedor
        let input = movement(a, "in", 3.0);
        create_movement_db(&db, input).await.unwrap();

        let mov_id: i64 = sqlx::query_scalar("SELECT id FROM movements WHERE type='in'")
            .fetch_one(&db)
            .await
            .unwrap();

        // Asignar proveedor 1
        update_movement_supplier_db(&db, mov_id, Some(supplier_1))
            .await
            .unwrap();
        let (sid, sname): (Option<i64>, Option<String>) =
            sqlx::query_as("SELECT supplier_id, supplier_name FROM movements WHERE id=?")
                .bind(mov_id)
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(sid, Some(supplier_1));
        assert_eq!(sname.as_deref(), Some("Proveedor 1"));

        let assigned = list_movements_page_db(
            &db,
            &MovementFilters {
                search: Some("PROVEEDOR 1".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(assigned.total, 1);

        // Cambiar a proveedor 2
        update_movement_supplier_db(&db, mov_id, Some(supplier_2))
            .await
            .unwrap();
        let (sid, sname): (Option<i64>, Option<String>) =
            sqlx::query_as("SELECT supplier_id, supplier_name FROM movements WHERE id=?")
                .bind(mov_id)
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(sid, Some(supplier_2));
        assert_eq!(sname.as_deref(), Some("Proveedor 2"));

        let previous = list_movements_page_db(
            &db,
            &MovementFilters {
                search: Some("PROVEEDOR 1".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(previous.total, 0);
        let replaced = list_movements_page_db(
            &db,
            &MovementFilters {
                search: Some("PROVEEDOR 2".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(replaced.total, 1);

        // Quitar proveedor
        update_movement_supplier_db(&db, mov_id, None)
            .await
            .unwrap();
        let (sid, sname): (Option<i64>, Option<String>) =
            sqlx::query_as("SELECT supplier_id, supplier_name FROM movements WHERE id=?")
                .bind(mov_id)
                .fetch_one(&db)
                .await
                .unwrap();
        assert_eq!(sid, None);
        assert_eq!(sname, None);

        let cleared = list_movements_page_db(
            &db,
            &MovementFilters {
                search: Some("PROVEEDOR 2".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(cleared.total, 0);

        // Rechaza movimientos anulados
        cancel_movement_db(&db, mov_id, "anulación".into())
            .await
            .unwrap();
        assert_eq!(
            update_movement_supplier_db(&db, mov_id, Some(supplier_1))
                .await
                .unwrap_err()
                .code,
            "cancelled_movement"
        );

        // Rechaza movimientos de salida
        let in_for_out = movement(a, "in", 2.0);
        create_movement_db(&db, in_for_out).await.unwrap();
        let out_input = movement(a, "out", 1.0);
        create_movement_db(&db, out_input).await.unwrap();
        let out_id: i64 = sqlx::query_scalar("SELECT id FROM movements WHERE type='out'")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(
            update_movement_supplier_db(&db, out_id, Some(supplier_1))
                .await
                .unwrap_err()
                .code,
            "supplier_not_allowed"
        );
    });
}

#[test]
fn product_default_supplier_can_be_saved_updated_and_migrated() {
    tauri::async_runtime::block_on(async {
        use crate::queries::list_products_db;

        let db = connect(Path::new(":memory:")).await.unwrap();
        let supplier = save_catalog_db(&db, catalog("supplier", None, "Distribuidora"))
            .await
            .unwrap();

        // Guardar producto con proveedor por defecto
        let mut prod = product(None, "Yerba", None);
        prod.default_supplier_id = Some(supplier);
        let prod_id = save_product_db(&db, prod).await.unwrap();

        let rows = list_products_db(&db, false).await.unwrap();
        let found = rows.into_iter().find(|p| p.id == prod_id).unwrap();
        assert_eq!(found.default_supplier_id, Some(supplier));
        assert_eq!(
            found.default_supplier_name.as_deref(),
            Some("Distribuidora")
        );

        // Actualizar a None (quitar proveedor por defecto)
        let mut update_prod = product(Some(prod_id), "Yerba", None);
        update_prod.default_supplier_id = None;
        save_product_db(&db, update_prod).await.unwrap();

        let rows = list_products_db(&db, false).await.unwrap();
        let found = rows.into_iter().find(|p| p.id == prod_id).unwrap();
        assert_eq!(found.default_supplier_id, None);
        assert_eq!(found.default_supplier_name, None);

        // Rechaza proveedor inexistente
        let mut invalid = product(None, "Café", None);
        invalid.default_supplier_id = Some(9999);
        assert_eq!(
            save_product_db(&db, invalid).await.unwrap_err().code,
            "unavailable"
        );

        // Rechaza proveedor archivado
        archive_record_db(&db, "supplier".into(), supplier, false)
            .await
            .unwrap();
        let mut archived_supp = product(None, "Té", None);
        archived_supp.default_supplier_id = Some(supplier);
        assert_eq!(
            save_product_db(&db, archived_supp).await.unwrap_err().code,
            "unavailable"
        );
    });
}

#[test]
fn product_stock_thresholds_can_be_configured_updated_and_migrated() {
    tauri::async_runtime::block_on(async {
        use crate::queries::list_products_db;

        let db = connect(Path::new(":memory:")).await.unwrap();

        // 1. Guardar producto con umbrales personalizados
        let mut prod = product(None, "Arroz", None);
        prod.stock_low_threshold = Some(3.0);
        prod.stock_medium_threshold = Some(12.0);
        prod.ignore_stock_alerts = Some(true);
        let prod_id = save_product_db(&db, prod).await.unwrap();

        let rows = list_products_db(&db, false).await.unwrap();
        let found = rows.into_iter().find(|p| p.id == prod_id).unwrap();
        assert_eq!(found.stock_low_threshold, Some(3.0));
        assert_eq!(found.stock_medium_threshold, Some(12.0));
        assert_eq!(found.ignore_stock_alerts, 1);

        // 2. Modificar umbrales
        let mut update_prod = product(Some(prod_id), "Arroz", None);
        update_prod.stock_low_threshold = Some(6.0);
        update_prod.stock_medium_threshold = Some(24.0);
        update_prod.ignore_stock_alerts = Some(false);
        save_product_db(&db, update_prod).await.unwrap();

        let rows = list_products_db(&db, false).await.unwrap();
        let found = rows.into_iter().find(|p| p.id == prod_id).unwrap();
        assert_eq!(found.stock_low_threshold, Some(6.0));
        assert_eq!(found.stock_medium_threshold, Some(24.0));
        assert_eq!(found.ignore_stock_alerts, 0);

        // 3. Volver a umbrales globales (None, None)
        let mut reset_prod = product(Some(prod_id), "Arroz", None);
        reset_prod.stock_low_threshold = None;
        reset_prod.stock_medium_threshold = None;
        save_product_db(&db, reset_prod).await.unwrap();

        let rows = list_products_db(&db, false).await.unwrap();
        let found = rows.into_iter().find(|p| p.id == prod_id).unwrap();
        assert_eq!(found.stock_low_threshold, None);
        assert_eq!(found.stock_medium_threshold, None);

        // 4. Rechazar bajo >= medio
        let mut invalid_range = product(None, "Fideos", None);
        invalid_range.stock_low_threshold = Some(15.0);
        invalid_range.stock_medium_threshold = Some(10.0);
        assert_eq!(
            save_product_db(&db, invalid_range).await.unwrap_err().code,
            "invalid_thresholds"
        );

        // 5. Rechazar bajo negativo
        let mut invalid_negative = product(None, "Sal", None);
        invalid_negative.stock_low_threshold = Some(-1.0);
        invalid_negative.stock_medium_threshold = Some(10.0);
        assert_eq!(
            save_product_db(&db, invalid_negative)
                .await
                .unwrap_err()
                .code,
            "invalid_thresholds"
        );

        // 6. Rechazar definir sólo uno de los dos límites
        let mut only_low = product(None, "Azúcar", None);
        only_low.stock_low_threshold = Some(5.0);
        assert_eq!(
            save_product_db(&db, only_low).await.unwrap_err().code,
            "invalid_thresholds"
        );

        // 7. Migración desde base de datos heredada sin columnas de umbrales
        let dir = temp_dir("migrate-legacy-thresholds");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("inventory.db");
        let legacy_sql = r#"
            CREATE TABLE products (
                id INTEGER PRIMARY KEY, name TEXT NOT NULL, name_key TEXT NOT NULL UNIQUE,
                description TEXT, category_id INTEGER, default_supplier_id INTEGER,
                base_presentation_id INTEGER NOT NULL, stock REAL NOT NULL DEFAULT 0,
                archived INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            CREATE TABLE presentations (
                id INTEGER PRIMARY KEY, product_id INTEGER NOT NULL REFERENCES products(id),
                name TEXT NOT NULL, name_key TEXT NOT NULL, factor REAL NOT NULL,
                archived INTEGER NOT NULL DEFAULT 0,
                UNIQUE(product_id, id)
            );
            CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT NOT NULL, name_key TEXT NOT NULL UNIQUE, color TEXT, icon TEXT);
            CREATE TABLE suppliers (id INTEGER PRIMARY KEY, name TEXT NOT NULL, name_key TEXT NOT NULL UNIQUE, contact TEXT, notes TEXT, archived INTEGER NOT NULL DEFAULT 0);
            CREATE TABLE movements (
                id INTEGER PRIMARY KEY, product_id INTEGER REFERENCES products(id), type TEXT NOT NULL,
                quantity REAL NOT NULL, presentation_id INTEGER, presentation_name TEXT NOT NULL,
                product_name TEXT NOT NULL, factor REAL NOT NULL, base_quantity REAL NOT NULL,
                supplier_id INTEGER REFERENCES suppliers(id), supplier_name TEXT, notes TEXT,
                reason TEXT, kind TEXT NOT NULL DEFAULT 'regular', created_at TEXT NOT NULL DEFAULT (datetime('now')),
                cancelled_at TEXT, cancellation_reason TEXT
            );
            CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
            INSERT INTO products(id, name, name_key, base_presentation_id, stock) VALUES(1, 'Harina', 'harina', 1, 10);
            INSERT INTO presentations(id, product_id, name, name_key, factor) VALUES(1, 1, 'Kilo', 'kilo', 1.0);
        "#;
        {
            let options = SqliteConnectOptions::new()
                .filename(&file)
                .create_if_missing(true);
            let raw = SqlitePoolOptions::new()
                .connect_with(options)
                .await
                .unwrap();
            sqlx::raw_sql(legacy_sql).execute(&raw).await.unwrap();
            raw.close().await;
        }
        // Abrir con connect migra automáticamente
        let migrated = connect(&file).await.unwrap();
        let rows = list_products_db(&migrated, false).await.unwrap();
        let harina = rows.into_iter().find(|p| p.id == 1).unwrap();
        assert_eq!(harina.name, "Harina");
        assert_eq!(harina.stock_low_threshold, None);
        assert_eq!(harina.stock_medium_threshold, None);
        assert_eq!(harina.ignore_stock_alerts, 0);
    });
}

#[test]
fn archiving_supplier_clears_product_default_supplier() {
    tauri::async_runtime::block_on(async {
        use crate::queries::list_products_db;

        let db = connect(Path::new(":memory:")).await.unwrap();
        let supplier = save_catalog_db(&db, catalog("supplier", None, "Proveedor Principal"))
            .await
            .unwrap();

        let mut prod = product(None, "Azúcar", None);
        prod.default_supplier_id = Some(supplier);
        let prod_id = save_product_db(&db, prod).await.unwrap();

        // Verificar que inicialmente tiene el proveedor asignado
        let rows = list_products_db(&db, false).await.unwrap();
        let found = rows.into_iter().find(|p| p.id == prod_id).unwrap();
        assert_eq!(found.default_supplier_id, Some(supplier));

        // Archivar el proveedor
        archive_record_db(&db, "supplier".into(), supplier, false)
            .await
            .unwrap();

        // Verificar que el producto quedó sin proveedor por defecto
        let rows = list_products_db(&db, false).await.unwrap();
        let found = rows.into_iter().find(|p| p.id == prod_id).unwrap();
        assert_eq!(found.default_supplier_id, None);
        assert_eq!(found.default_supplier_name, None);

        // El producto se puede editar normalmente sin error de proveedor no disponible
        let update_prod = product(Some(prod_id), "Azúcar Blanco", None);
        save_product_db(&db, update_prod).await.unwrap();
    });
}

#[test]
fn count_movements_respects_recent_and_oldest_limit() {
    tauri::async_runtime::block_on(async {
        let db = connect(Path::new(":memory:")).await.unwrap();
        let water = fixture(&db, "Agua").await;

        for _ in 0..10 {
            create_movement_db(&db, movement(water, "in", 1.0))
                .await
                .unwrap();
        }

        let recent_filter = MovementDeleteFilter {
            mode: "recent".into(),
            count: Some(3),
            from: None,
            to: None,
        };
        let count_recent = count_movements_db(&db, &recent_filter).await.unwrap();
        assert_eq!(count_recent, 3);

        let oldest_filter = MovementDeleteFilter {
            mode: "oldest".into(),
            count: Some(5),
            from: None,
            to: None,
        };
        let count_oldest = count_movements_db(&db, &oldest_filter).await.unwrap();
        assert_eq!(count_oldest, 5);

        let excess_filter = MovementDeleteFilter {
            mode: "recent".into(),
            count: Some(50),
            from: None,
            to: None,
        };
        let count_excess = count_movements_db(&db, &excess_filter).await.unwrap();
        assert_eq!(count_excess, 10);
    });
}

#[test]
fn restore_rejects_safety_backup_path() {
    tauri::async_runtime::block_on(async {
        let dir = temp_dir("restore-safety-path");
        let dest = dir.join("inventory.db");
        let db = connect(&dest).await.unwrap();
        fixture(&db, "Agua").await;
        let safety = dir.join("pre-restore-backup.db");
        std::fs::write(&safety, b"dummy").unwrap();

        let rw = RwLock::new(db);
        let err = restore_database_db(&rw, &dest, &safety, &safety)
            .await
            .unwrap_err();
        assert_eq!(err.code, "restore_same_file");
        let pool = rw.into_inner();
        pool.close().await;
        let _ = std::fs::remove_dir_all(&dir);
    });
}

#[test]
fn duplicate_factor_1_presentations_are_repaired_on_startup() {
    let dir = temp_dir("repair-duplicate-bases");
    let file = dir.join("inventory.db");

    // Crear base con producto que tiene dos presentaciones activas con factor = 1
    let raw_sql = r#"
        CREATE TABLE products (
            id INTEGER PRIMARY KEY, name TEXT NOT NULL, name_key TEXT NOT NULL UNIQUE,
            description TEXT, category_id INTEGER, default_supplier_id INTEGER,
            base_presentation_id INTEGER NOT NULL, stock REAL NOT NULL DEFAULT 0,
            stock_low_threshold REAL, stock_medium_threshold REAL, ignore_stock_alerts INTEGER NOT NULL DEFAULT 0,
            archived INTEGER NOT NULL DEFAULT 0, created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE TABLE presentations (
            id INTEGER PRIMARY KEY, product_id INTEGER NOT NULL REFERENCES products(id),
            name TEXT NOT NULL, name_key TEXT NOT NULL, factor REAL NOT NULL,
            archived INTEGER NOT NULL DEFAULT 0,
            UNIQUE(product_id, id)
        );
        CREATE TABLE categories (id INTEGER PRIMARY KEY, name TEXT NOT NULL, name_key TEXT NOT NULL UNIQUE, color TEXT, icon TEXT);
        CREATE TABLE suppliers (id INTEGER PRIMARY KEY, name TEXT NOT NULL, name_key TEXT NOT NULL UNIQUE, contact TEXT, notes TEXT, archived INTEGER NOT NULL DEFAULT 0);
        CREATE TABLE movements (
            id INTEGER PRIMARY KEY, product_id INTEGER REFERENCES products(id), type TEXT NOT NULL,
            quantity REAL NOT NULL, presentation_id INTEGER, presentation_name TEXT NOT NULL,
            product_name TEXT NOT NULL, factor REAL NOT NULL, base_quantity REAL NOT NULL,
            supplier_id INTEGER REFERENCES suppliers(id), supplier_name TEXT, notes TEXT,
            reason TEXT, kind TEXT NOT NULL DEFAULT 'regular', created_at TEXT NOT NULL DEFAULT (datetime('now')),
            cancelled_at TEXT, cancellation_reason TEXT
        );
        CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
        INSERT INTO products(id, name, name_key, base_presentation_id, stock) VALUES(1, 'Aceite', 'aceite', 1, 5);
        INSERT INTO presentations(id, product_id, name, name_key, factor, archived) VALUES(1, 1, 'Litro', 'litro', 1.0, 0);
        INSERT INTO presentations(id, product_id, name, name_key, factor, archived) VALUES(2, 1, 'Botella 1L', 'botella 1l', 1.0, 0);
    "#;
    tauri::async_runtime::block_on(async {
        let options = SqliteConnectOptions::new()
            .filename(&file)
            .create_if_missing(true);
        let raw = SqlitePoolOptions::new()
            .connect_with(options)
            .await
            .unwrap();
        sqlx::raw_sql(raw_sql).execute(&raw).await.unwrap();
        raw.close().await;
    });

    // connect / open_with_recovery debe sanear las duplicadas sin fallar y sin activar cuarentena
    let (db, notice) = open_with_recovery(&file).unwrap();
    assert!(notice.is_none());

    tauri::async_runtime::block_on(async {
        let active_bases: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM presentations WHERE product_id = 1 AND factor = 1 AND archived = 0"
        )
        .fetch_one(&db)
        .await
        .unwrap();
        assert_eq!(active_bases, 1);

        db.close().await;
        let _ = std::fs::remove_dir_all(&dir);
    });
}

#[test]
fn startup_repairs_missing_base_when_unidad_name_is_taken() {
    tauri::async_runtime::block_on(async {
        let db = connect(Path::new(":memory:")).await.unwrap();
        let (product_id, _) = fixture(&db, "Aceite").await;
        // La única presentación se archiva y deja de ser factor 1, de modo
        // que el saneamiento debe crear una base nueva sin chocar con el
        // nombre «Unidad» ya ocupado por esta fila.
        sqlx::query("UPDATE presentations SET factor = 10.0, archived = 1 WHERE product_id = ?")
            .bind(product_id)
            .execute(&db)
            .await
            .unwrap();

        sanitize_database_state(&db).await.unwrap();

        let row = sqlx::query(
            "SELECT p.base_presentation_id, pr.name FROM products p
             JOIN presentations pr ON pr.id = p.base_presentation_id
             WHERE p.id = ? AND pr.factor = 1 AND pr.archived = 0",
        )
        .bind(product_id)
        .fetch_one(&db)
        .await
        .unwrap();
        let base_id: i64 = row.get(0);
        let base_name: String = row.get(1);
        assert!(base_id > 0);
        assert_eq!(base_name, "Unidad 2");

        let active_bases: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM presentations WHERE product_id = ? AND factor = 1 AND archived = 0",
        )
        .bind(product_id)
        .fetch_one(&db)
        .await
        .unwrap();
        assert_eq!(active_bases, 1);

        db.close().await;
    });
}

#[test]
fn get_settings_resets_inverted_thresholds() {
    tauri::async_runtime::block_on(async {
        use crate::queries::get_settings_db;

        let db = connect(Path::new(":memory:")).await.unwrap();
        sqlx::query("UPDATE settings SET value='30' WHERE key='stock_low_threshold'")
            .execute(&db)
            .await
            .unwrap();
        sqlx::query("UPDATE settings SET value='10' WHERE key='stock_medium_threshold'")
            .execute(&db)
            .await
            .unwrap();

        let settings = get_settings_db(&db).await.unwrap();
        assert_eq!(settings.stock_low_threshold, 5.0);
        assert_eq!(settings.stock_medium_threshold, 20.0);
    });
}

#[test]
fn save_product_allows_swapping_presentation_names() {
    tauri::async_runtime::block_on(async {
        let db = connect(Path::new(":memory:")).await.unwrap();
        let mut initial = product(None, "Botella", None);
        initial.presentations.push(PresentationInput {
            id: None,
            name: "Pack".into(),
            factor: 6.0,
        });
        let pid = save_product_db(&db, initial).await.unwrap();
        let rows: Vec<(i64, String, f64)> = sqlx::query_as(
            "SELECT id, name, factor FROM presentations WHERE product_id=? AND archived=0 ORDER BY factor ASC",
        )
        .bind(pid)
        .fetch_all(&db)
        .await
        .unwrap();
        assert_eq!(rows.len(), 2);

        let mut swapped = product(Some(pid), "Botella", Some(rows[0].0));
        swapped.presentations = vec![
            PresentationInput {
                id: Some(rows[0].0),
                name: "Pack".into(),
                factor: 1.0,
            },
            PresentationInput {
                id: Some(rows[1].0),
                name: "Unidad".into(),
                factor: 6.0,
            },
        ];
        save_product_db(&db, swapped).await.unwrap();

        let updated: Vec<(i64, String)> = sqlx::query_as(
            "SELECT id, name FROM presentations WHERE product_id=? AND archived=0 ORDER BY factor ASC",
        )
        .bind(pid)
        .fetch_all(&db)
        .await
        .unwrap();
        assert_eq!(updated[0].1, "Pack");
        assert_eq!(updated[1].1, "Unidad");
    });
}

#[test]
fn ensure_positive_quantity_handles_large_decimals() {
    assert!(ensure_positive_quantity(999_999_999.123456).is_ok());
    assert!(ensure_positive_quantity(0.000001).is_ok());
    assert!(ensure_positive_quantity(1.0000001).is_err());
}

#[test]
fn save_settings_upserts_missing_rows() {
    tauri::async_runtime::block_on(async {
        use crate::queries::get_settings_db;

        let db = connect(Path::new(":memory:")).await.unwrap();
        sqlx::query(
            "DELETE FROM settings WHERE key IN ('stock_low_threshold','stock_medium_threshold','default_view')",
        )
        .execute(&db)
        .await
        .unwrap();

        save_settings_db(
            &db,
            Some(3.0),
            Some(15.0),
            Some("products".into()),
            None,
            None,
            None,
        )
        .await
        .unwrap();

        let settings = get_settings_db(&db).await.unwrap();
        assert_eq!(settings.stock_low_threshold, 3.0);
        assert_eq!(settings.stock_medium_threshold, 15.0);
        assert_eq!(settings.default_view, "products");
    });
}

#[test]
fn auto_backup_creates_daily_snapshot_and_rotates_old_files() {
    tauri::async_runtime::block_on(async {
        let dir = temp_dir("auto-backup-rotation");
        let live = dir.join("inventory.db");
        let db = connect(&live).await.unwrap();
        let _ = fixture(&db, "Agua").await;

        save_settings_db(&db, None, None, None, None, Some(true), Some(2))
            .await
            .unwrap();

        // Pre-poblar 3 respaldos antiguos ficticios para comprobar la rotación.
        let backups = auto_backups_dir(&live);
        std::fs::create_dir_all(&backups).unwrap();
        for old in [
            "auto-20200101-100000.db",
            "auto-20200102-100000.db",
            "auto-20200103-100000.db",
        ] {
            std::fs::write(backups.join(old), b"old").unwrap();
        }
        // Un archivo que no sigue el patrón `auto-*.db` nunca debe borrarse.
        std::fs::write(backups.join("manual.db"), b"keep").unwrap();

        assert!(run_auto_backup_if_due(&db, &live).await.unwrap());
        // Segunda ejecución el mismo día es idempotente.
        assert!(!run_auto_backup_if_due(&db, &live).await.unwrap());

        let entries = list_auto_backups_in_dir(&backups);
        assert_eq!(entries.len(), 2);
        assert!(backups.join("manual.db").exists());
        assert!(validate_backup(Path::new(&entries[0].path)).await.is_ok());

        db.close().await;
        let _ = std::fs::remove_dir_all(&dir);
    });
}
