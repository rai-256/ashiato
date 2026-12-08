# CH38 実装タスク — 衛星が本体の導いた結果（滞在の場所・場所ごとの期間）を読めるようにする

読む順: `deep.md`（Q1〜Q3）→ `defaults.md`（C1〜C18）→ このファイル → `specs/satellite-platform/spec.md` → `specs/data-sensitivity/spec.md` → `design.md` → `premises.md` → `docs/changes/CH38.md` → `CLAUDE.md`。

**前提**: ST45 は archive 済みで main にある（`satellite_read.rs`・台帳の表・`GET /satellite/v1/records`）。requires は無い。

検証は各タスクの本文に書いてある。「動いた」ではなくコマンドと終了コードで判定する。DB を使う検査は `docker compose up -d db` が前提。
件数つきの検証は、テストを走らせた後に `-- --list` の本数が下限以上かを同じコマンドの中で見る（0 本でも rc=0 になるため）。一時ファイルは `$TMPDIR` に書く（`/tmp` の固定名を使わない）。

## Global Constraints

- **テストには `Scenario: <名前>` の印を置く。** Rust はコメント（`// Scenario: …`）。`scripts/check_scenarios.py` が spec の全 Scenario と突き合わせる。印の名前は spec の `#### Scenario:` と**一字一句合わせる**
- **この change で新しく印を置く Scenario は 36 本**: satellite-platform の ADDED 23 本と、MODIFIED で足した 1 本（`導いた結果のエンドポイントへのリクエストも、口の名前つきで 1 リクエスト 1 行残る`）、data-sensitivity の MODIFIED で足した 12 本。全部このファイルのどこかの Task が名指しする。
  MODIFIED で本文の値だけを直した Scenario（版の値 `1.2` → `1.3`、食い違いの書き換え先 `1.3` → `1.4`、契約のページに載るエンドポイント）の印は既存のテスト（ST42・ST38・ST45）が持っている。**名前を変えない・印を消さない**。確かめる値だけを直す（Task 4）。Scenario `衛星向けの契約は宣言の口を載せ、版は 1.2` の名前は変えず、確かめる値を `1.3` にする（design D9）
- **深掘りの答え（第 1 回は推奨で先に書いた。本人の答えで推奨と違えば仕様が先に直る）**: Q1 滞在の場所と場所ごとの期間を作り、日ごとの稼働は作らない / Q2 計算に使った記録を全部台帳に残す / Q3 名前の無い所も出す（本人の答え。推奨と違ったので仕様を写し直した。design D13（仮）・D14（仮））。
  聞かない既定: C1〜C18（design の対応表）。仮: D2・D3・D5〜D8・D10〜D14（反転条件は design）
- **衛星に記録とその導いた結果を渡す経路は、`satellite_read.rs` の承認・印・欄の除去・台帳を当てる 1 つの関数だけ。** 導いた結果のハンドラと計算は素の記録の表（`core.event`・`core.event_live`）を読まない。場所の記録の原文（`raw`）も読まない（design D2（仮）・D3（仮））
- **本体の場所の画面（`GET /places`・`GET /places/candidates`）の振る舞いを変えない。** `places.rs` の当て方の関数は使い回すだけ（引数を足すのはよい）。`places_tests` が今のまま通ること
- **記録を読むエンドポイント（`GET /satellite/v1/records`）の振る舞いと記録の形を変えない。** ST45 の `st45_` のテストが、契約の版の値のほかは今のまま通ること
- **1 件でも結果を返すときは、台帳のリクエストの行・記録の行（`used`）・読み出しの記録の行が、同じトランザクションで commit 済みであること**（ST45 D8（仮）と同じ）。書けなければ 500 `{"error": "internal"}` で、場所も滞在も返さない
- **本体に新しい表を作らない。** 台帳の 2 つの表に列を足す移行 1 対だけ（`YYYYMMDDHHMM_satellite_read_ledger_endpoint.sql` と `.down.sql`）を `migrations/ORDER` の末尾に 1 行（design D5（仮））
- **名前は統一する**: エンドポイント `/satellite/v1/stay-places`・`/satellite/v1/place-periods`、クエリパラメータ `from`・`to`・`cursor`、本文 `stays`・`next_cursor`・`stay_id`・`place_kind`（`registered`・`unnamed`）・`place_id`・`place_name`・`since`・`places`・`first_day`・`last_day`・`minutes`、
  台帳の列 `endpoint`・`kinds`（リクエストの行）・`role`（記録の行。`returned`・`used`）、エラーの種別は既存のもの（`invalid_query`・`not_approved`・`invalid_cursor`・`unauthorized`・`not_satellite`・`internal`）、日は日本時間の `YYYY-MM-DD`、
  滞在の場所のカーソルの `kind` の欄は `@stay-places`（design D11（仮））、
  モジュール `crates/server/src/satellite_derived.rs`（導いた結果の計算とハンドラから呼ぶ関数）、テストの接頭辞 `ch38_`（Rust。`crates/server/src/ch38_*_tests.rs`）
