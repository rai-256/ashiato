# 収集側の送信契約

**C-01（Kotlin）と C-02（Rust）の 2 実装が同じ形を送る。** 片方だけ直す事故を防ぐため、
形と冪等キーの作り方はこの文書と `crates/server/src/ingest.rs` が単一の情報源になる。

> ★ 2026-10-11 追加（2026-10-11 の整合の確認）。**この契約は収集アプリ 2 本（C-01 / C-02）のためのもの。**
> 衛星（要件 §1.3 の P-xx）が従う契約は別に作る（衛星の基盤の Story（/stories で立てる））。書き手（FR-24 / FR-92）・
> 終わりの時刻（FR-91）・衛星の溜めと再送（FR-99）はそこで決まり、この文書の欄はまだそれを持たない。

## API の合言葉で通る口（ST44）

API の合言葉（`API_TOKEN`）で通る口は次の口だけ。これ以外の口は 403 で断る（携帯は `server_403`、PC は `send_unauthorized` として扱う）。新しい口を収集アプリが使うときは、この一覧に足すまで断る。

- `POST /ingest`
- `POST /heartbeat`
- `POST /drops`
- `POST /media/missing`
- `PUT /media/originals/{sha256}`
- `GET /contract`
- `HEAD /media/originals/{sha256}`
- `GET /feelings/reminder`
- `GET /outages`
- `GET /pauses`・`POST /pauses`（止める時間を読む・携帯で止めた分を伝える。下の「止める時間」）
- `GET /media/storage`（原本の置き場の空きのレベルと、送れない大きい動画の件数を読む。CH30）

## 送る形

`POST /ingest` に**記録の配列**を送る（まとめ送り。design D9）。
1 件だけの裸のオブジェクトも受け取る —— 既存の収集側を壊さないため（design D12）。

```
POST /ingest
authorization: Bearer <API_TOKEN>
content-type: application/json

[ {…}, {…}, {…} ]
```

| 欄 | 型 | 由来する要件 |
|---|---|---|
| `id` | uuid（収集側で生成） | FR-21 |
| `user_id` | uuid | FR-29 / PERM-1 |
| `logical_source` | text（登録簿にある値のみ） | FR-61 |
| `external_id` | text / null | FR-23 |
| `device_id` | text（**`origin` が `collected` なら必須**） | FR-24 |
| `origin` | `collected` / `authored` / `derived` | FR-25 |
| `event_time` | RFC3339（UTC） | FR-19 |
| `tz_offset_min` | integer | FR-20 |
| `tz_id` | IANA のタイムゾーン識別子 | FR-20 |
| `schema_version` | integer | FR-26 |
| `unit_system` | text / 省略可（既定 `si`） | FR-28 |
| `crs` | text / 省略可（既定 `EPSG:4326`） | FR-28 |
| `source_updated_at` | RFC3339 / 省略可（**外部サービス側の更新時刻**） | FR-22（ST03 / Q20） |
| `external_ref` | text / 省略可（**「対象ごと」の識別子**。重複の判定には使わない） | FR-23（ST03 / Q24） |
| `raw` | **text**（取得元から受け取った文字列そのまま。**空にできない**） | FR-18 |
| `payload` | JSON（解析済み） | FR-27 |

> **`external_id` は「記録 1 件ごと」の識別子。`external_ref` は「対象ごと」の識別子**
> （ST03 / 深掘り Q13 / Q18 / Q24）。動画 ID のように「対象」を指す識別子を `external_id` に
> 入れると、**同じ対象についての 2 件目が一意違反で落ちる** —— 登録簿の
> `external_id_kind`（`record` / `subject` / `none`）がどちらであるかを宣言する。
> **宣言を欠いたソースは `record` に倒れ、識別子を持たない記録が断られる**（Q16）。
>
> **`source_updated_at` は外部サービス側の更新時刻で、こちらの受信時刻ではない。**
> 保存済みより古い到着では既存の行を書き換えない。**持たない到着は「届いた順」で適用され、
> 保存済みの値を消さない** —— 消すと、以後は古い版が来ても止められない。
> 端末からの収集ではどちらも省略する。

**`raw` は JSON の値ではなく「文字列」で送る**（design D16）。取得元から受け取ったものが
JSON なら、その JSON を**文字列にくるんで**送る:

```json
{ "raw": "{\"lat\":35.68,\"lon\":139.76}", "payload": {"lat":35.68,"lon":139.76} }
```

> **なぜ文字列か**: JSON の値として送ると、DB（`jsonb`）が保存の時点でキー順を並べ替え、
> 重複キーを畳み、`1e2` を `100` に展開する。実測:
> `{"b":1,"a":2,"a":3}` → `{"a": 3, "b": 1}`。
> **原文を残す目的（署名の検証・外部サービスとの照合）は、型が正規化する限り達成できない**
> （深掘り 第 2 回）。代償として**原文への SQL クエリはできなくなる** —— 引く側は `payload` を使う。

**`raw` はサーバも触らない。** `payload` の文字列だけが取り込み口で Unicode NFC に揃えられる
（design D2）。原文のバイト列は一度変換すると二度と戻らないので、正規化の対象にしない。

## 終わりの時刻（任意の 3 欄。ST41）

幅のある出来事（滞在・睡眠・動画の視聴など）のために、記録は**終わりの時刻**を持てる。
**収集アプリ（C-01 / C-02）は今は送らない。** 送らない記録は終わりを持たない記録のまま、今と同じ形で残る。

| 欄 | 何を | 断られる条件 |
|---|---|---|
| `end_time` | 終わりの時刻（RFC 3339）。マイクロ秒より細かい桁は切り捨てて格納する | 3 欄の一部だけ（`invalid_end_time`） |
| `end_tz_offset_min` | 終わりの時刻の UTC からのずれ（分） | 3 欄の一部だけ・−1,439〜1,439 の外（`invalid_end_time`） |
| `end_tz_id` | 終わりの時刻のタイムゾーン識別子。IANA の一覧とは照らさない | 3 欄の一部だけ・空・U+0000 を含む（`invalid_end_time`） |

**3 欄は全部あるか全部無いか。** 終わりが始まりより前でも、未来でも、幅が何年あっても断らない（送られたまま残す）。
始まりの側（`tz_offset_min` / `tz_id`）の同じ検査は、この Story では足していない（ST39 へ申し送り）。

## 部品の版（任意の欄 `client_version`。ST49）

記録は、それを積んだ部品の組み立ての印（`<版番号>+<commit>[.dirty][.debug]`）を `client_version` に書いて送れる。**任意**で、**送らない記録は今と同じ形で入る**（版が「不明」になるだけ）。

- **検査しない・断らない。** 形が違っても記録は受け付ける。空の文字列は「不明」として入り、U+0000 は格納できないので取り除いて残る（前後の空白は除かない）
- **積む時点の版を書く。** 溜めた記録は、積んだときの版のまま送る（送る時点の版に書き換えない）
- **どの列に入るかは資格情報で決まる**（欄は 1 つ）。API の合言葉の要求は収集アプリの版（`collector_version`）、画面のログインの要求は画面の版（`web_version`）。要求の中身では選べない
- S-01 の版（`server_version`）は S-01 が自分で入れる。送り手が名乗る欄は無い
- 版は内容の鍵・原文・解析済みの内容に入らない。版だけが違う同じ記録は重複として畳まれ、先に入った行の版が残る
- **入れ替えは S-01 が先、収集アプリが後。** ST49 より前の S-01 は `client_version` を読み飛ばす（記録は入り、版だけが落ちる）

## 返る形

**送った順に並ぶ 1 件ごとの結果の配列。** 位置で対応づける。

```json
[ {"id":"…","duplicate":false,"accepted":true,"error":null},
  {"id":"…","duplicate":false,"accepted":false,"error":"unknown_origin"} ]
```

| 欄 | 意味 |
|---|---|
| `id` | 格納された記録の識別子。断られたときは null のことがある。**`accepted` が真で null** なら、本人が収集を止めていた時間の記録なので入れなかった（下の「止める時間」） |
| `duplicate` | 既に同じ 1 件があった（再送。行は増えていない） |
| `accepted` | **未送信から取り除いてよい。収集側はこれだけを見る** |
| `error` | 断った理由の種別。下の表を見る |

| `error` | 意味 |
|---|---|
| `malformed` | 欄の形が解釈できない（必須の欄が無い場合を含む） |
| `unknown_origin` | 由来の分類が列挙のどれでもない |
| `unknown_source` | 登録簿に無い論理ソース |
| `invalid_raw` | **原文が空、または DB に格納できないバイト（U+0000）を含む** |
| `missing_device_id` | **「収集した」記録なのに端末識別子が無い** |
| `missing_external_id` | 登録簿が「記録ごと」と宣言したソースなのに外部識別子が無い（ST03 / Q4 / Q18） |
| `empty_external_id` | `external_id` または `external_ref` が**空文字**（ST03 / R12） |
| `id_reused` | 既に格納された記録と**同じ `id` で別の記録**が届いた（ST03 / Q5） |
| `invalid_end_time` | **終わりの 3 欄が一部だけ・ずれが −1,439〜1,439 の外・タイムゾーン識別子が空か U+0000 を含む**（ST41。上の「終わりの時刻」） |
| `unknown_field` | **S-01 が知らない最上位の欄を持つ**（ST50 / D2。下の「送信契約の版」）。`malformed` ではない |
| `contract_unsupported` | **1 件の `contract_version` が S-01 の版より大きいか、正の整数でない**（ST50 / D4。下の「送信契約の版」） |

> ★ 2026-10-11 追加（2026-10-11 の整合の確認）。上の 8 種は収集アプリが受け取りうるものだけ。サーバの列挙
> （`lib.rs` の `IngestError`）は **15 種**で、残りの 7 種（`malformed_claim` / `claim_not_authored` /
> `claim_has_external_id` / `unknown_attribute_kind` / `invalid_claim_value` / `invalid_valid_from` /
> `invalid_supersedes`）は**個人属性の主張だけに当たる**。その表と当たる条件の正本は
> `openspec/specs/personal-entities/spec.md` の「形の合わない主張は受け付けない」。

> **`id_reused` は正常系では一生出ない。** 収集側の識別子は**毎回新しく振る**と決めてある
> （深掘り Q14）ので、この応答は**採番が壊れていることの印**として働く。
> 外部の識別子から `id` を導いてはいけない —— 導くと、更新された記録が
> 「同じ `id`・違う内容」として届き、**「更新する」と「断る」が同じ到着に逆を指す**。
>
> **`empty_external_id` は空文字が NULL ではないために要る。** 空文字は部分索引
> `event_dedup_ext` に載るので、断らないと**2 件目で一意違反になりまとめ送り全体が 500 になる**
> —— ST01 が `device_id` の空文字で踏んだのと同型。

> `invalid_raw` と `missing_device_id` は独立検証で足した（review R3 / R11 / R18）。
> どちらも**格納の前に断らないと 500 になる型**で、500 はまとめ送り全体を落とす ——
> 収集側は本文を読めず 1 件も取り除けないので、**その 1 件が後続を永久に止める**。
> 空の原文はさらに悪く、冪等キーが `logical_source` + `event_time` + `raw` だけから
> 作られるため、**別々の記録が 1 行に畳まれて `duplicate: true`（＝受理）として返る**。

### 状態符号

