# ST45 実装タスク — 承認した種類だけを衛星が読め、読んだ記録が残る

読む順: `deep.md`（Q1〜Q4。本人の答え）→ `defaults.md`（C1〜C18）→ このファイル → `specs/satellite-platform/spec.md` → `specs/data-sensitivity/spec.md` → `design.md` → `premises.md` → `docs/handoff/ST45.md` → `CLAUDE.md`。

**前提**: requires の ST42 は archive 済みで main にある。ST38（承認・欄の表・契約 1.1）と ST24（「出さない」の印・時間帯・重複の行の印）は、下流の PR の head で gate を通った SHA を下流の入口が取り込む（`python3 scripts/story_deps.py included ST45 ST38` と `… ST45 ST24` で確かめる）。この 2 つの archive は待たない。

検証は各タスクの本文に書いてある。「動いた」ではなくコマンドと終了コードで判定する。DB を使う検査は `docker compose up -d db` が前提。
件数つきの検証は、テストを走らせた後に `-- --list` の本数が下限以上かを同じコマンドの中で見る（0 本でも rc=0 になるため）。一時ファイルは `$TMPDIR` に書く（`/tmp` の固定名を使わない）。

## Global Constraints

- **テストには `Scenario: <名前>` の印を置く。** Rust はコメント（`// Scenario: …`）、bash は `echo "== Scenario: …"`、e2e は `// Scenario: …`。`scripts/check_scenarios.py` が spec の全 Scenario と突き合わせる。印の名前は spec の `#### Scenario:` と**一字一句合わせる**
- **この change で新しく印を置く Scenario は 67 本**: satellite-platform の ADDED 19 本と MODIFIED で足した 2 本（`記録を読むエンドポイントへのリクエストは、返したステータスのとおりに 1 リクエスト 1 行で残る`・`読み出しの記録に書けないときは、記録を読むエンドポイントは記録を返さず、台帳に結果 internal の行が残る`）、data-sensitivity の ADDED 44 本、名前を変えた 2 本（`衛星向けの契約は宣言の口を載せ、版は 1.2`・`節の頭に、承認した種類は衛星が読めて、書き込みはまだできないことが出る`。前の名前の印は消す）。全部このファイルのどこかの Task が名指しする。
  MODIFIED で本文の値だけを直した Scenario（版の値 `1.1` → `1.2`、節の頭の文）と、data-sensitivity の MODIFIED「本システムは記録の写しを拠点外に置かない」の 2 本の印は、既存のテスト（ST42・ST38・ST29 ほか）が持っている。**名前を変えない・印を消さない**。確かめる値と文だけを直す（Task 9・Task 10）
- **本人の決定（下流は変えない）**: Q1 消した滞在の時間に入る記録は、撮影位置と文字列の中の座標の両方を除く（書き出しと同じ範囲。D24（仮）で緯度経度を持ちうる論理ソースは中身ごと）/ Q2 読んだ台帳は全記録の書き出しに入れる（画面は作らない）/ Q3 期間は始まりの時刻が期間に入るものだけ返す（D25）/ Q4 位置を承認していない衛星には、PC の URL と題名・ひとことの座標も除く。
  聞かない既定: C1〜C18（design の対応表）。仮: D4・D5・D7・D8・D11〜D19・D24（反転条件は design）
