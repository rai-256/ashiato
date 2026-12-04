# ST45 実装タスク — 承認した種類だけを衛星が読め、読んだ記録が残る

読む順: `deep.md`（Q1〜Q4。本人の答え）→ `defaults.md`（C1〜C18）→ このファイル → `specs/satellite-platform/spec.md` → `specs/data-sensitivity/spec.md` → `design.md` → `premises.md` → `docs/handoff/ST45.md` → `CLAUDE.md`。

**前提**: requires の ST42 は archive 済みで main にある。ST38（承認・欄の表・契約 1.1）と ST24（「出さない」の印・時間帯・畳んだ仲間）は、下流の PR の head で gate を通った SHA を下流の入口が取り込む（`python3 scripts/story_deps.py included ST45 ST38` と `… ST45 ST24` で確かめる）。この 2 つの archive は待たない。

検証は各タスクの本文に書いてある。「動いた」ではなくコマンドと終了コードで判定する。DB を使う検査は `docker compose up -d db` が前提。
件数つきの検証は、試験を走らせた後に `-- --list` の本数が下限以上かを同じコマンドの中で見る（0 本でも rc=0 になるため）。一時ファイルは `$TMPDIR` に書く（`/tmp` の固定名を使わない）。

## Global Constraints

- **テストには `Scenario: <名前>` の印を置く。** Rust はコメント（`// Scenario: …`）、bash は `echo "== Scenario: …"`、e2e は `// Scenario: …`。`scripts/check_scenarios.py` が spec の全 Scenario と突き合わせる。印の名前は spec の `#### Scenario:` と**一字一句合わせる**
- **この change で新しく印を置く Scenario は 54 本**: satellite-platform の ADDED 16 本と MODIFIED で足した `記録を読む口の求めは、返した状態のとおりに 1 求め 1 行で残る` 1 本、data-sensitivity の ADDED 35 本、名前を変えた 2 本（`衛星向けの契約は宣言の口を載せ、版は 1.2`・`節の頭に、承認した種類は衛星が読めて、書き込みはまだできないことが出る`。前の名前の印は消す）。全部このファイルのどこかの Task が名指しする。
  MODIFIED で本文の値だけを直した Scenario（版の値 `1.1` → `1.2`、節の頭の文）の印は ST42・ST38・ST29 の試験が持っている。**名前を変えない・印を消さない**。確かめる値と文だけを直す（Task 9・Task 10）
- **本人の決定（下流は変えない）**: Q1 消した滞在の時間に入る記録は、撮影位置と文字の中の座標の両方を抜く / Q2 読んだ台帳は全記録の書き出しに入れる（画面は作らない）/ Q3 期間は始まりの時刻が期間に入るものだけ返す / Q4 位置を承認していない衛星には、PC の URL と題名・ひとことの座標も抜く。
  聞かない既定: C1〜C18（design の対応表）。仮: D4・D5・D7・D8・D11〜D19（反転条件は design）
- **衛星が記録を読む道は `GET /satellite/v1/records` の 1 つだけ。** 内部の口を衛星の資格情報に開けない（`access_log::middleware` の内部の口の判定を変えない）。承認・印・欄の抜き取り・台帳は `satellite_read::read_page` の 1 か所だけで行い、ハンドラに書かない（D2）
- **記録を 1 件でも返すときは、台帳の求めの行と記録の行と読み出しの記録の行が、同じトランザクションで commit 済みであること**（D8（仮））。応答を組んでから書く・書けなくても返す、の形にしない
- **欄の表（`core.kind_field`）の行を足さない・変えない**（D13（仮））。原文（`raw`）は衛星に渡さない（D6）
- **文字の中の座標の形を Rust に写さない。** 書き出しの `export::coord_in_raw_sql` を文字列ごとに SQL で当てる（D14（仮））。書き出しの関数の意味（`has_coordinates_sql`・`excluded_sql`・`overlap_sql` が選ぶ行）を変えない —— 使い回すために引数を足すのはよいが、書き出しの既存の試験（`export_` で始まるもの）が今のまま通ること
- **名前は統一する**: 口 `/satellite/v1/records`、引数 `kind`・`from`・`to`・`cursor`、本文 `records`・`next_cursor`、記録の欄 `id`・`logical_source`・`kind`・`event_time`・`end_time`・`tz_offset_min`・`tz_id`・`origin`・`schema_version`・`payload`、
  断りの種別 `invalid_query`・`unknown_kind`・`field_only_kind`・`not_approved`・`invalid_cursor`（と既存の `unauthorized`・`not_satellite`・`internal`）、
  表 `core.satellite_read_request`・`core.satellite_read_record`、書き出しのファイル `satellite_read_requests.jsonl`・`satellite_read_records.jsonl`、抜いた理由 `kind:<種類の名前>`・`no-location`・`erased-stay`、
  モジュール `crates/server/src/satellite_read.rs`（と `satellite_read/strip.rs`）、試験の接頭辞 `st45_`（Rust。`crates/server/src/st45_*_tests.rs`）