| | |
|---|---|
| `200` | **1 件以上を受け付けた。** 一部が断られていても 200（本文の `accepted` を見る） |
| `400` | **1 件も受け付けなかった。** 本文は同じ形の配列（空の配列・非配列を送ったときも空の配列を返す） |
| `401` | 資格情報が無いか一致しない |
| `426` | 見出し `Ashiato-Contract-Version` が S-01 の版より大きいか、正の整数として読めない。**何も格納せず、1 件ごとの結果も返さない**（下の「送信契約の版」） |

**一部の失敗で全部やり直さない。** 1 件の恒久的な失敗が後続を永久に止めるため、
成功した分だけを未送信から取り除く（design D9）。取り込み口は冪等なので、
成功したものを再送しても行は増えない（FR-22）。

## 送信契約の版（ST50）

収集アプリ 2 本が送る形（欄・断りの種別・口の道と見出し）に付ける**整数 1 つの版**。S-01 のデータベースの版（スキーマ版・移行）、封筒の `schema_version`、
収集アプリのビルドの版（ST49 の `client_version`）とは**別のもの**。今の版は **1**（最初の配った印 `v*` までは上げない）。

- **意味: S-01 は「自分の版以下」を全部受け付ける。** 版を上げたときも、古い版の収集アプリが送る形は受け付け続ける。逆に、S-01 より新しい版の収集アプリが送る形は受け付けない
- **見出し**: 収集アプリが送る 6 つの口（`/ingest` / `/heartbeat` / `/drops` / `/media/missing` / `PUT /media/originals/…` / `HEAD /media/originals/…`）は、要求に
  `Ashiato-Contract-Version: <正の整数>` を載せる。見出しが無い要求は版 1 とみなす（見出しを載せる前の収集アプリ）
- **`GET /contract`**: API の合言葉で `200 {"contract_version": N}`（N は S-01 の版。「N 以下を全部受け付ける」）。画面のログイン・衛星は `403`、合言葉が無ければ `401`。
  収集アプリは送る契機ごとに 1 回これで確かめる。`404` や読めない答えは「受け付けない」として送らずに残す
- **`426`**: 見出しが S-01 の版より大きい・正の整数として読めないとき。本文は `{"error": "contract_unsupported", "contract_version": N}`（N は S-01 の版。`HEAD` は本文を持たず `426` だけ）。
  何も格納しない。`409` は携帯の原本の送り手が `record_missing` と読むので使わない。**収集アプリは `426` を捨てず、記録を残して更新を待つ**
- **最初の配った印の後は、道・答えの形・見出しの名前・`426` と本文の鍵を変えない**（配った収集アプリが従い続ける）

### 1 件ごとの断り（`error`）

| `error` | いつ | 返る形 | 収集アプリ |
|---|---|---|---|
| `unknown_field` | `Caller::ApiToken` の要求の 1 件の**最上位**に、S-01 の型が知らない鍵がある（`payload` などの中は見ない） | 1 件ごとの結果の `accepted: false`。ほかの件は今どおり。1 件でも受け付ければ `200`、1 件も無ければ `400` | 捨てない。残して更新を待つ |
| `contract_unsupported` | 1 件の `contract_version` が S-01 の版より大きい、または正の整数でない | 同上 | 捨てない。残して更新を待つ |

- 知らない欄の判定は **S-01 自身の型の欄**で行い、要求が名乗る版の欄では行わない（収集アプリを古い版へ戻しても S-01 が断り続けないため）
- `unknown_field` を `malformed` にしない（携帯の収集アプリは `malformed` を恒久として記録ごと捨てる）。型に `deny_unknown_fields` を付けない
- 画面のログインで届く要求には、見出しの検査も知らない欄の検査も 1 件の版の検査も掛けない（今どおり読み飛ばす）

### 1 件の `contract_version`

記録・生存信号・破棄の報告・原本の欠けの 1 件は、任意の欄 `contract_version`（整数）を持てる。**その 1 件を溜めに積んだ時の契約の版**で、送った時の版ではない。
欄が無い 1 件は版 1。記録の表に残り、内容の鍵（冪等キー）と原文には入れない。見出しは載せた行の最大にする。

### 入れ替えの順

1. S-01 を先に入れる（`GET /contract` が版を答える。見出しの無い今の収集アプリはそのまま受け付けられる）
2. 収集アプリ 2 本を入れ替える。溜めに残っていた版を持たない行は版 1 として送られる
3. 戻すときは収集アプリを先に戻し、S-01 を後に戻す（逆にすると、新しい収集アプリが古い S-01 に当たって止まる。止まっても行は残り、S-01 を戻し直せば入る）

## 送信契約の版の履歴

版を上げた理由をここに残す（版の上げ忘れの検査が、この表の行を求める）。「最初の印」は、その版を載せて最初に配った `v*` のタグ。

| 版 | 最初の印 | 足した欄・変えたこと | 理由 |
|---|---|---|---|
| 1 | 未定 | 今の封筒の全部（`/ingest` の `IngestRequest`・`/heartbeat`・`/drops`・`/media/missing`・原本の口）と、最初の配った印までに足した欄（任意の `contract_version`、終わりの 3 欄など） | 最初の版 |

## 冪等の判定（**2 段**。ST03 / 深掘り Q2 / Q6 / Q15）

**外部サービス上の識別子があればそれで、無ければ内容の鍵で**畳む。判定は
**利用者ごと・論理ソースごと**。

| 登録簿の `external_id_kind` | 何で畳むか | 外部の更新を追えるか |
|---|---|---|
| `record` | `external_id` | **追える**（行が増えず、前の版が履歴に残る） |
| `subject` | 内容の鍵 | 追えない（**更新が行を増やす**。深掘り Q25） |
| `none` | 内容の鍵 | —— |

- **同じ内容でも `external_id` が違えば別の行**（Q6）。同一物の更新を追う手段が
  そこにしか無いため（扉 #12）。読む側は「内容の鍵が同じ複数行を 1 件として読む形」を使う
- **利用者識別子は索引にだけ足し、鍵の中身には混ぜない**（Q15）—— 誤った値を後から直せる
- **本人が消した記録は、同じ内容が別の識別子で届いても入らない**（Q19）。
  取り込まなかった 1 件は**受理として返る**ので、収集側は未送信から取り除いてよい

## 冪等キー

サーバが `logical_source` + `event_time` + `raw` から **SHA-256** で作る。
**`raw` は受け取った文字列そのものを混ぜる**（design D16）—— 構造として解釈し直すと、
保存する値と鍵の入力がずれる。同じ内容でも表記が違えば別の鍵になるので、
**収集側は 1 件を同じ形で直列化し続けなければならない**（再送のたびに形を変えると重複が入る）。
**収集側が採番した `id` は混ぜない** —— 混ぜると再送のたびに別物になり、重複が入る（FR-22）。

各項目は長さを前置してから混ぜる（`("ab","c")` と `("a","bc")` が同じ鍵にならないように）。

> **`DefaultHasher` から差し替えた**（design D1）。std は版をまたぐ出力の安定性を保証しておらず、
> **コンパイラを上げた日に同じ原文が別の鍵になり、全件が重複として二重に入る**。
> 鍵の算出は**サーバ側だけ**が行う。収集側は鍵を作らない。

同じ 1 件を 2 回送ると、2 回目は `"duplicate": true` が返り行は増えない。
**これを `tools/smoke.sh` の手順 5 と 13 が毎回確かめる。**

## 送る間隔

**5 分間隔で、その時点の未送信をまとめて送る**（design D9）。
60 秒ごとに 1 件ずつ HTTP を叩くと電池と通信量を最も消費するのに対し、
NFR-1 の上限は 1 時間あり余裕がある。間隔は可逆な決定なので、実測してから調整する。

### 束の切り方と本文の上限（CH34）

- **1 回に送る束は、200 件まで、かつ本文が 1,048,576 バイト（1 MiB）以下。** 測るのは実際に送る本文（JSON の配列）の **UTF-8 のバイト数**で、文字数ではない（多バイトの文字は 1 文字で複数バイト）。
  先頭から詰め、次の 1 件で超えるところで切る。残りは次の契機に回る。
- **取り込み口（`POST /ingest`）の本文の上限は 2,097,152 バイト（2 MiB）。** 超えると `413` を返す。ちょうどは通り、+1 バイトで `413`。
  束の上限（1,048,576）と取り込み口の上限（2,097,152）は、共有の材料 `docs/contracts/ingest-limits.json`（`batch_body_limit_bytes` / `ingest_body_limit_bytes`）が正本で、
  サーバ・PC・携帯の値がこれと同じであることを試験が確かめる。値を変えるときはこのファイルを先に直す。
- **`413` を受けたときの扱い:**
  - 何も取り除かない（受理された分だけを取り除く規則は変わらない）。**2 件以上の束が断られたら、次の契機で、束を件数・バイト数とも半分以下にして送る**
    （半分の規則は応答が来た次の 1 回だけに当て、網の失敗では消さない）。2 件以上の束は、断られた束と同じ束を続けて送らない。
    ただし、その束の**先頭の 1 件だけで断られた束の半分を超えるときは、その 1 件だけを送る**（飛ばすと半分に収まる行が無いときに半分の規則が解けない）。
  - **2 件以上の束**が断られたら、以後その送り手の束のバイトの上限を「断られた本文の半分」（1,048,576 を超えず、**65,536 バイト（64 KiB）を下回らない**）に下げ、**起動し直すまで戻さない**（中継が小さな上限を持つ場合に毎回断られ直さないため）。1 件だけの束の `413` では上限を下げず、半分の規則も当てない。
  - **1 件だけの束の `413`:** 同じ 1 件が**続けて 3 回** `413` で断られたら、本文の大きさに依らず送らない印（`too_large`。断られた分を飛ばす `skipped` とは別の集合）を付け、未送信に残したまま後ろの行を流す。
    3 回に届くまでは印を付けず、次の契機も同じ 1 件だけを送る（その間に 2 件以上の束を挟まない）。`413` の数は印が付くか受理されるまで通算で数え、
    `413` 以外の応答では 0 に戻さず、応答が来なかった回（網の失敗・時間切れ）では数を変えない。1 件ごとの結果で断られたら今どおり飛ばし、数は消す。
  - **1 件で上限（2,097,152 バイト）を超える行**は、1 回も送らずに送らない印を付ける。
  - **`413` の側の印は 24 時間ごとに 1 件だけで送り直す。** 印を付けてから 24 時間経った行は、次の契機でその 1 件だけの束で送る（その契機の要求はそれだけ）。
    受理されたら未送信から取り除く。`413` か、受理以外の応答なら、印を残して 24 時間を数え直す。応答が来なければ印を残し、次の契機でもう一度その 1 件だけを送る。
    **上限を超える側の印は送り直さない**（送れば必ず `413` になる）。
  - 送らない印と `413` の数と印を付けた時刻はメモリだけに持つ（数は起動し直すと 0 から数える）。起動し直すと 1 件だけの束で断られた行は再び送られ、ほかの行と同じ束に詰められて再び `413` になると、上の規則で束の上限が下がる（起動し直すまで）。
  - **PC** は何も捨てず・切り詰めず・別のファイルへ移さず、送れない行を残し続ける。件数はログと、新しい行が出たときの 1 回の通知で知らせる。
  - **携帯**は送れない行を「送れない記録の台帳」に載せ、未送信に残す。起動し直しても台帳は守られ、**積んでからの日数（90 日）では捨てない**。
    端末の空きを守る規則（2 GB の側）だけが掛かる。件数は常駐の通知とログに出る。