- **衛星が記録を読む経路は `GET /satellite/v1/records` の 1 つだけ。** 内部の API を衛星の資格情報に開けない（`access_log::middleware` の内部の API の判定を変えない）。承認・印・欄の除去・台帳は `satellite_read::read_page` の 1 か所だけで行い、ハンドラに書かない（D2・D26）
- **記録を 1 件でも返すときは、台帳のリクエストの行と記録の行と読み出しの記録の行が、同じトランザクションで commit 済みであること**（D8（仮））。レスポンスを組んでから書く・書けなくても返す、の形にしない
- **欄の表（`core.kind_field`）の行を足さない・変えない**（D13（仮））。原文（`raw`）は衛星に渡さない（D6）
- **文字列の中の座標の形を Rust に写さない。** 書き出しの `export::coord_in_raw_sql` を文字列ごとに SQL で当てる（D14（仮））。消した滞在の時間で中身ごと除くかは書き出しの `export::NO_COORD_SOURCES` で決める（D24（仮）。一覧を写さない）。書き出しの関数の意味（`has_coordinates_sql`・`excluded_sql`・`overlap_sql` が選ぶ行）を変えない —— 使い回すために引数を足すのはよいが、書き出しの既存のテスト（`export_` で始まるもの）が今のまま通ること
- **名前は統一する**: エンドポイント `/satellite/v1/records`、クエリパラメータ `kind`・`from`・`to`・`cursor`、本文 `records`・`next_cursor`、記録のフィールド `id`・`logical_source`・`kind`・`event_time`・`end_time`・`tz_offset_min`・`tz_id`・`origin`・`schema_version`・`payload`、
  エラーの種別 `invalid_query`・`unknown_kind`・`field_only_kind`・`not_approved`・`invalid_cursor`（と既存の `unauthorized`・`not_satellite`・`internal`）、
  表 `core.satellite_read_request`・`core.satellite_read_record`、書き出しのファイル `satellite_read_requests.jsonl`・`satellite_read_records.jsonl`、除いた理由 `kind:<種類の名前>`・`no-location`・`erased-stay`（場所は JSON Pointer。値全体を `{}` にしたときは空の文字列）、時刻の文字列は秒の小数 6 桁の UTC（`2026-11-10T00:00:00.000000Z`）、
  モジュール `crates/server/src/satellite_read.rs`（と `satellite_read/strip.rs`）、テストの接頭辞 `st45_`（Rust。`crates/server/src/st45_*_tests.rs`）
- **衛星の識別子の文字列・資格情報の値・リクエストのパラメータの文字列を、台帳・読み出しの記録・ログに出さない**（テストの値も偽の値だけ）
- **壊してはいけないもの**（Story）: ST28 の読み出しの記録（既存の行の形と、内部の API の 1 リクエスト 1 行）・ST24 の「出さない」の印（付け外しと束ねた形）。ST42・ST38 の衛星向けのエンドポイントとテストは版の値のほかは変わらず通る。書き出しの既存のテストは変わらず通る
- **新しい Rust の crate・npm の依存を足さない。** 移行は 1 対（`YYYYMMDDHHMM_satellite_read_ledger.sql` と `.down.sql`）で `migrations/ORDER` の末尾に 1 行（D21 で索引を足すなら同じ移行に入れる）
- **書き換え禁止の検査・偽データ・縦串のシナリオは Story ごとの新しいファイル**（`tools/check-immutable.d/`・`tools/seed.d/`・`tools/smoke.d/`）に置き、共有のスクリプトの本体に書き足さない
- **長いコマンドは `scripts/quiet-run`**（cargo test・e2e）。直している途中は `-p ashiato-server st45_<接頭辞>` に絞って走らせ、通ったら最後に Task 12 の全体を走らせる

## Task 1: 読んだ台帳の表と追記のみ（D18（仮））

- [x] 1.1 `migrations/<YYYYMMDDHHMM>_satellite_read_ledger.sql`（と `.down.sql`）を足し、`migrations/ORDER` の末尾に 1 行。`core.satellite_read_request`・`core.satellite_read_record` を D18（仮）の列で作る（当て直せる形）。`UPDATE`・`DELETE`・`TRUNCATE` を拒むトリガ（ST28 の `core.access_log` と同じ形）。`grants.sql` でアプリの役割に `SELECT, INSERT` と `seq` の `USAGE` だけを渡す。
  `tools/check-immutable.d/<移行と同じ時刻>_st45-satellite-read.sh` を足す（ST29・ST38 のファイルと同じ形。アプリの接続で 2 つの表の行の `UPDATE`・`DELETE`・`TRUNCATE` が拒まれることを見る）
  テスト（`crates/server/src/st45_ledger_tests.rs`。名前は `st45_ledger_` で始める）: `台帳の行は更新も削除もできない`・移行を 2 回当てても表と制約が同じ（印なし）
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_ledger_ && test "$(cargo test -p ashiato-server st45_ledger_ -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` rc=0 /
  `scripts/quiet-run immutable -- tools/check-immutable.sh` rc=0 / `tools/check-migrations.sh` rc=0