- **材料は本体の記録だけ**: 滞在は `s01-stay`・`origin='derived'`、場所は `s01-place`（spec・design D12（仮））
- **衛星の識別子の文字列・資格情報の値・リクエストのパラメータの文字列・場所の名前を、台帳・読み出しの記録・ログに出さない**（テストの値も偽の値だけ）
- **壊してはいけないもの**（`docs/changes/CH38.md`）: 記録を読むエンドポイントの振る舞いと記録の形・台帳の既存の行と追記のみ・本体の場所の画面・内部の API が衛星の資格情報を 403 で断ること
- **新しい Rust の crate・npm の依存を足さない**
- **長いコマンドは `scripts/quiet-run`**（cargo test）。直している途中は `-p ashiato-server ch38_<接頭辞>` に絞って走らせ、通ったら最後に Task 7 の全体を走らせる

## Task 1: 台帳の表にエンドポイント・使った種類・役割の列を足す（D5（仮））

- [x] 1.1 移行 1 対を足し `migrations/ORDER` の末尾に 1 行。`core.satellite_read_request` に `endpoint text NOT NULL DEFAULT '/satellite/v1/records'`（3 つのエンドポイントの名前の CHECK）と `kinds smallint[] NULL` を、`core.satellite_read_record` に `role text NOT NULL DEFAULT 'returned'`（`returned`・`used` の CHECK）を足す（`ADD COLUMN IF NOT EXISTS`。当て直せる形）。down は 3 つの列を落とす。
  `satellite_read.rs` の台帳の書き込みが、記録を読むエンドポイントの行にも `endpoint`・`kinds`（リクエストした種類の番号 1 つ。種類が読めなければ空の配列）・`role = 'returned'` を明示して書くようにする。`export.rs` の 2 つの列の一覧に新しい列を足す。
  テスト（`crates/server/src/ch38_ledger_tests.rs`。名前は `ch38_ledger_` で始める）: `記録を読むエンドポイントの記録の行は returned で残る`・`エンドポイントの列を持つ前に書いた台帳の行は、記録を読むエンドポイントの行として読める`（列を足す前の移行までを当てた DB に行を書いてから、この移行を当てる）・移行を 2 回当てても表と制約が同じ（印なし）
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch38_ledger_ && test "$(cargo test -p ashiato-server ch38_ledger_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_ && test "$(cargo test -p ashiato-server st45_ -- --list 2>/dev/null | grep -c ": test$")" -ge 78'` rc=0 /
  `tools/check-migrations.sh` rc=0 / `scripts/quiet-run immutable -- tools/check-immutable.sh` rc=0

## Task 2: 読み出しの関数を 2 つの呼び方に分ける（D3（仮）・D6（仮）・D14（仮））

