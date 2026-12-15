# ST24 実装タスク — 記録ごとに「どの衛星にも出さない」の印を付けられる

読む順: `deep.md`（**本人の答え Q1〜Q7**。第 1 回は推奨で先に書いてある）→ `defaults.md`（聞かない既定 C1〜C12）→ このファイル → `specs/data-sensitivity/spec.md` → `specs/browsing-views/spec.md` → ほかの `specs/` → `design.md` → `CLAUDE.md`。

**前提**: ST22（滞在を消す）・ST23（本文ごと消す）・ST25（1 日の記録）・ST17（気分）・ST19 / ST21（個人属性・場所）・ST29（衛星の資格情報）は archive 済みで main にある。

検証は各タスクの本文に書いてある。「動いた」ではなくコマンドと終了コードで判定する。DB を使う検査は `docker compose up -d db` が前提。
件数つきの検証は、試験を走らせた後に `-- --list` の本数が下限以上かを同じコマンドの中で見る（0 本でも rc=0 になるため）。一時ファイルは `$TMPDIR` に書く（`/tmp` の固定名を使わない）。

## Global Constraints

- **テストには `Scenario: <名前>` の印を置く。** Rust はコメント（`// Scenario: 1 件に印を付けると印と時刻が残る`）、TypeScript の e2e もコメント、bash は `echo "== Scenario: …"`。
  `scripts/check_scenarios.py` が spec の全 Scenario と突き合わせる。印の名前は spec の `#### Scenario:` と**一字一句合わせる**
- **この change の Scenario**: `data-sensitivity` の ADDED 65 本・`browsing-views` の ADDED 31 本・`data-durability` の ADDED 2 本と、MODIFIED で足した 6 本（`主観の記録に出さない印を付け外しできる`・`主張に出さない印を付け外しできる`・`場所の記録に出さない印を付け外しできる`・`収集した記録の出さない印は履歴なしで付け外しできる`・`履歴は親の出さない印に従う`・`畳んだ行のどれかに印があれば畳んだ形は印あり`）、計 **104 本に ST24 が印を置く**。全部このファイルのどこかの Task が名指しする。
  MODIFIED の 5 本にある既存の Scenario は文を変えていないので、今の印のある試験のまま通す。**既存の印を消さない**
- **本人の決定（下流は変えない）**: Q1 滞在の印は ST22 の消す範囲と同じ位置（携帯の位置・書庫の位置・位置の欄を持つ書庫の項目）にも付く / Q2 画面は 1 日の画面の全部（滞在・時刻順の 1 件・その日と滞在の気分）/ Q3 「この滞在を消す」のすぐ上のボタン（付いた後は「衛星に出さないを外す」）・閉じた行に「出さない」・外すときだけその場で短く確認（「<対象>の印を外しますか。」）・畳んだ行を開いた中に「まとめて衛星に出さない」（その時点の全件。後から届いた記録には付かない）/ Q4 滞在の印だけで付いた記録（書庫の記録）には外すボタンを出さず、文字「出さない（滞在の印）」を出す・まとめて外すは 1 件で付けた印の記録だけ（全件が滞在の印ならまとめのボタンを出さない）・外しても滞在の印が残れば（件数 0）その場で「出さない（滞在の印）」に変える / Q5 PC の離席・停止・除外の件数・携帯の取れていない区間の行にも、畳まれていない 1 件と同じボタンと確認を置く / Q6 画面が 1 件に畳んで出す同じ記録の行（同じ内容ハッシュの行・2 台の PC から届いた同じ訪問）は、印の後に遅れて届いた仲間も 1 件で付けた印を継ぐ（D38。いまの `withhold.rs` の `inherit_fold_mark`・`inherit_fold_marks` の形。継ぐ段を外さない） / Q7 印を外す確認は Q3 の短い確認のまま（D40）。衛星の承認（ST38）と同じ合言葉の入れ直しにはそろえず、外す API に合言葉の照合を足さない。
  （第 1 回は推奨で先に書いた。本人の答えが推奨と違えば上流が写してから下流へ渡す。）聞かない既定: D1〜D12（`defaults.md` C1〜C12）。本人の答えに依る決定: D13〜D15・D31・D32・D34・D38・D40。仮: D16〜D30・D33・D35〜D37・D39（反転条件は design）