## Task 2: 欄の除去の関数（D14（仮）・D15（仮）・D24（仮））

- [x] 2.1 `crates/server/src/satellite_read/strip.rs` を足す。入力は解析した値・論理ソースの名前と今の種類・衛星の読む承認の集まり・欄の表の解析した値の行・「消した滞在の時間に入るか」、出力は除いた後の値と除いた欄の一覧（JSON Pointer と理由）。
  規則は spec の 3 つの除く Requirement と D14（仮）・D15（仮）・D24（仮）のとおり: 欄の表に当たる欄は表の種類の承認で決め、`*#coords` は座標を見つけた文字列の欄を除く。表に当たらない欄は、種類が `location`・`stay`・`place` でなく位置の承認が無ければ、座標の名前の欄と座標を見つけた文字列の欄を除く。消した滞在の時間なら、承認を問わず、論理ソースが `export::NO_COORD_SOURCES` にあれば座標の名前と文字列の欄を除き、無ければ値全体を `{}` にする（理由 `erased-stay`）。
  「座標を見つけた値の欄」は、文字列の値と数値だけの配列（数値を `,` でつないだ文字列）を集めて `export::coord_in_raw_sql` を `unnest` に当てる 1 回の照会で決める（関数は照会の結果を受け取る形にし、照会は呼び出し側が同じトランザクションで投げる）。欄ごと除くのは、その文字列を持つ一番近いオブジェクトのキー（配列の中なら配列を持つキーごと）。一番外側が文字列か配列なら `{}`。空になったオブジェクトは残す
  テスト（`crates/server/src/st45_strip_tests.rs`。名前は `st45_strip_` で始める。印なし）: 座標の名前（`Lat`・`LONGITUDE`・`lngE7`・`latitude_deg`・`plate`）の判定が `export::coord_in_payload_sql` の判定と DB で一致する / 書き出しの座標の形ごとの材料（`export_file_tests.rs` の小数の組・`!3d!4d`・`!2d!3d`・度分・`lat=`・plus code・`%2C` で符号化した組）を文字列の欄に入れると欄ごと除かれ、形を持たない文字列（`v=1.2.3`・`2026-12-04 10:00`）と数値の配列（`[5, 12]`）は除かれない / 数値だけの配列 `[35.6812, 139.7671]` は除かれる / 1 つの欄に 2 つの理由が当たるときの理由の順 /
  深い入れ子の名前の欄・配列の中の文字列・一番外側が文字列の値 / 欄の表の `photo-location` の欄は位置の承認でなく写真の位置の承認で決まる / 消した時間で `NO_COORD_SOURCES` に無い論理ソースは `{}` で、ある論理ソースは欄ごと / 除いた欄の一覧の場所と理由
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_strip_ && test "$(cargo test -p ashiato-server st45_strip_ -- --list 2>/dev/null | grep -c ": test$")" -ge 7'` rc=0

## Task 3: 記録を読むエンドポイント・承認・期間とページ（D1〜D5（仮）・D25・D26・D8（仮）の書き方）

