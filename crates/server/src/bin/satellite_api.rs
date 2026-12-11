// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
//! 衛星向けの API の契約と、そこから作る Markdown のページを標準出力に書き出す（ST42 / design D1・D3）。
//! `satellite_api contract <大きい版>`（`v<大きい版>/openapi.json`）・`page <大きい版>`（`v<大きい版>/README.md`）・
//! `index`（`README.md`）。置き場は `docs/satellite-api/`。コミットされた写しとのずれは `tools/check-satellite-contract.sh` が見る。
#![allow(clippy::print_stdout)] // ここは標準出力が出口

use anyhow::Context as _;
use ashiato_server::satellite_api::{contract, ApiVersions};
use serde_json::Value;

const USAGE: &str = "使い方: satellite_api contract <大きい版> | page <大きい版> | index";

/// 版のページの断りの種別の表（値・状態の番号・意味。design D5）。契約の型の説明との一致は試験が見る。
const REFUSALS: [(&str, u16, &str); 14] = [
    ("unauthorized", 401, "資格情報が無いか認められない"),
    ("not_satellite", 403, "衛星の資格情報でない"),
    (
        "unsupported_version",
        404,
        "受けていない版。本文の `api_versions` が受ける版の一覧を示す",
    ),
    ("not_found", 404, "契約に無い道"),
    ("method_not_allowed", 405, "契約に無いメソッド"),
    (
        "unknown_kind",
        400,
        "宣言か記録の読み出しが名指しした種類を知らない（`unclassified` も名指しできない）",
    ),
    (
        "invalid_origin",
        400,
        "書く宣言の分類が `collected`・`authored`・`derived` のどれでもない",
    ),
    ("invalid_body", 400, "宣言の本文の形が合わない"),
    (
        "builtin_satellite",
        409,
        "最初から登録されている AI の資格情報では宣言できない",
    ),
    (
        "invalid_query",
        400,
        "記録の読み出しのパラメータが足りない・読めない・期間が逆",
    ),
    ("field_only_kind", 400, "欄だけの種類は記録として読めない"),
    ("not_approved", 403, "読む承認の無い種類"),
    ("invalid_cursor", 400, "読めないか別のリクエストのカーソル"),
    (
        "internal",
        500,
        "サーバの中の失敗（読み出しの記録に書けないときなど）",
    ),
];

/// 口として読むメソッド（ページに出す順）。
const METHODS: [&str; 8] = [
    "get", "put", "post", "delete", "patch", "head", "options", "trace",
];

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let versions = ApiVersions::embedded();
    let major = |major: &str| -> anyhow::Result<u32> { major.parse().context(USAGE) };
    match args.as_slice() {
        ["contract", m] => println!("{}", contract(&versions, major(m)?)?.to_pretty_json()?),
        ["page", m] => {
            let major = major(m)?;
            let document = serde_json::to_value(contract(&versions, major)?)?;
            print!("{}", render_page(major, &document));
        }
        ["index"] => print!("{}", render_index(&versions)),
        _ => anyhow::bail!(USAGE),
    }
    Ok(())
}

/// 手で書き換えないページの断り書き。
fn generated_note(command: &str) -> String {
    format!("<!-- 機械が作るページ。手で書き換えない（cargo run -p ashiato-server --bin satellite_api -- {command}） -->")
}

/// 入口のページ（`docs/satellite-api/README.md`）。
fn render_index(versions: &ApiVersions) -> String {
    let mut lines = vec![
        "# ashiato 衛星向け API".to_owned(),
        String::new(),
        generated_note("index"),
        String::new(),
        "衛星（本体の外で作るアプリ）が使う口の契約。本体の収集アプリと画面だけが使う内部の口は載せない。".to_owned(),
        String::new(),
        "## 許諾".to_owned(),
        String::new(),
        "この置き場（`docs/satellite-api/`）の契約とページは Apache-2.0（[LICENSE](LICENSE)）。".to_owned(),
        "本体は AGPL-3.0 だが、この契約から生成したクライアントに AGPL は及ばない。".to_owned(),
        String::new(),
        "## 版の一覧".to_owned(),
        String::new(),
        "| 版 | 外す日 | ページ | 契約 |".to_owned(),
        "|---|---|---|---|".to_owned(),
    ];
    for v in versions.versions() {
        let major = v.major;
        let sunset = v
            .sunset
            .map_or_else(|| "置いていない".to_owned(), |date| date.to_string());
        lines.push(format!(
            "| {} | {sunset} | [版 {major} のページ](v{major}/README.md) | [openapi.json](v{major}/openapi.json) |",
            v.version
        ));
    }
    lines.extend(
        [
            "",
            "## 版の規則",
            "",
            "- 口の道は大きい版を持つ（`/satellite/v<大きい版>/…`）。版は `<大きい版>.<小さい版>` で、製品の版とは別に数える",
            "- 同じ大きい版の中では壊さない。口や欄を足したら小さい版を上げる",
            "- 壊す変更は次の大きい版で出す",
            "- 前の大きい版は、次の版を最初に配ってから 6 か月以上、並べて受ける",
            "- 版を外す日は、その版の応答の見出し `Sunset`（外す日の 00:00 UTC）で予告する",
        ]
        .map(str::to_owned),
    );
    lines.join("\n") + "\n"
}

