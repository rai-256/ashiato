# ST45 design — 承認した種類だけを衛星が読め、読んだ記録が残る

## Context

なぜ要るかは `proposal.md` の Why。振る舞いの正本は `specs/satellite-platform/spec.md`（ADDED 2・MODIFIED 9）と `specs/data-sensitivity/spec.md`（ADDED 6）。ここでは今の形と制約だけを書く。

- **衛星向けの口**: `crates/server/src/satellite_api.rs` に `GET /satellite/v1/me`（ST42）、ST38 の実装（`aff8e8d`）で宣言の 2 つの口。契約は `SatelliteApiDoc` と `docs/satellite-api/`（ST38 で版 `1.1`）。口を足したら小さい版を上げ、`tools/check-satellite-contract.sh` が契約・ページ・版の一覧を突き合わせる
- **読み出しの記録**: `crates/server/src/access_log.rs` の `satellite_request` は、衛星向けの道の行を**ハンドラの後に**、返す状態で書く（`:168-190`）。注記「衛星向けの口は記録を返さず DB を変えないので」（`:171`）は、この Story で記録を返す口には当たらなくなる。内部の口は衛星の資格情報を 403（`:247-255`）
- **承認と欄の表**（ST38。`aff8e8d`）: `core.satellite_approval`（`revoked_at IS NULL` が生きた承認）・`core.kind_field`（`source_pattern`・`part`・`path`・欄の属する種類。32 行）・`core.source.kind_id`。最初の 2 つの AI は宣言の行を持たない（ST38 D8（仮））
- **印**（ST24。`c78e62d`）: `core.event.withheld_at`・`withheld_by`、時間帯 `core.withhold_span`、畳んだ仲間の 2 つの畳み方（`withhold::folded_by_hash_sql`・`folded_visit_sql`）、「その時間の位置」の範囲 `stay_store::LocationScope`（ST24 D28（仮））と、時間帯か印を持つ滞在の時間に入るかの条件（`withhold.rs` の `in_withheld_time_sql`。今は private）
- **書き出しの座標と幅**（ST33・CH02・CH04）: `crates/server/src/export/excluded.rs` が、消した滞在の時間（`core.stay_erased`。作り直しで消えた滞在を除く）と幅が重なる記録を SQL で選ぶ（`excluded_sql`・`overlap_sql`・`OVERLAP_CONDITION`）。座標の判定は記録単位で、解析した値には欄の名前（`coord_in_payload_sql`）、原文には並びの形（`coord_in_raw_sql`）を当てる。**欄を抜く関数は無い**（premises P3）
- **記録の列**: `core.event` は `id`・`logical_source`・`device_id`・`origin`・`event_time`・`tz_offset_min`・`tz_id`・`schema_version`・`content_hash`・`raw`・`payload`・`end_time`・`deleted_at` などを持つ（`migrations/202609081618_envelope.sql`・終わりの時刻の移行）。本文ごと消した記録は `raw = ''`
- **書き出し**: `export.rs` は表ごとに含める / 除くを決め、分類の無い表があると書き出しの試験が落ちる

## Goals / Non-Goals

**Goals**
- 衛星が記録を読む道は 1 つの口だけで、その口は 1 つの関数（門）を通る。門の外の道を作らない
- どの記録も、承認・印・消した状態・欄の規則を通ってからでないと応答に載らない。応答に載った記録は必ず台帳に行がある
- 版 1 に凍る形（口・引数・記録の欄・並び・期間の当て方・断り・続きの文字列）を、この Story の Scenario で固定する

**Non-Goals**
- 台帳を本人が見る画面（Q2。後の Story）
- 後から届いた記録を見つける口（C15。D22）
- 前の版・文字起こし・原本のファイル・消去の台帳を渡す口（C10。D7（仮））
- AI の経路（ST27 の MCP の道具）。門は ST27 が呼べる形にするだけ（D2）
- 衛星の書き込み（ST39）。書く封筒の形との揃え方は `docs/handoff/ST39.md`