- 行の形・送信の封筒・送信契約の版は変わらない（`/contract` の応答も同じ）。

## 守ること

- **登録簿に無い `logical_source` は断られる**（`error: "unknown_source"`）。ソースを増やす操作は
  「登録簿へ 1 行 INSERT」だけで、API のコードは変えない（FR-61）
- **水平精度でふるい落とさない**（design D11）。捨てた記録は後から復元できない。
  閾値を設けるなら読む側（ST16 / ST25）の仕事
- **バッファから捨てたときは、捨てた期間と件数を稼働記録に残す**（FR-9 / FR-33）。
  残さないと「データが無い」の意味が後から区別できなくなる
- **私的データをログに出さない**（製造準備 A-2）。出すのは件数・ソース名・所要時間・エラーの種別だけ

## C-01（`c01-app-usage`）が送る `payload` の形（ST06 / design D2）

**利用状況のイベント 1 件につき記録を 1 件送る。** 下表の順に直列化する。
`package` / `class` と種別固有の欄は取得元が値を返したときだけ置き、`null` は置かない。
`event_type` と `event_time` は省略しない。`app_label` は取得時点に表示名を引けたときだけ
`payload` の末尾に置き、取得元の原文である `raw` には置かない。

| 欄 | 型 | 省略の規則 |
|---|---|---|
| `package` | text | 取得元が返さなければ欄ごと省く |
| `class` | text | 取得元が返さなければ欄ごと省く |
| `event_type` | integer | 省略しない |
| `event_time` | RFC3339（UTC） | 省略しない |
| `configuration` | text | その種別で取得元が返したときだけ置く |
| `shortcut_id` | text | その種別で取得元が返したときだけ置く |
| `interaction_action` | text | その種別で取得元が返したときだけ置く |
| `interaction_category` | text | その種別で取得元が返したときだけ置く |
| `standby_bucket` | integer | その種別で取得元が返したときだけ置く |
| `app_label` | text | 表示名を引けたときだけ `payload` の末尾に置く。`raw` には置かない |

## C-01（`c01-app-usage`）が送る取りこぼし（`kind: gap`）の形（ST06 / FR-85 / design D4）

**取りに行ったが取れなかった期間は、イベントと同じ論理ソース（`c01-app-usage`）に記録 1 件として積む。**
下表の順に直列化し、**どの欄も省略しない**。`event_time` は**期間の終わり**（`end` と同じ値）——
始まりに置くと収集を始めた日より前へ落ちうる。**解析済み（`payload`）は原文と同じ**（足す欄が無い）。

**アプリの名前もパッケージの名前も入れない。** この 1 件が言えるのは「この期間の記録が無い」だけで、
そこに何があったかは誰も知らない。推測で埋めると、無かったことが「あった」として正典に入る。

| 欄 | 型 | 省略の規則 |
|---|---|---|
| `kind` | `gap` | 省略しない |
| `begin` | RFC3339（UTC） | 省略しない |
| `end` | RFC3339（UTC） | 省略しない |
| `reason` | `retention` / `clock_skew_abandoned` | 省略しない |

**`reason` は 2 つあり、混ぜない。** 扉 #14 の「データが無い」を②「動いていたが記録が無い」と
見分ける材料なので、**取りに行って無かった**のと**取りに行っていない**のは別のことを意味する:

| `reason` | いつ積むか | その期間を取得元に問い合わせたか |
|---|---|---|
| `retention` | 窓の始まりが取得元の見込みの保持（10 日）より前で、その手前は取得元に無かった | **問い合わせた**（無かった） |
| `clock_skew_abandoned` | 端末の時計と単調な経過の食い違いが 10 日を超えて解消せず、**諦めて**見込みの下限から取り直した（深掘り Q9=c / design D8） | **していない**（取得元にはまだ残っていたかもしれない） |

> **イベントの記録と分けるのは `kind` の有無だけ。** イベントの原文には `kind` が無い
> （取得元が返す欄だけで組み立てる）ので、この欄そのものが 2 種類を分ける。
> 受け手（ST14）はこの表を読んで gap を畳む。

## C-01（`c01-app-usage-rollup`）が送る `payload` の形（ST06 / design D3）

**アプリ・期間・粒度ごとの集計 1 件につき記録を 1 件送る。** 下表の順に直列化する。
`package` は取得元が値を返したときだけ置き、`null` は置かない。それ以外の取得元の欄は
省略しない。`app_label` は取得時点に表示名を引けたときだけ `payload` の末尾に置き、
取得元の原文である `raw` には置かない。

| 欄 | 型 | 省略の規則 |
|---|---|---|
| `granularity` | `daily` / `weekly` / `monthly` / `yearly` | 省略しない |
| `package` | text | 取得元が返さなければ欄ごと省く |
| `begin` | RFC3339（UTC） | 省略しない |
| `end` | RFC3339（UTC） | 省略しない |
| `last_used` | RFC3339（UTC） | 省略しない |
| `last_visible` | RFC3339（UTC） | 省略しない |
| `last_foreground_service_used` | RFC3339（UTC） | 省略しない |
| `total_foreground_ms` | integer（ミリ秒） | 省略しない |
| `total_visible_ms` | integer（ミリ秒） | 省略しない |
| `total_foreground_service_ms` | integer（ミリ秒） | 省略しない |
| `app_label` | text | 表示名を引けたときだけ `payload` の末尾に置く。`raw` には置かない |
## 位置（C-01）の記録の時刻（ST05 / design D6）

### Location.getTime() の出どころ

**確かめた結果（2026-09-29）: エミュレータでは、`getTime()` は端末の壁時計（`System.currentTimeMillis()`）から来ていた。
端末の時計を +5 分ずらすと `getTime()` も追従した。** 衛星の時計ではない（少なくともエミュレータの GNSS では）。

- 手順: API 35 の `google_apis` エミュレータ（`tools/android-emulator.sh` と同じ AVD）で `auto_time` を切り、計測テスト（使い捨て・commit しない）が
  `FusedLocationProviderClient.requestLocationUpdates`（`HIGH_ACCURACY`・1 秒）と `LocationManager` の `gps` を同時に購読。
  ホストから `adb emu geo fix` を 1 秒ごとに送り、テストが `UiAutomation.executeShellCommand("cmd alarm set-time <ms>")` で
  壁時計を +5 分ずらして 15 秒後に戻す。各 fix で `getTime()`・`currentTimeMillis()`・`getElapsedRealtimeNanos()` と `elapsedRealtimeNanos()` を並べた
- 結果: ずらす前も後も `getTime() - currentTimeMillis()` は −1〜−18 ms（受け取りまでの遅れ）で、+5 分（300000 ms）のずれは現れなかった。
  `getElapsedRealtimeNanos()` は端末の起動からの経過時間として単調に進み、時計を変えても影響を受けなかった。
  fused の `getTime()` は `gps` の `getTime()` と同じ値だった（fused は GNSS の値を素通しにしていた）
- **限界**: エミュレータの GNSS HAL は端末の壁時計で時刻を刻むので、**実機の衛星の時刻を持つ GNSS（時計が狂っていても正しい時刻を返す）で
  同じかは、この手順では確かめられていない**。実機では `getTime()` が衛星の時刻になりうる。
  だから `event_time` は補正せず（C4）、`received_device_time` / `fix_elapsed_ns` / `received_elapsed_ms` を並べて残す（D6）。
  **結果がどちらでも spec と以降の Task は変わらない**

### 位置の記録に足した 4 欄（ST05 / design D6 / Q2）

`raw`（文字列）と `payload`（解析済み）の**両方**に載る。`schema_version` は 1 のまま。

| 欄 | 型 | 中身 |
|---|---|---|
| `received_device_time` | RFC3339（ミリ秒まで・UTC） | 測位の結果を**受け取ったときの端末の壁時計**（`DeviceClock.wallMs()`） |
| `fix_elapsed_ns` | integer | 測位の結果が持つ起動からの経過時間（`Location.getElapsedRealtimeNanos()`、ナノ秒） |
| `received_elapsed_ms` | integer | 受け取ったときの起動からの経過時間（`DeviceClock.monoMs()`、ミリ秒） |
| `boot_count` | integer または `null` | 起動の識別（`Settings.Global.BOOT_COUNT`）。**取れない端末では `null`** |

- **この 4 欄を足す前に積んだ記録には無い。** 読む側は欄の有無を許す（未送信に積まれた記録は積んだときの文字列のまま送られる）
- **出来事時刻の意味は変わらない。** `event_time` と `device_time` は今までどおり `Location.getTime()` で、補正しない（C4）
- `fix_elapsed_ns` と `received_elapsed_ms` を並べると測位から受け取りまでの遅れが引け、`received_device_time` から測位の時点の端末の壁時計を戻せる

## 端末の時計のずれ（`c01-clock`）が送る `payload` の形（ST05 / design D5）

**端末が 1 時間ごと・起動時・時計の変更のときに 1 件ずつ送る。** 論理ソースは位置の記録（`c01-location`）と別。
`origin = collected`、`schema_version = 1`。原文（`raw`）は `payload` と同じ JSON を直列化した**文字列**（位置と同じ）。

```json
{
  "kind": "clock-skew",
  "trigger": "hourly",
  "available": true,
  "device_time": "2026-09-29T01:00:00.123Z",
  "elapsed_ms": 123456789,
  "boot_count": 42,
  "references": [
    {"source": "network",  "time": "2026-09-29T00:55:00.100Z", "skew_ms": 300023, "mono_before_ms": 123456780, "mono_after_ms": 123456781},
    {"source": "s01-date", "time": "2026-09-29T00:51:00.000Z", "skew_ms": 300456, "mono_before_ms": 123200000, "mono_after_ms": 123200310,
     "raw": "Tue, 29 Sep 2026 00:51:00 GMT"}
  ],
  "unavailable": [{"source": "gnss", "reason": "not_available"}]
}
```

| 欄 | 型 | 中身 |
|---|---|---|
| `kind` | string | 常に `clock-skew` |
| `trigger` | string | 測った契機（`hourly` / `startup` / `clock_changed`） |
| `available` | boolean | `references` が 1 件以上か。**1 つも取れなかった記録も 1 件残る**（`references: []`） |
| `device_time` | RFC3339（ミリ秒まで・UTC・`Z`） | 測ったときの端末の壁時計。**出来事時刻（`event_time`）と同じ値**で、補正しない |
| `elapsed_ms` | integer | 測ったときの起動からの経過時間（`elapsedRealtime`） |
| `boot_count` | integer または `null` | 起動の識別。**取れない端末では `null`**（そのときは `elapsed_ms` が戻ったことで起動を知る） |
| `references[]` | array | 取れた基準。各要素は `source`・`time`（基準の時刻）・`skew_ms`・`mono_before_ms`・`mono_after_ms`（読む直前と直後の `elapsedRealtime`）。`s01-date` は `raw`（`Date` 見出しそのまま）と `host`（基準にした宛先の `host:port`）も持つ |
| `unavailable[]` | array | 取れなかった基準。各要素は `source` と `reason`。`s01-date` が `unreadable` のときだけ `raw`（`Date` 見出しの原文）と `host` も持つ |