- [x] 2.1 `satellite_read.rs` の `read_page` から、種類と期間を受けて承認・印・消した記録・欄の除去を当てた後の記録（記録ごとのバイト列・表現のハッシュ・内容ハッシュ・除いた欄の一覧）を集める関数を切り出す。ページで区切るか（1,001 件取って 1,000 件を返す今の形）と、「始まりの時刻と識別子の組を上限にして、最初から読む」呼び方（滞在の場所の材料。D14（仮））と、論理ソースと由来の絞り込み（導いた結果は滞在が `s01-stay`・`origin='derived'`、場所が `s01-place`）を引数で選べるようにする。承認・印・消した記録・消した滞在の時間・欄の除去の照会は 1 か所のまま（複製しない）。
  `read_page` はこれを呼ぶ形にし、振る舞いは変えない。台帳の記録の行を書く関数に役割（`returned`・`used`）を渡せるようにする。
  テスト（`crates/server/src/ch38_gate_tests.rs`。名前は `ch38_gate_` で始める。印なし）: 同じ種類と期間で、ページで区切らずに集めた記録のバイト列が、記録を読むエンドポイントのレスポンスから切り出したバイト列と 1 件ずつ一致する（`stay` と `place`。「出さない」の印のある滞在・消した滞在の時間の場所の記録を含む材料で）/ 論理ソースと由来の絞り込みで書庫の訪問とほかの論理ソースの `place` の記録が落ちる / 始まりの時刻と識別子の組を上限にした呼び方で、上限と同じ始まりの時刻で識別子が後の滞在は材料に入らない
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch38_gate_ && test "$(cargo test -p ashiato-server ch38_gate_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_ && test "$(cargo test -p ashiato-server st45_ -- --list 2>/dev/null | grep -c ": test$")" -ge 78'` rc=0

## Task 3: 解析した値から場所の記録を組み、最初に居た日と名前の無い所を計算する（D7（仮）・D8（仮）・D13（仮））

- [x] 3.1 `places.rs` に、承認・印・欄の除去を当てた後の解析した値（と出来事の時刻・地域・取り込みの時刻）から `StoredPlaceRecord` を組む関数（`parse_place_record` を解析した値の JSON の文字列に当てる。`{}` は読めずに落ちる）と、当たった滞在の一番早い始まりの日本時間の日を出す関数を足す。
  `satellite_derived.rs` に、場所の記録と滞在（`StayPoint`。解析した値の `lat`・`lon` と `stay_store::span_of`）と場所の作った順（`core.place` の `seq`）から、滞在ごとの場所と、場所ごとの最初・最後に居た日と合計の分を出す純粋な関数を置く（`places_and_targets` の名前・広さ・座標の版の決め方と `assign`・`summarize` の丸めを使う。複製しない）。名前か座標の記録が 1 件も無い場所は的にしない（C14）。
  名前の無い所（D13（仮））: `places.rs` の `candidates` を、滞在ごとのまとまりの番号とまとまりに最初に入った滞在を返す関数と、それを `Candidate` に組む部分に分け、`candidates` の答えは変えない。`satellite_derived.rs` の計算は、登録した場所に当たらなかった代表点のある滞在をその関数でまとめ、滞在ごとの `place_kind` `unnamed` と識別子（最初に入った滞在の記録の識別子）、まとまりごとの最初・最後に居た日と合計の分を出す。
  `places_view` と `candidates_of` は変えない。
  テスト（`crates/server/src/ch38_calc_tests.rs`。名前は `ch38_calc_` で始める。印なし）: 場所の記録の原文と、その解析した値から組んだ記録が同じ（名前・座標・広さ・補足の記録ごと）/ `{}` の記録は落ち、名前の無い場所は的にならない / 最後の座標の記録が落ちると前の版が今まで続き、最後の名前の記録が落ちると前の名前になる / 最初に居た日は始まりの日、最後に居た日は終わりの日（日をまたぐ滞在）/ 合計と最後に居た日が `view_with_stays` の同じ材料の値と一致する /
  名前の無い所のまとまりの数と、まとまりごとの最初・最後に居た日と合計の分が、同じ材料の `candidates_view` と一致する / 識別子はまとまりに最初に入った滞在の識別子 / 後に始まる滞在を足しても前の滞在の識別子が変わらない
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch38_calc_ && test "$(cargo test -p ashiato-server ch38_calc_ -- --list 2>/dev/null | grep -c ": test$")" -ge 8 && scripts/quiet-run ct -- cargo test -p ashiato-server places_tests:: && test "$(cargo test -p ashiato-server places_tests:: -- --list 2>/dev/null | grep -c ": test$")" -ge 150'` rc=0