- **4 段階の感度に触らない**（D1）: `sensitivity` の列・`default_sensitivity()`・畳んだ形の `max(sensitivity)` を変えない。感度の値で印を判定するコードを書かない。既存の感度の Scenario（`主観の感度を変えられる` など）は今の試験のまま通す
- **錠の関数を変えない**（D5）: `core.reject_feeling_rewrite()` など主観・個人属性・場所の錠と、収集の記録の門の関数本体を書き換えない（md5 の守りがある）。印の列は錠を変えずに通る
- **名前は統一する**（D16（仮）・D27（仮））: 列 `withheld_at`・`withheld_by`（`'user'` / `'user:span'`）・台帳 `core.withhold_ledger`・時間帯 `core.withhold_span`・ビュー `core.text_extraction_withheld`・`core.media_original_withheld`・
  API `POST /records/withhold`（`{"id"}` → `{"withheld"}`）・`POST /records/withhold/release`（`{"id","confirmed":true}` → `{"released"}`）・拒否の理由 `confirm_required`（400）・`withheld_by_stay`（409。`stays` に今読める滞在の識別子）・読み出しの欄 `withheld`・`withheld_by`（`"user"` / `"user:span"` / `null`）・
  モジュール `crates/server/src/withhold.rs`・試験 `crates/server/src/withhold_tests.rs`（名前の接頭辞 `st24_`）・画面 `web/src/withhold.ts`・e2e `web/e2e/st24-withhold.spec.ts`・移行 `<作成時刻>_withhold_mark.sql`・検査 `tools/check-immutable.d/<移行と同じ時刻>_st24-withhold.sh`
- **API は画面のログインでだけ通す**: API の合言葉の許可の一覧（`data-sensitivity`「API の合言葉で通る口は…」）に足さない。衛星の資格情報の認可（ST29）も変えない
- **画面の文言**は `web/src/messages.ts` に置き、衛星がまだ読まないことを書かない（「今はまだ記録を読む衛星はありません」の類を置かない。D10）
- **長いコマンドは `scripts/quiet-run`**（cargo test・e2e）。移行は `migrations/ORDER` の末尾に 1 行。書き換え禁止の検査は共有の台本に書き足さず、新しい `tools/check-immutable.d/` のファイルに置く
- `docs/openapi.json` は API と欄を足したら作り直す（`tools/check-openapi.sh`）

## Task 1: 印の列・台帳・時間帯の表を足す移行

