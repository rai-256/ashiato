# ashiato 衛星向け API 版 1.3

<!-- 機械が作るページ。手で書き換えない（cargo run -p ashiato-server --bin satellite_api -- page 1） -->

契約（OpenAPI）: [`openapi.json`](openapi.json) ／ 版の一覧と版の規則: [入口](../README.md) ／ 許諾: Apache-2.0（[LICENSE](../LICENSE)）

衛星が使う口の契約。本体の収集アプリと画面のための内部の口は載せない。

断りの本文は `{"error": <種別>}`。資格情報の判定は版と道の判定より先で、資格情報が無いか認められない求めはどの道でも 401 `unauthorized`、衛星でない資格情報は 403 `not_satellite`。受けていない版の道（`/satellite` そのものを含む）は 404 `unsupported_version` で、受ける版の一覧 `api_versions` が付く。受ける版の中の契約に無い道は 404 `not_found`、契約にある道への契約に無いメソッドは 405 `method_not_allowed`。

外す日を置いた版の道の応答には、断りを含めて見出し `Sunset`（外す日の 00:00 UTC。例 `Sat, 10 Jul 2027 00:00:00 GMT`。RFC 8594）が付く。外す日を置いていない版の応答には付かない。

## 資格情報の渡し方

`satellite_credential`: 衛星の資格情報。`Authorization: Bearer ashsat_<識別子>_<乱数>` の見出しを付ける。

## 口

### `GET /satellite/v1/declaration`

状態を読む口。今の宣言と、本人の承認・見送りの状態を返す。

資格情報: `satellite_credential`

求め: 引数も本文も無い。