## Task 4: 滞在の場所のエンドポイントと、衛星向けの契約を 1.3 に上げる（D1・D4・D9・D11（仮）・D12（仮）・D13（仮）・D14（仮））

- [ ] 4.1 `satellite_api.rs` に `GET /satellite/v1/stay-places` のハンドラを足し、`lib.rs` の router に固定の文字列の `.route(` で足す（メソッド違いは既存の `method_not_allowed`）。パラメータの読み方とエラーの順（`invalid_query` → `not_approved` → `invalid_cursor`）、期間（始まりの時刻が `from` 以上 `to` 未満）・並び・1,000 件のページ・カーソル（`kind` の欄に `@stay-places`。D11（仮））は spec のとおり。
  材料は Task 2 の関数で集めた `s01-stay`（始まりの時刻の順でそのページの最後の滞在までの全部。`from` より前を含む。D14（仮））と `s01-place`（全期間の全部）、計算は Task 3。材料にした記録を全部、役割 `used` で台帳に書く（D12（仮）・D14（仮））。リクエストの行は `endpoint = '/satellite/v1/stay-places'`・`kinds` に `stay` と `place`・返した件数は滞在の数。
  `access_log::middleware` が行を書かずハンドラが同じトランザクションで書くエンドポイントの一覧に、このエンドポイントを足す。
  経路を足すのと同じ Task で衛星向けの契約に載せる（経路と契約の一致の試験を赤のままにしない）: `docs/satellite-api/versions.json` の版 1 を `1.3` にし、`SatelliteApiDoc` にこのエンドポイント（パラメータ・本文の型・エラーの種別。説明に「登録した場所に当たらない滞在は名前の無い所（`place_kind` `unnamed`。識別子はまとまりに最初に入った滞在の識別子で、前に始まる滞在や登録した場所が変わったとき・本体が滞在を作り直したときに変わりうる）」「日は日本時間」「カーソルは不透明な文字列」）を載せ、`docs/satellite-api/v1/openapi.json` と `README.md` を bin で生成し直す。
  版の値 `1.2` を固定している既存のテスト（`st42_tests.rs` の契約の版・版の一覧の材料・`/me` の本文・漏れの検査の値、`st38_declare_tests.rs`、`st45_` のテストに版の値があればそれも）を `1.3` に、食い違いの書き換え先 `1.3` を `1.4` に直す。印 `衛星向けの契約は宣言の口を載せ、版は 1.2` の名前は変えない（確かめる値だけ `1.3`）。契約のページの Scenario（`衛星向けの契約のページは、口・資格情報の渡し方・断りの種別・版・許諾を示す`）の確かめに `GET /satellite/v1/stay-places` を足す
  テスト（`crates/server/src/ch38_stay_places_tests.rs`。名前は `ch38_stay_places_` で始める）: `滞在ごとに、当たった登録した場所の識別子と名前が返る`・`2 つの場所の広さに入る滞在は近い方に当たり、同じ距離なら先に登録した場所に当たる`・`座標を変えた場所には、滞在の始まりの時刻の座標で当てる`・`同じ材料で、本体の場所の画面と同じ場所に当たる`・
  `代表点を持たない滞在は、どの場所にも当たらない`・`書庫の訪問は、滞在の場所の結果に出ない`・`最後に書いた座標や名前の記録が読めないときは、読める中で最後の記録で当てる`・`前の日に始まり境目をまたぐ滞在は、始まりの日の期間にだけ返る`・`1,000 件を超える期間はカーソルで読める`・`滞在の場所のパラメータの誤りとカーソルの誤りは拒否される`・
  `名前の無い所は、まとまりに最初に入った滞在の識別子で返る`・`登録した場所に当たった滞在は、名前の無い所のまとまりに入らない`・`前に始まる滞在を消すと、名前の無い所の識別子が変わる`・`名前の無い所を決めるために、期間より前に始まる滞在も計算の材料として台帳に残る`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch38_stay_places_ && test "$(cargo test -p ashiato-server ch38_stay_places_ -- --list 2>/dev/null | grep -c ": test$")" -ge 14'` rc=0 /
  `scripts/quiet-run contract -- tools/check-satellite-contract.sh` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st42_ && test "$(cargo test -p ashiato-server st42_ -- --list 2>/dev/null | grep -c ": test$")" -ge 36 && scripts/quiet-run ct -- cargo test -p ashiato-server st38_declare_ && test "$(cargo test -p ashiato-server st38_declare_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` rc=0