- **出どころ（`source`）は 3 種**: `network`（`SystemClock.currentNetworkTimeClock()`、API 33 以上）/ `gnss`（`SystemClock.currentGnssTimeClock()`、API 29 以上）/
  `s01-date`（送信がすでに受け取った応答の `Date` 見出し）。**3 つのそれぞれが `references` と `unavailable` のどちらかに 1 回ずつ**出る
- **理由（`reason`）の値**: `unsupported`（OS の版がその基準の口を持たない）/ `not_available`（いま取れない）/
  `no_response_since_last`（前回の測定より後に S-01 から応答を受け取っていない）/
  `clock_changed_since`（時計の変更より後に応答を受け取っていない）/ `unreadable`（`Date` 見出しが無い・読めない）/
  `error:<例外の型名>`（読み取りの失敗。値は出さず種別だけ）
- **差（`skew_ms`）の符号**: `端末の壁時計 − 基準の時刻`。**端末が進んでいれば正、遅れていれば負**
- **差に使う壁時計は、その基準を読む直前と直後の間で読む。** `network` / `gnss` は読んだ直後、`s01-date` は応答を読み終えた直後。
  測定の先頭で読んだ壁時計を使い回さない（測定の途中で時計が動いても差に混ざらない）。`device_time` とは別の読み
- **`s01-date` の差は 0〜+999 ms 大きく出る。** HTTP の `Date` は秒で切り捨てなので、基準の時刻が実際より最大 999 ms 手前になる（PC の測定と同じ偏り）
- **測定のために通信を起こさない。** 外部の時刻サーバにも問い合わせない。`s01-date` は送信が受け取った応答の見出しを読むだけ
- **生存信号（`heartbeat`）は送らない。** 測定記録の送信は記録だけで、測定のための生存信号の経路を足さない
- **私的なものをログに出さない。** 時刻の値・差・原文は出さず、件数・種別・`available` だけ

## C-01（`c01-health-permission`）が送る `payload` の形（ST11 / design D2）

**端末が健康データの権限の状態を観て、前に記録した状態から変わったときだけ 1 件送る。** 論理ソースは `c01-health-permission`（位置・時計とは別）。
`origin = collected`、`schema_version = 1`、`external_id` なし（登録簿の `external_id_kind = 'none'`）。
原文（`raw`）は `payload` と同じ JSON を直列化した**文字列**（時計と同じ）。**種類（FR-102）は「稼働状況」**
（登録簿にはまだ種類の列が無い。列を作る Story がこのソースを「稼働状況」で入れる）。

```json
{
  "kind": "health-permission",
  "trigger": "request_result",
  "device_time": "2026-10-24T01:00:00.123Z",
  "elapsed_ms": 123456789,
  "boot_count": 42,
  "availability": "available",
  "features": {"history": true, "background": true},
  "granted": {"sleep": true, "heart_rate": true, "steps": true, "exercise": true, "history": true, "background": false},
  "auto_requested": true
}
```

| 欄 | 型 | 中身 |
|---|---|---|
| `kind` | string | 常に `health-permission` |
| `trigger` | string | どこで観たか: `app_open`（アプリを開いた）/ `request_result`（権限の画面の結果が返った）/ `periodic`（収集の 6 時間ごとの見直し） |
| `device_time` | RFC3339（ミリ秒まで・UTC・`Z`） | 観たときの端末の壁時計。**出来事時刻（`event_time`）と同じ値**で、補正しない |
| `elapsed_ms` | integer | 観たときの起動からの経過時間（`elapsedRealtime`） |
| `boot_count` | integer または `null` | 起動の識別。取れない端末では `null` |
| `availability` | string | `available` / `not_installed` / `update_required` / `unreadable`（読む口が失敗した。`error` に例外の型名だけ） |
| `features` | object | `history`・`background`（boolean）: 履歴・背景の読み取りに端末が対応しているか。`availability` が `available` でないときは両方 `false` |
| `granted` | object | `sleep`・`heart_rate`・`steps`・`exercise`・`history`・`background`（boolean）: 権限ごとの許可。`available` でないときは全部 `false` |
| `auto_requested` | boolean | 健康データの権限を自動で求めたことがあるか。**断ったことは `granted` との組で読む**（求めた・許されていない） |

- **状態が変わったときだけ送る。** 変わったかは `availability`・`features`・`granted`・`auto_requested` だけで判定する。初めて観たとき（入れ直した後を含む）は必ず 1 件
- **判定に時刻を使わない。** `trigger`・`device_time`・`elapsed_ms`・`boot_count` は使わない。時計が戻っても進んでも、変わっていなければ 1 件にしない
- **生存信号（`heartbeat`）は送らない。** 状態が変わらない限り何も届かないのが正常で、何日届かなくても途切れの知らせは出ない（登録簿の `outage_target = false`）。稼働状況の格子にも出ない
- **健康データそのものは読まない・送らない。** 送るのは権限の状態と端末の対応の有無だけ
- **私的なものをログに出さない。** 出すのは種別（`health_permission_recorded`）・`trigger`・`availability` だけ

## C-02（`c02-window`）が送る `payload` の形（ST07 / design D1）

**PC の前景から生まれた 1 件は、種類ごとに次の項目を持つ。**
`raw` は**収集側が組んだ JSON をそのまま文字列で**送り、`payload` は同じ中身の解析済み
（`crates/collector-windows/src/contract.rs` の `WindowPayload` が唯一の情報源）。

| 欄 | 型 | どの種類が持つか |
|---|---|---|
| `kind` | `foreground` / `idle` / `powered-off` / `excluded` / `clock-skew` | 全部 |
| `at` | RFC3339（**ミリ秒・UTC**）。`event_time` と同じ値 | 全部 |
| `app_name` | text（アプリの表示名） | `foreground` |
| `exe_path` | text（実行ファイルのパス） | `foreground` |
| `process_name` | text | `foreground` |
| `title` | text（ウィンドウ題名） | `foreground` |
| `url` | text（**アドレスバーに見えている文字列そのまま**） | `foreground`（前景がブラウザのときだけ） |
| `url_unavailable` | `true`（**ブラウザだがアドレスバーが読めなかった**。読めた記録では省く） | `foreground` |
| `range_end` | RFC3339（範囲の終わり） | `idle`（出た側）/ `powered-off` / `excluded` |
| `idle_ms` | integer（**最後の入力からの経過時間**。出た側は区間の長さ） | `idle` |
| `transition` | `enter` / `leave` | `idle` |
| `reason` | `idle` / `locked` / `suspended` | `idle` |
| `ended_by` | `superseded` / `restart` / `unreadable`（**入力の再開以外で閉じた区間**。普通は省く） | `idle`（出た側） |
| `mono_gap_ms` | integer（見回りが飛んだ間に**単調時計**が進んだ長さ） | `idle`（`suspended`） |
| `excluded_count` | integer（**除外した変化の件数**。対象を前景にしたこと自体を 1 回と数える） | `excluded` |
| `boot_at` | RFC3339（**OS が最後に起動した時刻**。区間の始まりより後なら PC は本当に止まっていた。`clock-skew` では**起動の識別**） | `powered-off` / `clock-skew` |
| `clean_stop` | `true`（前回の収集が自分で止まった。電源断・強制終了では省かれる） | `powered-off` |
| `skew_ms` | integer（基準時刻との差。正なら PC の時計が進んでいる。HTTP の日付は秒で切り捨てなので 0〜+999 ms に偏る） | `clock-skew`（**`s01-date` が取れたときだけ。取れなかった記録では無い**） |
| `skew_reference` | text（基準の出どころ = 取り込み口の `host:port`。ループバックなら自分の時計と比べている） | `clock-skew`（**`s01-date` が取れたときだけ。取れなかった記録では無い**） |
| `clock_trigger` | `hourly` / `start` / `jump` / `retry`（測った契機。`jump` は壁時計の飛び・戻り、`retry` は取れなかった契機の測り直しで取れた記録） | `clock-skew` |
| `clock_available` | boolean（`clock_references` が 1 件以上か。**1 つも取れなかった記録も 1 件残る**） | `clock-skew` |
| `uptime_ms` | integer（測ったときの起動からの経過時間。`boot_at` と組で起動をまたいだ比較に使う。本番の刻みは秒） | `clock-skew` |
| `clock_references` | array（取れた基準。要素は下記） | `clock-skew` |
| `clock_unavailable` | array（取れなかった基準。要素は `source`・`reason`・`raw?`） | `clock-skew` |