## Decisions

### D1. 衛星が記録を読む口は `GET /satellite/v1/records` の 1 つ（C1）

- `lib.rs` の router に字面の `.route("/satellite/v1/records", get(...).fallback(satellite_api::method_not_allowed))` で足す。内部の口（`/feelings`・`/feelings/reminder`・`/stays`・`/day` など）は今どおり衛星の資格情報を 403 で断る（`access_log::middleware` は変えない）
- 主観は内部の口を開けず、この口から門を通って出る。正典 `subjective-log` の「資格情報を持つ呼び出し元」は書き換えない（衛星の資格情報を断るのは `satellite-platform` の側。申し送り st17 C2 はこれで受ける）

反転条件: 衛星が別の読み方（AI が 1 問で複数の種類を読む・件数だけを知る）を求めたら、版 1 の中の追加として口を足す。足す口も D2 の門を通す。

### D2. 門は 1 つのモジュールの 1 つの関数（C2）

- `crates/server/src/satellite_read.rs` に `read_page(tx, caller, query) -> Page` を置く。承認（D3）・期間と続き（D4（仮）・D5（仮））・返さない記録（D11（仮）・D12（仮））・欄の抜き取り（D13（仮）〜D17（仮））・台帳（D8（仮）・D18（仮））を、この関数だけが行う。HTTP の受け口（`satellite_api.rs` のハンドラ）は引数を読んで `read_page` を呼び、本文を組むだけ
- ST27 の MCP の道具は同じ `read_page` を呼ぶ（`docs/handoff/ST27.md`）。台帳と読み出しの記録の書き方も同じ関数が持つ

### D3. 承認は生きた承認の行で決め、種類は論理ソースの今の種類で引く（C3・C14）

- 承認: `core.satellite_approval` に `(satellite_id, kind_id, direction='read', revoked_at IS NULL)` の行があるか。最初の 2 つの AI も同じ（宣言の行を見ない）
- 返す記録の論理ソース: `core.source.kind_id = <求めた種類>`。選び直した製品は選び直した後の種類で引く
- 承認と記録の読み出しは同じトランザクション（読み込みの一貫性は `REPEATABLE READ`）で行い、求めの途中で取り消された承認を半分だけ効かせない
- 衛星が書いた記録（ST39）にも例外を作らない

### D4（仮）. 引数・期間・断りの順（Q3・C13）

- 引数は `kind`・`from`・`to`・`cursor`。`from` と `to` は必須で、オフセットを持つ RFC 3339 だけを受ける（オフセットの無い時刻を本体のタイムゾーンで読むと、衛星と本体で日の境目がずれる）。期間は半開（`from` 以上 `to` 未満）。期間の長さの上限は置かない（1 回の件数で区切る）
- 断りは spec の順（`invalid_query` → `unknown_kind` → `field_only_kind` → `not_approved` → `invalid_cursor`）。承認の有無は、種類の名前が正しいときだけ答える
- 種類は 1 回に 1 つ。知らない引数は無視する（後から引数を足しても、古い衛星が壊れない）

反転条件: 本人か衛星の作り手が、オフセットの無い時刻や複数の種類を求めたら、版 1 の中の追加として受ける（今の求めの意味は変えない）。期間の長さの上限を置くなら、新しい断りの種別を足す（今の求めを断る側に変えるのは壊す変更なので、新しい大きい版）。
変わる Requirement と Scenario: satellite-platform「衛星は承認した種類の記録を、種類と期間を指定して読める」の断りの文と `引数が足りない・期間が逆の求めは invalid_query で断られる`。

### D5（仮）. 区切りは絞った後に取り、続きは中身の読めない文字列（C13）