- [x] 3.1 `crates/server/src/satellite_read.rs` に `read_page` を置き、`satellite_api.rs` に `GET /satellite/v1/records` のハンドラを足して `lib.rs` の router に固定の文字列の `.route(` で足す（メソッド違いは既存の `method_not_allowed`）。
  パラメータの読み方・エラーレスポンスの順・期間（出来事の時刻が `from` 以上 `to` 未満）・並び（`event_time, id`）・1,001 件取って 1,000 件を返すページ・カーソル（D5（仮）。署名しない base64url の JSON）・承認（D3。同じトランザクションで確かめる）・重複の行をまとめないこと（D7（仮））を実装する。この Task から、欄の除去（Task 2 の関数。消した滞在の時間は Task 6 まで「入らない」として呼ぶ）を通した記録だけを返す。
  台帳のリクエストの行・記録の行と、読み出しの記録の行を同じトランザクションで書いてから返す（D8（仮））: `access_log::middleware` は、このエンドポイントで衛星の資格情報を通したリクエストの行を書かず、ハンドラが `AccessLog` の新しい「トランザクションで書く」関数で書く。`access_log.rs:171` の注記を直す。
  D26 の検査: `satellite_api.rs` のソースに `core.event` の文字列が無いことを grep で確かめるテストを 1 本置く（印なし）
  テスト（`crates/server/src/st45_read_tests.rs`。名前は `st45_read_` で始める）: `承認した種類の記録が、出来事の時刻の順に返る`・`同じ時刻の記録は識別子の順に返る`・`前の日に始まり境目をまたぐ滞在は、次の日だけの期間に返らない`・`続けて読む 2 つの期間で同じ記録は 2 回返らない`・
  `1,000 件を超える期間はカーソルで読み、次のページのあるレスポンスは 1,000 件ちょうど`・`ページの区切りの直前で承認を取り消すと、カーソルを付けたリクエストは拒否される`・`パラメータが足りない・期間が逆のリクエストは invalid_query で拒否される`・`知らない種類と欄だけの種類は承認より先に拒否される`・`読む承認の無い種類は not_approved で拒否され、件数も返らない`・
  `別のリクエストのカーソルを渡すと invalid_cursor で拒否される`・`知らない名前のクエリパラメータは無視される`・`印の無い重複の行は、まとめずにどちらも返る`・`衛星でない資格情報では記録を読むエンドポイントは通らない`・
  `承認した種類の記録だけが返り、承認していない種類は返らない`・`承認を取り消すと、次のリクエストから返らない`・`種類を選び直した製品の記録は、選び直した後の種類の承認で返る`・`外部 AI は最初の承認に無い種類を読めない`・`衛星の資格情報では主観の内部の API は通らない`・
  `記録を読むエンドポイントへのリクエストは、返したステータスのとおりに 1 リクエスト 1 行で残る`・`読み出しの記録に書けないときは、記録を読むエンドポイントは記録を返さず、台帳に結果 internal の行が残る`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_read_ && test "$(cargo test -p ashiato-server st45_read_ -- --list 2>/dev/null | grep -c ": test$")" -ge 21'` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server satellite_ && test "$(cargo test -p ashiato-server satellite_ -- --list 2>/dev/null | grep -c ": test$")" -ge 40'` rc=0（ST29・ST42 の衛星のテストが今のまま通る。内部の API のすべてで衛星の 403 を確かめるテストを含む）

## Task 4: 印・重複の行の印・消した記録と、書庫の印付けの隙間（D11（仮）・D12（仮））

- [x] 4.1 `read_page` の照会に、印・重複の行の印（ST24 の `withhold::folded_by_hash_sql`・`folded_visit_sql`。消した行も含める）・消した記録・本文ごと消した記録の除外を足す。`LocationScope` の範囲の記録で、有効な印の時間帯か印を持つ今読める滞在の時間（ST24 の `in_withheld_time_sql` を `pub(crate)` にして使う）か、本人が消した滞在の時間に入るものも除く。
  除いた記録はページで区切る前に除く（Task 3 のページの不変条件を崩さない）
  テスト（`crates/server/src/st45_withhold_tests.rs`。名前は `st45_withhold_` で始める。書庫の格納の後の印付けがまだ走っていない状態は、記録を直に入れて印の列を空のまま置いて作る）: `印のある記録は、承認があっても返らず、何も知らされない`・`重複の行のうち消した行だけが印を持つ記録も返らない`・`同じ内容ハッシュの行の一方に印があれば、もう一方も返らない`・
  `印の時間帯に入る書庫の位置は、印がまだ付いていなくても返らない`・`消した滞在の時間に入る書庫の位置は、削除の印がまだ付いていなくても返らない`・`消した記録と本文ごと消した記録は返らない`・`印のある記録が続く期間でも、記録の無いレスポンスにカーソルは付かない`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_withhold_ && test "$(cargo test -p ashiato-server st45_withhold_ -- --list 2>/dev/null | grep -c ": test$")" -ge 7 && scripts/quiet-run ct -- cargo test -p ashiato-server st24_ && test "$(cargo test -p ashiato-server st24_ -- --list 2>/dev/null | grep -c ": test$")" -ge 104'` rc=0