- **衛星の識別子の文字列・資格情報の値・求めの引数の文字列を、台帳・読み出しの記録・ログに出さない**（試験の値も偽の値だけ）
- **壊してはいけないもの**（Story）: ST28 の読み出しの記録（既存の行の形と、内部の口の 1 求め 1 行）・ST24 の「出さない」の印（付け外しと束ねた形）。ST42・ST38 の衛星向けの口と試験は版の値のほかは変わらず通る。書き出しの既存の試験は変わらず通る
- **新しい Rust の crate・npm の依存を足さない。** 移行は 1 対（`YYYYMMDDHHMM_satellite_read_ledger.sql` と `.down.sql`）で `migrations/ORDER` の末尾に 1 行（D21 で索引を足すなら同じ移行に入れる）
- **書き換え禁止の検査・偽データ・縦串のシナリオは Story ごとの新しいファイル**（`tools/check-immutable.d/`・`tools/seed.d/`・`tools/smoke.d/`）に置き、共有の台本の本体に書き足さない
- **長いコマンドは `scripts/quiet-run`**（cargo test・e2e）。直している途中は `-p ashiato-server st45_<接頭辞>` に絞って走らせ、通ったら最後に Task 12 の全体を走らせる

## Task 1: 読んだ台帳の表と追記のみ（D18（仮））

- [ ] 1.1 `migrations/<YYYYMMDDHHMM>_satellite_read_ledger.sql`（と `.down.sql`）を足し、`migrations/ORDER` の末尾に 1 行。`core.satellite_read_request`・`core.satellite_read_record` を D18（仮）の列で作る（当て直せる形）。`UPDATE`・`DELETE`・`TRUNCATE` を拒むトリガ（ST28 の `core.access_log` と同じ形）。`grants.sql` でアプリの役割に `SELECT, INSERT` と `seq` の `USAGE` だけを渡す。
  `tools/check-immutable.d/<移行と同じ時刻>_st45-satellite-read.sh` を足す（ST29・ST38 のファイルと同じ形。アプリの接続で 2 つの表の行の `UPDATE`・`DELETE`・`TRUNCATE` が拒まれることを見る）
  試験（`crates/server/src/st45_ledger_tests.rs`。名前は `st45_ledger_` で始める）: `台帳の行は書き換えも削除もできない`・移行を 2 回当てても表と制約が同じ（印なし）
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_ledger_ && test "$(cargo test -p ashiato-server st45_ledger_ -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` rc=0 /
  `scripts/quiet-run immutable -- tools/check-immutable.sh` rc=0 / `tools/check-migrations.sh` rc=0

## Task 2: 欄の抜き取りの関数（D14（仮）・D15（仮））