- 返さない記録（D11（仮）・D12（仮））は SQL の `WHERE` で除き、その後に `ORDER BY event_time, id LIMIT 1001` で取る。1,001 件目があれば `next_cursor` を作る。欄の抜き取り（D13（仮）〜）は記録を落とさないので、件数を変えない。これで「続きのある応答は 1,000 件ちょうど」「記録の無い応答に続きは付かない」が成り立つ
- 続きの文字列は、`{"v":1, "kind", "from", "to", "after":[event_time, id]}` を JSON にして base64url にしたもの。読めない・`v` が知らない値・`kind`・`from`・`to` が求めと違うものは `invalid_cursor`
- 署名しない: 衛星が位置を偽っても、門は求めごとに承認と印を確かめるので、渡るものは増えない（記録を飛ばすだけ）。署名の鍵を置くと、インストーラの秘密の初期化・修復に手が入る
- 続きは返した最後の記録の `(event_time, id)` だけから作る（返さなかった記録の位置を含めない）

反転条件: 続きの中身を衛星に読まれて困る事情（位置以外の値を入れたくなった）が出たら、署名か暗号化を足す（文字列の形は不透明と契約に書くので、衛星は壊れない）。
変わる Requirement と Scenario: 無い（どれも文字列の中身を見ない）。

### D6. 記録の形（C9）

- 欄は spec の 10 個だけ。`event_time`・`end_time` は UTC の RFC 3339（ミリ秒まで。`Z`）。`end_time` は列の `end_time` だけを返し、解析した値の終わりの鍵から作らない（作る規則は書き出しの幅の読み方で、記録の意味ではない）。終わりのタイムゾーン（`end_tz_*`）は版 1 の中で後から足せるので今は渡さない
- `payload` は D13（仮）〜D17（仮）で欄を抜いた解析した値。抜いた後に空になったオブジェクトもそのまま渡す（空かどうかで何かがあったことは分からない —— 元から空の記録もある）
- 応答の組み立て: 記録ごとに `serde_json::to_vec` で 1 回だけ文字列にし、その文字列を応答の本文に `RawValue` で埋め込み、同じ文字列の SHA-256 を台帳の表現のハッシュにする（D18（仮））。文字列にし直すと欄の順がずれてハッシュが合わなくなる

### D7（仮）. 畳まずに行ごとに返し、前の版・文字起こし・原本は返さない（C10）

- 同じ内容のハッシュの行・2 台の PC から届いた同じ訪問は、畳まずに行ごとに返す（識別子と時刻を行のまま保ち、続きの位置が 1 つに決まる）。印は D11（仮）のとおり仲間のどれかで見る
- 履歴の前の版・文字起こし・写真と動画の原本・消去の台帳を返す口は作らない。作るときは ST24 の束ねた形（`core.event_version_live`・`core.text_extraction_withheld`・`core.media_original_withheld`）を通し、原本の中の EXIF の位置をどう落とすかもそのとき決める（申し送り st38 R17）

反転条件: 衛星（AI）が同じ記録の重なりで困ったら、畳んだ形で読む引数を版 1 の中の追加として足す（今の求めの意味は変えない）。
変わる Requirement と Scenario: 無い（畳まないことを名指しする Scenario は無い）。

### D8（仮）. 台帳と読み出しの記録は同じまとまりで、応答の前に書く（C17）

- `access_log::middleware` の衛星向けの道で、`/satellite/v1/records` の求めのうち衛星の資格情報で通したものは、ハンドラの後に行を書かない（ハンドラが書く）。401・403 `not_satellite` は今どおり middleware が書く
- ハンドラは 1 つのトランザクションで、門の読み出し・台帳の求めの行と記録の行・読み出しの記録の行（結果は `satellite_outcome(返す状態)`）を書き、commit が通ってから本文を返す。`AccessLog` に、渡されたトランザクションで書く関数を足す
- どこかで落ちたら（台帳・読み出しの記録・commit のどれか）トランザクションを捨て、別のまとまりで、記録の行を持たない結果 `internal` の求めの行と、状態 500 の読み出しの記録の行を書き直す。書き直しも落ちたら何も書かずに 500 `{"error": "internal"}`
- これで「返した記録には必ず台帳の行がある」「読み出しの記録は 1 求め 1 行を超えない」が成り立つ。台帳が実際より多く残る道（commit は通ったが応答を送り届けられなかった）はあり、少なく残る道は無い
- `access_log.rs:171` の注記を「記録を読む口はハンドラが同じまとまりで書く」と直す