## Task 5: 場所ごとの期間のエンドポイント（D1・D4・D8（仮）・D10（仮）・D13（仮））

- [ ] 5.1 `satellite_api.rs` に `GET /satellite/v1/place-periods` のハンドラを足し、router に足す。材料は Task 2 の関数で集めた全期間の `s01-stay` と `s01-place`、計算は Task 3。名前の無い所（D13（仮））も同じ形で `places` に入れる。並びは登録した場所と名前の無い所を混ぜて最初に居た日の古い順、同じなら `place_id` の順で、ページで区切らない。`since` は材料の滞在の一番早い始まりの日（無ければ `null`）。
  材料にした記録を全部、役割 `used` で台帳に書く。リクエストの行は `endpoint = '/satellite/v1/place-periods'`・`kinds` に `stay` と `place`・期間とカーソルは空・返した件数は場所の数。middleware のエンドポイントの一覧にも足す。
  同じ Task で `SatelliteApiDoc` に載せ（説明に「場所ごとの期間はページで区切らない」「最初に居た日に書庫の訪問を数えない」「名前の無い所も `place_kind` `unnamed` で入る」）、契約とページを生成し直す（版は Task 4 の `1.3` のまま）。契約のページの Scenario の確かめに `GET /satellite/v1/place-periods` を足す
  テスト（`crates/server/src/ch38_place_periods_tests.rs`。名前は `ch38_place_periods_` で始める）: `場所ごとに、最初と最後に居た日と合計の分が返る`・`日をまたぐ滞在は、始まりの日を最初に居た日に、終わりの日を最後に居た日に数える`・`当たった滞在の無い場所は返らない`・`滞在が無ければ since は null で places は空`・`最後に居た日と合計の分は、本体の場所の画面と同じ値になる`・
  `書庫の訪問は最初に居た日にも比べた期間の始まりにも数えない`・`場所ごとの期間は最初に居た日の順に並ぶ`・`名前の無い所のまとまりは、本体の画面の名前の無いよく居た所と同じになる`・`名前の無い所の識別子は、ページをまたいでも場所ごとの期間とも同じになる`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch38_place_periods_ && test "$(cargo test -p ashiato-server ch38_place_periods_ -- --list 2>/dev/null | grep -c ": test$")" -ge 9'` rc=0 /
  `scripts/quiet-run contract -- tools/check-satellite-contract.sh` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st42_ && test "$(cargo test -p ashiato-server st42_ -- --list 2>/dev/null | grep -c ": test$")" -ge 36'` rc=0 /
  `bash -c 'cargo run -q -p ashiato-server --bin satellite_api -- contract 1 | jq -e ".info.version == \"1.3\" and (.paths | has(\"/satellite/v1/stay-places\")) and (.paths | has(\"/satellite/v1/place-periods\"))" >/dev/null'` rc=0

## Task 6: 承認・印・経路と台帳と読み出しの記録（D2（仮）・D3（仮）・D4・D5（仮））