- [ ] 2.1 `crates/server/src/satellite_read/strip.rs` を足す。入力は解析した値・論理ソースの名前と今の種類・衛星の読む承認の集まり・欄の表の解析した値の行・「消した滞在の時間に入るか」、出力は抜いた後の値と抜いた欄の一覧（JSON Pointer と理由）。
  規則は spec の 2 つの抜く Requirement と D14（仮）・D15（仮）のとおり: 欄の表に当たる欄は表の種類の承認で決め、`*#coords` は座標を見つけた文字の欄を抜く。表に当たらない欄は、種類が `location`・`stay`・`place` でなく位置の承認が無ければ、座標の名前の欄と座標を見つけた文字の欄を抜く。消した滞在の時間なら、承認とソースを問わず両方を抜く。
  「座標を見つけた文字の欄」は、文字列の葉を集めて `export::coord_in_raw_sql` を `unnest` に当てる 1 回の照会で決める（関数は照会の結果を受け取る形にし、照会は呼び出し側が同じトランザクションで投げる）。欄ごと抜くのは、その文字列を持つ一番近いオブジェクトの項目（配列の中なら配列を持つ項目ごと）
  試験（`crates/server/src/st45_strip_tests.rs`。名前は `st45_strip_` で始める。印なし）: 座標の名前（`Lat`・`LONGITUDE`・`lngE7`・`latitude_deg`・`plate`）の判定が `export::coord_in_payload_sql` の判定と DB で一致する / 書き出しの座標の形ごとの材料（`export_file_tests.rs` の小数の組・`!3d!4d`・`!2d!3d`・度分・`lat=`・plus code・`%2C` で符号化した組）を文字の欄に入れると欄ごと抜かれ、形を持たない文字（`v=1.2.3`・`2026-12-04 10:00`）は抜かれない /
  深い入れ子の名前の欄・配列の中の文字列・頂上が文字列の値 / 欄の表の `photo-location` の欄は位置の承認でなく写真の位置の承認で決まる / 抜いた欄の一覧の場所と理由
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_strip_ && test "$(cargo test -p ashiato-server st45_strip_ -- --list 2>/dev/null | grep -c ": test$")" -ge 6'` rc=0

## Task 3: 記録を読む口・承認・期間と区切り（D1〜D5（仮）・D8（仮）の書き方）

- [ ] 3.1 `crates/server/src/satellite_read.rs` に `read_page` を置き、`satellite_api.rs` に `GET /satellite/v1/records` のハンドラを足して `lib.rs` の router に字面の `.route(` で足す（メソッド違いは既存の `method_not_allowed`）。
  引数の読み方・断りの順・期間（出来事の時刻が `from` 以上 `to` 未満）・並び（`event_time, id`）・1,001 件取って 1,000 件を返す区切り・続きの文字列（D5（仮）。署名しない base64url の JSON）・承認（D3。同じトランザクションで確かめる）を実装する。この Task から、欄の抜き取り（Task 2 の関数。消した滞在の時間は Task 6 まで「入らない」として呼ぶ）を通した記録だけを返す。
  台帳の求めの行・記録の行と、読み出しの記録の行を同じトランザクションで書いてから返す（D8（仮））: `access_log::middleware` は、この口で衛星の資格情報を通した求めの行を書かず、ハンドラが `AccessLog` の新しい「トランザクションで書く」関数で書く。`access_log.rs:171` の注記を直す
  試験（`crates/server/src/st45_read_tests.rs`。名前は `st45_read_` で始める）: `承認した種類の記録が、出来事の時刻の順に返る`・`同じ時刻の記録は識別子の順に返る`・`前の日に始まり境目をまたぐ滞在は、次の日だけの期間に返らない`・`続けて読む 2 つの期間で同じ記録は 2 回返らない`・
  `1,000 件を超える期間は続きで読み、続きのある応答は 1,000 件ちょうど`・`区切りの直前で承認を取り消すと、続きの求めは断られる`・`引数が足りない・期間が逆の求めは invalid_query で断られる`・`知らない種類と欄だけの種類は承認より先に断られる`・`読む承認の無い種類は not_approved で断られ、件数も返らない`・
  `別の求めの続きを渡すと invalid_cursor で断られる`・`衛星でない資格情報では記録を読む口は通らない`・`承認した種類の記録だけが返り、承認していない種類は返らない`・`承認を取り消すと、次の求めから返らない`・`種類を選び直した製品の記録は、選び直した後の種類の承認で返る`・
  `外部 AI は最初の承認に無い種類を読めない`・`衛星の資格情報では主観の内部の口は通らない`・`記録を読む口の求めは、返した状態のとおりに 1 求め 1 行で残る`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_read_ && test "$(cargo test -p ashiato-server st45_read_ -- --list 2>/dev/null | grep -c ": test$")" -ge 17'` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server satellite_'` rc=0（ST29・ST42 の衛星の試験が今のまま通る。内部の口のすべてで衛星の 403 を確かめる試験を含む）

## Task 4: 印・仲間の印・消した記録と、書庫の印付けの隙間（D11（仮）・D12（仮））

- [ ] 4.1 `read_page` の照会に、印・畳んだ仲間（ST24 の `withhold::folded_by_hash_sql`・`folded_visit_sql`。消した行も含める）・消した記録・本文ごと消した記録の除外を足す。`LocationScope` の範囲の記録で、有効な印の時間帯か印を持つ今読める滞在の時間（ST24 の `in_withheld_time_sql` を `pub(crate)` にして使う）か、本人が消した滞在の時間に入るものも除く。
  除いた記録は区切りの前に除く（Task 3 の区切りの不変条件を崩さない）
  試験（`crates/server/src/st45_withhold_tests.rs`。名前は `st45_withhold_` で始める。書庫の格納の後の印付けがまだ走っていない状態は、記録を直に入れて印の列を空のまま置いて作る）: `印のある記録は、承認があっても返らず、何も知らされない`・`畳んだ仲間のうち消した行だけが印を持つ記録も返らない`・`同じ内容のハッシュの行の一方に印があれば、もう一方も返らない`・
  `印の時間帯に入る書庫の位置は、印がまだ付いていなくても返らない`・`消した滞在の時間に入る書庫の位置は、削除の印がまだ付いていなくても返らない`・`消した記録と本文ごと消した記録は返らない`・`印のある記録が続く期間でも、記録の無い応答に続きは付かない`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_withhold_ && test "$(cargo test -p ashiato-server st45_withhold_ -- --list 2>/dev/null | grep -c ": test$")" -ge 7 && scripts/quiet-run ct -- cargo test -p ashiato-server st24_'` rc=0