反転条件: 書き直しの行（`internal`）が、障害のたびに大量に積まれて邪魔だと分かったら、書き直しをやめる（失うのは「求めがあって渡らなかった」ことの記録で、渡った記録の行は失わない）。
変わる Requirement と Scenario: satellite-platform「衛星向けの口への求めを、読み出しの記録に 1 求め 1 行残す」の書き直しの文・data-sensitivity「衛星が読んだ記録を…台帳に残す」の書き直しの文と `台帳に書けないときは、記録を返さず 500 で断る`。

### D9. 衛星向けの契約を 1.2 に上げる

- `docs/satellite-api/versions.json` の版 1 を `1.2` にし、`SatelliteApiDoc` に記録を読む口・引数・記録の型・断りの種別（`invalid_query`・`unknown_kind`・`field_only_kind`・`not_approved`・`invalid_cursor`）を足し、`docs/satellite-api/v1/*` を書き出し直す。説明に「1 回 1,000 件まで」「続きは中身の読めない文字列」「期間は出来事の時刻が `from` 以上 `to` 未満」を書く
- ST38 の MODIFIED が名指す版の値 `1.1` を、写した Requirement の Scenario で `1.2` に直した（satellite-platform の MODIFIED 6 つ）。それを確かめる既存の試験（ST42 の `st42_tests.rs` の版の固定値、ST38 の `st38_declare_tests.rs` の `衛星向けの契約は宣言の口を載せ、版は 1.1` の印と値）も直す
- 足しただけなので壊す変更にならない（`tools/check-satellite-contract.sh` が通る）

### D10. 設定画面の節の頭の文を直す

- `web/src/messages.ts` の衛星の節の頭の文（ST38 の `lead`）を「衛星は承認した種類の記録を読めます。読ませた記録は取り戻せません。記録を書くことは、まだできません。」の形にする（文言の正本は `messages.ts`。spec は意味だけを決める）
- `web/e2e/st38-approvals.spec.ts` の `節の頭に、承認してもまだ渡らないことが出る` の印と確かめを、新しい名前と文に直す。`web/e2e/settings-satellites.spec.ts` の `設定画面に衛星と資格情報の節が出る` の確かめも直す
- 画面の構造は変えない（文 1 つ）ので、触れる見本（proto）は作らない

### D11（仮）. 返さない記録は印・仲間の印・消した・本文ごと消したで決める（C4・C5）

- `core.event_live`（消した行を除く）から読み、`raw <> ''`（本文ごと消した行を除く）・`withheld_at IS NULL` に加えて、`NOT EXISTS`（`core.event` の仲間で `withheld_at IS NOT NULL`。仲間は ST24 の 2 つの畳み方の SQL を使い、消した行も含める）で絞る
- 仲間の畳み方を ST24 と同じ関数から作るので、ST24 が畳み方を変えれば門も変わる

反転条件: 仲間の照会が読み出しを目に見えて遅くしたら、印の付いた仲間を持つ行の表（ビュー）を ST24 の側に置いて引く（判定は変えない）。
変わる Requirement と Scenario: 無い（性能だけ）。

### D12（仮）. 書庫の印付けの隙間は、時間帯と消した時間に照らして閉じる（C6）