## Task 5: 承認していない種類の欄を除いて渡し、記録の形を固定する（D6・D7（仮）・D13（仮）・D15（仮））

- [x] 5.1 `read_page` が Task 2 の関数に、欄の表（`core.kind_field` の `part = 'parsed'` の行。`source_pattern` を名前か前置きで当てる）と衛星の読む承認の集まりを渡す。記録の JSON は記録ごとに 1 回だけバイト列にし、レスポンスに `RawValue` で埋め込む（D6）。記録のフィールドは spec の 10 個だけ。時刻は秒の小数 6 桁の UTC で `Z`、`end_time` は列だけから作る
  テスト（`crates/server/src/st45_fields_tests.rs`。名前は `st45_fields_` で始める）: `写真を承認し写真の位置を承認していない衛星には、撮影位置を除いて写真を渡す`・`欄を除いて渡しても、DB の記録は書き換わらない`・`写真の位置も承認した衛星には、撮影位置を渡す`・`位置を承認していない衛星には、PC の閲覧の URL と題名の座標を欄ごと除く`・
  `位置を承認していない衛星には、ウィンドウの題名と URL・ひとことの座標を欄ごと除く`・`原文には無く解析した値の文字列にだけある座標も除く`・`位置を承認していない衛星には、欄の表に無い座標の名前の欄もどの深さでも除く`・`配列の中の文字列に座標があれば、その配列を持つキーごと除く`・`書庫の閲覧の URL の座標も、位置を承認していない衛星には欄ごと除く`・
  `位置を承認した衛星には、文字列の欄の座標も座標の名前の欄も渡す`・`位置・滞在・場所の種類の記録は、その種類の承認で座標ごと渡す`・`登録簿のどの論理ソースも、位置が中身の種類か除く側のどちらかで扱われる`（登録簿の全論理ソースを DB から読む。名前を手で並べない）・
  `記録は決まったフィールドだけを持つ`・`終わりの時刻を持つ記録は end_time を返す`・`続いた時間のキーだけを持つ記録の end_time は null`・`欄を除いた記録に、除いたことは添えられない`・`前の版・文字起こし・原本は記録を読むエンドポイントで返らない`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_fields_ && test "$(cargo test -p ashiato-server st45_fields_ -- --list 2>/dev/null | grep -c ": test$")" -ge 17'` rc=0

## Task 6: 消した滞在の時間に入る記録の座標を除く（D16（仮）・D17（仮）・D24（仮））

- [x] 6.1 `export/excluded.rs` の幅の計算を、座標の有無で絞らない形でも呼べるようにし（引数を足す。書き出しの呼び出しは今の形のまま）、`read_page` がページの記録の識別子について「幅が本人の消した滞在の時間と重なるか」を引いて Task 2 の関数に渡す。次の記録はページの外の記録も見る
  テスト（`crates/server/src/st45_erased_tests.rs`。名前は `st45_erased_` で始める）: `消した滞在の時間の動画とスクリーンショットは、写真の位置の承認があっても中身を渡さない`・`消した時間の前に始まり、長さで重なる動画の中身も渡さない`・`消した時間の前に始まり重なるウィンドウの題名も除く`・
  `消した滞在の時間の PC の閲覧と主観は座標の欄を除き、場所は中身を渡さない`・`消した滞在の時間でも、緯度経度を持たない論理ソースの座標の無い欄はそのまま渡す`・`登録簿のどの論理ソースからも、消した滞在の時間の座標は渡らない`（登録簿の全論理ソースを DB から読む）・`消した滞在の時間の外の写真は、承認どおりに撮影位置を渡す`・
  `消した滞在を戻すと、次のリクエストから座標を渡す`・`作り直しで消えた滞在の時間では、座標を除かない`。加えて印なしで: ページの最後の記録の幅がページの外の次の記録で決まる
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_erased_ && test "$(cargo test -p ashiato-server st45_erased_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10 && scripts/quiet-run ct -- cargo test -p ashiato-server export_ && test "$(cargo test -p ashiato-server export_ -- --list 2>/dev/null | grep -c ": test$")" -ge 136'` rc=0