## Task 5: 承認していない種類の欄を抜いて渡し、記録の形を固定する（D6・D7（仮）・D13（仮）・D15（仮））

- [ ] 5.1 `read_page` が Task 2 の関数に、欄の表（`core.kind_field` の `part = 'parsed'` の行。`source_pattern` を名前か前置きで当てる）と衛星の読む承認の集まりを渡す。記録の JSON は記録ごとに 1 回だけ文字列にし、応答に `RawValue` で埋め込む（D6）。記録の欄は spec の 10 個だけ
  試験（`crates/server/src/st45_fields_tests.rs`。名前は `st45_fields_` で始める）: `写真を承認し写真の位置を承認していない衛星には、撮影位置を抜いて写真を渡す`・`写真の位置も承認した衛星には、撮影位置を渡す`・`位置を承認していない衛星には、PC の閲覧の URL と題名の座標を欄ごと抜く`・
  `位置を承認していない衛星には、ウィンドウの題名と URL・ひとことの座標を欄ごと抜く`・`原文には無く解析した値の文字列にだけある座標も抜く`・`位置を承認していない衛星には、欄の表に無い座標の名前の欄もどの深さでも抜く`・`書庫の閲覧の URL の座標も、位置を承認していない衛星には欄ごと抜く`・
  `位置を承認した衛星には、文字の欄の座標も座標の名前の欄も渡す`・`位置・滞在・場所の種類の記録は、その種類の承認で座標ごと渡す`・`登録簿のどの論理ソースも、位置が中身の種類か抜く側のどちらかで扱われる`（登録簿の全論理ソースを DB から読む。名前を手で並べない）・
  `記録は決まった欄だけを持つ`・`終わりの時刻を持つ記録は end_time を返す`・`欄を抜いた記録に、抜いたことは添えられない`・`前の版・文字起こし・原本は記録を読む口で返らない`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_fields_ && test "$(cargo test -p ashiato-server st45_fields_ -- --list 2>/dev/null | grep -c ": test$")" -ge 14'` rc=0

## Task 6: 消した滞在の時間に入る記録の座標を抜く（D16（仮）・D17（仮））