- 求めの利用者の `LocationScope`（ST24 D28（仮））を組み、その範囲の論理ソースの記録で、(a) 有効な印の時間帯か印を持つ今読める滞在の時間に入るもの（ST24 の `in_withheld_time_sql` を `pub(crate)` にして使う）、(b) 本人が消した滞在（`core.stay_erased` の作り直しでないもの）の時間に入るもの（`LocationScope::within_sql`）を、印や削除の印が付いていなくても返さない
- 範囲の外の記録（写真・PC の記録・主観など）は、この照合では落とさない（消した滞在の時間なら D16（仮）で座標を抜く）

反転条件: 書庫の印付けが格納と同じまとまりに移り（ST24 D20（仮）の反転の逆）、隙間が無くなったら、この照合を外してよい（渡るものは増えない）。
変わる Requirement と Scenario: 無い（隙間が無くなれば Scenario はそのまま通る）。

### D13（仮）. 欄の表に PC と主観の行を足さず、門の規則で持つ（Q4・整合の確認 C5）

- 欄の表（ST38）は変えない（32 行のまま。`GET /kinds` の出力・設定画面・ST38 の試験も変わらない）。PC の閲覧とウィンドウの題名と URL・主観のひとことの座標は、data-sensitivity の 2 つ目の規則（位置を承認していない衛星には、位置が中身でない種類の記録から座標の名前の欄と座標を見つけた文字の欄を抜く）で抜く
- 理由: この規則は、表に行を足しても別に要る（収集アプリが後から足す座標の欄を拾う下限。C9・review/deep.md R5）。表に足すと、ST38 の未 archive の Requirement の行の数（32・9）と Scenario、設定画面と e2e を直す手間だけが増え、抜く欄は変わらない
- 残るもの: `GET /kinds` の `location` の欄には PC と主観の欄が出ない（画面の「位置に属する欄」と実際に抜く欄が、PC と主観の分だけ割れる。整合の確認 C5）

反転条件: 本人が設定画面で PC と主観の座標も「位置に属する欄」として見たいと言ったら、欄の表に `c02-window`・`c02-browser-history`・`s01-feeling` の `parsed *#coords`（と `raw *#coords`）の行を足す（抜く欄は変わらない。まだ何も渡していないので失うものは無い）。
変わる Requirement と Scenario（足すとき）: ST38 の data-sensitivity「種類をまたぐ欄を登録簿に持つ」の表と行の数・`検索・視聴の履歴の居た位置と URL の座標は位置の種類に属する`・`移行を 2 回当てても欄の表の行の数は同じ`（MODIFIED で積む）。

### D14（仮）. 「欄ごと」は、その文字列を持つ一番近いオブジェクトの項目（C7・K2）

- 解析した値を深さ優先でたどり、(1) 名前が座標の名前（`^(lat|lon|lng|latitude|longitude)(e7)?$`、大文字と小文字を区別しない。書き出しの `coord_in_payload_sql` と同じ）の項目を消し、(2) 値の文字列に座標の形が見つかったら、その文字列を持つ一番近いオブジェクトの項目を消す（文字列が配列の中なら、その配列を持つ項目ごと）。解析した値の頂上が文字列・配列のときは、値全体を空のオブジェクトにする
- 座標の形は Rust に写さない。頁の記録の解析した値から文字列の葉を全部集め（場所と文字列の組）、同じトランザクションで `SELECT ord FROM unnest($1::text[]) WITH ORDINALITY AS s(t, ord) WHERE <coord_in_raw_sql("s.t")>` を 1 回投げて、座標の形を持つ文字列を引く。形の正本は書き出しの `coord_in_raw_sql` の 1 つだけで、書き出しが形を足せば門も同じに変わる（サーバの crate に正規表現の依存を足さずに済む）
- 座標の名前の判定は Rust で行う（小文字にして末尾の `e7` を外し、`lat`・`lon`・`lng`・`latitude`・`longitude` のどれかと等しいか）。書き出しの `coord_in_payload_sql` の `like_regex` と同じ集合であることを、名前の材料（`Lat`・`LONGITUDE`・`lngE7`・`latitude_deg`・`plate` など）を両方に当てて結果が一致する試験で固定する
- 抜いた欄は、JSON Pointer（`/where/Latitude`）と理由で台帳の記録の行に残す（D18（仮））