- [x] 1.1 移行 `migrations/<作成時刻>_withhold_mark.sql` と `.down.sql` を足し、`migrations/ORDER` の末尾に 1 行足す（D1・D2・D11・D16（仮）・D26（仮））:
  `core.event` に `withheld_at timestamptz`・`withheld_by text`（空で始める。値を埋めない。2 列が揃って空か揃って値を持ち、`withheld_by` は `'user'` / `'user:span'` だけの CHECK）、
  台帳 `core.withhold_ledger`（追記のみ。書き換え・削除・切り詰めをトリガで拒む）、時間帯 `core.withhold_span`（行の削除・切り詰めと、`released_at` 以外の書き換え・`released_at` の書き直しを拒む）、
  `core.event_live` の作り直し・`core.event_version_live` の末尾に親の `withheld_at`・`withheld_by`・`core.event_folded` の末尾に `min(withheld_at) AS withheld_at`・文字起こしと写真の原本の印を読むビュー `core.text_extraction_withheld`・`core.media_original_withheld`（D24（仮）。ビューはすべてこの移行に置く）。アプリの役割への権限は既にある台帳と同じ形（`crates/server/src/grants.sql`）。
  前の版のビューの守りの注記（`migrations/202610251000_record_component_version.sql`・`202610300030_contract_version.sql` の頭）を読み、`.down.sql` は前の形に戻す。書き出しの列の分類（`crates/server/src/export.rs`）に印の 2 列を「出す」、2 つの表を「出さない（印の台帳）」で足す（足さないと書き出しが分類の欠けで落ちる）。
  `tools/check-immutable.d/<移行と同じ時刻>_st24-withhold.sh` に、psql から直に台帳と時間帯の表を書き換え・削除・切り詰めて拒まれることを見る節を置く（`echo "== Scenario: …"`）。
  試験（`withhold_tests.rs`・名前は `st24_migration_`。テスト用 DB。移行の前の版まで当てて行を入れてから、この版を当てる形は `access_migration_tests.rs` と同じ）:
  `// Scenario: 移行の前からある記録は印なしで読まれる`・`// Scenario: 感度が最も厳しい記録も印なしで読まれる`・`// Scenario: 新しく入る記録の既定の感度は変わらない`・`// Scenario: 出さない印の台帳の行は書き換えられない`・`// Scenario: 出さない印の台帳の行は消せず、表も切り詰められない`。ほかに、全版を 2 回当てて落ちないこと・`.down.sql` で前の形に戻ること・本文ごと消した滞在の行（`202610240500_record_purge.sql` の錠の下）に印の列を書けること（D22（仮）。時間帯の印が Task 3・4 で当てにする。拒まれたら D22 の反転条件に従う）を 1 本ずつ
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st24_migration_ && test "$(cargo test -p ashiato-server st24_migration_ -- --list 2>/dev/null | grep -c ": test$")" -ge 8'` rc=0 / `tools/check-migrations.sh` rc=0 / `scripts/quiet-run immutable -- tools/check-immutable.sh` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server export && test "$(cargo test -p ashiato-server export -- --list 2>/dev/null | grep -c ": test$")" -ge 30'` rc=0（書き出しの列の分類が欠けていない）

## Task 2: 1 件の印の付け外しの API と台帳・気分の紐づけ先

- [x] 2.1 `crates/server/src/withhold.rs` に、記録の識別子で印を付ける・外す段を置き、`lib.rs` の画面の API の並びに `POST /records/withhold`・`POST /records/withhold/release` を足す（D2・D6・D7・D16（仮）・D21（仮）・D22（仮））:
  利用者は行から取り、ログインの利用者と違えば 404。本文ごと消した記録（`raw = ''` で削除の台帳に消去がある記録）は 404。消した（戻せる）記録は受け付ける。二度目の印は付けた時刻を変えず件数 0・台帳に行を足さない。
  外す求めは `confirmed: true` が無ければ 400 `confirm_required`。印の列と台帳の行は 1 つのトランザクションで書く。この Task では滞在も 1 件として扱う（滞在の時間帯は Task 3）。`docs/openapi.json` を作り直す。
  試験（`withhold_tests.rs`・名前は `st24_api_`。画面のログインの印・API の合言葉は既存の試験の組み立て（`api_tests.rs`）と同じ）:
  `// Scenario: 1 件に印を付けると印と時刻が残る`・`// Scenario: 主観の記録にも印を付けられる`・`// Scenario: 個人属性の主張と場所の記録にも印を付けられる`・`// Scenario: 二度目の印で付けた時刻は動かない`・`// Scenario: 消した記録にも印を付けられ、戻しても印が残る`・
  `// Scenario: 知らない識別子には印を付けられない`・`// Scenario: 本文ごと消した記録には印を付けられない`・`// Scenario: 他の利用者の記録には印を付けられない`・`// Scenario: ログインの無い印の求めは断られる`・`// Scenario: API の合言葉では印を付けられない`・
  `// Scenario: 確認済みの指定を添えると印が外れる`・`// Scenario: 確認済みの指定の無い外す求めは断られる`・`// Scenario: 印の無い記録を外しても何も変わらない`・`// Scenario: ログインの無い外す求めは断られる`・`// Scenario: API の合言葉では印を外せない`・`// Scenario: 他の利用者の記録の印は外せない`・`// Scenario: 付けると外すが台帳に残る`・`// Scenario: 台帳に書けないと印も付かない`（台帳の CHECK に反する値を試験用の入口から渡す。`deletion.rs` の `erase_with_action` と同じ形）
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st24_api_ && test "$(cargo test -p ashiato-server st24_api_ -- --list 2>/dev/null | grep -c ": test$")" -ge 18'` rc=0 / `scripts/quiet-run openapi -- tools/check-openapi.sh` rc=0
- [x] 2.2 気分の記録の印を紐づけ先（その日・その滞在）ごとに付け外しする（D30（仮））: 気分の記録に印を付けると同じ利用者・同じ紐づけ先の気分の記録の全部（前と後・書き直した前の答え）に `'user'` の印、外すと全部を外す（件数は指定した 1 件）。気分の書き込み（取り込み API の `ingest.rs` が保存する経路）は、印のある紐づけ先に書いた記録に保存と同じトランザクションで印を付け、台帳に積む。書き込みの応答は変えない。
  試験（`withhold_tests.rs`・名前は `st24_feeling_`）: `// Scenario: その日の気分に印を付けると前と後と書き直した答えの全部が印を持つ`・`// Scenario: 印のある日に後から書いた気分も印を持つ`・`// Scenario: 気分の印を外すとその日の気分の全部の印が外れる`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st24_feeling_ && test "$(cargo test -p ashiato-server st24_feeling_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server feelings && test "$(cargo test -p ashiato-server feelings -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` rc=0（気分の既存の試験が緑のまま）

## Task 3: 滞在の印をその時間の位置へ広げる（Q1）

- [x] 3.1 `deletion.rs` の `erase_using_action` が組んでいる「その時間の位置」の範囲（滞在を作った元の位置のソース ∪ 書庫の位置・点と区間の分け方・位置の欄を持つ書庫の項目）を `stay_store` の関数 1 つへ移し、消す段がそれを呼ぶようにする（D28（仮））。ST22・ST23 の試験がそのまま通る。
  印の API が滞在を指したとき、同じトランザクションで時間帯の表に 1 行足し、同じ関数の範囲の位置に `'user:span'` の印を付けて台帳に積む。滞在の印を外すと、その時間帯の `released_at` を書き、その時間帯から付いた位置の印を外す（1 件で付けた印・ほかの有効な時間帯に入る行は外さない。D13・D18（仮））
  試験（`withhold_tests.rs`・名前は `st24_stay_`）: `// Scenario: 滞在に印を付けるとその時間の位置も印を持つ`・`// Scenario: 滞在の印は書庫の位置と位置の欄を持つ書庫の項目にも付く`・`// Scenario: 滞在の印の範囲は滞在を消す範囲と同じ`・`// Scenario: 滞在の時間の外の位置には滞在の印が付かない`・
  `// Scenario: 同じ時間の PC のウィンドウの記録には滞在の印が付かない`・`// Scenario: 滞在の印を外すとその時間の位置の印も外れる`・`// Scenario: 1 件で付けた位置の印は滞在の印を外しても残る`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st24_stay_ && test "$(cargo test -p ashiato-server st24_stay_ -- --list 2>/dev/null | grep -c ": test$")" -ge 7'` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server deletion && test "$(cargo test -p ashiato-server deletion -- --list 2>/dev/null | grep -c ": test$")" -ge 20'` rc=0（ST22 の消す範囲が変わっていない）

## Task 4: 作り直し・後から届いた記録・書庫・重なる時間帯・時間帯の中の 1 件

- [x] 4.1 滞在の作り直し（`stay_store.rs`）が滞在を書くのと同じトランザクションで、有効な時間帯に重なる新しい滞在・統合された滞在と、その時間の位置（Task 3 の関数の範囲）に `'user:span'` の印を付けて台帳に積む（D11・D19（仮））。
  取り込み API が位置の記録を保存するのと同じトランザクションで、有効な時間帯か印を持つ滞在の時間に入る記録に印を付ける（`stay_store::mark_late_arrivals` の隣。作り直しの成否に依らない。D20（仮）・D29（仮））。取り込み API の応答は変えない。
  書庫から入った位置と位置の欄を持つ項目には、格納の直後のまとまりで同じ判定で印を付ける（`stay_store::mark_archive_arrivals` の隣。D20（仮））。時間帯の印は、時間帯に入る消した記録・本文ごと消した記録にも付ける（D22（仮））。
  滞在以外の `'user:span'` だけの記録の外す求めは 409 `withheld_by_stay`（今読める滞在の識別子を `stays` に添える）、`'user:span'` だけの滞在の外す求めは重なる有効な時間帯のうちその滞在の時間に入る部分だけをやめ（残りは新しい時間帯の行）、その時間の吸収された滞在の行の印も外す、`'user'` の記録が滞在の印の範囲（Task 3 の関数の範囲）に入り有効な時間帯に入っていれば `'user:span'` へ移して件数 0・台帳に「外す」（範囲に入らない種類は時間帯の中でも外して件数 1）、`'user:span'` の記録に 1 件で付けると `'user'` へ移して件数 0・台帳に「付ける」（滞在なら新しい時間帯も足す）（D17（仮）・D21（仮））。
  試験（`withhold_tests.rs`・名前は `st24_span_`。作り直しの失敗は `deletion_tests.rs` の「作り直しが失敗しても…」と同じ差し込み）:
  `// Scenario: 統合で吸収された滞在の印は統合後の滞在に残る`・`// Scenario: 統合で広がった部分の位置も印を持つ`・`// Scenario: 統合で広がった部分に後から届いた位置は印を持って入る`・`// Scenario: 作り直しで割れた滞在はどちらも印を持つ`・`// Scenario: 印の時間帯に後から届いた位置は印を持って入る`・`// Scenario: 印の時間帯の外に届いた位置は印を持たない`・
  `// Scenario: 印の時間帯に書庫から入った位置は印を持つ`・`// Scenario: 消した滞在に印を付けて戻すと、その時間の位置も印を持つ`・`// Scenario: 作り直しが失敗しても後から届いた位置は印を持つ`・
  `// Scenario: 滞在の印を外した後に届いた位置は印を持たない`・`// Scenario: 重なる 2 つの時間帯の一方を外しても、もう一方の中の位置は印を持つ`・`// Scenario: 滞在の印で付いた位置は 1 件では外せない`・`// Scenario: 1 件で付けた印を外しても、時間帯の中なら印は残る`・`// Scenario: 滞在の印の範囲に入らない記録は、時間帯の中でも 1 件で外せる`・
  `// Scenario: 統合された滞在から外すと時間帯ごと印が外れる`・`// Scenario: 割れた滞在の片方から外しても、もう片方は印を持つ`・`// Scenario: 滞在の印の後に 1 件で付けた位置の印は、滞在の印を外しても残る`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st24_span_ && test "$(cargo test -p ashiato-server st24_span_ -- --list 2>/dev/null | grep -c ": test$")" -ge 17'` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server stay && test "$(cargo test -p ashiato-server stay -- --list 2>/dev/null | grep -c ": test$")" -ge 20'` rc=0（作り直しの既存の試験が緑のまま）

## Task 5: 錠が印を通すこと・消す / 戻す / 本文ごと消すで印が変わらないこと

- [x] 5.1 錠の関数は変えず（D5）、4 つの種類で印の付け外しが通り凍結した列が引き続き拒まれることと、消す・戻す・本文ごと消すが印の列に触れないことを試験で固定する（D8・D22（仮））。
  `tools/check-immutable.d/` の Task 1 のファイルに、psql から直に主観・主張・場所・収集の記録の印を付け外しして通ることを見る節を足す。
  試験（`withhold_tests.rs`・名前は `st24_lock_`。DB に直接つなぐ文は sqlx で撃つ）: `// Scenario: 主観の記録に出さない印を付け外しできる`・`// Scenario: 主張に出さない印を付け外しできる`・`// Scenario: 場所の記録に出さない印を付け外しできる`・`// Scenario: 収集した記録の出さない印は履歴なしで付け外しできる`・
  `// Scenario: 印のある滞在を消して戻しても印は残る`・`// Scenario: 本文ごと消しても印の列は残る`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st24_lock_ && test "$(cargo test -p ashiato-server st24_lock_ -- --list 2>/dev/null | grep -c ": test$")" -ge 6'` rc=0 / `scripts/quiet-run immutable -- tools/check-immutable.sh` rc=0

## Task 6: 履歴の版・畳んだ形・文字起こし・写真の原本の印

- [x] 6.1 Task 1 の移行で足したビュー（`core.event_version_live`・`core.event_folded`・`core.text_extraction_withheld`・`core.media_original_withheld`）の印の列を読む試験を足す（D3・D4・D24（仮））。
  書き出しの説明書の畳み方の文（`crates/server/src/export/doc.rs`）を畳んだ形の印に合わせて直す（`export_file_tests.rs` の `export_readme_fold_rule_matches_the_event_folded_view` が通る）。
  試験（`withhold_tests.rs`・名前は `st24_view_`）: `// Scenario: 履歴は親の出さない印に従う`・`// Scenario: 畳んだ行のどれかに印があれば畳んだ形は印あり`・`// Scenario: 印のある記録の文字起こしは印ありで読まれる`・`// Scenario: 同じ原本を指す 2 件の一方に印があれば原本は印あり`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st24_view_ && test "$(cargo test -p ashiato-server st24_view_ -- --list 2>/dev/null | grep -c ": test$")" -ge 4'` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server export_readme_fold_rule && test "$(cargo test -p ashiato-server export_readme_fold_rule -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` rc=0

## Task 7: 本人の読み出しと書き出し

- [x] 7.1 1 日の並びの滞在・`/stays/detail`・`/day/records`・`/feelings` の各記録に `withheld`（印の有無）と `withheld_by`（印の付き方。列の値のまま、印が無ければ `null`。D16（仮）・D32）を足す。既にある欄は変えない。印で絞らない（D9）。書き出しは Task 1 の分類で印の列を出し、印の台帳と時間帯の表を「入らないもの」に出す。`docs/openapi.json` を作り直し、`web/src` の型（`timeline.ts`・`stays.ts`・`feelings.ts`）に欄を足す。
  試験（`withhold_tests.rs`・名前は `st24_read_`）: `// Scenario: 印のある記録も 1 日の記録に出る`・`// Scenario: 印のある滞在も 1 日の並びに出る`・`// Scenario: 印のある気分も読み出しに出る`・`// Scenario: 滞在の印で付いた記録は、読み出しで付き方が分かる`・`// Scenario: 印のある記録も書き出しに出て、印の列を持つ`・`// Scenario: 印の台帳は書き出しに入らない`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st24_read_ && test "$(cargo test -p ashiato-server st24_read_ -- --list 2>/dev/null | grep -c ": test$")" -ge 6'` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server export && test "$(cargo test -p ashiato-server export -- --list 2>/dev/null | grep -c ": test$")" -ge 30'` rc=0（書き出しの既存の試験が緑のまま）/
  `scripts/quiet-run openapi -- tools/check-openapi.sh` rc=0 / `bash -c 'cd web && npx tsc --noEmit'` rc=0

## Task 8: 滞在の詳細の「衛星に出さない」のボタン（Q3）

- [x] 8.1 `web/src/withhold.ts`（API を呼ぶ関数と型）と、`DayView.tsx` の滞在の詳細の末尾、「この滞在を消す」のすぐ上に「衛星に出さない」のボタンを置く（D15・D25（仮））: 24×24 CSS px 以上・キーボードで押せる・押すと確認なしで付き、文字が「衛星に出さないを外す」に変わる・添え書きを出さない・印のある滞在を押すとその場に「この滞在とその時間の位置の印を外しますか。」と「外す」「やめる」（外した後の効果の文は出さない。D23（仮））・
  閉じた滞在の行の右端に文字「出さない」・「この滞在を消す」（44 px）は今のまま末尾・応答が返るまで押せず、失敗ならボタンは元のまま失敗をその場に出す。文言は `messages.ts`。
  e2e（`web/e2e/st24-withhold.spec.ts`。本物のブラウザで実寸と位置を測る。偽データは `tools/seed.d/` の新しいファイルに置く）: `// Scenario: ボタンは「この滞在を消す」のすぐ上にあり 24 px を下回らない`・`// Scenario: 押すと確認なしで印が付き、閉じた行に「出さない」が出る`・`// Scenario: 外そうとするとその場で確認が出て、やめると外れない`・
  `// Scenario: 確認で外すを選ぶと印が外れる`・`// Scenario: キーボードだけで印を付けられる`・`// Scenario: 印の付け外しに失敗するとボタンは元に戻る`（API を `page.route` で失敗させる）・`// Scenario: 応答を待つ間はボタンを押せない`（`page.route` で応答を遅らせ、送った回数を数える）
  検証: `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e -- st24-withhold.spec.ts'` rc=0 /
  `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e -- day-erase.spec.ts st23-purge.spec.ts day-stays.spec.ts'` rc=0（ST22・ST23 の画面が緑のまま）/ `bash -c 'cd web && npx tsc --noEmit && npx vitest run'` rc=0 /
  `bash -c '! grep -nE "読む衛星は(まだ)?ありません|まだ.{0,10}衛星.{0,10}読" web/src/messages.ts'` rc=0（衛星がまだ読まないことを書かない。D10）

## Task 9: 時刻順の 1 件・畳んだ行のまとめ・気分のボタン（Q2・Q3・Q4）

- [x] 9.1 Task 8 と同じ形のボタンと確認を、時刻順の記録 1 件（畳んだ行を開いた中の 1 件ごとと、畳まれない 1 件の行の右。D33（仮）。ラベル「出さない」/「出さないを外す」。確認は「この 1 件の印を外しますか。」）・その日の気分の欄（`DayFeeling.tsx`。確認は「この日の気分の印を外しますか。」）・滞在の詳細の滞在の気分（確認は「この滞在の気分の印を外しますか。」）に置く（D14・D15）。
  畳んだ行を開いた中に「まとめて衛星に出さない」を置く（D15・D31）: 印の無い記録があれば、画面が読み込んだその畳んだ行の印の無い記録について、画面の並び順（時刻の早い順）に、前の応答を待ってから次の 1 件の API を呼び、確認を出さない。全件に印があれば「まとめて衛星に出さないを外す」になり、押すと「<件数> 件の印を外しますか。」（件数は 1 件で付けた印の記録の数。D23（仮））の確認を 1 回だけ出し、「外す」で 1 件で付けた印の記録の外す API を順に呼ぶ（滞在の印だけの記録には送らない。D32）。送る間はまとめと中の 1 件のボタンを押せなくし、途中で失敗したらそこで止め、成功した分は応答のとおりに出して失敗をその場に出す。印のある記録の閉じた行・気分の欄に文字「出さない」。
  滞在の印だけで付いた記録（`withheld_by` が `"user:span"`。時刻順の記録には書庫の記録も並ぶ）には、畳んだ行の中の 1 件も畳まれていない 1 件も外すボタンを出さず、ボタンの場所に文字「出さない（滞在の印）」を出す。全件が滞在の印の畳んだ行にはまとめのボタンを出さない。外す応答が件数 0 なら、その記録が出ている行（滞在の行・移動などの行）の `/day/records` を読み直し、その記録の `withheld`・`withheld_by` のとおりに出す（滞在の印が残っていれば「出さない（滞在の印）」。D32・D25（仮））。409 が返ったときは、ほかの失敗と同じに扱う（D17（仮））。文言は `messages.ts` に置き、外し方（「滞在から外してください」の類）を書かない。
  e2e（`web/e2e/st24-withhold.spec.ts` に足す）: `// Scenario: 時刻順の 1 件に印を付けられる`・`// Scenario: その日の気分に印を付けられる`・`// Scenario: 滞在の気分に印を付けられる`・`// Scenario: 畳んだ行の中の全件にまとめて印を付けられる`・`// Scenario: まとめて外すときは 1 回だけ確かめる`（この 2 本は、THEN の確認が出ない・全件の状態・文字や文面を別々の assert にする）・
  `// Scenario: 時刻順の 1 件の印を外すときも短く確かめる`・`// Scenario: まとめて外す確認でやめると印は残る`・`// Scenario: まとめて付ける途中で失敗すると、そこまでに付いた印は残る`（`page.route` で 3 件目を失敗させる）・
  `// Scenario: まとめて付けた後に届いた記録には印が付かない`（まとめて付けた後、取り込み API で同じアプリの記録を 1 件足して同じ畳んだ行に入れ、画面を読み直す）・`// Scenario: 気分の印を外そうとするとその場で確認が出て、やめると外れない`・
  `// Scenario: 滞在の印で付いた書庫の記録には外すボタンが出ない`・`// Scenario: 畳まれていない書庫の記録も滞在の印なら外すボタンが出ない`・`// Scenario: 滞在の印が混ざった畳んだ行のまとめて外すは、1 件で付けた記録だけを数えて外す`（外す API に送られた識別子を `page.route` で数える）・`// Scenario: 外しても滞在の印が残る記録は、その場で滞在の印の表示に変わる`・`// Scenario: 外した件数が 0 でも印が無ければ、印の無い表示に変わる`（画面を読み込んだ後に外す API を直に呼んで先に外し、それから画面で外す）
  （`滞在の印で付いた書庫の記録には外すボタンが出ない`・`滞在の印が混ざった畳んだ行のまとめて外すは、1 件で付けた記録だけを数えて外す`・`外した件数が 0 でも印が無ければ、印の無い表示に変わる` の 3 本は、THEN の主張ごとに別々の assert にする）
  （滞在の印を持つ位置の欄つきのマイアクティビティの記録は、偽データを `tools/seed.d/` の新しいファイルに置くか、試験の中で書庫の読み込みと滞在の印の API で作る）
  検証: `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e -- st24-withhold.spec.ts day-timeline.spec.ts day-feeling.spec.ts'` rc=0 / `bash -c 'cd web && npx tsc --noEmit && npx vitest run'` rc=0

## Task 10: 全体の確かめ

- [x] 10.1 この change の全 Scenario に印があること、サーバの全試験・lint が通ることを確かめる。
  検証: `python3 scripts/check_scenarios.py . st24-withhold-from-satellites` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server && test "$(cargo test -p ashiato-server st24_ -- --list 2>/dev/null | grep -c ": test$")" -ge 69'` rc=0 /
  `scripts/quiet-run clippy -- cargo clippy -p ashiato-server --all-targets -- -D warnings` rc=0 / `tools/check-migrations.sh` rc=0
  絞った検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st24_ && test "$(cargo test -p ashiato-server st24_ -- --list 2>/dev/null | grep -c ": test$")" -ge 69'` rc=0

## Task 11: 離席・停止・除外・取れていない区間の行の印（Q5）

- [x] 11.1 離席の記録の印を対にそろえる（`data-sensitivity`「離席の記録は、離席した記録と戻った記録の対で印を持つ」。D35（仮））。`crates/server/src/withhold.rs` の 1 件の付け外しで、指定した記録が PC の離席の記録（`c02-window` の `kind = 'idle'`）なら、同じ利用者・同じ `device_id`・同じ `event_time` で `transition` が逆の記録を同じまとまりで付け・外し、台帳に記録ごとに行を積む（件数は指定した 1 件）。
  印のある「離席した」（`enter`）記録の対になる「戻った」（`leave`）記録が後から届いたら、保存と同じまとまりで印を付ける（D29（仮）の後から届いた記録の段と同じ置き場）。読み出し（`crates/server/src/day_records.rs`）は変えない（対の印はいつもそろう）。錠の関数・収集の記録の門の関数本体は変えない（D5）。
  試験（`crates/server/src/withhold_tests.rs`。名前の接頭辞 `st24_away_pair_`）: `// Scenario: 戻った後の離席の行に印を付けると、離席した記録にも印が付く`・`// Scenario: 離席の間に付けた印は、後から届いた戻った記録にも付く`（取り込みの API で届ける。偽データの戻った記録は、記録の時刻を離席の始まりにし、区間の終わりを戻った時刻にする。読み出しは `/day/records`）・`// Scenario: 離席の記録の印を外すと、対の両方の印が外れる`
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st24_ && test "$(cargo test -p ashiato-server st24_away_pair_ -- --list 2>/dev/null | grep -c ": test$")" -ge 3 && test "$(cargo test -p ashiato-server st24_ -- --list 2>/dev/null | grep -c ": test$")" -ge 83'` rc=0
- [x] 11.2 時刻順の記録の PC の離席・PC の停止・PC の除外の件数・携帯の取れていない区間の行に、畳まれていない 1 件と同じボタン（「出さない」/「出さないを外す」）と確認（「この 1 件の印を外しますか。」）を行の右に置く（`browsing-views`「1 日の画面から印を付けられる記録」。D34・D33（仮））。1 日の一覧の取れていない時間の行（`GapRow`）には置かない（D36（仮））。`web/src/timeline.ts` の `isMarkable` を時刻順の記録 1 件の全部（画面に出る種類）に広げ、事実と違う注記（「識別子が無い」「本人に問うている」）を直す。印のある行の右に文字「出さない」。
  e2e（`web/e2e/st24-withhold.spec.ts` に足す。偽データは `tools/seed.d/` の新しいファイルか試験の中の取り込み API で置く）: `// Scenario: 離席・停止・除外・取れていない区間の行にも印を付けられる`（4 つの行ごとに、確認が出ない・文字「出さない」・ボタンの文字を別々の assert にする。ボタンの幅と高さが 24 以上であることも測る）・`// Scenario: 離席の行の印を外すときは 1 件と同じに確かめる`・`// Scenario: 離席・停止・除外・取れていない区間の行も、確認で外すを選ぶと印が外れる`（行ごとに、確認の文・「出さない」の文字が消えること・ボタンの文字を別々の assert にする）・`// Scenario: 滞在に印を付けた時間の中の離席の行は、印の無いまま 1 件で付けられる`（THEN の 4 つ —— 印が無いこと・「出さない」のボタンが出ること・文字「出さない（滞在の印）」が出ないこと・押すと確認なしで印が付くこと —— を別々の assert にする）
  検証: `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e -- st24-withhold.spec.ts day-timeline.spec.ts day-feeling.spec.ts'` rc=0 / `bash -c 'cd web && npx tsc --noEmit && npx vitest run'` rc=0
- [x] 11.3 この change の全 Scenario に印があること、サーバの全試験・lint が通ることを確かめ直す（Task 10 の後に Scenario を足したため）。
  検証: `python3 scripts/check_scenarios.py . st24-withhold-from-satellites` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server && test "$(cargo test -p ashiato-server st24_ -- --list 2>/dev/null | grep -c ": test$")" -ge 83'` rc=0 /
  `scripts/quiet-run clippy -- cargo clippy -p ashiato-server --all-targets -- -D warnings` rc=0
  絞った検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st24_ && test "$(cargo test -p ashiato-server st24_ -- --list 2>/dev/null | grep -c ": test$")" -ge 83'` rc=0

## Task 12: 畳んで 1 件に見える仲間の印の継承を、本人の決定として確かめる（Q6）

- [x] 12.1 `data-sensitivity`「畳んで 1 件に見える同じ記録の行は、付ける・外す・後から届くで印がそろう」（D38。Q6 の本人の答え「継ぐ」）の 5 本の Scenario が、試験（`crates/server/src/withhold_tests.rs` の `st24_settle_`）で印を持って通ることを確かめる。そのうち `印のある記録と同じ内容ハッシュの行が後から届くと印を持つ` はまだ試験が無いので、`withhold_tests.rs` に `st24_settle_` の試験を 1 本足す（先の記録と後着の 2 行は同じ内容ハッシュにし、同じ時刻と URL の別の端末の訪問にしない。同じ訪問の畳み方だけで通らないようにする。取り込み API の行は保存の直後に、書庫の行は格納の直後に印が無く見回りの後に印があること・台帳の「付ける」の行が取り込み API の行と書庫の行にそれぞれ 1 つあることを別々の assert にする。先の記録は閲覧の訪問でない種類にする）。継ぐ段（`withhold.rs` の `inherit_fold_mark`・`inherit_fold_marks`）は外さず、振る舞いを変えない。印が欠けていれば足す:
  `// Scenario: 同じ訪問の一方に印を付けると畳んだ仲間の全部が印を持ち、外すと全部が外れる`・`// Scenario: 印のある訪問と同じ訪問が後から届くと印を持つ`・`// Scenario: 書庫から入った同じ訪問は格納の後の見回りで印を持つ`・`// Scenario: 時間帯の印だけを持つ後着の仲間は 1 件の印へ上がる`・`// Scenario: 印のある記録と同じ内容ハッシュの行が後から届くと印を持つ`
  検証: `python3 scripts/check_scenarios.py . st24-withhold-from-satellites` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st24_ && test "$(cargo test -p ashiato-server st24_settle_ -- --list 2>/dev/null | grep -c ": test$")" -ge 12 && test "$(cargo test -p ashiato-server st24_ -- --list 2>/dev/null | grep -c ": test$")" -ge 94'` rc=0
- [x] 12.2 どの Task も名指していなかった 4 本の Scenario が、いまの試験で印を持って通ることを確かめる（振る舞いは変えない。印が欠けていれば足す）:
  `// Scenario: 統合で広がった部分の位置の 1 件の印を外しても、滞在の印は残る`・`// Scenario: 吸収された滞在の気分も、吸収先の滞在の気分と一緒に印を持ち、一緒に外れる`・`// Scenario: 別の端末の同じ時刻の離席の記録は、対として扱わない`（`crates/server/src/withhold_tests.rs`）・`// Scenario: まとめて外す途中で滞在の印が残る記録があっても、後の記録の印が外れたことはその場で出る`（`web/e2e/st24-withhold.spec.ts`）
  検証: `python3 scripts/check_scenarios.py . st24-withhold-from-satellites` rc=0 /
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st24_ && test "$(cargo test -p ashiato-server st24_ -- --list 2>/dev/null | grep -c ": test$")" -ge 94'` rc=0 /
  `scripts/quiet-run e2e -- bash -c 'set -a; [ -f .env ] && . ./.env; set +a; cd web && npm run test:e2e -- st24-withhold.spec.ts'` rc=0