- [ ] 6.1 `export/excluded.rs` の幅の計算を、座標の有無で絞らない形でも呼べるようにし（引数を足す。書き出しの呼び出しは今の形のまま）、`read_page` が頁の記録の識別子について「幅が本人の消した滞在の時間と重なるか」を引いて Task 2 の関数に渡す。次の記録は頁の外の記録も見る
  試験（`crates/server/src/st45_erased_tests.rs`。名前は `st45_erased_` で始める）: `消した滞在の時間の動画とスクリーンショットの撮影位置は、写真の位置の承認があっても渡らない`・`消した時間の前に始まり重なるウィンドウの題名も抜く`・`消した滞在の時間の PC の閲覧・主観・場所の座標を抜く`・
  `消した滞在の時間でも、座標を持たない欄はそのまま渡す`・`消した滞在の時間の外の写真は、承認どおりに撮影位置を渡す`・`消した滞在を戻すと、次の求めから座標を渡す`。加えて印なしで: 作り直しで消えた滞在の時間では抜かない（D17（仮））・頁の最後の記録の幅が頁の外の次の記録で決まる
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_erased_ && test "$(cargo test -p ashiato-server st45_erased_ -- --list 2>/dev/null | grep -c ": test$")" -ge 8 && scripts/quiet-run ct -- cargo test -p ashiato-server export_'` rc=0

## Task 7: 台帳に残るもの・書けないときの 500（D8（仮）・D18（仮））

- [ ] 7.1 台帳の求めの行（結果・件数・種類・期間・続きの位置・サーバの版）と記録の行（内容のハッシュ・表現のハッシュ・抜いた欄の一覧）が spec のとおり残ることを確かめ、足りないところを直す。どこかで落ちたら、トランザクションを捨てて別のまとまりで `internal` の求めの行と状態 500 の読み出しの記録の行を書き直す（D8（仮））
  試験（`crates/server/src/st45_audit_tests.rs`。名前は `st45_audit_` で始める。記録の行の表に書けない状態は、ST29・ST44 が読み出しの記録を書けなくする作り方に合わせて作る）: `読んだ記録が、衛星・資格情報の 1 本・種類・期間つきで台帳に残る`・`記録の行の表現のハッシュは、応答に載せた記録の文字列の SHA-256 と一致する`・`断った求めと 0 件の求めも、求めた種類と期間つきで残る`・
  `台帳に書けないときは、記録を返さず 500 で断る`・`台帳は記録の読み出しにも衛星にも出ない`・`台帳には衛星の識別子の文字列も資格情報の値も残らない`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_audit_ && test "$(cargo test -p ashiato-server st45_audit_ -- --list 2>/dev/null | grep -c ": test$")" -ge 6 && scripts/quiet-run ct -- cargo test -p ashiato-server access_'` rc=0

## Task 8: 台帳を書き出しに入れる（D20）

- [ ] 8.1 `export.rs` の分類に `satellite_read_request`・`satellite_read_record` を `Include` で足し（列の一覧を足す）、説明書（`export/doc.rs`）の「入るもの」に 2 つのファイルを足す
  試験（`crates/server/src/st45_export_tests.rs`。名前は `st45_export_` で始める）: `書き出しに 2 つの台帳のファイルが全列で入る`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_export_ && test "$(cargo test -p ashiato-server st45_export_ -- --list 2>/dev/null | grep -c ": test$")" -ge 1 && scripts/quiet-run ct -- cargo test -p ashiato-server export_'` rc=0

## Task 9: 衛星向けの契約を 1.2 に上げる（D9）

- [ ] 9.1 `docs/satellite-api/versions.json` の版 1 を `1.2` にし、`SatelliteApiDoc` に記録を読む口（引数・本文・記録の型・断りの種別。説明に「1 回 1,000 件まで」「続きは中身の読めない文字列」「期間は出来事の時刻が `from` 以上 `to` 未満」）を載せ、`docs/satellite-api/v1/openapi.json` と `README.md` を bin で書き出し直す。
  版の値 `1.1` を固定している既存の試験（`st42_tests.rs` の契約の版・版の一覧の材料・`/me` の本文・漏れの検査の値、`st38_declare_tests.rs`）を `1.2` に直し、`st38_declare_tests.rs` の印 `衛星向けの契約は宣言の口を載せ、版は 1.1` を `衛星向けの契約は宣言の口を載せ、版は 1.2` に直す。
  spec の MODIFIED の Scenario で値が変わったもの（`衛星向けの契約のページは、口・資格情報の渡し方・断りの種別・版・許諾を示す`・`衛星向けの契約の版は、版の一覧の版で、渡した版番号に依らない`・`版の一覧と契約の版が食い違うと検査が落ちる`（書き換え先は `1.3`）・`確かめる口は、衛星の識別子・名前と受ける版の一覧を返す`・`今の木では、どの版も外す日を持たず、外す変更も無い`・`版の一覧に無い版の道は、版の一覧つきの 404 になる`）の確かめを新しい値に合わせる
  検証: `scripts/quiet-run contract -- tools/check-satellite-contract.sh` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st42_ && scripts/quiet-run ct -- cargo test -p ashiato-server st38_declare_'` rc=0 /
  `bash -c 'cargo run -q -p ashiato-server --bin satellite_api -- contract 1 | jq -e ".info.version == \"1.2\" and (.paths | has(\"/satellite/v1/records\"))" >/dev/null'` rc=0 /
  `bash -c '! git grep -n "版は 1.1" -- crates web tools'` rc=0