反転条件: 欄ごと抜くと渡したい文字（地図でないページの題名など）まで落ちて困ると本人が言ったら、座標の部分だけを伏せる形に緩める（緩める向きなので、本人に聞いてから）。
変わる Requirement と Scenario: data-sensitivity の 2 つの抜く Requirement の「欄ごと」の文と、`payload` が欄を持たないと確かめる Scenario 全部。

### D15（仮）. 位置が中身の種類は `location`・`stay`・`place`。欄の表が先に効く（C9）

- 2 つ目の規則を当てない種類は、論理ソースの今の種類が `location`・`stay`・`place` のもの（滞在・訪問は `stay`、経路・移動・生の信号は `location`。FR-88）。種類で決めるので、論理ソースの一覧を持たない（書き出しの `COORD_SOURCES` / `NO_COORD_SOURCES` に当たる一覧が要らない）。新しいソースは種類が付いた時点で、どちらの側かが決まる（未分類はどの衛星にも渡らない）
- 欄の表に当たる欄（写真・動画の `parsed lat`・`lon` は `photo-location`）は、表の種類の承認で決め、2 つ目の規則を当てない。表に当たらない欄に 2 つ目の規則を当てる
- 試験は、登録簿の全論理ソースを DB から読み、種類ごとに抜く側か渡す側かを確かめる（spec `登録簿のどの論理ソースも、位置が中身の種類か抜く側のどちらかで扱われる`）

反転条件: 本人が「滞在だけ承認した衛星には、滞在の座標も渡したくない」と言ったら、`stay`・`place` を抜く側に移す（締める向き。失うものは無い）。
変わる Requirement と Scenario: data-sensitivity の 2 つ目の規則の文と `位置・滞在・場所の種類の記録は、その種類の承認で座標ごと渡す`・`登録簿のどの論理ソースも…`。

### D16（仮）. 消した滞在の時間は、書き出しの幅の計算を使い回して決める（Q1・整合の確認 C2）

- `export/excluded.rs` の幅の計算（消した時間 `erased_spans`・次の記録 `span_next`・`OVERLAP_CONDITION`）を、座標を持つかの絞り（`has_coordinates_sql`）を外せる形にして、門から「この頁の記録のうち、幅が消した時間と重なるもの」の識別子を引く。座標の有無は Rust の側（D14（仮））で欄ごとに見る（書き出しの絞りは原文の並びで判定するので、解析した値にだけある座標を取りこぼす。K2）
- 頁の 1,000 件の識別子に絞って幅を計算する（書き出しの全件の計算を頁ごとに走らせない）。「次の記録まで」の次の記録は頁の外の記録も見る（頁の境目で幅が変わらない）
- 書き出しの試験（`export_overlap_tests` ほか）が今のまま通ることで、使い回しても書き出しの除く範囲が変わらないことを見る

反転条件: 書き出しが幅の読み方を変えたら、門も同じ関数で変わる（意図したもの）。門だけ別の読み方にしたいと分かったら、関数を分ける。
変わる Requirement と Scenario: 無い（読み方を変えるときは、`消した時間の前に始まり重なるウィンドウの題名も抜く` の時刻の材料を見直す）。

### D17（仮）. 作り直しで消えた滞在の時間では抜かない

- 消した時間は、書き出しと同じく `core.stay_erased` のうち `deleted_by` が作り直しの印（`stay_store::REBUILD_PREFIX`）で始まらないものだけ。作り直しで割れ・統合された滞在の前の形は、本人が消したものではない

反転条件: 本人が「作り直しで消えた滞在の時間も…」と言うことは考えにくいが、言ったら印の条件を外す（締める向き）。
変わる Requirement と Scenario: data-sensitivity「消した滞在の時間に入る記録から…」の最後の文。

### D18（仮）. 台帳の形（C11・C12）