- [ ] 6.1 2 つのエンドポイントについて、承認の片方だけ・「出さない」の印（滞在と場所の名前の記録）・本人が消した滞在・消した滞在の時間で中身が空になった場所の記録・衛星でない資格情報の扱いと、台帳の行（エンドポイント・使った種類・`used` の行・拒否したときは記録の行なし）と読み出しの記録の行が spec のとおりになることを確かめ、足りないところを直す。
  台帳か読み出しの記録に書けないときは 500 `{"error": "internal"}` で場所も滞在も返さず、別のトランザクションで結果 `internal` のリクエストの行を書き直す（ST45 の作り方に合わせる）
  テスト（`crates/server/src/ch38_audit_tests.rs`。名前は `ch38_audit_` で始める。表現のハッシュは同じときに `kind=stay`・`kind=place` で読んだレスポンスから切り出したバイト列で計算する）: `導いた結果は、材料の種類の片方だけの承認では返らない`・`「出さない」の印のある滞在は、導いた結果の計算に入らない`・`原文には名前があっても、衛星に中身を返さない場所の記録の名前は渡らない`・`名前の記録に「出さない」の印がある場所は、その名前で返らない`・`本人が消した滞在は、導いた結果の計算に入らない`・`導いた結果のエンドポイントは、衛星でない資格情報では通らない`・
  `導いた結果のリクエストは、エンドポイントと使った種類つきで台帳に残る`・`導いた結果の計算に使った記録は、当たらなかったものも含めて全部 used の行で残る`・`導いた結果のリクエストを拒否したときは、記録の行を残さない`・`導いた結果のリクエストで台帳に書けないときは、場所も滞在も返さず internal の 1 行だけが残る`・`導いた結果のエンドポイントへのリクエストも、口の名前つきで 1 リクエスト 1 行残る`。
  加えて印なしで: 読み出しの記録に書けないときの 500 / 滞在の場所の 1 ページの `used` の行が、始まりの時刻の順でそのページの最後の滞在までに始まる読める滞在の数と読める場所の記録の数の和になる / カーソルを付けたリクエストの直前に承認を取り消すと 403 / 内部の API（`GET /places` を含む）は衛星の資格情報で今どおり 403
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch38_audit_ && test "$(cargo test -p ashiato-server ch38_audit_ -- --list 2>/dev/null | grep -c ": test$")" -ge 15 && scripts/quiet-run ct -- cargo test -p ashiato-server access_ && test "$(cargo test -p ashiato-server access_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` rc=0

## Task 7: 全体

- [ ] 7.1 `cargo fmt --all -- --check`・`cargo clippy --workspace --all-targets -- -D warnings`・`cargo test --workspace`・契約の検査・移行の検査・Scenario の突き合わせ・縦串
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && scripts/quiet-run all -- cargo test --workspace'` rc=0 /
  絞った検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch38_'` rc=0 /
  `bash -c 'tools/check-openapi.sh && tools/check-satellite-contract.sh && tools/check-migrations.sh && tools/check-log-private.sh && tools/check-secrets.sh && python3 scripts/check_scenarios.py . ch38-satellite-derived-reads'` rc=0 /
  `scripts/quiet-run smoke -- tools/smoke.sh` rc=0

## 人間の確認待ち（確認バッチ）

- [ ] 8.1 本人の DB で、本体が導いた滞在（`s01-stay`・`origin='derived'`・消していないもの）の全期間の件数と、本体の場所の記録（`s01-place`）の件数を数え、`GET /satellite/v1/place-periods` 1 回あたりの台帳の `used` の行の数（滞在の数＋場所の記録の数）と、`GET /satellite/v1/stay-places` で直近の 1 週を読む 1 ページあたりの `used` の行の数（そのページの最後の滞在までに始まる滞在の数＋場所の記録の数。D14（仮））と、場所ごとの期間の `places` の件数（登録した場所と名前の無い所の合計。D10（仮））とバイト（1 行 271 B で見積もる）を design の「Risks」に「1 回の量:」で始まる行として書く。lookback が週に 1 回ずつ呼ぶとしたときの年の量が ST45 の年 約 48 GB の 1 割を超えるなら、D5（仮）の形は保ち、`docs/handoff/ST31.md` に申し送る（design D5（仮）・D10（仮）・D12（仮）・D14（仮））
  > 物理: realdata（本人の滞在と場所の記録の量は本人の手元の DB にだけあり、テストの材料で再現できない）
