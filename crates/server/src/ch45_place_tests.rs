use std::path::Path;
use tower::ServiceExt as _;

use super::backup::place::{
    classify_contents, format_drive, is_drive_value, older_place_service, place_sddl,
    retained_after_prune, same_acl, select_place,
};

#[tokio::test]
#[allow(clippy::await_holding_lock, clippy::unwrap_used)]
async fn ch45_place_http_scenarios_use_drive_and_acl_hooks() {
    // Scenario: 権限の読み返しが食い違えば、作ったフォルダを消して断る
    // Scenario: 既定の置き場に戻すと、設定から選んだ置き場が外れ、前の組は残る
    // Scenario: インストーラで選んだフォルダは、画面にそのまま出る
    // Scenario: 前に選んでいた置き場を選び直すと、印は新しくなり、前の組は残る
    // Scenario: 印の無い中身がある置き場は選ばない
    // Scenario: ドライブの文字でない置き場の値は受けない
    // Scenario: インストーラで置き場を変えても、前の置き場が出る
    // Scenario: インストーラで送り先を変えても、元の保管庫が出る
    let _env_lock = super::st55_tests::env_lock();
    let _env = super::st55_tests::EnvRestore::save(&[
        "ASHIATO_SERVICE_MODE",
        "ASHIATO_SETTINGS_PATH",
        "ASHIATO_BACKUP_DIR",
        "ASHIATO_BACKUP_TEST_DRIVES",
        "ASHIATO_BACKUP_TEST_ACL",
    ]);
    let directory = tempfile::tempdir().unwrap();
    let settings = directory.path().join("profile/config/server.json");
    let root = directory.path().join("E");
    std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
    std::fs::write(
        &settings,
        serde_json::json!({
            "ASHIATO_BACKUP_ENCRYPT":"false",
            "ASHIATO_BACKUP_CHOSEN_DIR": root
        })
        .to_string(),
    )
    .unwrap();
    let default_sets = directory.path().join("default/sets");
    std::fs::create_dir_all(&default_sets).unwrap();
    std::env::set_var("ASHIATO_SERVICE_MODE", "1");
    std::env::set_var("ASHIATO_SETTINGS_PATH", &settings);
    std::env::set_var("ASHIATO_BACKUP_DIR", &default_sets);
    std::env::set_var(
        "ASHIATO_BACKUP_TEST_DRIVES",
        serde_json::json!([
            {"name":"E:","filesystem":"NTFS","total_bytes":100,"free_bytes":80,"root":root}
        ])
        .to_string(),
    );
    std::env::set_var("ASHIATO_BACKUP_TEST_ACL", "mismatch");
    let pool = super::testdb::pool().await;
    let mut values: std::collections::BTreeMap<_, _> = std::env::vars().collect();
    // 環境は書き換えない（並んで走る試験の、アプリの役割の接続が所有者になる）
    values.insert("DATABASE_URL".to_owned(), super::testdb::url());
    let config =
        super::backup::run::BackupConfig::from_values(super::build_channel(), &values).unwrap();
    let app = super::App::for_test(pool, "test-token-0123456789abcdef").with_backup(Some(config));
    let cookie = super::testdb::web_cookie(&app, app.web_password_for_test()).await;

    let response = super::router(app.clone())
        .oneshot(
            axum::http::Request::builder()
                .uri("/backup/settings")
                .header(axum::http::header::COOKIE, &cookie)
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let body = http_body_util::BodyExt::collect(response.into_body())
        .await
        .unwrap()
        .to_bytes();
    assert!(String::from_utf8_lossy(&body).contains("ashiato-backups/sets"));

    let response = super::router(app.clone())
        .oneshot(
            axum::http::Request::builder()
                .uri("/backup/drives")
                .header(axum::http::header::COOKIE, &cookie)
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), axum::http::StatusCode::OK);

    let put = |place: &str| {
        let place = place.to_owned();
        let app = app.clone();
        let cookie = cookie.clone();
        async move {
            let password = app.web_password_for_test();
            super::router(app.clone())
                .oneshot(
                    axum::http::Request::builder()
                        .method(axum::http::Method::PUT)
                        .uri("/backup/settings/local")
                        .header(axum::http::header::COOKIE, &cookie)
                        .header(axum::http::header::CONTENT_TYPE, "application/json")
                        .body(axum::body::Body::from(
                            serde_json::json!({"place": place, "password": password}).to_string(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap()
        }
    };
    let response = put("E:").await;
    assert_eq!(response.status(), axum::http::StatusCode::BAD_REQUEST);
    let refused = http_body_util::BodyExt::collect(response.into_body())
        .await
        .unwrap()
        .to_bytes();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&refused).unwrap(),
        serde_json::json!({"error": "place_unusable", "reason": "permissions"})
    );
    // 断ったら、この回に作った親のフォルダも残さない
    assert!(!root.join("ashiato-backups").exists());

    std::env::set_var(
        "ASHIATO_BACKUP_TEST_ACL",
        r#"{"default":"D:P(A;;0x1;;;S-1-1)","chosen":"D:P(A;;0x1;;;S-1-1)"}"#,
    );
    let response = put("E:").await;
    assert_eq!(response.status(), axum::http::StatusCode::OK);
    let chosen_sets = root.join("ashiato-backups/sets");
    let custom_sets = root.join("keep/ashiato-backups/sets");
    assert_eq!(
        super::backup::place::drives(Some(&custom_sets), None)[0].place,
        Some(custom_sets.display().to_string())
    );
    std::fs::create_dir_all(chosen_sets.join("set-1")).unwrap();
    std::fs::write(chosen_sets.join("set-1/manifest.json"), b"{}").unwrap();
    let first_mark = std::fs::read(chosen_sets.join("place.json")).unwrap();
    assert_eq!(put("default").await.status(), axum::http::StatusCode::OK);
    let response = super::router(app.clone())
        .oneshot(
            axum::http::Request::builder()
                .uri("/backup/settings")
                .header(axum::http::header::COOKIE, &cookie)
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let body = http_body_util::BodyExt::collect(response.into_body())
        .await
        .unwrap()
        .to_bytes();
    assert!(
        serde_json::from_slice::<serde_json::Value>(&body).unwrap()["retained"]
            .to_string()
            .contains("ashiato-backups/sets")
    );
    let response = super::router(app.clone())
        .oneshot(
            axum::http::Request::builder()
                .method(axum::http::Method::DELETE)
                .uri("/backup/leftovers/repos/0?repository=")
                .header(axum::http::header::COOKIE, &cookie)
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    // 前の置き場の行は「片付けた」で外せない（組が残っている案内を消させない。code.md R6）
    assert_eq!(response.status(), axum::http::StatusCode::NOT_FOUND);
    let still =
        super::backup::controls::read_or_default(&app.backup.as_ref().unwrap().controls_file())
            .unwrap();
    assert!(still
        .retained
        .iter()
        .any(|copy| copy.place.contains("ashiato-backups")));

    assert_eq!(put("E:").await.status(), axum::http::StatusCode::OK);
    assert_ne!(
        first_mark,
        std::fs::read(chosen_sets.join("place.json")).unwrap()
    );
    std::fs::remove_file(chosen_sets.join("place.json")).unwrap();
    std::fs::write(chosen_sets.join("unmarked"), b"x").unwrap();
    assert_eq!(
        put("E:").await.status(),
        axum::http::StatusCode::BAD_REQUEST
    );

    let mut controls =
        super::backup::controls::read_or_default(&app.backup.as_ref().unwrap().controls_file())
            .unwrap();
    controls.chosen_place_snapshot = Some(chosen_sets.display().to_string());
    controls.offsite_url_snapshot = Some("rest:http://old:8000/repo".to_owned());
    super::backup::controls::write(&app.backup.as_ref().unwrap().controls_file(), &controls)
        .unwrap();
    let f_root = directory.path().join("F");
    super::service::replace_setting_at(
        &settings,
        "ASHIATO_BACKUP_CHOSEN_DIR",
        &f_root.display().to_string(),
    )
    .unwrap();
    super::service::replace_setting_at(
        &settings,
        "ASHIATO_OFFSITE_URL",
        "rest:http://new:8000/repo",
    )
    .unwrap();
    let response = super::router(app.clone())
        .oneshot(
            axum::http::Request::builder()
                .uri("/backup/settings")
                .header(axum::http::header::COOKIE, &cookie)
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let body = http_body_util::BodyExt::collect(response.into_body())
        .await
        .unwrap()
        .to_bytes();
    let settings_json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(settings_json["retained"].to_string().contains("old:8000"));
    assert!(settings_json["retained"]
        .to_string()
        .contains("ashiato-backups/sets"));
    for value in [r#"E:\keep"#, r#"\\nas\keep"#, "EF:"] {
        assert_eq!(
            put(value).await.status(),
            axum::http::StatusCode::BAD_REQUEST
        );
    }
}

#[test]
fn ch45_place_accepts_one_drive_letter() {
    assert!(is_drive_value("E:"));
    assert!(is_drive_value("c:"));
}

#[test]
fn ch45_place_rejects_folder_unc_and_two_letters() {
    for value in [r"E:\keep", r"\\nas\keep", "EF:"] {
        assert!(!is_drive_value(value), "{value}");
    }
}

#[test]
fn ch45_place_same_acl_ignores_order() {
    assert!(same_acl(
        "D:P(A;OICI;0x1;;;S-1-1)(A;OICI;0x2;;;S-1-2)",
        "D:P(A;OICI;0x2;;;S-1-2)(A;OICI;0x1;;;S-1-1)"
    ));
}

#[test]
fn ch45_place_same_acl_requires_chosen_protected_dacl() {
    assert!(same_acl(
        "D:(A;OICI;0x1;;;S-1-1)",
        "D:P(A;OICI;0x1;;;S-1-1)"
    ));
    assert!(!same_acl(
        "D:P(A;OICI;0x1;;;S-1-1)",
        "D:(A;OICI;0x1;;;S-1-1)"
    ));
    assert!(!same_acl("", ""));
}

#[test]
fn ch45_place_same_acl_rejects_different_entries() {
    assert!(!same_acl(
        "D:P(A;OICI;0x1;;;S-1-1)",
        "D:P(A;OICI;0x2;;;S-1-1)"
    ));
}

#[test]
fn ch45_place_empty_contents_are_accepted() {
    assert!(classify_contents(true, false).is_ok());
}

#[test]
fn ch45_place_marked_contents_are_accepted_when_existing() {
    assert!(classify_contents(false, true).is_ok());
}

#[test]
fn ch45_place_unmarked_contents_are_rejected() {
    assert_eq!(classify_contents(false, false), Err("not_empty"));
}

#[test]
fn ch45_place_drive_is_displayed_with_filesystem_space_and_kind() {
    assert_eq!(
        format_drive("E:", "NTFS", 20, 100, "external"),
        "E:（NTFS・空き 20 GB / 100 GB・外付け）"
    );
}

#[test]
fn ch45_place_retained_prune_keeps_unreadable_copy() {
    let entries = vec![("/old".to_owned(), Ok(0)), ("/live".to_owned(), Ok(2))];
    assert_eq!(
        retained_after_prune(entries),
        vec![("/live".to_owned(), Some(2))]
    );
}

#[test]
fn ch45_place_retained_prune_keeps_copy_when_count_cannot_be_read() {
    let entries = vec![("/old".to_owned(), Err(()))];
    assert_eq!(
        retained_after_prune(entries),
        vec![("/old".to_owned(), None)]
    );
}

#[test]
fn ch45_place_folder_path_is_not_a_drive_value() {
    assert!(!is_drive_value(
        Path::new("E:\\keep").to_string_lossy().as_ref()
    ));
}

#[test]
fn ch45_place_same_acl_strips_inherited_marker_before_comparing() {
    assert!(same_acl("D:P(A;ID;0x1;;;S-1-1)", "D:P(A;;0x1;;;S-1-1)"));
}

/// 既定の置き場は、環境の `ASHIATO_BACKUP_DIR` でなく組み上がった設定（`BackupConfig::sets_dir`）から渡す。
/// インストーラはその鍵を `server.json` に書かないので、Windows の本物では環境に無い。
#[test]
#[allow(clippy::unwrap_used)]
fn ch45_place_uses_default_sets_without_the_environment_key() {
    let _env_lock = super::st55_tests::env_lock();
    let _env = super::st55_tests::EnvRestore::save(&[
        "ASHIATO_BACKUP_DIR",
        "ASHIATO_BACKUP_TEST_DRIVES",
        "ASHIATO_BACKUP_TEST_ACL",
    ]);
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("E");
    std::fs::create_dir_all(&root).unwrap();
    std::env::remove_var("ASHIATO_BACKUP_DIR");
    std::env::set_var(
        "ASHIATO_BACKUP_TEST_DRIVES",
        serde_json::json!([{"name":"E:","filesystem":"NTFS","root":root}]).to_string(),
    );
    std::env::set_var(
        "ASHIATO_BACKUP_TEST_ACL",
        r#"{"default":"D:P(A;;0x1;;;S-1-1)","chosen":"D:P(A;;0x1;;;S-1-1)"}"#,
    );
    let chosen = select_place("E:", Path::new("/state/backups/sets-dev")).unwrap();
    assert_eq!(chosen.sets, root.join("ashiato-backups/sets-dev"));
    assert!(chosen.sets.join("place.json").is_file());
    chosen.rollback();
    assert!(!root.join("ashiato-backups").exists());
    assert!(root.exists());
}

#[test]
fn ch45_place_sddl_copies_the_default_entries() {
    // 既定の置き場は、閉じた親から受け継ぐ（`ID`）。サービスのほかは管理者と SYSTEM だけ（issue #627）
    let default = "O:BAD:AI(A;OICIID;0x1301bf;;;S-1-5-80-1-2)(A;OICIID;FA;;;BA)(A;OICIID;FA;;;SY)";
    assert_eq!(
        place_sddl(default).as_deref(),
        Some(
            "O:S-1-5-80-1-2G:S-1-5-80-1-2D:P(A;OICI;0x1301bf;;;S-1-5-80-1-2)(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)"
        )
    );
    assert!(same_acl(default, &place_sddl(default).unwrap_or_default()));
    assert_eq!(place_sddl("O:BAD:AI(A;OICI;0x1200a9;;;LA)"), None);
}

// issue #627: 前の版が作った置き場（本人の読みつき）は、使う前に閉じる相手と見分ける。広い群の読みは受けない
#[test]
fn h627_older_place_is_recognised_only_with_one_reader() {
    let default = "O:BAD:AI(A;OICIID;0x1301bf;;;S-1-5-80-1-2)(A;OICIID;FA;;;BA)(A;OICIID;FA;;;SY)";
    let older = |who: &str, flags: &str| {
        format!("D:{flags}(A;OICI;0x1200a9;;;{who})(A;OICI;0x1301bf;;;S-1-5-80-1-2)")
    };
    for who in ["LA", "S-1-5-21-1-2-3-1001"] {
        assert_eq!(
            older_place_service(default, &older(who, "P")),
            Some("S-1-5-80-1-2")
        );
    }
    for who in ["AU", "BU", "WD"] {
        assert_eq!(older_place_service(default, &older(who, "P")), None);
    }
    assert_eq!(older_place_service(default, &older("LA", "")), None);
    assert_eq!(
        older_place_service(default, &place_sddl(default).unwrap_or_default()),
        None
    );
}