- `core.satellite_read_request`: `seq bigserial PRIMARY KEY`・`user_id uuid`・`at timestamptz`・`satellite_id uuid`・`credential_id uuid`・`kind_id smallint NULL`（種類の名前に当たったときだけ）・`period_from timestamptz NULL`・`period_to timestamptz NULL`・`after_time timestamptz NULL`・`after_id uuid NULL`（続きの位置。読めたときだけ）・`result text CHECK IN (7 つ)`・`returned integer NOT NULL`・`server_version text NOT NULL`
- `core.satellite_read_record`: `request_seq bigint REFERENCES core.satellite_read_request(seq)`・`ord integer`（応答の中の順）・`event_id uuid`・`content_hash text`・`repr_sha256 text`（16 進 64 文字）・`removed jsonb`（`[{"path": "/lat", "reason": "kind:photo-location" | "no-location" | "erased-stay"}]`。抜いた欄が無ければ `[]`）。主キーは `(request_seq, ord)`
- `event_id` に外部キーを張らない（記録の行は本文ごと消しても残るが、台帳は記録の表の都合に縛られない）
- 追記のみ: `UPDATE`・`DELETE`・`TRUNCATE` を拒むトリガ（ST28 の読み出しの記録と同じ形）。アプリの役割には `SELECT, INSERT` と `seq` の列の `USAGE` だけを渡す（`grants.sql`）
- 書き換え禁止の検査は `tools/check-immutable.d/<移行と同じ時刻>_st45-satellite-read.sh`（共有の台本に書き足さない）

反転条件: 量（D19（仮））が多いと分かったら、ハッシュを `bytea` に、識別子を求めの行の配列に持ち替える（持つ情報は変えない）。
変わる Requirement と Scenario: 無い（列の形は Scenario が名指さない。書き出しの Scenario は「表の列とちょうど一致」で見る）。

### D19（仮）. 台帳の量は数える台本を置き、確認バッチで本人の DB に当てる（C18）

- `tools/st45-ledger-volume.sh` を置く: 論理ソースごとの 1 日あたりの記録の件数（直近 30 日の平均）を DB から数え、「AI が 1 問で 1 週間の `location`・`window`・`browser-history`・`app-usage` を読み、1 日 20 問」の想定で台帳の年の量（行数とバイト）を出す。想定の値は引数で変えられる
- 試しの DB の値で 1 回走らせ、結果を design のこの節に書き足す（下流の Task）。本人の DB の値は確認バッチで同じ台本を当てて見る（`> 物理: realdata`）

反転条件: 年の量が NFR-9 の拠点外の保管（年 12 GB 前後）の 1 割を超えたら、D18（仮）の持ち方を替える。

### D20. 台帳を書き出しに入れる（Q2）

- `export.rs` の分類に `satellite_read_request`・`satellite_read_record` を `Include` で足す（ファイル `satellite_read_requests.jsonl`・`satellite_read_records.jsonl`）。説明書（`export/doc.rs`）の「入るもの」に 2 つを足す。ST38 D11 と同じ置き方
- 台帳は記録の読み出し（画面の口）と衛星向けの口のどちらからも読まない（読む SQL を置かない）

### D21. 期間で引く索引は下流が決める（C16）

- 門の照会（`logical_source = ANY(<種類の論理ソース>) AND event_time >= $from AND event_time < $to AND (event_time, id) > $after ORDER BY event_time, id`）に合う索引が今の `core.event` に無ければ、移行で `(user_id, logical_source, event_time, id)` の索引を足すかを、試しの DB の `EXPLAIN` を見て下流が決める。速さだけの話で、渡るものは変わらない

### D22. 後から届いた記録を見つける口は作らない（C15）

- 衛星は期間を読み直す。取り込みの時刻（`ingest_time`）・更新・削除の時刻で引く口は、版 1 の中の追加として後から足せる（review/deep.md の C15 の確認）

### D23. 置き場と名前