## Task 7: 台帳に残るもの・書けないときの 500（D8（仮）・D18（仮））

- [x] 7.1 台帳のリクエストの行（書いた順の番号・時刻・結果・件数・種類・期間・カーソルの位置・サーバの版）と記録の行（利用者・内容ハッシュ・表現のハッシュ・除いた欄の一覧）が spec のとおり残ることを確かめ、足りないところを直す。どこかで落ちたら、トランザクションを捨てて `internal` のリクエストの行と状態 500 の読み出しの記録の行を、それぞれ別のトランザクションで書き直す（D8（仮））
  テスト（`crates/server/src/st45_audit_tests.rs`。名前は `st45_audit_` で始める。記録の行の表に書けない状態は、ST29・ST44 が読み出しの記録を書けなくする作り方に合わせて作る。表現のハッシュはレスポンスの本文のバイト列から `records` の n 件目を切り出して計算する）: `読んだ記録が、時刻・衛星・資格情報の 1 本・種類・期間つきで台帳に残る`・`表現のハッシュは、レスポンスから切り出した記録のバイト列の SHA-256 と一致する`・`除いた欄の一覧は、場所と理由を持つ`・
  `カーソルを付けたリクエストは、カーソルの位置を台帳に残す`・`拒否したリクエストと 0 件のリクエストも、リクエストした種類と期間つきで残る`・`引数の誤りで拒否したリクエストも、結果の種別つきで残る`・`台帳に書けないときは、記録を返さず 500 を返す`・`台帳に書けずに 500 を返したリクエストは、結果 internal の 1 行だけが残る`・
  `台帳は記録の読み出しにも衛星にも出ない`（内部の API の契約に載る GET のエンドポイントを契約から読んで全部呼ぶ）・`台帳には衛星の識別子の文字列も資格情報の値も残らない`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_audit_ && test "$(cargo test -p ashiato-server st45_audit_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10 && scripts/quiet-run ct -- cargo test -p ashiato-server access_ && test "$(cargo test -p ashiato-server access_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` rc=0

## Task 8: 台帳を書き出しに入れる（D20）

- [x] 8.1 `export.rs` の分類に `satellite_read_request`・`satellite_read_record` を `Include` で足し（列の一覧を足す）、説明書（`export/doc.rs`）の「入るもの」に 2 つのファイルを足す
  テスト（`crates/server/src/st45_export_tests.rs`。名前は `st45_export_` で始める）: `書き出しに 2 つの台帳のファイルが全列で入る`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_export_ && test "$(cargo test -p ashiato-server st45_export_ -- --list 2>/dev/null | grep -c ": test$")" -ge 1 && scripts/quiet-run ct -- cargo test -p ashiato-server export_ && test "$(cargo test -p ashiato-server export_ -- --list 2>/dev/null | grep -c ": test$")" -ge 136'` rc=0

## Task 9: 衛星向けの契約を 1.2 に上げる（D9）

- [x] 9.1 `docs/satellite-api/versions.json` の版 1 を `1.2` にし、`SatelliteApiDoc` に記録を読むエンドポイント（パラメータ・本文・記録の型・エラーの種別。説明に「1 回 1,000 件まで」「カーソルは不透明な文字列」「期間は出来事の時刻が `from` 以上 `to` 未満」「時刻は秒の小数 6 桁の UTC」）を載せ、`docs/satellite-api/v1/openapi.json` と `README.md` を bin で生成し直す。
  版の値 `1.1` を固定している既存のテスト（`st42_tests.rs` の契約の版・版の一覧の材料・`/me` の本文・漏れの検査の値、`st38_declare_tests.rs`）を `1.2` に直し、`st38_declare_tests.rs` の印 `衛星向けの契約は宣言の口を載せ、版は 1.1` を `衛星向けの契約は宣言の口を載せ、版は 1.2` に直す。
  spec の MODIFIED の Scenario で値が変わったもの（`衛星向けの契約のページは、口・資格情報の渡し方・断りの種別・版・許諾を示す`・`衛星向けの契約の版は、版の一覧の版で、渡した版番号に依らない`・`版の一覧と契約の版が食い違うと検査が落ちる`（書き換え先は `1.3`）・`確かめる口は、衛星の識別子・名前と受ける版の一覧を返す`・`今の木では、どの版も外す日を持たず、外す変更も無い`・`版の一覧に無い版の道は、版の一覧つきの 404 になる`）の確かめを新しい値に合わせる
  検証: `scripts/quiet-run contract -- tools/check-satellite-contract.sh` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st42_ && test "$(cargo test -p ashiato-server st42_ -- --list 2>/dev/null | grep -c ": test$")" -ge 36 && scripts/quiet-run ct -- cargo test -p ashiato-server st38_declare_ && test "$(cargo test -p ashiato-server st38_declare_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` rc=0 /
  `bash -c 'cargo run -q -p ashiato-server --bin satellite_api -- contract 1 | jq -e ".info.version == \"1.2\" and (.paths | has(\"/satellite/v1/records\"))" >/dev/null'` rc=0 /
  `bash -c '! git grep -n "版は 1.1" -- crates web tools'` rc=0

## Task 10: 設定画面の節の頭の文（D10）

- [x] 10.1 `web/src/messages.ts` の衛星の節の頭の文を、承認した種類は衛星が読めること・読んだ記録は戻らないこと・記録を書くことはまだできないことの文に直す（「承認しても…渡りません」と「記録を読むことも書くこともできません」を消す）。
  e2e: `web/e2e/st38-approvals.spec.ts` の印 `節の頭に、承認してもまだ渡らないことが出る` を `節の頭に、承認した種類は衛星が読めて、書き込みはまだできないことが出る` に直し、新しい文が見えて前の文が無いことを確かめる。`web/e2e/settings-satellites.spec.ts` の `設定画面に衛星と資格情報の節が出る` の確かめを新しい文に合わせる（印の名前は変えない）。
  録画のスクリプト `tools/recording/st38/st38-approvals.rec.ts`（`:80` 付近の頭の文の確かめ）も新しい文に直す
  検証: `scripts/quiet-run e2e -- bash -c 'cd web && npm run test:e2e -- st38-approvals.spec.ts settings-satellites.spec.ts'` rc=0 /
  `bash -c 'cd web && npx tsc --noEmit && npx vitest run && npm run lint'` rc=0 /
  `bash -c '! git grep -n -e "承認しても、読み出しと書き込みの口ができるまで" -e "記録を読むことも書くこともできません" -- web tools'` rc=0

## Task 11: 台帳の量と期間のインデックス（D19（仮）・D21）

- [x] 11.1 `tools/st45-ledger-volume.sh` を置く（DB の URL を引数か環境で受け、論理ソースごとの直近 30 日の 1 日あたりの件数と、想定（引数で変えられる。既定は「1 週間の `location`・`window`・`browser-history`・`app-usage` を 1 日 20 問」）から台帳の年の行数とバイトを出す。`--self-test` で材料の DB に当てて数を確かめる）。
  テスト用の DB で 1 回走らせ、結果を design.md の D19（仮）の節に「年の量:」で始まる行として書き足す。読み出しの関数の照会の `EXPLAIN` をテスト用の DB で見て、1 日分の期間の計画が `core.event` の Seq Scan なら移行に `(user_id, logical_source, event_time, id)` のインデックスを足す（足したか・足さなかった理由と `EXPLAIN` の要点を D21 に「インデックス:」で始まる行として書き足す）
  検証: `tools/st45-ledger-volume.sh --self-test` rc=0 / `tools/check-migrations.sh` rc=0 /
  `bash -c 'grep -q "^- 年の量:" openspec/changes/st45-satellite-read-gate/design.md && grep -q "^- インデックス:" openspec/changes/st45-satellite-read-gate/design.md'` rc=0

## Task 12: 全体

- [x] 12.1 `cargo fmt --all -- --check`・`cargo clippy --workspace --all-targets -- -D warnings`・`cargo test --workspace`・契約の検査・移行の検査・Scenario の突き合わせ・e2e の全体
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && scripts/quiet-run all -- cargo test --workspace'` rc=0 /
  絞った検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_'` rc=0 /
  `bash -c 'tools/check-openapi.sh && tools/check-satellite-contract.sh && tools/check-migrations.sh && tools/check-log-private.sh && tools/check-secrets.sh && python3 scripts/check_scenarios.py . st45-satellite-read-gate'` rc=0 /
  `scripts/quiet-run smoke -- tools/smoke.sh` rc=0 /
  `scripts/quiet-run e2e -- bash -c 'cd web && npm run test:e2e'` rc=0 /
  絞った検証: `scripts/quiet-run e2e -- bash -c 'cd web && npm run test:e2e -- st38-approvals.spec.ts settings-satellites.spec.ts'` rc=0

## 人間の確認待ち（確認バッチ）

- [x] 13.1 本人の DB に `tools/st45-ledger-volume.sh` を当て、台帳の年の量が NFR-9 の拠点外の保管（年 12 GB 前後）の 1 割を超えないかを見る（超えたら 1 件 1 行の形は保ち、台帳の量を ST31 の拠点外の保管の試算に入れて決め直す。design D19（仮）・deep.md Q5）
  > 物理: realdata（本人の DB の記録の量は本人の手元にだけあり、テストの材料で再現できない）
  > 結果: 確認バッチ 20261207-0900 で 年 約 48 GB（1 割を超えた）。反転条件どおり 1 件 1 行の形は保ち、design D19 の「年の量（本人の DB）」と `docs/handoff/ST31.md` の st45-satellite-read-gate Q5 に申し送った（`docs/verify/20261207-0900.md`・issue #424）

## Task 14: 台帳の除いた欄に、キーの座標を書かない（D27・深掘り Q6）

- [x] 14.1 `crates/server/src/satellite_read/strip.rs` の除いた欄（`Removed`）に、オブジェクトのキーに座標を見つけて除いた欄の印を持たせ、`crates/server/src/satellite_read.rs` が台帳の記録の行の `removed` を書くとき、その欄は `{"path": <キーを持つオブジェクトの場所>, "key": true, "reason": …}` にする（一番外側のオブジェクトのキーなら `path` は空の文字列。キーの名前は書かない。同じオブジェクトの下で 2 つ以上のキーを除けばキーごとに 1 組。値の欄・値全体を空にした組の形は今のまま）。衛星へ渡す値から除く場所（キーの欄ごと除く）は変えない。
  既存の試験の期待を直す: `crates/server/src/st45_erased_tests.rs` の `removed[0]`（`/visits/35.6812,139.7671` → `{"path": "/visits", "key": true, "reason": "erased-stay"}`）と `crates/server/src/st45_fields_tests.rs` の同じ形の期待（`no-location`）。
  テスト（`crates/server/src/st45_audit_tests.rs`。名前は `st45_audit_` で始める）: `キーの中の座標で除いた欄は、台帳にキーの名前を残さない`（台帳の記録の行の全列を文字列にして `35.6812`・`34.7025` が無いことも見る）
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_audit_ && test "$(cargo test -p ashiato-server st45_audit_ -- --list 2>/dev/null | grep -c ": test$")" -ge 11 && scripts/quiet-run ct -- cargo test -p ashiato-server st45_erased_ && test "$(cargo test -p ashiato-server st45_erased_ -- --list 2>/dev/null | grep -c ": test$")" -ge 11 && scripts/quiet-run ct -- cargo test -p ashiato-server st45_fields_ && test "$(cargo test -p ashiato-server st45_fields_ -- --list 2>/dev/null | grep -c ": test$")" -ge 18'` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && python3 scripts/check_scenarios.py . st45-satellite-read-gate'` rc=0
