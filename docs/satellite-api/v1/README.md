# ashiato 衛星向け API 版 1.0

<!-- 機械が作るページ。手で書き換えない（cargo run -p ashiato-server --bin satellite_api -- page <大きい版>） -->

契約（OpenAPI）: [`openapi.json`](openapi.json) ／ 版の一覧と版の規則: [入口](../README.md) ／ 許諾: Apache-2.0（[LICENSE](../LICENSE)）

衛星が使う口の契約。本体の収集アプリと画面のための内部の口は載せない。

断りの本文は `{"error": <種別>}`。資格情報の判定は版と道の判定より先で、資格情報が無いか認められない求めはどの道でも 401 `unauthorized`、衛星でない資格情報は 403 `not_satellite`。受けていない版の道（`/satellite` そのものを含む）は 404 `unsupported_version` で、受ける版の一覧 `api_versions` が付く。受ける版の中の契約に無い道は 404 `not_found`、契約にある道への契約に無いメソッドは 405 `method_not_allowed`。

外す日を置いた版の道の応答には、断りを含めて見出し `Sunset`（外す日の 00:00 UTC。例 `Sat, 10 Jul 2027 00:00:00 GMT`。RFC 8594）が付く。外す日を置いていない版の応答には付かない。

## 資格情報の渡し方

`satellite_credential`: 衛星の資格情報。`Authorization: Bearer ashsat_<識別子>_<乱数>` の見出しを付ける。

## 口

### `GET /satellite/v1/me`

確かめる口。衛星が、資格情報を設定できたかと、サーバが受ける版を確かめる。

資格情報: `satellite_credential`

求め: 引数も本文も無い。

| 状態 | 説明 | 応答の型 |
|---|---|---|
| 200 | 求めた衛星自身と、受ける版の一覧 | `application/json` の [`SatelliteMe`](#satelliteme) |
| 401 | 資格情報が無いか認められない（`unauthorized`） | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |
| 403 | 衛星の資格情報でない（`not_satellite`） | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |
| 404 | この版を受けていない（`unsupported_version`。版を外した後など） | `application/json` の [`SatelliteUnsupportedVersion`](#satelliteunsupportedversion) |
| 405 | 契約に無いメソッド（`method_not_allowed`） | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |
| 500 | サーバの中の失敗（`internal`。読み出しの記録に書けないときなど） | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |

## 型

### `SatelliteIdentity`

衛星の識別子と名前。

| 欄 | 型 | 必須 | 説明 |
|---|---|---|---|
| `id` | string | はい | 登録した識別子。 |
| `name` | string | はい | 登録した名前。 |

### `SatelliteMe`

確かめる口の応答。衛星自身と受ける版のほかは返さない。

| 欄 | 型 | 必須 | 説明 |
|---|---|---|---|
| `api_versions` | [`ServedVersion`](#servedversion) の配列 | はい | サーバが受ける衛星向けの API の版。 |
| `satellite` | [`SatelliteIdentity`](#satelliteidentity) | はい | 求めた衛星自身。 |

### `SatelliteRefusal`

衛星向けの口の断りの本文。

| 欄 | 型 | 必須 | 説明 |
|---|---|---|---|
| `error` | string | はい | 断りの種別。版 1 の値は `unauthorized`（401。資格情報が無いか認められない）・`not_satellite`（403。衛星の資格情報でない）・`unsupported_version`（404。受けていない版）・`not_found`（404。契約に無い道）・`method_not_allowed`（405。契約に無いメソッド）・`internal`（500。サーバの中の失敗。読み出しの記録に書けないときなど）。知らない値は状態の番号で扱う。 |

### `SatelliteUnsupportedVersion`

受けていない版を呼ばれたときの断りの本文（404）。

| 欄 | 型 | 必須 | 説明 |
|---|---|---|---|
| `api_versions` | [`ServedVersion`](#servedversion) の配列 | はい | サーバが受ける衛星向けの API の版。 |
| `error` | string | はい | 断りの種別。`unsupported_version`。 |

### `ServedVersion`

サーバが受ける版の 1 つ。

| 欄 | 型 | 必須 | 説明 |
|---|---|---|---|
| `sunset` | string（date） または null | はい | 外す日（`YYYY-MM-DD`）。置いていなければ `null`。 |
| `version` | string | はい | `<大きい版>.<小さい版>`。 |

## 断りの種別

断りの本文は `{"error": <種別>}`。知らない値は状態の番号で扱う。

| `error` | 状態 | 意味 |
|---|---|---|
| `unauthorized` | 401 | 資格情報が無いか認められない |
| `not_satellite` | 403 | 衛星の資格情報でない |
| `unsupported_version` | 404 | 受けていない版。本文の `api_versions` が受ける版の一覧を示す |
| `not_found` | 404 | 契約に無い道 |
| `method_not_allowed` | 405 | 契約に無いメソッド |
| `internal` | 500 | サーバの中の失敗（読み出しの記録に書けないときなど） |