- モジュール `crates/server/src/satellite_read.rs`（門）と `crates/server/src/satellite_read/strip.rs`（欄の抜き取りと座標の形）、ハンドラは `satellite_api.rs`
- 試験は `crates/server/src/st45_*_tests.rs`、名前の接頭辞 `st45_`。移行は作成時刻 `YYYYMMDDHHMM_satellite_read_ledger.sql`（と `.down.sql`）、`migrations/ORDER` の末尾に 1 行
- 偽データ・縦串のシナリオを足すなら Story ごとの新しいファイル（`tools/seed.d/`・`tools/smoke.d/`）

## 聞かない既定（C）と決定の対応

| C | 決定 |
|---|---|
| C1 | D1 |
| C2 | D2 |
| C3 | D3・D4（仮） |
| C4 | D11（仮）（知らせない: D5（仮）・D6） |
| C5 | D11（仮） |
| C6 | D12（仮） |
| C7 | D13（仮）・D14（仮） |
| C8 | D16（仮）（Q1 で文字の欄まで広げた） |
| C9 | D6・D15（仮） |
| C10 | D7（仮） |
| C11 | D18（仮） |
| C12 | D18（仮）・D20 |
| C13 | D4（仮）・D5（仮） |
| C14 | D3 |
| C15 | D22 |
| C16 | D21 |
| C17 | D8（仮） |
| C18 | D19（仮） |

## Risks / Trade-offs

- **[版 1 に凍る]** 口・引数・記録の欄・並び・期間の当て方・断りの種別は、main に入った日から版 1 の中で変えられない → 迷った所は足すだけで後から広げられる側（引数は必須・種類は 1 つ・終わりのタイムゾーンは渡さない・知らない引数は無視）に寄せた
- **[外部 AI に最初から渡る]** ST38 の最初の承認で、外部 AI は位置・滞在・場所・アプリ利用・ウィンドウ・ブラウザ履歴・健康・稼働状況を読める。この Story が口を開けると、外部 AI の資格情報を発行した時点から、それらが外へ出る（ST38 の決定。PERM-12） → 設定画面の節の頭の文（D10）で、読ませた記録は戻らないことを出す
- **[座標の見落とし]** 座標の形は書き出しと同じで、書き出しの形に無い書き方は見落とす（premises P3） → 形を足すのは書き出しと同じ置き場（`coord_in_raw_sql`）で、門は同じ式を文字列ごとに当てるので、足した形はそのまま門にも効く（D14（仮））
- **[欄ごと抜くと文字も落ちる]** 座標を含む題名・URL・ひとことは丸ごと渡らない → 本人の答え（Q1・Q4）の代償として受ける。緩めるのは D14（仮）の反転条件
- **[台帳の量]** AI が読み始めると 1 記録 1 行で増える → D19（仮）で数え、多ければ持ち方を替える
- **[台帳が多めに残る]** commit の後に応答を届けられないと、渡っていない読みが残る → 少なく残る道は無いので受ける（D8（仮））
- **[ST38 の注記]** ST38 の data-sensitivity の承認の Requirement の注記「読み出しの口（ST45）ができるまで衛星は記録を読めない」は、この Story の後は経緯の文になる。注記だけなので MODIFIED にしない

## Migration Plan

- 前進: `migrations/<YYYYMMDDHHMM>_satellite_read_ledger.sql`（D18（仮）の 2 表・トリガ・`grants.sql`。索引は D21 の判断しだい）。`migrations/ORDER` の末尾に 1 行。当て直せる形（`IF NOT EXISTS`）
- 戻し: 同じ名前の `.down.sql`（2 表とトリガを外す）。戻すと台帳の行は消える —— 戻す前に全記録の書き出しで台帳を外へ残す（衛星に渡った記録の記録は、ほかに残らない）
- 口を開ける日: 移行・門・台帳・契約 1.2・画面の文を同じ PR で入れる（口だけ先に入らない）