**`clock_references[]` の要素**: `source`・`mono_before_ms` / `mono_after_ms`（その基準を読む直前と直後の `uptime_ms`。**読み取り時間の上限**の幅）は必ず持つ。
`s01-date` は `time`・`skew_ms`・`host`（取り込み口の `host:port`）。`windows-time-sync` は `raw`（`w32tm /query /status /verbose` の出力。
cp932 のバイト列なので、**ASCII 以外のバイトと `\` は `\xNN`** に直して持つ）・`last_sync`（最後に正常に同期した時刻。表示のまま）・
`sync_source`・`os_offset_ms`（位相のずれ）・`sync_via`（どこから読んだか: `w32tm` / `eventlog`）。状態なので `windows-time-sync` は `skew_ms` を持たない。
**W32Time が止まっていた**（`w32tm` が `0x80070426`）ときは System のイベントログの Time-Service の同期の記録（Event 35 / 37）の最新 1 件から読み、
`sync_via: eventlog`・`last_sync` は**UTC の RFC 3339**（イベントの `TimeCreated`）・`sync_source` はイベントの `TimeSource`・`raw` はイベントの XML・`os_offset_ms` は無い。
記録が無い・読めないときは `clock_unavailable` に `service_stopped`。

- **出どころは 2 つ**（`s01-date` = 取り込み口の応答の日付 / `windows-time-sync` = Windows の時刻同期の状態）。
  **2 つのそれぞれが `clock_references` と `clock_unavailable` のどちらかに 1 回ずつ**出る。
  `reason` は `timeout` / `unreachable`（`s01-date`）・`spawn_failed` / `service_stopped`（Windows Time サービスが止まっていた。`w32tm` の終了コード `0x80070426`）/ `exit:<code>` / `timeout`（`windows-time-sync`）・
  `unparsed`（出力から項目を 1 つも読めなかった。`raw` を持つ）・`worker_failed`（読み取りのスレッドが結果を返さなかった）
- **取れなかった記録は 1 時間の契機ごとに 1 件まで**。測り直し（60 秒ごと）では増やさず、取れたら `retry` の記録を 1 件残す

> **`at` を原文にも入れる理由**: 冪等キーは `logical_source` + `event_time` + `raw` から
> 作られる。本文を持たない記録（`excluded`）の原文が全部同じ文字列だと、
> **同じ秒の 2 件が 1 件に畳まれて除外の件数が黙って減る**。
>
> **項目の並びと省略の規則まで契約**（`payload_shape_is_pinned` が 1 文字単位で固定）。
> 形を後から変えると、**同じ 1 件が別の鍵になって二重に入る**。
>
> **`excluded` は本文を 1 つも持たない**（FR-83 / 深掘り Q5）。除外の判定は
> **送る前**に行う —— 送ってから消すと、消す前にバックアップ（FR-66 / FR-68）へ入る。
>
> **感度の欄は無い**（深掘り Q3）。収集した記録の既定（`sensitivity = 1` =
> 外部 AI に出してよい）に委ねる。**収集側が厳しい側を付けない。**
>
> ★ 2026-10-11 注記（2026-10-11 の整合の確認）。4 段階の感度は要件から外れた（PERM-2★）。衛星に何を出すかは
> 衛星 × 種類の承認（PERM-11）と、本人が記録ごとに付ける「出さない」の印（PERM-2 / PERM-15）で決まる。
> **この既定の値（`sensitivity = 1`）は「出さない」の印ではない** —— 種類ごとの既定を写しただけで、
> 既にある記録はすべて印なしとして始める（PERM-2★）。収集側が欄を持たないことは変わらない。

PC 側の `blockers` は **`foreground`（前景が読めない）/ `uiautomation`（URL の経路が
応答しない）/ `idle`（最後の入力からの経過時間が読めない）** の 3 つ（design D4）。
**信号を出す瞬間ではなく、前回の信号からの区間に一度でも欠けたもの**を挙げる。
端末側の `permission` / `sensor` / `network` とは別の語彙。

ブラウザ履歴のソース（`c02-browser-history`）の生存信号の `blockers` は、ウィンドウの 3 つと混ぜない別の語彙（ST08 design D12）:
**`history-none-found`（履歴が 1 つも見つからない）/ `history-unreadable:<browser>:<profile_dir>`（そのプロファイルの履歴を読めない）/
`history-not-queued`（読めたが、送る準備 —— 除外の登録を読む・未送信に積む・手元の帳面に書く —— を終えられなかった。ST08 deep.md 第 5 回 Q10）/
`history-sent-version-unreadable`（送った版の最大値のファイルがあるのに読めず、上書きせずに退避した。時計が戻った後の更新を取りこぼしうる。
ST08 deep.md 第 8 回 Q13）**。どれを載せた信号も `capturable=false`（`history-sent-version-unreadable` は ST08 design D17（仮））。
**種別だけを載せ、URL もパスも載せない**（FR-13 ★ 2026-10-05）。区間に読みが無ければ開けるかを確かめ、その結果と直近の取得
（前の起動のものを含む）が送る準備を終えられたかで決める（docs/audit/2026-10-12-consistency.md K1）。

> **C-02 は 400 の本文も読む**（`ureq` の既定は 400 で本文を捨てる）。
> 1 件ごとの結果の件数が送った件数と合わない応答では、**何も取り除かない**。

## C-02（`c02-browser-history`）が送る `payload` の形（ST08 / design D4 / D5 / D6 / D15）

`kind` は `visit`（訪問 1 件）/ `vanished`（消えた訪問のまとまり）/ `excluded`（除外した数）/ `profiles`（ディレクトリ名と表示名の対応）の 4 つ。
どれも `at`（出来事の時刻。UTC・**マイクロ秒**。`event_time` と同じ値）、`browser`（`chrome` / `edge` / `brave` / `vivaldi` / `opera` / `firefox`）、
`family`（`chromium` / `firefox`）、`tz_basis: "collected-at"` を持つ。`visit` / `vanished` / `excluded` は `profile_dir`（ディレクトリ名。
**表示名は載せない** —— 改名で全訪問が「内容が変わった」にならないため）も持つ。

`visit` はさらに `visit_id` / `visit_time_raw`（DB の値そのまま）・`url` / `title`（DB の文字列そのまま。題名が NULL なら欄を省く）・
`transition` / `transition_core`・`from_visit` / `opener_visit`（0 は省く）を持ち、Chromium だけ `visit_duration_us` / `is_known_to_sync`、
他の端末から同期で入った訪問だけ `originator_cache_guid` / `originator_visit_id` を持つ。
**URL の行が見つからない訪問は `url` と `title` を省く**（時刻・遷移・滞在時間は持つ。捨てない —— ST08 deep.md 第 4 回 Q8）。
`tz_id` / `tz_offset_min` は**その内容を読んだ取得のときの PC のもの**で、`tz_basis` がそれを示す。

`external_id` は `v1:<kind>:<sha256 の 16 進 64 桁>`。`visit` は `family` / `browser` / `profile_dir` / `visit_id` / `visit_time_raw` / `url` の組を
区切り `\x1f` で繋いだ全体のハッシュ（URL の無い訪問は `url` を組から省く）で、**識別子から URL・訪問時刻・プロファイルを読めない**（本文を消しても識別子は残るため）。
`vanished` / `excluded` / `profiles` は中身（整列した識別子・対応表）から決まり、取得の時刻と `device_id` を入れない
（やり直しで同じ事実が 2 件にならず、設定の打ち直しで読み直した 90 日ぶんが二重にならない）。

履歴は**その内容を読んだ時刻。ただし、その訪問について前に送った版より前にしない（前の版 + 1 マイクロ秒）**を `source_updated_at` に置く
（ST08 deep.md 第 6 回 Q11 / design D15。帳面を作り直した後も、収集アプリが持つ送った版の最大値より前にしない —— design D16（仮））。
**例外**: 前に送った版の記録（送った版の最大値と帳面）がどちらも失われた（無い・読めない）後は前に送った版を持たないので、
前に届いた版より前になりうる（取り込み口はその到着を古いとして捨てる）。収集アプリの保存場所（`state_dir`）ごと消えた・入れ直した場合を含む
（ST08 deep.md 第 7 回 Q12 / 第 8 回 Q13）。
履歴 DB は更新時刻を持たないので収集側が版を決め、未送信の再送で古い題名の到着が新しい題名を書き戻すのを防ぐ（持たないと取り込み口は「届いた順」で当てる）。
**読んだ時刻そのものではない** —— PC の時計が戻った後は読んだ時刻より先の値になる（戻った後の題名・滞在時間の更新を古い到着として捨てさせないため）。
読む側は、この値を「いつ読んだか」として使わない（届いた時刻は `ingest_time`）。

## C-01（`c01-photo` / `c01-screenshot` / `c01-image` / `c01-video`）が送る写真・画像・動画の記録と原本（ST09 / design D3 / D4 / D5 / D10 / D11）

**論理ソースは保存先のフォルダで決める**（design D3（仮））: 動画は `c01-video`、`DCIM/Screenshots/` と `Pictures/Screenshots/` は `c01-screenshot`、
`DCIM/` の下は `c01-photo`、それ以外の画像は `c01-image`。最初に決めたもので固定する（フォルダを動かしても記録は動かさない）。

### `payload`（`/ingest`）

`kind` は `media`（写真・画像・動画）か `vanished`（端末から消えた事実）。`kind = media` の欄（名前は書き出しの分類が読む `lat` / `lon` / `duration_ms` に合わせてある）:

| 欄 | 何を |
|---|---|
| `kind` | `media` |
| `sha256` | ファイル全体のバイトの SHA-256（16 進の小文字）。**外部識別子もこれ**（`external_id_kind = record`） |
| `media_id` / `volume` | 端末の一覧の項目の番号と置き場の名前 |
| `previous_sha256` | 同じ項目の番号で中身が変わったとき、変わる前のハッシュ（Q7）。無ければ欄を持たない |
| `taken_at_exif` / `offset_exif` | EXIF の `DateTimeOriginal` と `OffsetTimeOriginal`（動画は入れ物の作成時刻）。文字列のまま |
| `date_taken_store` / `date_added` | 端末の一覧の `DATE_TAKEN` と `DATE_ADDED`（端末に保存された時刻）。前者は持つが出来事の時刻には採らない |
| `time_basis` | `taken`（撮影時刻を採った）か `stored`（保存された時刻を採った）。Q14 |
| `tz_basis` | `exif`（メタのずれ）か `device`（読んだ時点の端末の地域を当てた）。C7 |
| `lat` / `lon` | 写真・動画自身のメタの位置だけ（C6）。無ければ欄を持たない |
| `make` / `model` / `width` / `height` / `mime` / `size_bytes` | あれば |
| `duration_ms` | 動画の長さ |
| `relative_path` / `display_name` | 保存先のフォルダと元のファイル名（D-02 の名前に使う） |

- **出来事の時刻（`event_time`）**は撮影時刻 = `taken_at_exif` を `offset_exif`（無ければ端末の地域）で読んだもの。
  撮影時刻が無い・`2000-01-02T00:00:00Z` より前・`date_added` より 24 時間以上後なら `date_added` を採り `time_basis = stored`（Q14）。
- **原文（`raw`）**は `{"store": {<一覧の行の全部の列>}, "exif": {<タグ名>: <文字列>}, "omitted": [<落としたタグ名>]}` の JSON の文字列。
  動画は `exif` の代わりに `container`（入れ物のメタの全部のキー）。縮小画像と、256 バイトを超える UNDEFINED / BYTE のタグ（`MakerNote` など）は値を入れず `omitted` に名前を挙げる。
  文字のタグは長さで切らない。
- **更新**: 同じハッシュの項目で、一覧の行か原文が送ったものから変わったら、同じ外部識別子で原文を送り直す（前の版は履歴に残る）。`source_updated_at` は載せない。
- **消えた事実**（`kind = vanished`）: 端末の一覧から項目が消えたことを 1 件の記録にする。外部識別子は `vanished:<sha256>:<volume>:<media_id>`。元の記録は変えない。
- 位置の権限（`ACCESS_MEDIA_LOCATION`）が無い間は、写真・画像・動画のファイルを開かない（Q15）。権限が戻るまで待つ（記録を作らない）。

### 画像と動画の原本の受け口（D-02。design D10。動画は CH30 から）

写真・画像・動画の原本を、記録が受理された後に端末が**端末のファイルから読んで**送る（端末に写しを作らない。Q4。動画は CH30 から）。
資格情報は `/ingest` と同じ。`user_id` はクエリで渡す。

| 要求 | 何をする | 応答 |
|---|---|---|
| `PUT /media/originals/{sha256}?user_id=<uuid>` | 本文は原本のバイトのまま。この経路だけ本文の上限は **1 GiB**（ほかの経路の 2 MB は変えない） | 下の表 |
| `HEAD /media/originals/{sha256}?user_id=<uuid>[&size_bytes=<n>]` | 受け取りの行があり、置いたファイルが残っているかの問い合わせ（本文を受けない）。`size_bytes` は送ろうとしている本文の大きさ（端末の一覧の値。CH30 の収集アプリは付ける） | 行があり、並びの名前に受け取った大きさのファイルがあれば（空きに依らず）`200`、どちらかが無ければ `404`（本人が D-02 から動かした・消した原本は、送り直すと置き直す）。404 になる場面で原本の置き場のドライブの空きから `size_bytes`（無ければ 0）を引いた残りが下限（10 GiB）を割っていれば `503` `storage_low`（断っている間に、入らない動画を読んでから `PUT` で断られない） |

`PUT` の応答（本文は `{"error": "<語>"}`。成功は `{"status": "stored"}` / `{"status": "already"}`）:

| 状態 | `error` | いつ | 端末の扱い |
|---|---|---|---|
| `201` | — | 置いて、受け取りの行を積んだ | 送り待ちの行を消す |
| `200` | — | 受け取りの行がすでにあり、置いたファイルも残っている | 同上 |
| `400` | `malformed` / `interrupted` | ハッシュや `user_id` の形が不正 / 本文が途中で切れた | 試し直す |
| `409` | `record_missing` | 記録がまだ無い（原本が記録より先に届いた） | 試し直す。記録が端末の未送信に無いまま最初の `409` から 7 日続くと、原本の欠け `record_missing` |
| `413` | `too_large` | 1 GiB を超えた | 原本の欠け `too_large` |
| `426` | `contract_unsupported` | 見出し `Ashiato-Contract-Version` が S-01 の版より大きいか読めない（`HEAD` は本文なしの `426` だけ） | 送らずに残す。`409` と違い欠けにしない。更新を待つ |
| `422` | `hash_mismatch` | 本文のハッシュが指したものと違う（送っている間に端末のファイルが変わった） | 試し直す（次の回の 1 回目の読みで `changed` と分かる） |
| `422` | `video_not_accepted` | **動画を受け取らない前のサーバだけ**が返す（CH30 以降のサーバは動画も置くので返さない） | 新しい端末は行を消さず欠けにもせず、24 時間は動画の行を飛ばして画像だけを送る（待ちは実行中だけ持つ。design D13（仮））。新しい端末は動画の本文の前に `GET /media/storage` を打ち、404（前のサーバ）なら本文を送らずに同じく待つので、この 422 は問い合わせが届かなかったときだけ受ける |
| `422` | `name_refused` | 置く名前を決められない（置き場の外を指す・名前に区切りが残る・どの名前も別の中身が取っている） | 欠けにせず行を残して試し直す。ほかの原本の送りは止めない |
| `503` | `storage_low` | 原本の置き場のドライブの空きが下限（10 GiB）を割った（空きから本文の大きさを引いた残りで見る）。本文を読む前に断る。`HEAD` も同じ | 行を残して試し直す（1 分から倍、上限 1 時間）。欠けにせず、何日続いても印を消さない。記録・生存信号・欠け・破棄の報告は断らない |
| `503` | `storage_unavailable` | D-02 に書けない（置き場が無い・設定も既定も決められない・ディスクが一杯・権限が無い） | 試し直す（1 分から倍、上限 1 時間） |

**止めていた時間の写真・動画の原本**（記録を入れなかったもの）には、`HEAD` も `PUT` も `200` を返す（`PUT` の本文は読まず、何も置かない）。
「もう送らなくてよい」の意味で、受け取ったという意味ではない。欠けの報告（`POST /media/missing`）も受けたことにして残さない。

置いたファイルは `<置き場>/<YYYY>/<MM>/<YYYYMMDD-HHMMSS>_<名前>`（時刻は記録の出来事の時刻を記録の地域で読んだもの。名前は `display_name` を整えたもの。
同じ名前で中身が違えば `<stem>_<sha256 の頭 8 文字><ext>`、それも取られていれば `<stem>_<sha256 の全部><ext>`。名前は 120 文字・170 バイトに収める）。
フォルダは持ち主だけが入れる（Unix は 0700）、ファイルは持ち主だけが読める（0600）。受け取りの行（`core.media_original`）はファイルの場所を持たない。

### 原本の欠け（`POST /media/missing`。design D11）

送る前に原本を失った事実を、記録とは別の受け口で報告する。`/drops` と同じ形（複数件をまとめて受け、1 件ごとの結果を `id` / `duplicate` / `accepted` / `error` の配列で返す）。

| 欄 | 何を |
|---|---|
| `id` | 収集側で採番。冪等キー |
| `user_id` / `device_id` | 利用者と端末 |
| `logical_source` | 原本を持つソース（`c01-photo` / `c01-screenshot` / `c01-image` / `c01-video`）。1 GiB を超える動画は `too_large` の欠けになる |
| `sha256` | 原本の内容ハッシュ |
| `reason` | `vanished`（端末から消えた）/ `changed`（送る前に中身が変わった）/ `unreadable`（開けない）/ `too_large`（受け口が 413）/ `record_dropped`（端末の空きが足りずに記録が捨てられた）/ `record_rejected`（記録が恒久的に断られた）/ `record_missing`（記録が端末の未送信に無いまま 7 日届かなかった） |
| `noticed_at` | 端末が欠けに気づいた時刻 |
| `client_version` | 任意。欠けを作った収集アプリの組み立ての印（ST49。形は検査しない・空は不明）。API の合言葉のときだけ `collector_version` に入り、冪等の判定には使わない。S-01 の版は S-01 が入れる |

位置・ファイル名は載せない。端末は断られても取り除かず、**生存信号・破棄の報告と同じく、空きが足りないときの破棄で捨てない**（R6）。
断りの理由は `malformed` / `unknown_source` / `invalid_sha256` / `invalid_reason` / `missing_device` / `id_reused`。

### 生存信号の語彙（メディアの 4 つのソース。design D6 / D7）

メディアの `blockers` は C-01 の `permission` / `sensor` / `network` と混ぜない別の語（サーバは語彙を検査しない）:

| 語 | いつ |
|---|---|
| `permission` | 写真と動画へのアクセスが無い |
| `media_location` | `ACCESS_MEDIA_LOCATION` が無い（Q15） |
| `partial` | 「選んだ写真だけ」（C12） |
| `stage_read` / `stage_hash` / `stage_enqueue` / `stage_ledger` | その区間の契機が 1 回以上あり、すべてがその段で失敗した（C19） |

**接続の有無は `blockers` に入れず、任意の真偽値 `network`**（送る契機の時点で接続があったか）に載せる。メディアの 4 つのソースだけが載せる
（位置・アプリ利用・集計・時計は載せない）。欄の無い要求は今のまま受け、列 `core.heartbeat.network` は `NULL`（分からない）になる。

---

# 生存信号の送信契約（ST02 / FR-78）

**記録とは別の受け口 `POST /heartbeat`。** 統合しない（design D9）—— `/ingest` は記録の
エンベロープ（`event_time` / `tz_id` / `schema_version` / `crs` …）を必須にしており、
生存信号はそのどれも持たない。混ぜると片方のために必須の欄が緩む。

## なぜ送るか

FR-33 は**記録を生成したときにしか**稼働記録を書かないので、記録が 0 件の日は
行が無いだけになり、扉 #14 が求める「動きが無かったのか / 収集が壊れていたのか」を
区別できない。**区別は遡って作れない** —— day one から送らなければ、その期間は永久に
判別できない。

## 送る形

```json
[
  {
    "id": "uuid（収集側で採番。冪等キーには混ぜない）",
    "user_id": "uuid",
    "logical_source": "c01-location",
    "device_id": "端末識別子",
    "emitted_at": "2026-05-01T00:00:00Z",
    "capturable": true,
    "blockers": [],
    "attempts": 360,
    "successes": 230,
    "raw": "{\"alive\":true,...}"
  }
]
```

| 欄 | 何を | 断られる条件 |
|---|---|---|
| `emitted_at` | **信号を作った時刻**。受信時刻ではない | 形が解釈できない |
| `capturable` | そのソースを**取得できる状態か**（権限・センサ・接続）。**例外: メディアの 4 つのソースは接続を含めない**（`network` に別に載せる）。語彙は上の「生存信号の語彙」 | — |
| `blockers` | 満たされていないもの。`permission` / `sensor` / `network`。**例外: メディアの 4 つのソースは `network` を `blockers` に入れない**（接続は `network` 欄に別に載せる）。語彙は上の「生存信号の語彙」 | `capturable=false` なのに空（`missing_blockers`） |
| `network` | 任意。送る契機の時点で接続があったか（真偽値）。**メディアの 4 つのソースだけが載せる**。無ければ「分からない」（ST09 / design D7） | — |
| `client_version` | 任意。収集アプリが信号を**積んだ時の版**（ST51 / design D6）。原文にも同じ値を入れる。形を検査せず断らない。空の文字列は「不明」、U+0000 は取り除く。無ければ「不明」。行の列は `collector_version` | — |
| `attempts` | 前回の信号からの**取得の試行回数** | 欄が無い（`malformed`）/ 負（`invalid_counts`） |
| `successes` | そのうち成功した回数 | `attempts` を超える（`invalid_counts`） |
| `raw` | 原文。**バイト単位で素通し**される | 空 / U+0000 を含む（`invalid_raw`） |
| `logical_source` | どのソースの信号か | 登録簿に無い（`unknown_source`）。★ 2026-10-11 追加（2026-10-11 の整合の確認。サーバの `HeartbeatError` は持っていたが、この表に無かった） |

**原文の追加の欄 `unused_app_restrictions`（ST13 / design D12）。** `c01-location` の原文だけに載る
（`"unused_app_restrictions": "exempt"`）。値は 4 つ:

| 値 | 意味 |
|---|---|
| `exempt` | 使っていないアプリの一時停止の対象から外れている |
| `not_exempt` | 外れていない（OS が数か月開かれないと権限を剥がす対象） |
| `unsupported` | その仕組みを持たない端末 |
| `unknown` | 読めなかった |

これは `/heartbeat` の欄ではなく**原文の中だけ**で、`capturable` と `blockers` には影響しない。
S-01 は稼働状況の知らせのためにこの欄を**読むだけ**で、取得できる状態の判定には使わない。

**原文の追加の欄 `unsent_records` / `unsent_oldest_enqueued_at`（CH35 / design D2）。** どのソースの原文にも載せられる 2 つの鍵（生存信号の最上位の欄ではなく、原文の JSON の最上位）:

| 鍵 | 型 | 意味 |
|---|---|---|
| `unsent_records` | 0 以上の整数 | そのソースの未送信の記録の件数（生存信号・破棄の報告・原本を数えない。控えの無い行・送らない印の付いた記録も数える） |
| `unsent_oldest_enqueued_at` | RFC 3339 の UTC の時刻 | 未送信の記録のうち、積んだ時刻が分かるものの最も古い積んだ時刻。送らない印の付いた記録は入れない。分かるものが無い・件数 0 なら鍵を置かない |

- **契約の版は上げない。** 原文の中の鍵で、最上位の欄を足さない。前の版のサーバはこの鍵を**読まないだけで、断らない**（原文は素通し）。
- サーバは原文を JSON として読み、件数と時刻を別々に `core.heartbeat` の列へ入れる。読めない値（型が違う・負・時刻が読めない）だけを「分からない」にし、生存信号は断らない。
- 途切れの判定（`not_sending`）は時刻だけを使う。積んだ時刻でない値（出来事の時刻・起動の時刻）を時刻として載せない。

**理由の無い「取れない」を断る**のは、それが状態③「動いていたが取れない状態だった」の
証拠にならないため —— 権限なのかセンサなのか接続なのかが分からなければ、
扉 #14 が求めた区別に届かない。

**成功が試行を超える信号を断る**のは、取得率が 1 を超えると「眠っていた / 生きていた」の
区別が数として壊れるため。端末の時計が戻ったときに起きうるので、
**収集側は `attempts` を `successes` より小さくしない**（そうしないと未送信に居座る）。

## 返る形

`/ingest` と**同じ形**（`id` / `duplicate` / `accepted` / `error` の配列、送った順）。
**`accepted` が真の分だけを未送信から取り除く。**
400 は「1 件も受け付けなかった」ことを意味し、本文は同じ形のまま返る。

## 冪等キー

サーバが `logical_source` + **`emitted_at`** + `raw` から SHA-256 で作る（記録と同じ作り）。
**収集側が採番した `id` は混ぜない** —— 混ぜると再送のたびに別物になる。
ST01 の Outbox は部分失敗の後で送り直すので、**重複の到着は常態**。

## 送る間隔

**登録簿の想定間隔（`core.source.expected_gap_sec`）に合わせる。**
初期値は 位置 6 時間 / アプリ利用 6 時間 / 写真 6 時間 / ウィンドウ 6 時間 /
ブラウザ履歴 24 時間（FR-35）。**ずらすと、受け手が「想定間隔を超えて何も来ない」と
判定する窓とずれ、正常な運用が「途絶」に見える**（FR-80）。

送信そのものは記録と**同じ 5 分の契機**に乗せる（未送信の仕組みも同じ）。
送出方式は **ST01 の R46（Doze の除外を要求しない）に従う** —— ST02 で決め直さない。

## 再送の扱い

**記録と同じ未送信の仕組み**（追記 JSONL・書きかけの回収・壊れた行の退避）に乗る。
**ファイルは分ける**（~~`heartbeat.jsonl`~~ ★ 2026-10-11: 区切りの置き場 `SegmentStore` の `heartbeats`。記録は `records`）
—— 同じ JSONL に混ぜると、読み戻しで片方が「壊れた行」に見えて退避に回る。

> ★ 2026-10-11 訂正（2026-10-11 の整合の確認）。`heartbeat.jsonl` は ST01 / ST02 の 1 本のファイルで、ST04 で
> 区切りの置き場（`SegmentStore`。`LocationService.kt` の `newHeartbeatOutbox`）へ移した。古いファイルは起動時に
> 取り込まれるだけ（`LegacyOutbox.kt`）。生存信号の置き場は**上限の対象にしない**（捨てない。ST04 の C1 / design D13）。

積んだ 1 件をそのまま送り直すので、**再送は最初と同じ冪等キーを持つ**。

## 守ること

- **記録の生成に相乗りさせない。** 記録が 1 件も生成されない期間に稼働を残すことが
  FR-78 の目的そのもので、記録の契機から呼ぶと記録が 0 件の日には 1 件も出ない
- **収集していないソースの信号を出さない**（design D20）。出すと「収集していないものを
  動いていた・取得できる状態だった」と報告することになり、NFR-13 の達成日数が偽装される
- **私的データを原文に入れない。** 生存信号の原文に載るのは稼働・取得可否・回数と、
  `c01-location` だけの `unused_app_restrictions`（4 つの値）で、位置の値は入らない
- **`unused_app_restrictions` は `c01-location` の原文だけ。** 他のソースの原文には載せない。
  `capturable` / `blockers` を変えない（外れていなくても取れる状態は変わらない）

---

# 破棄の報告の送信契約（ST04 / FR-9 / FR-33）

**記録・生存信号とは別の受け口 `POST /drops`。** 端末の未送信を保持の上限で捨てたとき、
置き場に書けずに失ったとき、置き場の行が読めなかったときに、**失ったことを範囲と件数で残す**。

## なぜ送るか

扉 #14 の「データが無い」は「バッファから破棄されたのか」を区別できなければならない。
**その事実は捨てた時点を過ぎると端末にも残らない**ので、どの端末が・なぜ・どの時間に何件捨てたかを
受け手が行として持つ（`core.drop_report` / `core.drop_report_hour`。書き換えも削除もできない）。

## 送る形

```json
[
  {
    "id": "uuid（端末が採番。冪等キーには混ぜない）",
    "user_id": "uuid",
    "logical_source": "c01-location",
    "device_id": "端末識別子",
    "reason": "age",
    "created_at": "2026-09-14T00:00:00Z",
    "range_start": "2026-06-01T01:00:00Z",
    "range_end": "2026-06-01T04:00:00Z",
    "count": 180,
    "hourly": [
      {"hour": "2026-06-01T01:00:00Z", "count": 60},
      {"hour": "2026-06-01T02:00:00Z", "count": 60},
      {"hour": "2026-06-01T03:00:00Z", "count": 60}
    ],
    "raw": "{…上の欄を組んだ JSON の文字列そのもの…}"
  }
]
```

| 欄 | 何を | 断られる条件 |
|---|---|---|
| `device_id` | どの端末が捨てたか | 無い・空（`missing_device`） |
| `reason` | `age`（CH33 より前の版の収集アプリだけが送る）/ `bytes`（容量の上限で捨てた。CH33 より前は 2 GB）/ `write_failed`（置き場に書けなかった）/ `unreadable`（置き場の行が読めなかった） | 無い・4 つのどれでもない（`invalid_reason`） |
| `created_at` | 端末が報告を作った時刻 | 形が解釈できない（`malformed`） |
| `range_start` / `range_end` | 捨てた記録の**出来事の時刻**の範囲。**始まりを含み終わりを含まない** | 終わりが始まりより後でない・片側だけ・`age` / `bytes` で欠く（`invalid_range`） |
| `count` | 捨てた件数 | 0 以下（`invalid_count`） |
| `hourly` | 出来事の時刻の **UTC の 1 時間**ごとの件数。`hour` は正時 | 合計が `count` と合わない・範囲と重ならない時間・正時でない・重複・範囲を持つのに空（`invalid_hourly`） |
| `raw` | 原文。**バイト単位で素通し**される | 空 / U+0000 を含む（`invalid_raw`） |
| `client_version` | 任意。報告を作った収集アプリの組み立ての印（ST49。形は検査しない・空は不明）。API の合言葉のときだけ `collector_version` に入る。**`raw` と報告の鍵には入れない**ので、版だけが違う同じ報告は 1 件のまま（先に入った行の版が残る）。S-01 の版は S-01 が入れる | 断られない |

**範囲と `hourly` を持たない形**は `write_failed` と `unreadable` にだけ許す（出来事の時刻が分からない破棄）。
その報告はどの日の件数にも入らない。

**範囲の終わり**（端末の規則）: 同じソースで破棄せずに残った最も古い記録の出来事の時刻が、
最後に捨てた記録から 1 時間以内ならその時刻、なければ最後に捨てた記録の時刻 + 1 ms。
**1 件だけ捨てても終わりは始まりより後**になる。

**位置の値・原文の中身を載せない。** 報告に載るのはソース・端末・理由・時刻の範囲・件数だけ。

## 返る形

`/ingest` / `/heartbeat` と**同じ形**（`id` / `duplicate` / `accepted` / `error` の配列、送った順）。
400 は「1 件も受け付けなかった」ことを意味し、本文は同じ形のまま返る。
**同じ `id` で原文の違う報告**は `id_reused` で 1 件ごとに断る（500 にしない。一括ごと一時的な失敗に読まれると、後ろの報告が届かなくなる）。

**端末は `accepted` が真の分だけを未送信から取り除き、断られた報告は理由を問わず残して送り直す**
（証拠を捨てると扉 #14 の区別が遡って作れない）。形の不正で断られた報告は端末に残り続けるので、
**端末は断られない形でしか報告を作らない**。

## 冪等キー

サーバが `logical_source` + `raw` から SHA-256 で作る。**端末が採番した `id` は混ぜない。**
端末は**一度でも送ろうとした報告を書き換えない**（凍結）ので、再送は最初と同じ鍵になる。
凍結の後に続けて捨てた分は新しい報告になる。

## 稼働状況での見え方

`GET /coverage` の日のセルに `dropped_count`（その日に属する時間ごとの件数の合計）と
`dropped_ranges`（`[{from, to, count}]`。`Asia/Tokyo` の `HH:MM`、日の終わりまで続けば `24:00`）が載る。
同じソースの範囲は**端が接するもの・重なるものをつないでから**、その日を丸ごと覆えば「破棄された期間」になる。
丸ごと覆わない破棄は状態を決めない（画面は印と週の詳細の文字で出す）。

---

# 止める時間（`/pauses`。issue #612）

本人が、集める種類と時刻を選んで収集を止める。**止めた時間の記録は、再開した後にも入れない。** 操作は画面と携帯のアプリの両方からできる。
この節は S-01 と画面が実装した形と、**収集アプリ 2 本が従う取り決め**。携帯は `Pause*.kt`、PC は `crates/collector-windows/src/pause.rs` が当てる。操作を積むのは携帯だけで、PC は読むだけ。

## 種類

| 値 | 本人に見せる名前 | 止まるソース |
|---|---|---|
| `location` | 位置 | `c01-location`・書庫のタイムラインと移行前の位置（`c03-timeline-*` / `c03-legacy-*`） |
| `media` | 写真・動画・スクリーンショット | `c01-photo` / `c01-screenshot` / `c01-image` / `c01-video` と、その原本 |
| `app_usage` | 携帯のアプリ利用 | `c01-app-usage` / `c01-app-usage-rollup`・マイアクティビティの Android |
| `pc_window` | PC のウィンドウ | `c02-window` |
| `pc_browser` | PC のブラウザ履歴 | `c02-browser-history`・書庫の Chrome の履歴・マイアクティビティの Chrome |

対応の正本は `crates/server/src/pause.rs` の `kind_of`。時計のずれ（`c01-clock`）と権限の状態（`c01-health-permission`）は止まらない。

## S-01 が入れないもの

止めた時間は**始まりを含み、終わりを含まない** `[start_at, end_at)`。どの経路（収集アプリの送信・書庫の取り込み）でも同じ所で見る。

- 記録は**出来事の時刻**（`event_time`）で見る。届いた時刻では見ない。止める前の記録は、止めている間に遅れて届いても入る。止めた時間の記録は、再開した後に届いても、送り直しても入らない
- 書庫の訪問と移動（始まりと終わりを持つ位置の記録）は、止めた時間に**一部でもかかれば**入れない。止める直前に始まった移動は、行き先に着いた時刻と場所を持つから
- 外部の識別子で更新される記録が、更新で止めた時間へ動くときは、更新を当てずに前の版を残す
- アプリ利用の集計（`c01-app-usage-rollup`）の `event_time` は箱の終わりなので、箱（`begin`〜`end`）で見る。日ごとの箱は、一部でもかかれば入れない。週・月・年の箱は、`last_used` などの時刻が止めた時間の中のときだけ入れない（かかるだけで捨てると、数時間の停止で 1 年ぶんの集計が消える。残した箱の合計には、止めた間の分が混じりうるので、止めた時間と重なる箱は衛星に渡さない）
- PC の中身の無い幅（`idle` の出た側・`powered-off`・`excluded`）が、止めた時間に始まって**後まで続く**ときは入れる。止めた時間の中で終わるものは入れない
- 判定の正本は DB の関数 `core.pause_hits`（`migrations/202612271500_pause.sql`）
- 入れる例外: 収集の具合の記録（`c01-app-usage` の `kind: gap`・`c02-window` の `kind: clock-skew`）。生存信号・破棄の報告も今までどおり受ける

## 操作を送る（`POST /pauses`）

操作 1 回が 1 件。配列でまとめて送り、送った順に `id` / `duplicate` / `accepted` / `error` の結果が返る。見出し `Ashiato-Contract-Version` と 1 件の `contract_version` の扱いは、ほかの口と同じ。

| 欄 | 何を |
|---|---|
| `id` | 操作 1 回の識別子。送り直しても同じ値 |
| `user_id` / `device_id` | 利用者と端末（収集アプリは `device_id` 必須） |
| `pause_id` | どの停止への操作か。`start` で新しく振り、`extend` と `resume` は同じ値を指す。`GET /pauses` の `open[].pause_id` を使えば、画面で始めた停止も携帯から延ばせる・再開できる |
| `action` | `start` / `extend` / `resume` |
| `kinds` | `start` だけ。上の表の値を 1 つ以上 |
| `start_at` | `start` だけ。省くと `at`。「今から」なら省く。**`at` より前にはできない**（過ぎた時間はさかのぼって止めない。入力が分の刻みなので、1 分までは `at` とみなす） |
| `end_at` | `start` と `extend`。自動で再開する時刻。**必ず要る** |
| `at` | 端末で操作した時刻。収集アプリは必須。画面からは読まず、サーバの時計を使う |
| `sent_at` | 送る時の、**`at` と同じ時計**の時刻。収集アプリは必須で、**送り直すたびに書き直す**。S-01 はサーバの時計との差を `at` の時計のずれとみなし、並べる順を直す。同じ起動の中なら `at` に「押してから経った時間（単調時計）」を足した値にする（下の 9） |

```json
[ {"id":"…","user_id":"…","device_id":"…","pause_id":"…","action":"start","kinds":["location","media"],
   "at":"2026-12-25T01:00:00Z","sent_at":"2026-12-25T03:20:00Z","end_at":"2026-12-25T04:00:00Z"},
  {"id":"…","user_id":"…","device_id":"…","pause_id":"（上と同じ）","action":"resume","at":"2026-12-25T03:10:00Z","sent_at":"2026-12-25T03:20:00Z"} ]