| 状態 | 説明 | 応答の型 |
|---|---|---|
| 200 | 宣言ごとの今の状態 | `application/json` の [`DeclarationState`](#declarationstate) |
| 401 | 資格情報が無いか認められない（`unauthorized`） | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |
| 403 | 衛星の資格情報でない（`not_satellite`） | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |
| 404 | この版を受けていない（`unsupported_version`） | `application/json` の [`SatelliteUnsupportedVersion`](#satelliteunsupportedversion) |
| 405 | 契約に無いメソッド（`method_not_allowed`） | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |
| 500 | サーバの中の失敗（`internal`） | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |

### `PUT /satellite/v1/declaration`

宣言の口。衛星が、読む種類と書く種類（書く種類は分類つき）の集まりを送り、今の宣言をそれに置き換える。
前と同じ宣言は何も変えない。宣言が増えた種類は承認待ちになり、本人が画面で承認する。

資格情報: `satellite_credential`

本文（必須）: `application/json` の [`DeclarationBody`](#declarationbody)

| 状態 | 説明 | 応答の型 |
|---|---|---|
| 200 | 置き換えた後の宣言ごとの状態 | `application/json` の [`DeclarationState`](#declarationstate) |
| 400 | 知らない種類・未分類（`unknown_kind`）、分類が 3 つのどれでもない（`invalid_origin`）、形の合わない本文（`invalid_body`）。宣言は変わらない | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |
| 401 | 資格情報が無いか認められない（`unauthorized`） | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |
| 403 | 衛星の資格情報でない（`not_satellite`） | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |
| 404 | この版を受けていない（`unsupported_version`） | `application/json` の [`SatelliteUnsupportedVersion`](#satelliteunsupportedversion) |
| 405 | 契約に無いメソッド（`method_not_allowed`） | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |
| 409 | 最初から登録されている AI の資格情報（`builtin_satellite`） | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |
| 500 | サーバの中の失敗（`internal`） | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |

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

### `GET /satellite/v1/place-periods`

場所ごとの期間のエンドポイント。承認した（`stay` と `place` の両方）衛星に、全期間の場所ごとの最初と最後に居た日と合計の分を返す。
場所ごとの期間はページで区切らない（パラメータも取らない）。最初に居た日に書庫の訪問を数えない。
名前の無い所も `place_kind` `unnamed` で入る（識別子は滞在の場所と同じで、変わりうる）。使った記録は台帳に残る。

資格情報: `satellite_credential`

求め: 引数も本文も無い。

| 状態 | 説明 | 応答の型 |
|---|---|---|
| 200 | 場所ごとの期間（最初に居た日の古い順、同じなら `place_id` の順）と、材料の滞在の一番早い始まりの日 | `application/json` の [`PlacePeriodsBody`](#placeperiodsbody) |
| 401 | 資格情報が無いか認められない（`unauthorized`） | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |
| 403 | 衛星の資格情報でない（`not_satellite`）か、`stay` と `place` のどちらかの読む承認が無い（`not_approved`） | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |
| 404 | この版を受けていない（`unsupported_version`） | `application/json` の [`SatelliteUnsupportedVersion`](#satelliteunsupportedversion) |
| 405 | 契約に無いメソッド（`method_not_allowed`） | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |
| 500 | サーバの中の失敗（`internal`。台帳か読み出しの記録に書けないときなど）。場所も滞在も返さない | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |

### `GET /satellite/v1/records`

記録を読む口。承認した種類の記録を、出来事の時刻が `from` 以上 `to` 未満の期間で、1 回に 1,000 件まで返す。
返した記録は台帳に残る。

記録が無い事は、出来事や利用が無かった事を意味しない。返さなかった記録があっても、その事は知らせない。

資格情報: `satellite_credential`

| 引数 | 場所 | 型 | 必須 | 説明 |
|---|---|---|---|---|
| `kind` | query | string | はい | 種類の名前（1 回に 1 つ） |
| `from` | query | string | はい | 期間の始まり（含む）。オフセットを持つ RFC 3339。クエリ文字列では URL エンコードする（`+09:00` の `+` は `%2B09:00`。符号化しない `+` は空白と読まれ `invalid_query` になる。`Z` なら符号化は要らない） |
| `to` | query | string | はい | 期間の終わり（含まない）。オフセットを持つ RFC 3339。`from` と同じく URL エンコードする |
| `cursor` | query | string | いいえ | 前のレスポンスの `next_cursor`（不透明な文字列） |

| 状態 | 説明 | 応答の型 |
|---|---|---|
| 200 | 記録（出来事の時刻と識別子の順）と次のページのカーソル | `application/json` の [`RecordsPage`](#recordspage) |
| 400 | パラメータが足りない・読めない・期間が逆（`invalid_query`）、知らない種類（`unknown_kind`）、欄だけの種類（`field_only_kind`）、読めないか別のリクエストのカーソル（`invalid_cursor`） | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |
| 401 | 資格情報が無いか認められない（`unauthorized`） | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |
| 403 | 衛星の資格情報でない（`not_satellite`）か、読む承認の無い種類（`not_approved`） | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |
| 404 | この版を受けていない（`unsupported_version`） | `application/json` の [`SatelliteUnsupportedVersion`](#satelliteunsupportedversion) |
| 405 | 契約に無いメソッド（`method_not_allowed`） | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |
| 500 | サーバの中の失敗（`internal`。台帳か読み出しの記録に書けないときなど）。記録は返さない | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |

### `GET /satellite/v1/stay-places`

滞在の場所のエンドポイント。承認した（`stay` と `place` の両方）衛星に、期間の滞在ごとに、当たった登録した場所か名前の無い所を返す。
登録した場所に当たらない滞在は名前の無い所（`place_kind` `unnamed`。識別子はまとまりに最初に入った滞在の識別子で、
前に始まる滞在や登録した場所が変わったとき・本体が滞在を作り直したときに変わりうる）。
日は日本時間。カーソルは不透明な文字列。使った記録は台帳に残る。

資格情報: `satellite_credential`

| 引数 | 場所 | 型 | 必須 | 説明 |
|---|---|---|---|---|
| `from` | query | string | はい | 期間の始まり（含む）。オフセットを持つ RFC 3339。クエリ文字列では URL エンコードする（`+09:00` の `+` は `%2B09:00`。符号化しない `+` は空白と読まれ `invalid_query` になる。`Z` なら符号化は要らない） |
| `to` | query | string | はい | 期間の終わり（含まない）。オフセットを持つ RFC 3339。`from` と同じく URL エンコードする |
| `cursor` | query | string | いいえ | 前のレスポンスの `next_cursor`（不透明な文字列）。このエンドポイントのものだけ |

| 状態 | 説明 | 応答の型 |
|---|---|---|
| 200 | 滞在ごとの場所（始まりの時刻と識別子の順）と次のページのカーソル | `application/json` の [`StayPlacesPage`](#stayplacespage) |
| 400 | パラメータが足りない・読めない・期間が逆（`invalid_query`）、読めないか別のリクエストのカーソル（`invalid_cursor`） | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |
| 401 | 資格情報が無いか認められない（`unauthorized`） | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |
| 403 | 衛星の資格情報でない（`not_satellite`）か、`stay` と `place` のどちらかの読む承認が無い（`not_approved`） | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |
| 404 | この版を受けていない（`unsupported_version`） | `application/json` の [`SatelliteUnsupportedVersion`](#satelliteunsupportedversion) |
| 405 | 契約に無いメソッド（`method_not_allowed`） | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |
| 500 | サーバの中の失敗（`internal`。台帳か読み出しの記録に書けないときなど）。場所も滞在も返さない | `application/json` の [`SatelliteRefusal`](#satelliterefusal) |

## 型

### `DeclarationBody`

宣言の本文。`read` と `write` はどちらも省ける（省くと空の集まり）。ほかの欄は断る（`invalid_body`）。

| 欄 | 型 | 必須 | 説明 |
|---|---|---|---|
| `read` | string の配列 | いいえ | 読む種類の名前。`unclassified` は名指しできない。64 個まで。 |
| `write` | [`DeclaredWrite`](#declaredwrite) の配列 | いいえ | 書く種類と、その分類。64 個まで。 |

### `DeclarationState`

宣言と承認の今の状態。宣言ごとに 1 項目で、記録・件数・ほかの衛星・資格情報は持たない。

| 欄 | 型 | 必須 | 説明 |
|---|---|---|---|
| `kinds` | [`KindState`](#kindstate) の配列 | はい | 宣言した種類と向きごとの今の状態（種類の番号・向きの順）。 |

### `DeclaredWrite`

書く種類 1 つの宣言。`kind` と `origin` のほかの欄は断る（`invalid_body`）。

| 欄 | 型 | 必須 | 説明 |
|---|---|---|---|
| `kind` | string | はい | 種類の名前。 |
| `origin` | string | はい | 分類。`collected`（収集した）・`authored`（本人が書いた）・`derived`（導いた）のどれか。 |

### `KindState`

宣言した種類 1 つ（種類の名前と向き）の今の状態。

| 欄 | 型 | 必須 | 説明 |
|---|---|---|---|
| `direction` | string | はい | `read`（読む）か `write`（書く）。 |
| `kind` | string | はい | 種類の名前（`GET /kinds` の名前）。 |
| `state` | string | はい | `approved`（承認済み）・`pending`（承認待ち）・`dismissed`（本人が見送った）。 |

### `PlacePeriodItem`

場所 1 件の期間。

| 欄 | 型 | 必須 | 説明 |
|---|---|---|---|
| `first_day` | string | はい | 最初に居た日。滞在の始まりの日（日本時間の `YYYY-MM-DD`）。書庫の訪問は数えない |
| `last_day` | string | はい | 最後に居た日。滞在の終わりの日（日本時間の `YYYY-MM-DD`） |
| `minutes` | integer（int64） | はい | 合計の分 |
| `place_id` | string（uuid） | はい | 場所の識別子。`unnamed` ではまとまりに最初に入った滞在の識別子 |
| `place_kind` | string | はい | `registered`（登録した場所）・`unnamed`（名前の無い所） |
| `place_name` | string または null | はい | 登録した場所の名前。名前の無い所は `null` |

### `PlacePeriodsBody`

場所ごとの期間のエンドポイントの 200 の本文。

| 欄 | 型 | 必須 | 説明 |
|---|---|---|---|
| `places` | [`PlacePeriodItem`](#placeperioditem) の配列 | はい | 最初に居た日の古い順、同じなら `place_id` の順。ページで区切らない |
| `since` | string または null | はい | 材料の滞在の一番早い始まりの日（日本時間の `YYYY-MM-DD`）。滞在が無ければ `null` |

### `RecordsPage`

記録を読む口の 200 の本文。

| 欄 | 型 | 必須 | 説明 |
|---|---|---|---|
| `next_cursor` | string または null | はい | 次のページがあるときの不透明な文字列。同じ `kind`・`from`・`to` に添えて次を読む。無ければ `null`。 |
| `records` | [`SatelliteRecord`](#satelliterecord) の配列 | はい | 出来事の時刻と記録の識別子の順。1 回に 1,000 件まで。 |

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

### `SatelliteRecord`

記録 1 件の形（版 1 に凍る 10 個のフィールド。D6）。

| 欄 | 型 | 必須 | 説明 |
|---|---|---|---|
| `end_time` | string または null | はい | 出来事の終わりの時刻（秒の小数 6 桁の UTC）。無ければ `null`。 |
| `event_time` | string | はい | 出来事の時刻（秒の小数 6 桁の UTC）。 |
| `id` | string（uuid） | はい | 記録の識別子。 |
| `kind` | string | はい | 論理ソースの今の種類の名前（リクエストした種類）。 |
| `logical_source` | string | はい | 論理ソースの名前。 |
| `origin` | string | はい | 由来（`collected`・`authored`・`derived`）。 |
| `payload` | object | はい | 解析した値（承認していない種類の欄を除いたもの）。 |
| `schema_version` | integer（int32） | はい | 記録が書かれた時点の版。 |
| `tz_id` | string | はい | タイムゾーンの識別子。 |
| `tz_offset_min` | integer（int32） | はい | 出来事の時刻の UTC からのずれ（分）。 |

### `SatelliteRefusal`

衛星向けの口の断りの本文。

| 欄 | 型 | 必須 | 説明 |
|---|---|---|---|
| `error` | string | はい | 断りの種別。版 1 の値は `unauthorized`（401。資格情報が無いか認められない）・`not_satellite`（403。衛星の資格情報でない）・`unsupported_version`（404。受けていない版）・`not_found`（404。契約に無い道）・`method_not_allowed`（405。契約に無いメソッド）・`unknown_kind`（400。宣言か記録の読み出しが名指しした種類を知らない）・`invalid_origin`（400。書く宣言の分類が 3 つのどれでもない）・`invalid_body`（400。宣言の本文の形が合わない）・`builtin_satellite`（409。最初から登録されている AI は宣言できない）・`invalid_query`（400。記録の読み出しのパラメータが足りない・読めない・期間が逆）・`field_only_kind`（400。欄だけの種類は記録として読めない）・`not_approved`（403。読む承認の無い種類）・`invalid_cursor`（400。読めないか別のリクエストのカーソル）・`internal`（500。サーバの中の失敗。読み出しの記録に書けないときなど）。知らない値は状態の番号で扱う。 |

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

### `StayPlaceItem`

滞在 1 件が当たった場所。

| 欄 | 型 | 必須 | 説明 |
|---|---|---|---|
| `place_id` | string（uuid） または null | はい | 場所の識別子。`unnamed` ではまとまりに最初に入った滞在の識別子 |
| `place_kind` | string または null | はい | `registered`（登録した場所）・`unnamed`（名前の無い所）。代表点を持たない滞在は `null` |
| `place_name` | string または null | はい | 登録した場所の名前。名前の無い所と代表点を持たない滞在は `null` |
| `stay_id` | string（uuid） | はい | 滞在の記録の識別子（`GET /satellite/v1/records?kind=stay` の `id`） |

### `StayPlacesPage`

滞在の場所のエンドポイントの 200 の本文。

| 欄 | 型 | 必須 | 説明 |
|---|---|---|---|
| `next_cursor` | string または null | はい | 次のページがあるときの不透明な文字列。同じ `from`・`to` に添えて次を読む。無ければ `null`。 |
| `stays` | [`StayPlaceItem`](#stayplaceitem) の配列 | はい | 始まりの時刻と識別子の順。1 回に 1,000 件まで。 |

## 断りの種別

断りの本文は `{"error": <種別>}`。知らない値は状態の番号で扱う。

| `error` | 状態 | 意味 |
|---|---|---|
| `unauthorized` | 401 | 資格情報が無いか認められない |
| `not_satellite` | 403 | 衛星の資格情報でない |
| `unsupported_version` | 404 | 受けていない版。本文の `api_versions` が受ける版の一覧を示す |
| `not_found` | 404 | 契約に無い道 |
| `method_not_allowed` | 405 | 契約に無いメソッド |
| `unknown_kind` | 400 | 宣言か記録の読み出しが名指しした種類を知らない（`unclassified` も名指しできない） |
| `invalid_origin` | 400 | 書く宣言の分類が `collected`・`authored`・`derived` のどれでもない |
| `invalid_body` | 400 | 宣言の本文の形が合わない |
| `builtin_satellite` | 409 | 最初から登録されている AI の資格情報では宣言できない |
| `invalid_query` | 400 | 記録の読み出しのパラメータが足りない・読めない・期間が逆 |
| `field_only_kind` | 400 | 欄だけの種類は記録として読めない |
| `not_approved` | 403 | 読む承認の無い種類 |
| `invalid_cursor` | 400 | 読めないか別のリクエストのカーソル |
| `internal` | 500 | サーバの中の失敗（読み出しの記録に書けないときなど） |
