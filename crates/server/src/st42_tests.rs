// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! ST42 衛星向けの API の契約（版を付けて公開する）。
#![allow(clippy::unwrap_used)]

use crate::satellite_api::{self, ApiVersions};
use crate::ApiDoc;
use serde_json::{json, Value};
use utoipa::OpenApi as _;

/// 衛星向けの契約を、コミットする版の一覧から作り直したもの。
fn satellite_contract() -> Value {
    let versions = ApiVersions::embedded();
    serde_json::to_value(satellite_api::contract(&versions, 1).unwrap()).unwrap()
}

/// 内部の口の契約を作り直したもの。
fn internal_contract() -> Value {
    serde_json::to_value(ApiDoc::openapi()).unwrap()
}

fn paths(document: &Value) -> Vec<&str> {
    document["paths"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect()
}

// Scenario: 衛星向けの契約は内部の口の契約と別に作られ、互いの口を持たない
#[test]
fn st42_contract_is_separate_from_internal_contract() {
    let satellite = satellite_contract();
    let internal = internal_contract();
    let internal_paths = paths(&internal);

    assert!(internal_paths.contains(&"/events"));
    assert!(
        !internal_paths
            .iter()
            .any(|path| *path == "/satellite" || path.starts_with("/satellite/")),
        "内部の口の契約に衛星向けの道がある: {internal_paths:?}"
    );
    for path in paths(&satellite) {
        assert!(
            !internal_paths.contains(&path),
            "衛星向けの契約に内部の口がある: {path}"
        );
    }
    assert!(satellite["paths"].get("/events").is_none());
}

// Scenario: 衛星向けの契約は Apache-2.0 を宣言し、内部の口の契約は今の式のまま
#[test]
fn st42_contract_declares_apache_and_internal_stays_agpl() {
    assert_eq!(
        satellite_contract()["info"]["license"],
        json!({"name": "Apache-2.0", "identifier": "Apache-2.0"})
    );
    assert_eq!(
        internal_contract()["info"]["license"]["identifier"],
        "AGPL-3.0-only WITH AdditionRef-ashiato-play-services"
    );
}

// Scenario: 衛星向けの契約は資格情報の渡し方を持ち、すべての口に付ける
#[test]
fn st42_contract_requires_satellite_credential_everywhere() {
    let document = satellite_contract();
    let schemes = document["components"]["securitySchemes"]
        .as_object()
        .unwrap();
    assert_eq!(schemes.len(), 1);
    let (name, scheme) = schemes.iter().next().unwrap();
    assert_eq!(scheme["type"], "http");
    assert_eq!(scheme["scheme"], "bearer");
    let description = scheme["description"].as_str().unwrap();
    assert!(
        description.contains("Authorization: Bearer ashsat_<識別子>_<乱数>"),
        "{description}"
    );

    // 文書全体に付けるので、口が自分の security を持つときはそれが同じ方式を求めることも見る
    let required = json!([{ name: [] }]);
    assert_eq!(document["security"], required);
    for (path, item) in document["paths"].as_object().unwrap() {
        for (method, operation) in item.as_object().unwrap() {
            if let Some(security) = operation.get("security") {
                assert_eq!(security, &required, "{method} {path}");
            }
        }
    }

    let refusal = &document["components"]["schemas"]["SatelliteRefusal"];
    assert_eq!(refusal["required"], json!(["error"]));
    let error = &refusal["properties"]["error"];
    assert_eq!(error["type"], "string");
    // 種別を足しても型の選べる値が増えないように、列挙にしない（D5）
    assert!(error.get("enum").is_none());
    let known = error["description"].as_str().unwrap();
    for kind in [
        "unauthorized",
        "not_satellite",
        "unsupported_version",
        "not_found",
        "method_not_allowed",
        "internal",
    ] {
        assert!(known.contains(&format!("`{kind}`")), "{kind}: {known}");
    }
}

#[test]
fn st42_contract_version_comes_from_the_version_list() {
    assert_eq!(satellite_contract()["info"]["version"], "1.0");

    let versions = ApiVersions::parse(
        r#"{"versions": [{"major": 1, "version": "1.7", "sunset": null, "notice": null}]}"#,
    )
    .unwrap();
    let document = satellite_api::contract(&versions, 1).unwrap();
    assert_eq!(document.info.version, "1.7");

    let error = satellite_api::contract(&versions, 2).err().unwrap();
    assert!(error.to_string().contains('2'), "{error}");
}

#[tokio::test]
async fn st42_contract_server_can_be_built_with_another_version_list() {
    let pool = sqlx::postgres::PgPoolOptions::new()
        .connect_lazy("postgres://nobody@127.0.0.1:1/none")
        .unwrap();
    let app = crate::App::new(
        pool,
        "fake-token".to_owned(),
        "fake-web-password",
        "fake-session-key",
        1,
        ashiato_build_stamp::Channel::Dev,
    );
    assert_eq!(app.satellite_versions(), &ApiVersions::embedded());

    let other = ApiVersions::parse(
        r#"{"versions": [{"major": 1, "version": "1.0", "sunset": "2027-07-10", "notice": null}]}"#,
    )
    .unwrap();
    let app = app.with_satellite_versions(other.clone());
    assert_eq!(app.satellite_versions(), &other);
    assert_eq!(
        other.versions[0].sunset,
        chrono::NaiveDate::from_ymd_opt(2027, 7, 10)
    );
}