```

| `error` | 意味 | 収集アプリ |
|---|---|---|
| `malformed` / `invalid_kinds` / `invalid_range` / `past_start` / `missing_device` / `id_reused` / `unknown_pause` | 操作そのものが不正 | 取り除き、**止まらなかった（延びなかった・再開しなかった）事を本人に通知する**。黙って消すと、止めたつもりのまま収集に戻る |
| `clock_skew` | 端末の時計が 1 時間を超えてずれている、`at` が `sent_at` より後、または `at` がこの機能ができた 2026-12-27 より前 | 端末の中では止めたまま、「時計がずれていて伝えられない」と本人に通知する。時計が直ったら、時刻を下の 9 の控えから計算し直し、新しい `id` で送る |
| `already_ended` / `not_later` | 画面からの操作だけが受ける | — |
| `unknown_field` / `contract_unsupported` | S-01 が古い | 捨てずに残して更新を待つ |

**S-01 は、操作を届いた順ではなく、押した順に当て直す。** 圏外の携帯の操作が後から届いても、画面の操作と混ざっても、答えは 1 つに決まる。

押した順は、次のように決める。

- 別の端末や画面の操作とは、`at` に（求めが届いた時のサーバの時刻 − `sent_at`）を足した時刻で比べる。時計が 15 分遅い携帯で再開しても、その前に画面で延ばした操作より後になる
- その差が **30 秒以内なら、時計は合っているとみなして `at` のまま**比べる（30 秒は、収集アプリが 1 回の送信を諦めるまでの長さ。
  届くのにかかった時間を、時計のずれと取り違えないため）。だから `POST /pauses` の 1 回の待ちは 30 秒までにする。
  時計が 30 秒以内で遅れた端末で、画面の操作のすぐ後（遅れより短い間）に押した操作は、画面より前とみなされて効かない
- 同じ端末の操作どうしは `at` の順。ただし、ずれが 30 秒を超えて変わっていれば、間に時計が直ったとみなし、直した時刻で比べる
- 直すのは**並べる順だけ**。止める時間の端は `at` のまま（端末の記録の `event_time` も同じ時計なので、端だけを直すと食い違う）。
  だから、時計のずれた携帯の操作は、本当の時刻で見ると端がずれの分だけ前後する。画面で止めて 10 分後に、15 分遅い携帯で再開すると、
  始まりより前の再開になり、その停止は無くなる。50 分進んだ携帯で始まる 20 分前に取り消すと、始まった後の再開になり、30 分の停止が残る

当て方:

- 再開: `at` で終わる。まだ始まっていない停止は無くなる
- 延長: `at` にまだ続いていれば終わりを延ばす。もう終わっていた・再開していたなら、`at` から改めて止める（間の時間は止めない）。今の終わりより前を言う延長は、短くしない
- 端末の時刻は丸めない（丸めると、すぐ届いたか後で届いたかで答えが変わる）。画面の操作は、もう届いている操作より後に並べる

**止めた・延ばした事が後から届いたとき**、その時間の記録がもう入っていれば（つながるのが遅れた PC の分など）、S-01 が隠す（論理削除。本文は消さない）。
本文を消すのは、本人が滞在の「本文ごと消す」を押した時だけ（一緒に消える範囲は `openspec/specs/record-deletion/spec.md`）。
後から届いた再開で止めない事になった分は、戻す（本文ごと消した分は戻らない）。隠した記録に、止めた時間の外へ動く更新が届いたときも、更新を当てて戻す。

## 止める時間を読む（`GET /pauses?user_id=…&since=…`）

```json
{ "now": "2026-12-25T02:00:00Z",
  "kinds": [ {"kind":"location","spans":[{"start_at":"2026-12-25T01:00:00Z","end_at":"2026-12-25T04:00:00Z"}]}, … ],
  "open":  [ {"pause_id":"…","kinds":["location","media"],"state":"active","start_at":"…","end_at":"…"} ] }