/// 版ごとのページ（`docs/satellite-api/v<大きい版>/README.md`）。口・型・資格情報は大きい版 `major` の契約 `document` から読む。
fn render_page(major: u32, document: &Value) -> String {
    let info = &document["info"];
    let mut lines = vec![
        format!("# ashiato 衛星向け API 版 {}", text(&info["version"])),
        String::new(),
        generated_note(&format!("page {major}")),
        String::new(),
        format!(
            "契約（OpenAPI）: [`openapi.json`](openapi.json) ／ 版の一覧と版の規則: [入口](../README.md) ／ 許諾: {}（[LICENSE](../LICENSE)）",
            text(&info["license"]["identifier"])
        ),
        String::new(),
        text(&info["description"]).to_owned(),
        String::new(),
        "## 資格情報の渡し方".to_owned(),
    ];
    for (name, scheme) in entries(&document["components"]["securitySchemes"]) {
        lines.push(String::new());
        lines.push(format!("`{name}`: {}", cell(&scheme["description"])));
    }
    lines.extend([String::new(), "## 口".to_owned()]);
    for (path, item) in entries(&document["paths"]) {
        for method in METHODS {
            if let Some(operation) = item.get(method) {
                let security = operation.get("security").unwrap_or(&document["security"]);
                render_operation(&mut lines, method, path, operation, security);
            }
        }
    }
    lines.extend([String::new(), "## 型".to_owned()]);
    for (name, schema) in entries(&document["components"]["schemas"]) {
        render_schema(&mut lines, name, schema);
    }
    lines.extend(
        [
            "",
            "## 断りの種別",
            "",
            "断りの本文は `{\"error\": <種別>}`。知らない値は状態の番号で扱う。",
            "",
            "| `error` | 状態 | 意味 |",
            "|---|---|---|",
        ]
        .map(str::to_owned),
    );
    for (value, status, meaning) in REFUSALS {
        lines.push(format!("| `{value}` | {status} | {meaning} |"));
    }
    lines.join("\n") + "\n"
}