## Task 10: 設定画面の節の頭の文（D10）

- [ ] 10.1 `web/src/messages.ts` の衛星の節の頭の文を、承認した種類は衛星が読めること・読んだ記録は戻らないこと・記録を書くことはまだできないことの文に直す（「承認しても…渡りません」を消す）。
  e2e: `web/e2e/st38-approvals.spec.ts` の印 `節の頭に、承認してもまだ渡らないことが出る` を `節の頭に、承認した種類は衛星が読めて、書き込みはまだできないことが出る` に直し、新しい文が見えて前の文が無いことを確かめる。`web/e2e/settings-satellites.spec.ts` の `設定画面に衛星と資格情報の節が出る` の確かめを新しい文に合わせる（印の名前は変えない）
  検証: `scripts/quiet-run e2e -- bash -c 'cd web && npm run test:e2e -- st38-approvals.spec.ts settings-satellites.spec.ts'` rc=0 /
  `bash -c 'cd web && npx tsc --noEmit && npx vitest run && npm run lint'` rc=0 /
  `bash -c '! git grep -n "承認しても、読み出しと書き込みの口ができるまで" -- web/src web/e2e'` rc=0

## Task 11: 台帳の量と期間の索引（D19（仮）・D21）

- [ ] 11.1 `tools/st45-ledger-volume.sh` を置く（DB の URL を引数か環境で受け、論理ソースごとの直近 30 日の 1 日あたりの件数と、想定（引数で変えられる。既定は「1 週間の `location`・`window`・`browser-history`・`app-usage` を 1 日 20 問」）から台帳の年の行数とバイトを出す。`--self-test` で材料の DB に当てて数を確かめる）。
  試しの DB で 1 回走らせ、結果を design.md の D19（仮）の節に書き足す。門の照会の `EXPLAIN` を試しの DB で見て、`core.event` に合う索引が無ければ移行に `(user_id, logical_source, event_time, id)` の索引を足す（足したか・足さなかった理由を D21 に書き足す）
  検証: `tools/st45-ledger-volume.sh --self-test` rc=0 / `tools/check-migrations.sh` rc=0

## Task 12: 全体

- [ ] 12.1 `cargo fmt --all -- --check`・`cargo clippy --workspace --all-targets -- -D warnings`・`cargo test --workspace`・契約の検査・移行の検査・Scenario の突き合わせ・e2e の全体
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && scripts/quiet-run all -- cargo test --workspace'` rc=0 /
  絞った検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st45_'` rc=0 /
  `bash -c 'tools/check-openapi.sh && tools/check-satellite-contract.sh && tools/check-migrations.sh && tools/check-log-private.sh && tools/check-secrets.sh && python3 scripts/check_scenarios.py . st45-satellite-read-gate'` rc=0 /
  `scripts/quiet-run smoke -- tools/smoke.sh` rc=0 /
  `scripts/quiet-run e2e -- bash -c 'cd web && npm run test:e2e'` rc=0 /
  絞った検証: `scripts/quiet-run e2e -- bash -c 'cd web && npm run test:e2e -- st38-approvals.spec.ts settings-satellites.spec.ts'` rc=0

## 人間の確認待ち（確認バッチ）

- [ ] 13.1 本人の DB に `tools/st45-ledger-volume.sh` を当て、台帳の年の量が NFR-9 の拠点外の保管（年 12 GB 前後）の 1 割を超えないかを見る（超えたら D18（仮）の持ち方を替える）
  > 物理: realdata（本人の D-01 の記録の量は本人の手元にだけあり、試験の材料で再現できない）