```

- `kinds` は 5 つ全部を返す。`spans` は過ぎた分・今・これからで、重なりはつないである。`since` を渡すと、それより後に終わる分だけ
- `open` は終わっていない停止（延ばす・再開する相手）。`state` は `active`（止めている）か `scheduled`（これから）

## 収集アプリが守ること

1. **止める時間を端末に残す。** `GET /pauses` の最後の答えと、まだ送れていない自分の操作を、起動し直しても残る所に置く。止めているかは、最後の答えに自分の操作を上の規則で当てたもので決める。**受理された操作も、それより後に取れた `GET /pauses` の答えに置き換わるまで消さない** —— 受理の直後に圏外になると、停止がどちらにも無くなり、収集が戻ってしまう。つながらなくても、再起動しても、これだけで止まり・終わりの時刻に再開する
2. **聞く時**: 起動した時と、送る契機ごと（読み取りと送信の前）。聞けなければ、残してある答えのまま続ける
   系統（開発版・正式版）の違う S-01 の答えには従わない。`Ashiato-Channel` は `GET /contract` にだけ付くので、確かめてから聞く
3. **止めている種類は読み取らない。** さかのぼって読む種類（写真・アプリ利用・ブラウザ履歴）は、再開した後の読み取りでも、止めた時間の分を**未送信に積む前に**飛ばす。見方は上の「S-01 が入れないもの」と同じ。
   **取得元が古い分を消す種類は、止め始めの時刻までの取り残しを、休む前に読み切る**（読めなければ間を空けて試す）。消えるまでより長く止めると、再開してからでは取れない。
   携帯のアプリ利用（イベントと集計。約 10 日で消える）は、止めるたびに、止め始めの時刻までを問い合わせる。
   PC のブラウザ履歴（Chromium は 90 日で消える）は、前の読み取りから停止の終わりまでが 60 日以上になる時だけ、1 回読む。
   止めた時間の訪問は積まない。「消えた」「表示名」は読んだ時刻で作るので、この読みでは積まず、再開した後の取得に任せる。「除外した件数」は止める直前の時刻で作る。
   止めている間に、前の停止がもっと早く再開していたと分かった時も、同じ条件でもう 1 回読む
4. **順番: 操作 → 記録。** 送れていない操作があるうちは、その操作が指す種類の記録を送らない。先に記録を送ると、圏外で早めに再開した後の記録を、再開を知らない S-01 が入れずに「受理」と答え、端末からも消える
5. 入れなかった記録（`accepted` が真で `id` が null）も受理と同じに扱い、未送信から取り除く。写真・動画なら原本の送り待ちからも外す（外さずに問い合わせても、`HEAD` が `200` を返して終わる）。
   さかのぼって読める種類は、入らなかった物を覚えておき、止めていない事になったら積み直す（端末が停止を知る前に終わっていると、端末の控えからは分からない）。
   覚えるのは識別子と時刻だけで、中身は取得元から読み直す。PC の「消えた」「除外した件数」「表示名」の記録は読み直せないので、入らなければ戻らない
6. **生存信号は、止めている種類の分も送り続ける。** `capturable` は今の権限のまま、`attempts` と `successes` は 0。止めている事を `blockers` に入れない（故障と区別が付かなくなる）。
   途切れとサーバの異常（`GET /server-alerts`）と空きの問い合わせも、止めている間も今までどおり続ける（原本の食い違いやバックアップの知らせは、収集を止めていても要る）
7. 画面で早めに再開されたのを後から知ったときは、`end_at` からさかのぼって読める種類は読む
8. **PC は、再開した時に、いま前にある窓の記録を 1 件積む。** 1 日の画面は使った時間を停止の始まりで打ち切るので、積まないと次に切り替えるまで空く。**終わった後に知った停止**（圏外）では、前から続く窓・離席・ロックを、停止の終わりの時刻から開き直す（携帯のアプリ利用は取得元のイベントだけを送るので、積まない）
9. **押した時の時計は信じきらない。** 操作を積む時に、起動からの経過時間（単調時計）と起動の番号も控える。**1 回目に送る直前に**、同じ起動の中なら
   `at`・`start_at`・`end_at` を経過時間から計算し直して端末に残し、**以後は変えない**（圏外の間に時計が狂い、つながると直るため）。
   送り直しで書き直すのは `sent_at` だけ。ほかの値が 1 ミリ秒でも変わると、受理済みの操作が `id_reused` で断られる。
   **`sent_at` は、今の時計を読まず、残した `at` に、押してから経った時間を足して作る** —— 1 回目に送った後で時計が直っても、`at` の時計のずれが正しく伝わる。
   間に再起動が挟まり、経った時間が分からない時だけ、今の時計を書く。
   **計算し直すのは、時計が 30 秒を超えて動いた時だけ**（携帯の実装）。30 秒以内は S-01 も時計が合っているとみなす幅で、
   ふだんの時刻合わせのたびに、本人が選んだ終わりの時刻を数秒ずらさない。
   止める時間を当てる時は、時計のずれで**ずらさない**（S-01 は `event_time` をずらさずに比べるので、端末だけがずらすと、再開した後の記録が捨てられる）。
   ただし「**いま読み取りを休むか**」だけは、時計が 5 分を超えて飛んでも戻らないように、**その停止の端を書いた時計のいま**でも見る ——
   この携帯で押して書いた端は、押した時の携帯の時計が飛ばずに進んでいたらの時刻、画面やほかの端末が書いた端は、サーバの時計の時刻
   （画面で始めた停止を携帯で延ばせば、始まりと終わりで時計が違う）。この携帯で再開したら、その時刻までに終わる停止では、もう休まない。
   別の時計と比べてはいけない（ずれたままの携帯で、再開を押しても戻らず、終わった停止がまた始まる）。時刻で記録を飛ばす判定には使わない。
   同じ端末で続けて押した操作の `at` は、時計が少し戻っていても、必ず前の操作より後にする（S-01 は `at` の順に当てる）。
   `GET /pauses` の `now` と端末の時計が数分を超えてずれていたら、本人に知らせる
10. **止めた時間に保存した画像と同じ中身を、再開した後に保存し直した時は、新しい記録が受理されるまで原本の行を `HEAD` の `200` で消さない。**
   S-01 は新しい記録が届くまで「止めた時間の原本」と答えるので、先に問い合わせると、新しい記録の原本が送られないまま終わる
11. **7 日を超えて止める・延ばす時は、携帯の画面でも、終わりの年と日数を見せて確かめてから操作を積む**（2026-12-28 本人。S-01 は長さで断らない）
12. `GET /pauses` や `POST /pauses` が `404`（前の S-01）なら、端末の中では止めたまま、操作を残し、その種類の記録を送らずに更新を待つ