/// 口 1 つの節。
fn render_operation(
    lines: &mut Vec<String>,
    method: &str,
    path: &str,
    operation: &Value,
    security: &Value,
) {
    lines.extend([
        String::new(),
        format!("### `{} {path}`", method.to_uppercase()),
    ]);
    for paragraph in [&operation["summary"], &operation["description"]] {
        if let Some(paragraph) = paragraph.as_str() {
            lines.extend([String::new(), paragraph.to_owned()]);
        }
    }
    let schemes: Vec<String> = security
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(entries)
        .map(|(name, _)| format!("`{name}`"))
        .collect();
    let schemes = if schemes.is_empty() {
        "要らない".to_owned()
    } else {
        schemes.join(" か ")
    };
    lines.extend([String::new(), format!("資格情報: {schemes}")]);

    let parameters = operation["parameters"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    let body = &operation["requestBody"];
    if parameters.is_empty() && body.is_null() {
        lines.extend([String::new(), "求め: 引数も本文も無い。".to_owned()]);
    }
    if !parameters.is_empty() {
        lines.extend(
            [
                "",
                "| 引数 | 場所 | 型 | 必須 | 説明 |",
                "|---|---|---|---|---|",
            ]
            .map(str::to_owned),
        );
        for parameter in parameters {
            lines.push(format!(
                "| `{}` | {} | {} | {} | {} |",
                text(&parameter["name"]),
                text(&parameter["in"]),
                type_of(&parameter["schema"]),
                yes_no(parameter["required"] == true),
                cell(&parameter["description"]),
            ));
        }
    }
    if !body.is_null() {
        let required = if body["required"] == true {
            "必須"
        } else {
            "任意"
        };
        lines.extend([
            String::new(),
            format!("本文（{required}）: {}", content_of(body)),
        ]);
    }

    lines.extend(["", "| 状態 | 説明 | 応答の型 |", "|---|---|---|"].map(str::to_owned));
    for (status, response) in entries(&operation["responses"]) {
        lines.push(format!(
            "| {status} | {} | {} |",
            cell(&response["description"]),
            content_of(response),
        ));
    }
}

/// 型 1 つの節。欄を持たない型は、型の形だけを示す。
fn render_schema(lines: &mut Vec<String>, name: &str, schema: &Value) {
    lines.extend([String::new(), format!("### `{name}`")]);
    if let Some(description) = schema["description"].as_str() {
        lines.extend([String::new(), description.to_owned()]);
    }
    if schema["properties"].is_null() {
        lines.extend([String::new(), format!("型: {}", type_of(schema))]);
        return;
    }
    lines.extend(["", "| 欄 | 型 | 必須 | 説明 |", "|---|---|---|---|"].map(str::to_owned));
    let required = schema["required"].as_array();
    for (field, property) in entries(&schema["properties"]) {
        let required = required.is_some_and(|names| names.iter().any(|n| n == field.as_str()));
        lines.push(format!(
            "| `{field}` | {} | {} | {} |",
            type_of(property),
            yes_no(required),
            cell(&property["description"]),
        ));
    }
}

/// 求めの本文か応答の、内容の種類と型。
fn content_of(value: &Value) -> String {
    let contents: Vec<String> = entries(&value["content"])
        .map(|(media, content)| format!("`{media}` の {}", type_of(&content["schema"])))
        .collect();
    if contents.is_empty() {
        "無し".to_owned()
    } else {
        contents.join(" か ")
    }
}

/// 型の呼び名。`$ref` は型の節へのリンクにする。
fn type_of(schema: &Value) -> String {
    if let Some(name) = schema["$ref"]
        .as_str()
        .and_then(|r| r.strip_prefix("#/components/schemas/"))
    {
        return format!("[`{name}`](#{})", name.to_lowercase());
    }
    for (key, separator) in [("oneOf", " か "), ("anyOf", " か "), ("allOf", " と ")] {
        if let Some(parts) = schema[key].as_array() {
            return parts
                .iter()
                .map(type_of)
                .collect::<Vec<_>>()
                .join(separator);
        }
    }
    let name = |kind: &str| match kind {
        "array" => format!("{} の配列", type_of(&schema["items"])),
        "null" => "null".to_owned(),
        kind => {
            let mut notes = Vec::new();
            if let Some(format) = schema["format"].as_str() {
                notes.push(format.to_owned());
            }
            if let Some(values) = schema["enum"].as_array() {
                let values: Vec<String> = values.iter().map(|v| format!("`{}`", text(v))).collect();
                notes.push(format!("{} のどれか", values.join(" ")));
            }
            if schema["additionalProperties"].is_object() {
                notes.push(format!("値は {}", type_of(&schema["additionalProperties"])));
            }
            if notes.is_empty() {
                kind.to_owned()
            } else {
                format!("{kind}（{}）", notes.join("。"))
            }
        }
    };
    match &schema["type"] {
        Value::String(kind) => name(kind),
        Value::Array(kinds) => kinds
            .iter()
            .map(|kind| name(text(kind)))
            .collect::<Vec<_>>()
            .join(" または "),
        _ => "任意の JSON".to_owned(),
    }
}

/// JSON の物の中身。物でなければ空。
fn entries(value: &Value) -> impl Iterator<Item = (&String, &Value)> {
    value.as_object().into_iter().flatten()
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

/// 表の欄に入る形にする（改行はつなぎ、区切りの `|` は逃がす）。
fn cell(value: &Value) -> String {
    text(value).replace('\n', "").replace('|', "\\|")
}

fn yes_no(yes: bool) -> &'static str {
    if yes {
        "はい"
    } else {
        "いいえ"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn st42_page_refusals_match_contract_description() {
        let document = serde_json::to_value(contract(&ApiVersions::embedded(), 1).expect("版 1"))
            .expect("JSON");
        let description = document["components"]["schemas"]["SatelliteRefusal"]["properties"]
            ["error"]["description"]
            .as_str()
            .expect("説明");
        assert_eq!(description.matches('`').count(), REFUSALS.len() * 2);
        for (value, status, _) in REFUSALS {
            assert!(
                description.contains(&format!("`{value}`（{status}。")),
                "{value} {status}"
            );
        }
    }

    #[test]
    fn st42_page_shows_parameters_and_request_body() {
        let document = json!({
            "info": {"version": "1.0", "description": "試し", "license": {"identifier": "Apache-2.0"}},
            "paths": {"/satellite/v1/try/{id}": {"post": {
                "summary": "試しの口",
                "parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string"}}],
                "requestBody": {"required": true, "content": {"application/json":
                    {"schema": {"$ref": "#/components/schemas/Try"}}}},
                "responses": {"204": {"description": "受けた"}}
            }}},
            "components": {"schemas": {"Try": {"type": "object", "required": ["tags"], "properties": {
                "tags": {"type": "array", "items": {"type": "string"}},
                "note": {"type": ["string", "null"], "description": "一|二\n三"},
                "mode": {"type": "string", "enum": ["a", "b"]},
                "at": {"type": "string", "format": "date"},
                "any": {}
            }}}}
        });
        let page = render_page(1, &document);
        for line in [
            "<!-- 機械が作るページ。手で書き換えない（cargo run -p ashiato-server --bin satellite_api -- page 1） -->",
            "### `POST /satellite/v1/try/{id}`",
            "| `id` | path | string | はい |  |",
            "本文（必須）: `application/json` の [`Try`](#try)",
            "| 204 | 受けた | 無し |",
            "| `tags` | string の配列 | はい |  |",
            "| `note` | string または null | いいえ | 一\\|二三 |",
            "| `mode` | string（`a` `b` のどれか） | いいえ |  |",
            "| `at` | string（date） | いいえ |  |",
            "| `any` | 任意の JSON | いいえ |  |",
        ] {
            assert!(page.lines().any(|l| l == line), "無い行: {line}\n{page}");
        }
    }
}
