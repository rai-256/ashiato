<!-- 処置の判定: re-review -->
# code-verify — ch45-backup-controls-web（2026-12-22。HEAD 9fbd677f9。d03bc309c 以降にコードの変更は無い: `git diff --stat d03bc309c..HEAD -- . ':!openspec' ':!.superpowers'` が空）

## 申告: 20/21（`[x]` 20・人間の確認待ち 13.1 が 1）・検証コマンド一覧と実測

| 項目 | 検証コマンド（tasks.md のまま） | 申告 | 実測（この席で走らせた結果） |
|---|---|---|---|
| 1.1 | `cargo test -p ashiato-server ch45_plan_` ＋ list ≥12 | PASS | 16 本。`ch45_` の全体（156 本）で緑。一致 |
| 1.2 | `st30_` ＋ list ≥250 | PASS | rc=0（44s）。一致 |
| 2.1 | `ch45_retain_` ＋ list ≥5 | PASS | 6 本。`ch45_` の全体で緑。一致 |
| 3.1 | `ch45_offsite_`（rest-server つき）＋ list ≥10 | PASS | 22 本。**何も壊さずに 4 回流して 1 回落ちた**（R4）。不一致（揺らぎ） |
| 4.1 | `ch45_now_` ＋ list ≥13 / `check-openapi.sh` | PASS | 20 本は緑。`check-openapi.sh` は rc=0。一致 |
| 5.1 | `ch45_settings_` ＋ list ≥19 / `check-openapi.sh` | PASS | 25 本は緑。一致 |
| 5.2 | `st59_` ＋ list ≥10 | PASS | rc=0（67s）。一致 |
| 6.1 | `ch45_place_` ＋ list ≥13 / windows-gnu clippy（server） | PASS | 14 本は緑。clippy は rc=0。**ただし Windows の判定は実物で通らない**（R1）。不一致 |
| 7.1 | `ch45_alert_` ＋ list ≥16 / `check-openapi.sh` | PASS | 28 本は緑。一致 |
| 7.2 | `ch39_judge_`（--lib）≥22 / `ch39_ledger_` ≥8 | PASS | rc=0 / rc=0。一致 |
| 8.1 | `ashiato-collector-windows --lib ch45_notice_` ≥3 | PASS | rc=0。一致 |
| 8.2 | gradle `*Ch45OffNoticeTest*` ≥3 | PASS | rc=0（82s）。一致 |
| 8.3 | `ch39_notice_` ≥19 / gradle `*Ch39ServerAlertNoticeTest*` ≥23 | PASS | rc=0 / rc=0。一致 |
| 9.1 | `ashiato-setup ch45_` ≥3 / windows-gnu clippy（setup） | PASS | rc=0 / rc=0。一致 |
| 10.1 | `backup-install.sh --self-test` / `--list` に 13 の名前 | PASS | rc=0 / rc=0。**`install-windows` はこのブランチで一度も走っていない**（`gh run list --branch feat/ch45-backup-controls-web` が空、`git ls-remote origin feat/ch45-backup-controls-web` が空、evidence.jsonl に 10.1 の行が無い）。self-test は偽の道具で動くので R1 を見ない。不一致 |
| 11.1 | vitest `backup-panel.test.tsx` / `tsc --noEmit` | PASS | 15 passed rc=0 / rc=0。一致 |
| 11.2 | playwright `ch45-backup-controls.spec.ts` ≥18 | PASS | 18 passed rc=0。**画面の 3 か所を壊しても 18 passed**（R2）。不一致（観ていない） |
| 11.3 | playwright `ch39-server-alert-band.spec.ts` ≥8 | PASS | rc=0（100s）。一致 |
| 12.1 | `grep` ×3 / `check_chain.py` | PASS | rc=0 / rc=0。一致 |
| 12.2 | `check_scenarios.py` / workspace test / workspace clippy / 全 e2e | PASS | `check_scenarios.py` は rc=0（`scenarios: OK`）。workspace test・workspace clippy・全 e2e はこの席では流していない（evidence.jsonl の d03bc309c の PASS。以降コードの変更は無い） |
| 13.1 | 人間の確認（本物の外付け） | `[ ]` | 見ていない |

## R1. サーバが作る置き場の権限は、サーバ自身の読み返しの比べ方で「既定の置き場と違う」になる（Windows では画面で選んだ置き場が `place_unusable` / `permissions` で断られる見込み）
- 処置: fixed D7
- 成果物: `crates/server/src/backup/place.rs:348`（作る SDDL）/ `crates/server/src/backup/place.rs:51-64`（`same_acl`）/ `crates/installer/src/backup_dir.rs:265-270`（インストーラの `same_acl`）/ `tools/release/backup-install.sh:224-230`
- 根拠: `place.rs` の `same_acl` を書き換えずに抜き出して計算した → P1 の既定の置き場と `place.rs:348` で作る形の比較が `server_created_same=false`、インストーラの試験の値の組も `installer_vectors_same=false`（詳しくは下）
  - `place.rs:348` は ACE に継承の印を付けずに作る: `D:P(A;;0x1301bf;;;{service})(A;;0x1200a9;;;{owner})`。P1 の実測（`premise-checks/p1-result-2026-12-19.txt`）とインストーラ（`backup_dir.rs:277` の `(A;OICI;…)`）は `OICI` で作っている
  - `place.rs` の `same_acl`・`acl_entries`・`normalize_ace` を書き換えずに抜き出し、`$TMPDIR` の外の作業場で `$TMPDIR/ch45v/acl/` で `rustc` に掛けて実行した（作業ツリーのソースには触れていない。Linux での計算で、本物の Windows では走らせていない）:
    - P1 で読み返した既定の置き場 `D:P(A;OICI;0x1200a9;;;<本人>)(A;OICI;0x1301bf;;;<svc>)` と、`place.rs:348` で作った形 → `server_created_same=false`
    - 同じ既定の置き場と `OICI` 付きの形 → `oici_same=true`
    - インストーラの試験が使う既定の置き場 `D:AI(A;OICIID;…)`（`backup_dir.rs:1011`）と、インストーラが作る置き場 `D:P(A;OICI;…)`（`:1012`。インストーラの `check_existing_acl` は ok と判定する） → `installer_vectors_same=false`。サーバ側は `!default_protected` でも false を返す（`place.rs:58`）。本物の既定の置き場は受け継ぎ（`(I)`）を持つ前提である（`backup-install.sh:228` の `sed 's/(I)//'`）。そうなら、インストーラが作った置き場を画面から選び直しても断られる
  - Linux の試験は `ASHIATO_BACKUP_TEST_ACL` の差し込みで `acl_values` を差し替えるので、この組み合わせを通らない。`install-windows` は一度も走っていない（上の表 10.1）
  - 継承の無い ACE で作ると、中に作る組のフォルダは本人の読み（`0x1200a9`）を受け継がない（SDDL の意味から言える。実物では確かめていない）
- kind: technical
- 提案: `place.rs:348` を `(A;OICI;…)` にする。サーバの `same_acl` は、インストーラと同じく「選んだ側が保護されていること」だけを見る（既定の置き場の `AI`・`ID` は許す）。上の 2 組（P1 の値・インストーラの試験の値）を `place.rs` の単体試験に入れ、merge の前に `install-windows` を緑にする
- 判定: ADDRESSED（re-review 1 @2a422cba62857f0c988660a010f139af3f482681）
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）
- 判定: ADDRESSED（re-review 14 @0504fdd19395e609cee197778b808aefb9684c02）

## R2. 画面の e2e が、印を置いた Scenario の主張の一部しか観ていない（3 か所を消しても、その 3 か所を観る試験は落ちない）
- 処置: fixed 11.2
- 成果物: `web/e2e/ch45-backup-controls.spec.ts:78-87` / `web/src/BackupPanel.tsx:50,122,128`
- 根拠: `BackupPanel.tsx` の 3 か所を一度に消した。`{offsite.password_set && <p>{m.passwordSaved}</p>}` → `{null}`、状態の 1 行目の `${status.local.taking !== null ? m.taking : ""}` → 空、残っている写しの前の置き場の行 → `null`。その上で `npx playwright test e2e/ch45-backup-controls.spec.ts` を走らせると **`18 passed`・rc=0** だった（`git checkout` で戻し、前後の `git diff | md5sum` は同じ `d41d8cd9…`）。
  対照の実験: 同じ 3 か所に加えて、鍵の指紋の行（`{offsite.key_fingerprint && …}`）も消して流した。結果は **`1 failed`（`鍵の指紋だけを表示する`）・`17 passed`** で、落ちたのは指紋の 1 本だけだった。`tools/stack.sh` は変えたソースから画面を作り直している（ログに `== 画面を build`）。消した 3 か所が本物のブラウザに届いたうえで、どの試験も観ていない。戻した後に流し直すと `18 passed`。Scenario ごとに観ていないもの:
  - 「保存した rest-server のパスワードは、入力に戻らず、保存済みと出る」（`:79`）: URL とパスワードを入れて保存する操作が無い。「保存済み（変えるときだけ入れる）」を見ていない。見ているのは入力の属性と空の値だけ
  - 「今すぐ取るを押すと求めが 1 回送られ、待つ間はボタンが押せない」（`:83`）: 「取っています」も「今すぐ送る」が押せないことも見ていない。`waitForRequest` は 1 回を待つだけで、2 回目が無いことは数えていない
  - 「前の置き場と元の保管庫が残っていることが節に出る」（`:85`）: GIVEN の前の置き場 `E:\ashiato-backups\sets` を置いていない（元の保管庫だけ）
  - 「携帯の幅でも…横にスクロールせず、押せる所は 24 px 以上」（`:87`）: spec は「2 つのタブを順に開く」と言うが、試験は拠点外のタブを開かない
- kind: technical
- 提案: 4 本の試験を Scenario の WHEN / THEN のとおりに書き直す（保存した後の「保存済み」、取っている間の 1 行目の「取っています」と両方のボタンの `disabled`、PUT の数、前の置き場の行、拠点外のタブの 360 px）
- 判定: NOT ADDRESSED（re-review 1 @2a422cba62857f0c988660a010f139af3f482681）: 状態 1 行目の「・取っています」(BackupPanel.tsx:50, messages.ts:151)を観る試験が web/e2e にも web/src/__tests__ にも無い（grep が空）。3 か所のうち 1 か所は消しても落ちない。
- 判定: ADDRESSED（re-review 2 @0343c26956b90f09a56e5c729eb5f75c0807ad88）
- 判定: NOT ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）: web/e2e/ch45-backup-controls.spec.ts:89-90 の Scenario の試験が毎回落ちる。拠点内のタブに無い「今すぐ送る」（BackupPanel.tsx:123-128）を待つため。logs/20261222-055056-e2e45.log:105-152 は 1 failed / 18 passed。後ろの「1 回だけ」「押せるように戻る」は実行されず、CI（ci.yml:439）も赤になる
- 判定: NOT ADDRESSED（re-review 7 @f49739d7163f7ce10d18c3bc94070954b7cf1610）: web/e2e/ch45-backup-controls.spec.ts:91 の Scenario「保存した rest-server のパスワードは、入力に戻らず、保存済みと出る」の試験は、URL とパスワードを入れて保存する操作が無いまま（指摘の 1 項目め。spec.md:606-609 の WHEN / THEN）。toHaveValue("") は開いた直後の空を見るだけで、web/src/BackupPanel.tsx:73 の setOffsitePassword("") を消しても落ちる試験が無い（コードから読んだもの）。:95 の落ちる試験は直り（20 passed）、指摘の 3 か所の削除は検出される。
- 判定: ADDRESSED（re-review 8 @9c641b2f779fed04843842890aa26fdbc0b519ad）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）

## R3. `controls.json` が壊れると、画面から直す道が無く、バックアップは止まったままになる（D18 の「画面で保存し直せば読める形に書き直す」が無い）
- 処置: fixed 5.1
- 成果物: `crates/server/src/backup/settings.rs:185-192,520-523,699-702` / design.md D18（仮）
- 根拠: `ch45_settings_tests.rs` の末尾に使い捨ての試験を 1 本足して走らせ、`git checkout` で戻した（前後の `git diff | md5sum` は同じ）。`controls.json` を `{` にして画面のログインで叩いた結果は次のとおり。
  - `GET /backup/settings` → `500 {"error":"not_configured"}`
  - `PUT /backup/settings/local {"hour":4}` → `500 not_configured`
  - `PUT /backup/settings/local`（予定の全部・`enabled:true`・正しいパスワード） → `500 not_configured`
  - `PUT /backup/settings/offsite`（`enabled:true`・正しいパスワード） → `500 not_configured`
  - 終わった後の `controls.json` は `"{"` のまま

  どの PUT も、書く前に `response_settings` が `controls::read_or_default` の誤りで 500 を返す。画面は節を読めず（`loadFailed`）、帯は `backup_unreadable` を出し続ける。予定の回は取らない（D18）。`controls.json` を書けるのはサーバのサービスだけなので（distribution の Requirement）、本人が直すには管理者で消すしかない。消すと、入切・切った時刻・残っている写しの一覧（前の置き場・元の保管庫の URL）を失う
- kind: technical
- 提案: PUT は `controls.json` が読めないとき、既定に倒さず、本文で全部の値（予定と入切）を送らせて書き直す（D18 のとおり）。残っている写しの一覧は戻せないので、壊れたファイルは消さずに `controls.json.broken-<時刻>` へ退避する。この経路を観る試験を 1 本足す
- 判定: ADDRESSED（re-review 1 @2a422cba62857f0c988660a010f139af3f482681）
- 判定: ADDRESSED（re-review 2 @0343c26956b90f09a56e5c729eb5f75c0807ad88）
- 判定: ADDRESSED（re-review 3 @754d538fc2ac366882a2a1ea3a36e8bd845aad74）
- 判定: ADDRESSED（re-review 4 @11e4fcd2fccd7e2fe39d963b6dbb2266e049fc50）
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）
- 判定: ADDRESSED（re-review 10 @9ea443e23cf3c13c62edd398cd64d1c5fe12fb26）
- 判定: ADDRESSED（re-review 11 @c2d8449e5560520ad105ccf5180a22ae39d41e16）
- 判定: ADDRESSED（re-review 12 @e230f654098a2094aac3ee63db52e27b27392587）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）
- 判定: ADDRESSED（re-review 15 @59749aca66e72f1a4fcce30f10758c8d5395c205）

## R4. 拠点外の保持の試験が、何も壊さなくても 4 回に 1 回落ちた（3.1 の検証の一部）
- 処置: fixed 3.1
- 成果物: `crates/server/src/st31_offsite_tests.rs:623-654`（`ch45_offsite_disabled_retention_retries_after_unreachable`）
- 根拠: 作業ツリーを変えずに `cargo test -p ashiato-server ch45_` を 3 回続けて流した（rest-server つき）。1 回目は **rc=101、155 passed・1 failed**（`finished in 158.59s`）、2・3 回目は rc=0（17〜19s）。この席の最初の 1 回も rc=0 だったので、合わせて 4 回中 1 回落ちた。落ちた所: `st31_offsite_tests.rs:235` `次日の保持 が来ない: OffsiteStatusRecord { … last_failure: Some(OffsiteFailure { at: 2026-12-20T17:00:00Z, kind: Unreachable }), … last_retention_only: Some(2026-12-20T17:00:00Z) … }`。12/22 の `tick` の後、120 秒待っても 12/22 の保持だけの回が来ていない。ほかに、関係の無い壊し方（`alert.rs` の 7 日を 8 日に、`Every6h` を 8 時間に）の回でも、同じ試験と `ch45_offsite_disabled_full_is_not_sent`（`:495` `拠点外を切っても拠点内の完全は取る` left 0 right 1）が落ちた。仕組みが試験の待ち方なのか、送る仕事の「1 日 1 回」の扱いなのかは確かめていない
- kind: technical
- 提案: 落ちた回の状態から原因を切り分ける。試験の待ち方なら、`tick` が前の失敗の処理を終えてから進むよう直す。送る仕事の側なら、前の日の失敗の後に次の日の保持だけの回を落とさないよう直す。直したら `ch45_offsite_` を 10 回続けて流して緑を見る
- 判定: ADDRESSED（re-review 1 @2a422cba62857f0c988660a010f139af3f482681）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）

## R5. ST33 の e2e「書き終えた後の操作できる要素」の守りから、バックアップの節がまるごと外れた
- 処置: fixed 12.2
- 成果物: `web/e2e/settings-export.spec.ts:515-517`
- 根拠: 実行で確かめた。バックアップの節の「保存」ボタンに `download: "x.zip"` を付け（R2 の対照の実験と同じ回。戻した）、`npx playwright test e2e/settings-export.spec.ts -g "書き終えた後の操作できる要素"` を流すと **`1 passed`・rc=0**。`download` 属性の付いた要素があっても、ST33 の守りは落ちない。差分は `git diff fa0529f8..HEAD -- web/e2e/settings-export.spec.ts` で見た。`els.filter((el) => el.closest('[data-testid="backup-section"]') === null)` が足されていて、節の中の要素は `download` 属性・`file:` のリンク・`.zip` のリンクの検査からも外れる（外す理由として書かれているのは「保存」の文字だけ）。st30・st31・ch39 の既存の試験の行は消えていない（`git diff … | grep '^-'` は空。`collector_scope_tests.rs` は path の引数の値を 1 行足しただけ）
- kind: technical
- 提案: 外すのは文字の検査（`/保存/`）だけにして、`download`・`file:`・`.zip` の検査は節の中にも掛ける
- 判定: ADDRESSED（re-review 1 @2a422cba62857f0c988660a010f139af3f482681）

## 手 1: 固定値の再計算
- 再計算した値: `place.rs` の `same_acl` を P1 の実測の値とインストーラの試験の値で計算した（R1）
- ほかの固定値: ch45 の試験の固定値（`0x1301bf`・`0x1200a9` の SDDL、`test-token-…`）はハッシュではなく入力。`hash_is_pinned` 型の直書きは見つからなかった（`grep -E '[0-9a-f]{16,}|sha256'` を `ch45_*.rs`・`place.rs`・`backup_dir.rs` に掛けた）

## 手 2・手 4: ガードと本人の決定をわざと壊す（7 件。どれも `git checkout` で戻し、前後の `git diff | md5sum` が同じ `d41d8cd9…`）
| 壊したもの | 本人の決定 | 実行 | 結果 |
|---|---|---|---|
| `alert.rs:76` 7 日 → 8 日 | Q2 7 日で OS の通知 | `cargo test -p ashiato-server ch45_` | rc=101、7 failed（`ch45_alert_local_off_changes_after_seven_days` ほか） |
| `alert.rs:6` 50 時間 → 51 時間 | Q4 50 時間は変えない | `… -- ch45_ ch39_` | rc=101、7 failed（`ch39_judge_stale_after_fifty_hours_not_at_boundary` ほか） |
| `settings.rs` URL を変えてもパスワードを求めない | 守りの弱まる変更 | `ch45_` | rc=101（`ch45_settings_http_round_trip_…`） |
| `settings.rs` 暗号化を切ってもパスワードを求めない | 同上 | `ch45_` | rc=101（同上） |
| `settings.rs` rest-server のパスワードを変えても求めない | 同上 | `ch45_` | rc=101（同上） |
| `settings.rs` 置き場を変えても求めない | 同上 | `ch45_` | rc=101（同上） |
| `plan.rs` `Every6h => 6` → 8 | Q4 6 時間ごと | `ch45_` | rc=101、4 failed（`ch45_plan_six_hour_schedule_wraps_to_the_next_day` ほか。4 件のうち `ch45_offsite_disabled_full_is_not_sent` は R4 の揺らぎの可能性があり、数えていない） |

壊していない決定（試験の名前で担保を grep だけした）: Q5 今すぐ取るは予定と同じ種類（`ch45_now_take_uses_the_scheduled_kind`）・Q8 今すぐ送るは完全（`ch45_now_send_is_full`）・Q7 切っている間も最新を残す（`ch45_retain_disabled_local_keeps_the_latest_chain`）・Q2 短い種類は通知しない（`ch45_notice_offsite_no_source_is_ignored`・`Ch45OffNoticeTest`）・Q3 パスワードを返さない（`ch45_settings_password_is_not_returned`）。画面の部品は R2 のとおり 3 か所を壊しても e2e が落ちなかった（対照の鍵の指紋は落ちた）。`tools/release/backup-install.sh --self-test` は rc=0 だが、偽の道具で動くので R1 を見ない

## 手 3: Scenario と試験の突き合わせ
`python3 scripts/check_scenarios.py . ch45-backup-controls-web` → rc=0（`scenarios: OK`。4821 件・担保あり 4819・人間の確認待ち 2 はどちらも別の capability）。印の先を見たずれは R2（画面の 4 本）。R1 の Windows の 6 本は、印が `backup-install.sh` にあるのに一度も走っていない。
1 件ずつ印の先と spec を突き合わせたのは、e2e の 18 本のうち 12 本（`ch45-backup-controls.spec.ts` の 54・56・58・60・66・76・78・82・84・86・90・92 行の印）と、壊して確かめた試験（手 2・4 の表）だけ。e2e の残り 6 本（62・64・72・74・80・88 行の印）と、サーバ側の印およそ 105 本（`ch45_scenario_tests.rs` の全部を含む）は、印が全部あることを機械で見ただけで、主張の階層までは読んでいない

## 手 5: `[x]` と実体
表のとおり。挙がったテストのファイルとターゲットは全部ある（`web/e2e/ch45-backup-controls.spec.ts`・`web/src/__tests__/backup-panel.test.tsx`・`tools/seed.d/ch45.sh`・`Ch45OffNoticeTest.kt`・`tools/check-openapi.sh`）。`--test <名前>` 型の検証は無い

## 手 6: 隙間
R3（壊れた `controls.json` から戻る道が無い。退避しないと残っている写しの一覧を失う）。拠点外の Story（ST31）の範囲には、この席で新しく見つけた隙間は無い

## 手 7: 該当なし（確かめた範囲: `python3 scripts/plan_fix.py pending openspec/changes/ch45-backup-controls-web` → `[]`・rc=0。`correction-review.md` は作っていない）

## code-verify の結論
- 結論: 不一致（5 件。R1 サーバが作る置き場の権限が、サーバ自身の比べ方で既定と違うになる（Windows で断られる見込み。実物は未確認） / R2 画面の e2e が Scenario の一部しか観ていない / R3 壊れた controls.json から画面で戻れない / R4 拠点外の保持の試験が 4 回に 1 回落ちた / R5 ST33 の e2e の守りがバックアップの節から外れた）
- 確かめた範囲: 書かれたとおりに走らせたのは 1.2・5.2・7.2・8.1〜8.3・9.1・6.1 の clippy・`check-openapi.sh`・10.1・11.1〜11.3・12.1・12.2 の `check_scenarios.py`。1.1〜7.1 の `ch45_<区分>_` は、`ch45_` をまとめて 4 回流したものと `--list` の本数で代えた。壊して確かめたのはサーバ 7 件と画面 3 件（対照つき）と ST33 の守り 1 件。ほかに、壊れた controls.json を使い捨ての試験 1 本で見た。`same_acl` は抜き出して計算した。既存の試験の差分・evidence.jsonl・CI の走った跡も読んだ
- 見ていない範囲: e2e の印 6 本と、サーバ側の印およそ 105 本（`ch45_scenario_tests.rs` を含む）の主張の階層。本物の Windows（`install-windows` は未実行で、R1 の実物の挙動・継承の無い ACE の下の組の権限も見ていない）、本物の外付け（13.1）、12.2 の workspace の全試験・workspace clippy・全 e2e（この席では流していない。evidence の d03bc309c の PASS だけ）、`DELETE /backup/leftovers/repos/{index}` の番号が読み直しの間にずれる経路（読んだだけで実行していないので指摘にしていない）、R4 の原因

## security review（fa0529f..65c5ec7）

見た経路:
- 新しい 7 本の口（`GET /backup/settings`・`GET /backup/drives`・`PUT /backup/settings/local`・`PUT /backup/settings/offsite`・`DELETE /backup/leftovers/repos/{index}`・`POST /backup/take-now`・`POST /backup/offsite/send-now`。`lib.rs:5477-5489`）→ `authorize_web`（`backup/settings.rs:351`）/ `begin`（`backup/now.rs:71`）→ `Caller::WebSession` 以外は 401/403（4）
- 画面のログインはあるがパスワードを打ち直さない求め（拾った携帯の形）→ `setting_changes_local` / `setting_changes_offsite` → `password_gate`（`settings.rs:367`）→ 403 / 429、`server.json` は変わらない（4）
- 置き場の値 → `is_drive_value`（`backup/place.rs:46`。2 文字のドライブ文字だけ）→ `drive_root(value).join("ashiato-backups/sets")`。求めのパスは使わず、`../` や UNC が入る道は無い（3）
- 保管先の URL → `valid_url`（`settings.rs:120`）→ `server.json`。restic を呼ぶたびに `Restic::command` が `pin_private` を通す（`offsite/restic.rs:553`）。保持だけの回（`offsite/sender.rs:312`）も `ensure_private` と保管庫の id の照合を済ませてから `forget`（2）
- rest-server のパスワード → `server.json` だけ。`GET` は `password_set`、ログは項目の名前だけ（`log_settings_changed`、`settings.rs:781`）。既存の `ch45_scenario_rest_password_is_never_shown` が、応答・ログ・`core.access_log` に PROBE が出ないことを見ている（2）
- `controls.json` → `controls::write`（`backup/controls.rs:113`。unix は 0o600 で書きかけを作ってから名前を替える）。`server.json` は前の mode を受け継ぐ（`service.rs:320`）（2）
- 試験の差し込み `ASHIATO_BACKUP_TEST_DRIVES` / `_ACL` → `#[cfg(ashiato_test_build)]` の中だけ。この cfg は `ASHIATO_RELEASE!=1` のときだけ立ち（`build.rs:38`）、配る組み立ては `tools/release/build.sh:89` で立てない（2）
- `DELETE /backup/leftovers/repos/{index}` → `controls.retained.remove(index)`（`settings.rs:668`）。行の種類（前の置き場か元の保管庫か）を見ない → R6（4）
- 画面 `BackupPanel.tsx` → 値は React の文字として出すだけ（`dangerouslySetInnerHTML` 無し）。パスワードの 2 つの入力は `type="password"`・`autoComplete="off"`（`BackupPanel.tsx:121,126`）（2）
- 依存: 足したのは `windows-sys` の feature だけ（`crates/winsvc/Cargo.toml`）。crate・npm・gradle の依存は増えていない。`Cargo.lock` も変わっていない（2）

安全の決め手: 新しい 7 本の口はどれも、ハンドラの最初に `crate::authorize` を呼び、`Caller::WebSession` だけを通す（`settings.rs:351` / `now.rs:71`）。守りの弱まる変更は、そのうえで `password_gate` を通る —— 確かさ 4。`ch45_scenario_tests.rs` に使い捨ての試験 3 本を足して `cargo test -p ashiato-server secrev_ch45 -- --nocapture --test-threads=1` を走らせ、3 passed（rc=0）。そのあと `git checkout` で戻し、md5 が前と同じことを確かめた。
  - (a) 7 本の口 × {印なし・収集アプリの token・衛星の資格情報・偽の cookie} の 28 求めが、それぞれ 401・403・403・401。`server.json` と `controls.json` のバイト列は変わらない
  - (b) ログインの cookie はあるがパスワードが無い・違う求め 11 通りが、すべて 403 `wrong_password`（最後は 429）。拠点内・拠点外を切る、暗号化を切る、`E:` と `e:` を選ぶ、URL を変える、rest のパスワードを変える。ログインのパスワードを rest のパスワードの欄（`password`）へ入れて URL を変える、もこれに含む。`server.json` は変わらず、読み直しても両方とも入ったまま

見ていない範囲: 本物の Windows で `create_secure_directory_tree` が付ける DACL と、`ashiato-backups` の親フォルダ（外付けの根では Authenticated Users が作れる）を、ほかの利用者が先に作ったときの扱い。インストーラの `trusted_owners` の変更（`installer/src/backup_dir.rs`）。`tools/release/backup-install.sh`。収集アプリの通知の文言の表（固定の文だけと読んだ）。今すぐを押し続けて置き場の空きを使い切らせる経路（DoS として扱い、追っていない）

## R6. 「片付けた」の口が元の保管庫の行に限らず、前の置き場の行も消せる。そのため、ログイン中の端末を拾った人が、前の置き場に記録の写しが残っているという案内を、パスワードなしで消せる
- 処置: fixed 5.1
- 成果物: crates/server/src/backup/settings.rs
- 根拠: `delete_leftover_repo`（`settings.rs:650-674`）は、番号が範囲の中かだけを見て `controls.retained.remove(index)` する。spec は、この口で外すのを「元の保管庫の行」（`specs/data-durability/spec.md:478`）に限っている。前の置き場の行は「目録のある組が無くなったら一覧から外す」（同 :475）で、サーバが数えて外すものとしている。使い捨ての試験で確かめた: 前の置き場 `E:\…\sets` に組 `set-1` を置き、一覧が `retained:[{place:"…/E/ashiato-backups/sets",repository:""}]` の状態で、cookie だけを付けて `DELETE /backup/leftovers/repos/0` を送った。結果は 200 で、次の `GET /backup/settings` は `retained:[]`。置き場には `place.json`・`set-1` が残ったまま。置き場を変えた後は、前の置き場の組は保持で外れない（D11）。この案内は、後で消した記録を含む写しがそこに残っていることを本人が知る、ただ 1 つの道になる（確かさ 4）
- kind: technical
- 提案: `delete_leftover_repo` で `controls.retained[index].place` が空でない（前の置き場の）行は 404 か 400 で断り、試験を 1 本足す。画面の番号と、サーバが読み直した一覧の番号がずれる場合にも備えて、番号でなく保管庫の URL を照らして外す形も検討する
- 判定: ADDRESSED（re-review 1 @2a422cba62857f0c988660a010f139af3f482681）
- 判定: ADDRESSED（re-review 2 @0343c26956b90f09a56e5c729eb5f75c0807ad88）
- 判定: ADDRESSED（re-review 3 @754d538fc2ac366882a2a1ea3a36e8bd845aad74）
- 判定: ADDRESSED（re-review 4 @11e4fcd2fccd7e2fe39d963b6dbb2266e049fc50）
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）
- 判定: ADDRESSED（re-review 10 @9ea443e23cf3c13c62edd398cd64d1c5fe12fb26）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）

## /code-review（fa0529f..9f29199）

見た: Claude Code の組み込みの `/code-review`（12 件）。写しは scripts/code_review_record.py

## R7. The 今すぐ取る and 今すぐ送る buttons fail on every click. `takeNow`/`sendNow` POST with no `Content-Type` header, but `now::begin` in crates/server/src/backup/now.rs rejects any request that is not `application/json` with 415. The panel then shows the generic not-saved notice. The e2e and vitest suites mock these endpoints, so they never catch it. Fix: send `headers: {"Content-Type": "application/json"}` with a body such as `"{}"`, or drop the content-type check for these empty-body POSTs.
- 処置: fixed 11.2
- 成果物: web/src/BackupPanel.tsx:77
- 根拠: A logged-in user presses 今すぐ取る. fetch('/api/backup/take-now', {method:'POST'}) goes out without Content-Type, the server returns 415 unsupported_media_type, no backup is taken, and the UI says 保存できません.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @2a422cba62857f0c988660a010f139af3f482681）
- 判定: ADDRESSED（re-review 2 @0343c26956b90f09a56e5c729eb5f75c0807ad88）
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 7 @f49739d7163f7ce10d18c3bc94070954b7cf1610）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）

## R8. After the user changes the backup place in the UI, take-now and send-now still write to the old place. `begin` clones `app.backup`, the config fixed at startup. The scheduler reloads its config from server.json (`reload_settings`), but `run_now`, `planned_kind` and the send-now `set_dir` keep the stale `chosen` sets_dir. Fix: rebuild the config with `reload_config_from_settings` (or `refreshed_config`) before calling `run_now`, as the scheduler does.
- 処置: fixed D13
- 成果物: crates/server/src/backup/now.rs:97
- 根拠: The user moves the place from default to E: through PUT /backup/settings/local, which updates server.json without a restart. Pressing 今すぐ取る then writes the set to the old place, which is now listed as a leftover copy. Send-now looks for the set under the stale path.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @2a422cba62857f0c988660a010f139af3f482681）
- 判定: ADDRESSED（re-review 4 @11e4fcd2fccd7e2fe39d963b6dbb2266e049fc50）
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）

## R9. `retry_offsite` now starts a blocking task on every review, and each task waits on the sender lock with `lock_sender`. The old code used `try_lock` and spawned nothing while the sender was busy. During a long offsite send, one blocked thread piles up per POLL. They can fill tokio's blocking pool, which stalls every other `spawn_blocking` (status reads, set scans, alert reads). Fix: keep the `try_lock` guard and skip the review while the sender is held.
- 処置: fixed D4
- 成果物: crates/server/src/backup/mod.rs:547
- 根拠: A first full upload to a slow REST repository takes several hours. Each POLL adds a thread blocked on the Mutex. Hundreds accumulate, and `/backup-status` and the backup runs, which use `spawn_blocking`, hang or slow down badly.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @2a422cba62857f0c988660a010f139af3f482681）
- 判定: ADDRESSED（re-review 2 @0343c26956b90f09a56e5c729eb5f75c0807ad88）
- 判定: ADDRESSED（re-review 4 @11e4fcd2fccd7e2fe39d963b6dbb2266e049fc50）
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）

## R10. When local is on and offsite is off, `retention_only_due` decides from the offsite `last_retention_only`. Only `sender.retain_only` writes that value. If no sender exists (`self.sender` is None because `Sender::new` failed), the value never updates and `review` returns early on every pass after the daily start time. Scheduled local backups then never run while offsite is off. Fix: in that branch, skip the retention-only path (or record the timestamp) when there is no sender, and keep it from blocking the scheduled backup decision.
- 処置: fixed D5
- 成果物: crates/server/src/backup/mod.rs:754
- 根拠: Sender creation fails at boot (for example the staging cleanup errors) and the user turns offsite off. From the start hour onward, every review runs retention only and returns, so no local set is taken all day, every day.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: NOT ADDRESSED（re-review 1 @2a422cba62857f0c988660a010f139af3f482681）: mod.rs:730-765 retention_only_due は offsite.repository.is_none() だけを見て self.sender の有無を見ない。sender が None だと :574 の更新が走らず last_retention_only が進まず、review が :563 の枝で毎回戻る。拠点外を切り sender が無いと拠点内の予定の取得が止まる。
- 判定: ADDRESSED（re-review 2 @0343c26956b90f09a56e5c729eb5f75c0807ad88）
- 判定: ADDRESSED（re-review 4 @11e4fcd2fccd7e2fe39d963b6dbb2266e049fc50）
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）

## R11. controls.json is written read-modify-write from several places with no lock between them: GET /backup/settings (`response_settings`, which prunes and appends retained entries), put_local, put_offsite and delete_leftover_repo. Every writer also uses the same temp file `controls.json.tmp`. Two concurrent requests can lose an update, such as an off switch being reverted, or leave a corrupted file. A corrupted file makes the scheduler stop with `Wait::Unreadable` and raises an Unreadable alert. Fix: serialize controls.json updates behind one mutex in App (re-read inside the lock) and use a unique temp name per write.
- 処置: fixed 5.1
- 成果物: crates/server/src/backup/settings.rs:196
- 根拠: The panel reloads (GET, which drops an empty retained entry and writes controls) while a PUT that turns local off is in flight. The GET read controls before the PUT and writes after it, so local.enabled is back to true and backups resume against the user's choice.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @2a422cba62857f0c988660a010f139af3f482681）
- 判定: ADDRESSED（re-review 2 @0343c26956b90f09a56e5c729eb5f75c0807ad88）
- 判定: ADDRESSED（re-review 3 @754d538fc2ac366882a2a1ea3a36e8bd845aad74）
- 判定: ADDRESSED（re-review 4 @11e4fcd2fccd7e2fe39d963b6dbb2266e049fc50）
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）
- 判定: ADDRESSED（re-review 10 @9ea443e23cf3c13c62edd398cd64d1c5fe12fb26）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）

## R12. `delete_leftover_repo` removes `controls.retained[index]` by position and does not check that the entry is a repository entry (place empty). Each GET can reorder or shrink the list (it drops empty places and appends snapshots), so an index the UI took from an earlier GET can point at a different entry, including a local place. It also asks for no password, unlike other destructive changes. Fix: identify the entry by its content (place and repository), reject entries whose place is not empty, and reconsider the password gate.
- 処置: fixed D11
- 成果物: crates/server/src/backup/settings.rs:600
- 根拠: The UI lists [repoA, placeB]. Another GET drops an empty place in front of them, which shifts the indexes. Clicking 片付ける on repoA sends DELETE /leftovers/repos/1 and removes placeB's record instead.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @2a422cba62857f0c988660a010f139af3f482681）
- 判定: ADDRESSED（re-review 2 @0343c26956b90f09a56e5c729eb5f75c0807ad88）
- 判定: ADDRESSED（re-review 3 @754d538fc2ac366882a2a1ea3a36e8bd845aad74）
- 判定: ADDRESSED（re-review 4 @11e4fcd2fccd7e2fe39d963b6dbb2266e049fc50）
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）
- 判定: ADDRESSED（re-review 10 @9ea443e23cf3c13c62edd398cd64d1c5fe12fb26）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）

## R13. Once a drive has been chosen, no place radio button is checked. The server reports `local.place` as a full path (`<root>\ashiato-backups\<name>`, from `place_from_values`), while the radio values are drive names such as `E:`. `checked={local.place === drive.name}` is never true, so the UI looks as if neither default nor the chosen drive is selected. Fix: mark the drive checked using `drive.place` or a match on the drive root, or have the API return the drive name.
- 処置: fixed D13
- 成果物: web/src/BackupPanel.tsx:106
- 根拠: The user picks E: and saves. After the reload, settings.local.place is 'E:\\ashiato-backups\\ashiato', so no radio is checked and the user cannot see where backups go.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @2a422cba62857f0c988660a010f139af3f482681）
- 判定: ADDRESSED（re-review 2 @0343c26956b90f09a56e5c729eb5f75c0807ad88）
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 7 @f49739d7163f7ce10d18c3bc94070954b7cf1610）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）

## R14. On Windows, the place the user just chose is listed as a leftover copy on every page load. `SETS = "ashiato-backups/sets"` is joined in one piece, so `selection.sets.display()` is `E:\ashiato-backups/sets` with a forward slash. `put_local` stores that string in `chosen_place_snapshot` and compares it in `retain(copy.place != now_place)`. `response_settings` compares it as a string against `config.chosen.sets_dir`, which is `E:\ashiato-backups\sets`. The strings never match, so each GET pushes the current place into `retained`, and because it holds sets it is never pruned. Fix: build the path with `.join("ashiato-backups").join(sets_name)`, or compare `Path`s instead of display strings.
- 処置: fixed D13
- 成果物: crates/server/src/backup/place.rs:10
- 根拠: On a Windows server the user selects E: and saves. The next GET /backup/settings sees snapshot 'E:\\ashiato-backups/sets' != current 'E:\\ashiato-backups\\sets', appends it to retained, and the panel shows the active backup place as 残っている写し.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @2a422cba62857f0c988660a010f139af3f482681）
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）

## R15. Dev-channel builds write the place mark into the wrong folder. `selected_sets` always returns `<drive>\ashiato-backups\sets`, but `BackupConfig::from_values` uses `sets-dev` for Channel::Dev (`root/ashiato-backups/sets-dev`). The dev server therefore writes `place.json` and the ID into `sets` while it probes `sets-dev` for the mark. The chosen place is treated as unavailable or mismatched, and the snapshot comparison also flags the current place as a leftover. Fix: pass the channel's sets name into `selected_sets`/`select_place` (and into `drives()`'s place match).
- 処置: fixed D13
- 成果物: crates/server/src/backup/place.rs:279
- 根拠: A dev build user picks E:. The mark lands in E:\\ashiato-backups\\sets, server.json gets CHOSEN_DIR=E:\\ with the new ID, and the scheduler probes E:\\ashiato-backups\\sets-dev, finds no matching mark, and reports chosen_unavailable instead of backing up to E:.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @2a422cba62857f0c988660a010f139af3f482681）
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）

## R16. `get_drives`, `put_local` (through `select_place` → `selected_sets` → `drives(None)`) and `response_settings` (through `count_retained` on every retained place) make blocking filesystem and Win32 calls directly on the async runtime. `GetVolumeInformationW` on a disconnected network or removable drive, or `read_dir` on an unplugged USB place, can stall for seconds or longer and block a tokio worker. Elsewhere the codebase moves such calls off the runtime on purpose (code.md R47). Fix: wrap the drive enumeration, place selection and retained counting in `spawn_blocking`.
- 処置: fixed 5.1
- 成果物: crates/server/src/backup/settings.rs:327
- 根拠: A mapped network drive N: is offline. Opening the settings page calls /backup/drives, and GetVolumeInformationW on N:\\ blocks the worker thread for the SMB timeout. Other requests on that worker (alerts, ingest) stall meanwhile.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @2a422cba62857f0c988660a010f139af3f482681）
- 判定: ADDRESSED（re-review 2 @0343c26956b90f09a56e5c729eb5f75c0807ad88）
- 判定: ADDRESSED（re-review 3 @754d538fc2ac366882a2a1ea3a36e8bd845aad74）
- 判定: ADDRESSED（re-review 4 @11e4fcd2fccd7e2fe39d963b6dbb2266e049fc50）
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）
- 判定: ADDRESSED（re-review 10 @9ea443e23cf3c13c62edd398cd64d1c5fe12fb26）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）

## R17. The CH45 Windows release check asserts values the server never produces, so the real run always fails. `assert_ch45_drive_view` expects an exFAT drive to have reason `no_permissions`, but `place::drives` reports `filesystem`. The PUT check reads `json["reason"] == "permissions"`, but the handler returns `{"error": ...}`, and the reason for an exFAT drive is `filesystem` (from `selected_sets`). The Linux self-test only feeds fabricated `no_permissions` data, so it passes. Fix: assert `reason == "filesystem"` in the drive view and read `["error"] == "filesystem"` from the PUT response.
- 処置: fixed 10.1
- 成果物: tools/release/backup-install.sh:135
- 根拠: Running the backup-install scenario on Windows with an exFAT VHD as DRIVE_X: the /backup/drives entry has reason 'filesystem', assert_drive_view fails with an AssertionError, and the scenario dies before any CH45 web checks run.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @2a422cba62857f0c988660a010f139af3f482681）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）
- 判定: ADDRESSED（re-review 14 @0504fdd19395e609cee197778b808aefb9684c02）

## R18. `put_offsite` drops the login-check permit as soon as `password_gate` returns (`if let Err(r) = ...`), while `put_local` keeps it as `_permit` until the write is done. web_session says the permit must be held until the replacement finishes, so a concurrent secret or password change can now interleave with the offsite settings write after the check. Fix: bind the permit (`let _permit = ...`) and hold it through `write_controls_and_settings`, as put_local does.
- 処置: fixed D9
- 成果物: crates/server/src/backup/settings.rs:702
- 根拠: The login password is changed concurrently while a PUT /backup/settings/offsite checked against the old password. The offsite URL or password change commits after the secret swap, under a check that is no longer valid.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @2a422cba62857f0c988660a010f139af3f482681）
- 判定: ADDRESSED（re-review 2 @0343c26956b90f09a56e5c729eb5f75c0807ad88）
- 判定: ADDRESSED（re-review 3 @754d538fc2ac366882a2a1ea3a36e8bd845aad74）
- 判定: ADDRESSED（re-review 4 @11e4fcd2fccd7e2fe39d963b6dbb2266e049fc50）
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）
- 判定: ADDRESSED（re-review 10 @9ea443e23cf3c13c62edd398cd64d1c5fe12fb26）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）

## settle_review（re-review 1 @2a422cb）: 処置の直しが新しく壊したもの

## R19. 片付けは今も位置（index）で行を決める。GET が一覧を並べ替えたときに、別の repository 行を外す余地が残る。パスワードの要否も見直されていない。
- 成果物: crates/server/src/backup/settings.rs
- 根拠: crates/server/src/backup/settings.rs:763（re-review 1 の New Breakage。Minor）
- kind: technical
- 処置: fixed D11
- 判定: ADDRESSED（re-review 2 @0343c26956b90f09a56e5c729eb5f75c0807ad88）
- 判定: ADDRESSED（re-review 3 @754d538fc2ac366882a2a1ea3a36e8bd845aad74）
- 判定: ADDRESSED（re-review 4 @11e4fcd2fccd7e2fe39d963b6dbb2266e049fc50）
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）
- 判定: ADDRESSED（re-review 10 @9ea443e23cf3c13c62edd398cd64d1c5fe12fb26）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）

## settle_review（re-review 2 @0343c26）: 処置の直しが新しく壊したもの

## R20. 片付けが index を無視して URL だけで照合するようになったので、cookie 付きの /backup/leftovers/repos/5?repository=<old> は 200 で行を外す。ch45_scenario_clearing_repository_requires_web_login は NOT_FOUND を期待するので落ちるはず（後続の rows.len()==1 も成り立たない）。レポートは cargo test ch45_ が完了しなかったと認めている。試験の期待を直すか、範囲外の index は 404 にする。
- 成果物: crates/server/src/ch45_scenario_tests.rs
- 根拠: crates/server/src/ch45_scenario_tests.rs:~340（re-review 2 の New Breakage。Important）
- kind: technical
- 処置: fixed 6.1
- 判定: ADDRESSED（re-review 3 @754d538fc2ac366882a2a1ea3a36e8bd845aad74）

## R21. パスの index を受けて使わない。API 契約の「表示したときの残存コピーの番号」と実装が食い違う。
- 成果物: crates/server/src/backup/settings.rs（delete_leftover_repo）
- 根拠: crates/server/src/backup/settings.rs（delete_leftover_repo）（re-review 2 の New Breakage。Minor）
- kind: technical
- 処置: fixed 6.1
- 判定: ADDRESSED（re-review 3 @754d538fc2ac366882a2a1ea3a36e8bd845aad74）
- 判定: ADDRESSED（re-review 4 @11e4fcd2fccd7e2fe39d963b6dbb2266e049fc50）
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）
- 判定: ADDRESSED（re-review 10 @9ea443e23cf3c13c62edd398cd64d1c5fe12fb26）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）

## final review（fa0529f..2dc738a）

見た: `superpowers:requesting-code-review` の `code-reviewer.md` をそのまま（whole-branch。`.superpowers/sdd/tasks/review-fa0529f82..2dc738a15.diff`）。
Task ごとの Minor と ⚠️ も全体で確かめた。申し送り `docs/handoff/CH45.md` は無い。
読んでいない範囲: `winsvc/filesystem.rs`・`alert.rs` の細部・`plan.rs`・インストーラ・`backup-install.sh`・web の試験。
reviewer の判定: Ready to merge = No（直してから）。R22 と R23 はこの席（final）でもコードを開いて確かめた。

## R22. 暗号化が入っていると、「今すぐ取る」で取った組の目録が平文で書き直され、その組が読めなくなる（Critical）
- 処置: fixed 4.1
- 成果物: `crates/server/src/backup/run.rs:1154-1173`
- 根拠: `finish()`（`run.rs:2566-2568`）は鍵があれば目録を `encrypt_bytes` で書く。今すぐの回は取り終えた後に `origin` を差し替えた目録を平文で `fs::write` し直す。`scan_sets_with_key`（`run.rs:649-653`）は `encryption.json` があると age で目録を解くので、平文の目録は `scan.unreadable` に入る。今すぐ送るは取ったばかりの完全を送れず、その組は戻すことも鎖の親にすることもできない。`run_now` を最後まで走らせる試験は無い（`run_now(` を呼ぶのは `now.rs:132` だけ）。Task 4 F10 と同じ所
- kind: technical
- 提案: `origin` を `take()` に渡して `finish()` で 1 回だけ書く。暗号化した Site で今すぐの回を走らせ、`scan_sets_with_key` で読めることを見る試験を足す
- 判定: ADDRESSED（re-review 4 @11e4fcd2fccd7e2fe39d963b6dbb2266e049fc50）
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）

## R23. PC と携帯の収集アプリが領域 `offsite` の知らせを捨てるので、拠点外を切って 7 日を超えた OS 通知（`offsite_off_long`）が出ない（Critical）
- 処置: fixed 8.1 / 8.2
- 成果物: `crates/collector-windows/src/server_alert_notice.rs:463` / `collector-android/app/src/main/kotlin/dev/ashiato/collector/ServerAlertNotice.kt:82` / 試験の材料 `crates/collector-windows/src/server_alert_notice.rs:9`・`collector-android/app/src/test/**/Ch45OffNoticeTest.kt:51-53`
- 根拠: サーバは `offsite_*` を領域 `offsite` で返す（`crates/server/src/server_alert_store.rs:23-25`、`ch39_api_tests.rs:163`）。収集アプリは `domain == "backup"` で絞る（見張りも同じ `decide` を通る）。試験の材料が `"backup"` で作るので素通りした。Scenario「切ってから 7 日を超えると、PC にも通知が 1 回出る」は本物の経路で成り立たない。Task 11 F1 は web だけで直され、収集アプリに同じ欠陥が残った
- kind: technical
- 提案: 種類ごとに領域を照らす（`offsite_*` は `offsite`）。試験の材料はサーバの応答の形（領域 `offsite`）で作る
- 判定: ADDRESSED（re-review 4 @11e4fcd2fccd7e2fe39d963b6dbb2266e049fc50）
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）
- 判定: ADDRESSED（re-review 11 @c2d8449e5560520ad105ccf5180a22ae39d41e16）

## R24. R13 の直しが本物のサーバでは効かない。`/backup/drives` が既定の置き場を「今の置き場」として渡すので、選んだドライブのラジオが選ばれない
- 処置: fixed D13
- 補足: `/backup/drives` は選んだ sets の実パス（`E:\keep\ashiato-backups\sets`）をそのドライブの行の `place` に返す（place.rs・settings.rs）。画面は選んでいる置き場を一番上に、場所ごと選んだ形で出し、ドライブが一覧に無ければ場所だけの行を出す（BackupPanel.tsx。e2e「選んだフォルダの置き場を一番上に選んだ形で出す」）。
- 成果物: `crates/server/src/backup/settings.rs:379` / `web/src/BackupPanel.tsx:116`
- 根拠: `get_drives` は `app.backup.sets_dir`（起動時の既定の置き場。`run.rs:144-147`）を `drives(current)` に渡す。`place.rs:122-128` の `drive.place` は選んだドライブと一致せず、`local.place === drive.place` が成り立たない。D13 の「インストーラで選んだフォルダを選んだ形で一番上に出す」も成り立たない。e2e は `/backup/drives` を差し替えているので気づけない（R13 の判定は ADDRESSED）
- kind: technical
- 提案: `refreshed_config` の `chosen.sets_dir` を渡す。サーバの試験で、選んだ後の `/backup/drives` の `place` が `local.place` と一致することを見る
- 判定: ADDRESSED（re-review 4 @11e4fcd2fccd7e2fe39d963b6dbb2266e049fc50）
- 判定: NOT ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）: ドライブ直下は直った（settings.rs:395-396）。インストーラで選んだフォルダ（E:\keep）は place.rs:124 の drive.place に一致せず、BackupPanel.tsx:116 は既定とドライブの行しか描かないので、選んだ形で出ない（D13・指摘の根拠の後半）
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 7 @f49739d7163f7ce10d18c3bc94070954b7cf1610）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）
- 判定: ADDRESSED（re-review 10 @9ea443e23cf3c13c62edd398cd64d1c5fe12fb26）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）

## R25. インストーラで置き場・送り先を変えたことの検出が、画面の PUT が書いた控えにしか依らない。足した後に控えを揃えないので、片付けた行が次の GET で戻る
- 処置: fixed D11
- 成果物: `crates/server/src/backup/settings.rs:259-307`（`response_settings`）/ `crates/server/src/backup/settings.rs:658,719,865,881`
- 根拠: `chosen_place_snapshot` と `offsite_url_snapshot` を書くのは画面の PUT だけ。spec の「控えた保管庫の URL」（`specs/**/spec.md:477`。ST31 の `target::read_receipt`）を読まないので、画面で URL を一度も保存していない利用者では `offsite-dest` で変えても元の保管庫が一覧に出ない（試験は控えを手で置く: `ch45_place_tests.rs:182-183`）。足した後も控えを今の値に揃えないため、元の保管庫を「片付けた」で外しても次の GET（`:292-307`）でまた足され、前の置き場の組が無くなって外した行（`:259-273`）も同じ GET で足し直される（`:278-289`）
- kind: technical
- 提案: 一覧に足したら控えを今の値にする。拠点外の変更は receipt と照らして検出する。「片付けた後の GET で戻らない」試験を足す
- 判定: ADDRESSED（re-review 4 @11e4fcd2fccd7e2fe39d963b6dbb2266e049fc50）
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）
- 判定: ADDRESSED（re-review 10 @9ea443e23cf3c13c62edd398cd64d1c5fe12fb26）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）

## R26. 今すぐ取るの途中で画面に「・取っています」が出ない（`run_now` が `progress.begin_run` を呼ばない）
- 処置: fixed D17
- 成果物: `crates/server/src/backup/mod.rs`（`run_now`）/ `crates/server/src/backup/status.rs:200,218` / `web/src/BackupPanel.tsx:50`
- 根拠: `status.local.taking` は今すぐの回の間ずっと null。画面は `taking` だけを見るので spec:620 の THEN が本物の経路で成り立たない。e2e は `taking` を入れた偽の状態（`web/e2e/ch45-backup-controls.spec.ts:12-13`）と 409 でしか見ていない（R2 の判定は ADDRESSED）
- kind: technical
- 提案: `run_now` でも `begin_run` を立てる。サーバの試験で、今すぐの回の間の `/backup-status` に `taking` が出ることを見る
- 判定: ADDRESSED（re-review 4 @11e4fcd2fccd7e2fe39d963b6dbb2266e049fc50）
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 7 @f49739d7163f7ce10d18c3bc94070954b7cf1610）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）

## R27. R8 と同じ型の残り: 状態と異常の判定が、起動したときの設定を使い続ける
- 処置: fixed D8
- 成果物: `crates/server/src/lib.rs:4709-4745`（`manifest_times_for_alert`・`offsite_configured`）/ `crates/server/src/backup/status.rs:179-222`（`read_places`・`read_offsite`）/ `crates/server/src/backup/settings.rs:618-625`（`no_key`）
- 根拠: どれも起動したときの `app.backup` を使う。画面で置き場や送り先を変えても、サーバを起こし直すまで `backup_chosen_unavailable`・拠点外の異常（`offsite_off` / `offsite_no_source`）・状態の組の数が古い値で判定される
- kind: technical
- 提案: R8 と同じく `refreshed_config`（`reload_config_from_settings`）で読み直した設定を使う
- 判定: NOT ADDRESSED（re-review 4 @11e4fcd2fccd7e2fe39d963b6dbb2266e049fc50）: backup/settings.rs:637-641 の no_key は今も起動時の app.backup.local_read_key を見る（status.rs:179 と lib.rs:4677 は直った）
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）
- 判定: ADDRESSED（re-review 10 @9ea443e23cf3c13c62edd398cd64d1c5fe12fb26）
- 判定: ADDRESSED（re-review 11 @c2d8449e5560520ad105ccf5180a22ae39d41e16）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）

## R28. now.rs の Scenario の印が、Scenario の全部を観ない試験に付いている（Global Constraints の「印は全部を観る試験にだけ」）
- 処置: fixed 12.2
- 補足: now.rs の印を全部外し、本物の口を叩いて `run_now` を最後まで走らせ、組（目録の種類・由来・依る組）・状態の口・保管庫を読む 13 本（`backup/now_scenarios.rs`）へ移した。sender.rs の「今すぐ送るを押すと」「昼に今すぐ送る」の印も同じ試験へ移した。口の時計は `App::now`（試験は `App::at`）。
- 成果物: `crates/server/src/backup/now.rs:300-469`（試験）
- 根拠: `now.rs:300-338`（増分の組が 1 つできる／完全を取る）は `kind_for` と 202 だけで組ができたことを見ない。`:341-349`（終わってから取る）は錠の取得と解放だけ。`:358-367`（余白が残らなければ）は `has_room` と 202 だけ。`:419-433`（確かめが通らなければ送らない）は `!notice.verified` の同語反復。`:436-457`（ずらさない）は組 1 つの `kind_for`。`:460-469` は「切っている」を含む Scenario で `offsite_off` を試していない。code-verify はサーバ側の印を読んでいない。R22 が見つからなかったのはこのため
- kind: technical
- 提案: 本物の `run_now` を最後まで走らせる結合試験（暗号化あり・なし）を足し、組ができる・読める・`taking` に出ることを見る。全部を観ない試験からは印を外す
- 判定: NOT ADDRESSED（re-review 4 @11e4fcd2fccd7e2fe39d963b6dbb2266e049fc50）: now.rs:256,266,366,426: 結合試験は無く、印は錠や定数だけを見る試験へ移った
- 判定: NOT ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）: now.rs:256,266,288,302,366 の印は錠や 409 だけを見る試験に残る。run_now を最後まで走らせる試験は無い
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）

## R29. 更新の途中の印があると、今すぐの求めを 202 を返した後で黙って捨てる
- 処置: fixed D6
- 成果物: `crates/server/src/backup/mod.rs:101-104`（`run_now` の `update_mark` で return）
- 根拠: spec:208 は「待たせ、終わってから取る」。202 を返した後なので、ログにも状態にも残らない（Task 4 の ⚠️ と F16 が今も成り立つ）。同じ所で種類を錠の前に決めている（Task 4 F12）
- kind: technical
- 提案: 更新の印が消えるまで待ってから取る（または 409 で断る）。種類は錠を取った後に決める
- 判定: ADDRESSED（re-review 4 @11e4fcd2fccd7e2fe39d963b6dbb2266e049fc50）
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）

## R30. Task ごとの Minor のうち、全体で確かめて今も成り立つもの（まとめ。Minor）
- 処置: fixed 1.1 / 4.1
- 成果物: `crates/server/src/backup/controls.rs:118,143` / `crates/server/src/backup/mod.rs`（review の `begin_run`・`reload_settings`）/ `crates/server/src/backup/offsite/sender.rs:123-126,300-305` / `crates/server/src/backup/run.rs:1217` / `crates/server/src/backup/now.rs:137,146` / `crates/server/src/service.rs:287-311` / `crates/server/src/backup/settings.rs:238-257,272,288,306,410,526,648` / `crates/server/src/backup/status.rs:194-198` / `crates/collector-windows/src/server_alert_notice.rs:561` / `collector-android/app/src/main/kotlin/dev/ashiato/collector/ServerAlertNotifier.kt:69-70` / `crates/installer/src/backup_dir.rs:835` / `docs/install.md` / `web/src/BackupPanel.tsx`
- 根拠:
  - T1 F10: 名前を替えた後の dir sync が無い（`controls.rs:143`）。T1 F13: 壊れたファイルの上では予定の変更時刻を残さない（`controls.rs:118`。R3 の退避の経路でも記録しない）
  - T2 F6: 保持だけの回でも `running_since` が立ち、拠点内を入れ拠点外を切っている間、restic の forget 中に「取っています」に見える
  - T3 F10: 最新の完全を名前で比べる（`sender.rs:300-305`）。`refresh_config` が `server.json` の変更のたびに reconcile を立てる（`sender.rs:123-126`）ので、ログインのパスワードを変えただけで、送っていない今すぐの完全を送りうる
  - T4 F11: `run.rs:1217`。T4 F13: take-now / send-now の OpenAPI の responses が 202 と 409 だけ（`now.rs:137,146`）
  - T5 F12: `replace_settings_at` の許す鍵の表が全体に効き、空の値で鍵を消す（`service.rs:287-311`）。T5 F14・F15・F19・F21: `settings.rs:526,648`・`settings.rs:410`・`reload_settings`
  - T6 F13: GET が書いて誤りを捨てる（`settings.rs:272,288,306`）。R16 の付随: `count_retained` が全体の錠（`settings.rs:238-257`）を持ったまま外れたドライブを読み、全口がその間待つ
  - T7 F12: `status.rs:194-198` が async の中で同期に読む
  - T8 F1・F3・F4・F5: `server_alert_notice.rs:561` の `unreachable!`、携帯の題の直書き（`ServerAlertNotifier.kt:69-70`）、長い 2 種類の本文の試験が無い
  - T9 F1: `backup_dir.rs:835` は部分一致
  - T12 F4: `docs/install.md` の「拠点外だけを切った場合も同じ（今すぐ取るは使えない）」が実装（`now.rs:49-53`。拠点外だけ切っても取れる）と違う。7 日で通知が出ることに触れていない
  - T11 F8・F9・F10: `BackupPanel.tsx` が長い 1 行。`copy.place !== ""` で区別している
  - 解消を確かめたもの: T1 F7（API は `weekday_name`）。T7 ⚠️ now_pending（走っている間も true。ボタンを押せなくする用途には問題ない）。R19〜R21 の URL の問い合わせ文字列はログに出ない（`access_log` が MatchedPath）
- kind: technical
- 提案: settle が項目ごとに直すか、理由を付けて見送るかを決める。`docs/install.md` の食い違い（T12 F4）は利用者に見える文なので直す
- 判定: NOT ADDRESSED（re-review 4 @11e4fcd2fccd7e2fe39d963b6dbb2266e049fc50）: controls.rs:118-121（T1 F13）、mod.rs:580（T2 F6）、now.rs:150,159（T4 F13）、server_alert_notice.rs:571（T8 F1）が残り、見送る理由も無い
- 判定: NOT ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）: T1 F13: controls.rs:118 は変わらない。T4 F13: docs/openapi.json が未更新で take-now/send-now は 202/403/409 のまま
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 7 @f49739d7163f7ce10d18c3bc94070954b7cf1610）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）
- 判定: ADDRESSED（re-review 10 @9ea443e23cf3c13c62edd398cd64d1c5fe12fb26）
- 判定: ADDRESSED（re-review 11 @c2d8449e5560520ad105ccf5180a22ae39d41e16）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）

## final review の付記（指摘ではない）
- HEAD での workspace の試験の緑は未確認。evidence.jsonl の最後の PASS は d03bc309c（settle の直し a5addade1 より前）。reviewer の別の worktree では DB が起動しておらず、`ch45_` の 60 本が基盤の理由で落ち、DB を使わない 100 本は通った
- `install-windows` はこのブランチで一度も走っていない（R1 の提案と code-verify の 10.1 の行と同じ）

## settle_review（re-review 4 @11e4fcd）: 処置の直しが新しく壊したもの

## R31. `cargo clippy -p ashiato-server --lib -- -D warnings` が 2 件のエラーで落ちる。`let result = result;`（redundant_locals）と、run.rs:1474 の `take` の引数 8 個（too_many_arguments）。CI（.github/workflows/ci.yml:159）も `-D warnings` で走らせる。
- 処置: fixed 12.2
- 成果物: crates/server/src/backup/run.rs
- 根拠: crates/server/src/backup/run.rs:1157（re-review 4 の New Breakage。Important）
- kind: technical
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）

## R32. `drives()` に今の置き場を渡すため、`same_drive`（place.rs:128-131）が選んだドライブに付く。E: を選ぶと E: に「同じドライブです。ドライブの故障は守りません」と出て、状態の置き場の C: からは消える。spec:390・586 に反する。今の置き場と状態の置き場を分けて渡す。
- 処置: fixed D13
- 成果物: crates/server/src/backup/settings.rs
- 根拠: crates/server/src/backup/settings.rs:393（re-review 4 の New Breakage。Important）
- kind: technical
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）
- 判定: ADDRESSED（re-review 10 @9ea443e23cf3c13c62edd398cd64d1c5fe12fb26）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）

## R33. `current_config` は ASHIATO_SETTINGS_PATH があると設定を作り直し、`sizes` が毎回空になる（run.rs:359）。本番では /backup-status のたびに全部の組の大きさを数え直す。`app.backup` の `sizes` を引き継ぐ。
- 処置: fixed D8
- 成果物: crates/server/src/backup/status.rs
- 根拠: crates/server/src/backup/status.rs:179（re-review 4 の New Breakage。Important）
- kind: technical
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）

## R34. Scenario の印が NowGate の錠だけを見る試験（:256, :266, :366）と定数どうしを比べる試験（:426）へ移った。組も送りも作らない試験が Scenario を担保していることになり、Global Constraints の「印は全部を観る試験にだけ」に反する。
- 処置: fixed 12.2
- 補足: R28 と同じ直し。錠・409・定数だけを見る試験（now.rs）には印が残っていない（`grep -n Scenario crates/server/src/backup/now.rs` は 0 件）。
- 成果物: crates/server/src/backup/now.rs
- 根拠: crates/server/src/backup/now.rs:256（re-review 4 の New Breakage。Important）
- kind: technical
- 判定: NOT ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）: now.rs:256,266,366 は NowGate の錠だけ、now.rs:288,302 は 409 だけを見る試験に Scenario の印がある
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）

## R35. 保守の錠を取ったまま、更新の印が消えるのを上限なしで待つ。錠は削除後の詰め直しと共有している（lib.rs:5812-5850）ので、印が残ると保守が止まり、NowGate も busy のままになる。錠の外で待ち、錠を取った後に確かめ直す。この待ちを観る試験も無い。
- 処置: fixed D6
- 成果物: crates/server/src/backup/mod.rs
- 根拠: crates/server/src/backup/mod.rs:102（re-review 4 の New Breakage。Important）
- kind: technical
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）

## R36. 足した試験の Site の設定には ASHIATO_OFFSITE_URL が無い（st30_tests.rs:693-723）。`repository.is_none()` だけで false になるので、`!has_sender` を消しても通る。
- 処置: fixed 3.1
- 成果物: crates/server/src/backup/mod.rs
- 根拠: crates/server/src/backup/mod.rs:1094（re-review 4 の New Breakage。Minor）
- kind: technical
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）

## R37. ASHIATO_OFFSITE_URL が無く receipt がある場合、控えは None に戻り、次の GET で receipt から行がまた足される。「片付けた」行が戻る。
- 処置: fixed D11
- 成果物: crates/server/src/backup/settings.rs
- 根拠: crates/server/src/backup/settings.rs:295（re-review 4 の New Breakage。Minor）
- kind: technical
- 判定: ADDRESSED（re-review 5 @52552d6342495578d584a669fe048ac913d5d4fb）
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）
- 判定: ADDRESSED（re-review 10 @9ea443e23cf3c13c62edd398cd64d1c5fe12fb26）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）

## settle_review（re-review 5 @52552d6）: 処置の直しが新しく壊したもの

## R38. ch45_place_http_scenarios_use_drive_and_acl_hooks が必ず落ちる。DELETE に ?repository= が無く、404 を期待する所で 400 が返る（単独実行で再現）。report の「既存の環境依存」は誤り。
- 処置: fixed 6.1
- 成果物: crates/server/src/ch45_place_tests.rs
- 根拠: crates/server/src/ch45_place_tests.rs:150（re-review 5 の New Breakage。Important）
- kind: technical
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）

## R39. take-now と send-now の注釈を変えた後に作り直していない（401・415 の欠落、403 の説明の違い）。tools/check-openapi.sh（ci.yml:234）が落ちる。
- 処置: fixed 4.1
- 成果物: docs/openapi.json
- 根拠: docs/openapi.json（re-review 5 の New Breakage。Important）
- kind: technical
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）

## R40. ch45_status_endpoint_reports_retention_only_result（st30_tests.rs:3885）が一括実行で Null と 3 の不一致で落ちた（単独では成功）。状態の口がプロセスの ASHIATO_SETTINGS_PATH を読むようになり、並走する試験の環境を拾うためと推定（原因は未実験）。
- 処置: fixed D8
- 成果物: crates/server/src/backup/status.rs
- 根拠: crates/server/src/backup/status.rs:184（re-review 5 の New Breakage。Important）
- kind: technical
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）

## R41. current_place() は選んだ置き場が読めないと既定に倒れる。ドライブが挿さっていて印が合わない場合、local.place は選んだままなのに、どのラジオも選ばれない。
- 処置: fixed D13
- 成果物: crates/server/src/backup/settings.rs
- 根拠: crates/server/src/backup/settings.rs:396（re-review 5 の New Breakage。Minor）
- kind: technical
- 判定: ADDRESSED（re-review 6 @9202e345b22fd27b76cdf43e155d9d827c8d21c8）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）
- 判定: ADDRESSED（re-review 10 @9ea443e23cf3c13c62edd398cd64d1c5fe12fb26）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）

## settle_review（re-review 6 @9202e34）: 処置の直しが新しく壊したもの

## R42. 一番上に出す行を保存前の下書き local.place から決めるため、ドライブを選んだ瞬間に並びが変わる。矢印キーでは届かないドライブが出うる（コードから読んだもので未実行）。保存済みがインストーラで選んだフォルダのときは、別の行を選ぶとその行が消え、読み直すまで戻せない
- 処置: fixed D13
- 成果物: web/src/BackupPanel.tsx
- 根拠: web/src/BackupPanel.tsx:140（re-review 6 の New Breakage。Minor）
- kind: technical
- 判定: ADDRESSED（re-review 7 @f49739d7163f7ce10d18c3bc94070954b7cf1610）
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）

## final review（fa0529f..265e92f）

見た: `superpowers:requesting-code-review` の `code-reviewer.md` をそのまま（whole-branch の 2 回目。`.superpowers/sdd/tasks/review-fa0529f82..265e92fa1.diff`）。settle の範囲 `2dc738a..265e92f` の 20 ファイルは全部読んだ。R1〜R42 と Task ごとの Minor・⚠️ を渡し、重ねて書かないようにした。申し送り `docs/handoff/CH45.md` は無い。
読んでいない範囲: インストーラ（`crates/installer`）・`winsvc/filesystem.rs`・`backup/alert.rs`・`tools/release/backup-install.sh`・web の vitest・`messages.ts` / `serverAlerts.ts`・`ServerAlertNotifier.kt`。Task の ⚠️ のうち T9・T5・T3・T6 は確かめていない。
走らせたもの: `cargo fmt --all --check` rc=0、`tools/check-openapi.sh` rc=0、`cargo clippy --workspace --all-targets -- -D warnings` 41 件で落ちる（`.superpowers/sdd/logs/20261222-061859-clippyall.log`）、Windows の cross clippy の server 側 rc=101（`.superpowers/sdd/logs/20261222-062417-clippywin.log`。collector-windows 側は通った）、`npm run lint` 12 件で落ちる。`cargo test` と e2e は走らせていない。
reviewer の判定: Ready to merge = With fixes。R22〜R42 は実質直っている。CI の 3 つの job がこのブランチの変更で落ちる（R43〜R45）。

## R43. `cargo clippy --workspace --all-targets -- -D warnings`（ci.yml:159）が 41 件の `unwrap_used` で落ちる。R31 の直しは `--lib` だけで確かめていた（Critical。CI が赤になる）
- 処置: fixed 12.2
- 成果物: `crates/server/src/backup/mod.rs`（試験 `ch45_schedule_*` 付近 1094〜1150。24 件）/ `crates/server/src/st31_offsite_tests.rs`（`mod wired` に足した試験。17 件）
- 根拠: `.superpowers/sdd/logs/20261222-061859-clippyall.log`。起点 fa0529f と main には `backup/mod.rs` の `ch45_` 試験も `st31_offsite_tests.rs` の `unwrap()` も無い（53ab620d8 / 8e63158e3 / 263e37cbf / 8c1fc065c / a5c671aba / ed2a9f83f / 0343c2695 が持ち込んだ）。`Cargo.toml:34` が `unwrap_used` を deny にしている。settle の報告の「`--all-targets` は既存の指摘で落ちる」は誤り
- kind: technical
- 提案: 2 つの試験モジュールに `#![allow(clippy::unwrap_used)]` を付ける（`now_scenarios.rs` と同じ形）。確かめるときは CI と同じ `--workspace --all-targets` で走らせる
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）

## R44. Windows 向けの cross clippy（ci.yml:309）が `offsite/sender.rs` の `with_wall_clock` の `dead_code` で落ちる（Critical。CI が赤になる）
- 処置: fixed 12.2
- 成果物: `crates/server/src/offsite/sender.rs:122`
- 根拠: `.superpowers/sdd/logs/20261222-062417-clippywin.log`。9202e345b で足した関数の印は `#[cfg(test)]` なのに、呼ぶのは `#[cfg(all(test, unix))]` の `crates/server/src/backup/now_scenarios.rs` だけなので、Windows では使われない
- kind: technical
- 提案: `#[cfg(all(test, unix))]` にする
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）

## R45. `npm run lint`（ci.yml:409）が 12 件で落ちる。settle の報告の「今回触っていない行の既存の 11 件」は誤りで、どれもこのブランチが足したファイルにある（Critical。CI が赤になる）
- 処置: fixed 11.1
- 成果物: `web/src/BackupPanel.tsx:111,112,117` / `web/src/backup.ts:70-71` / `web/e2e/ch45-backup-controls.spec.ts:55,64,94`
- 根拠: `BackupPanel.tsx` と `backup.ts` には画面の文言の直書きがある（製造準備 A-2 の規則）。`ch45-backup-controls.spec.ts:55,64` は array-type と no-unsafe-assignment、`:94` は 9c641b2f7 で増えた array-type（`Array<Record<…>>`）
- kind: technical
- 提案: 文言は `web/src/messages.ts` へ移す。配列は `T[]` の形で書き、`any` で受けている所には型を付ける
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）

## R46. `current_config()` が非同期の worker の上で同期の I/O をする。よく呼ばれる口に入ったので、呼ぶたびに拠点外の鍵を資格情報ストアから読み出す（Important。R16 / T7 F12 と同じ型）
- 処置: fixed 5.1
- 成果物: `crates/server/src/backup/status.rs:184`（`/backup-status`）/ `crates/server/src/lib.rs:4677`（`server_alerts_get`。PC と携帯の収集アプリが定期的に叩く）/ `crates/server/src/backup/settings.rs:658`（`put_local`）
- 根拠: `current_config` は呼ぶたびに `server.json` を読み、`BackupConfig::from_values` を作る。その中の `offsite::key::read_stored` が Windows では資格情報ストアを読む（`crates/server/src/offsite/key.rs:92-103`）。`get_drives` は `off_runtime` で包んでいるが、この 3 か所は包んでいない。状態と異常を読むたびに鍵の秘密がメモリへ展開され、tokio の worker が塞がる
- kind: technical
- 提案: `spawn_blocking` / `off_runtime` で包む。あるいは鍵を読まずに置き場と送り先だけを読み直す軽い関数を分ける。入口の `current_config` 自体を async にして中で blocking へ逃がすと、同じ型の指摘がまた出るのを防げる
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）
- 判定: ADDRESSED（re-review 10 @9ea443e23cf3c13c62edd398cd64d1c5fe12fb26）
- 判定: ADDRESSED（re-review 11 @c2d8449e5560520ad105ccf5180a22ae39d41e16）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）

## R47. 今すぐの回は、更新の印を待つ間に上限なく黙って止まりうる。この待ちを観る試験も無い（Important。R35 の後半「この待ちを観る試験も無い」が今も成り立つ）
- 処置: fixed D6
- 成果物: `crates/server/src/backup/mod.rs:103-111` / `crates/server/src/backup/now_scenarios.rs`
- 根拠: 更新が途中で落ちて印が残ると、202 を返した求めがずっと待つ。NowGate は busy のままなので、以後の今すぐ取る・今すぐ送るはどちらも 409 `busy` になり、ログにも状態にも何も残らない。`run_now` の経路で `update_mark` を置く試験は無い（あるのは予定の回の `st30_tests.rs:3421` と `ch39_backup_tests.rs:256` だけ）
- kind: technical
- 提案: 待ち始めに 1 回だけログを出し、`config.stop` を見て抜ける。`now_scenarios.rs` に「印がある間は組ができず、印を消すと取る」試験を足す
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）

## R48. R22 の提案のうち、暗号化した Site で今すぐの回を走らせる試験が無い（Minor）
- 処置: fixed 4.1
- 成果物: `crates/server/src/backup/now_scenarios.rs`（または `crates/server/src/backup/now.rs`）
- 根拠: `ch45_now_take_runs_to_a_readable_full_set`（`crates/server/src/backup/now.rs:270`）も `now_scenarios.rs` も暗号化なしで走る。`encryption_tests.rs` には `run_now` / `SetOrigin::Now` が無い。構造上は直っているが、同じ退行を捕まえる試験が無い
- kind: technical
- 提案: 暗号化した Site で `run_now` を最後まで走らせ、`scan_sets_with_key` で読めることを見る試験を足す
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）

## R49. Scenario「今すぐ送るで取った完全は、その週の予定の完全をずらさない」の筋書きでは、壊しても印の付いた試験が落ちない（Minor。spec 側の問題）
- 処置: fixed 12.2
- 成果物: `openspec/changes/ch45-backup-controls-web/specs/**/spec.md:258` 以下 / `crates/server/src/backup/now_scenarios.rs`
- 根拠: 筋書きは「火曜に送り、日曜 2:00」なので、日曜 2:00 は必ず完全になる。`kind_for`（`crates/server/src/backup/plan.rs`）が今すぐの完全を予定の完全に数えるよう壊しても、印の付いた試験は落ちない（settle の報告も認めている）。区別できるのは、印の無い `crates/server/src/backup/now.rs:470` の単体だけ
- kind: technical
- 提案: Scenario を「日曜 2:00 を逃し、同じ日に今すぐ送る」のような、区別の付く筋書きに直すかを spec の持ち主が決める
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）
- 判定: ADDRESSED（re-review 11 @c2d8449e5560520ad105ccf5180a22ae39d41e16）
- 判定: ADDRESSED（re-review 15 @59749aca66e72f1a4fcce30f10758c8d5395c205）

## R50. `controls::write` が、名前の付け替えに成功した後に親フォルダの sync の失敗で Err を返しうる。画面には「保存できませんでした」が出るのに、実際は保存されている（Minor）
- 処置: fixed 1.1
- 成果物: `crates/server/src/backup/controls.rs:155-157`
- 根拠: 付け替えの後の sync の失敗をそのまま Err で返している
- kind: technical
- 提案: sync の失敗はログに残して Ok を返す
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）

## R51. R40 の守り（状態の置き場が違う設定を捨てる）は `current_config` にしか無く、`response_settings` は守られない（Minor）
- 処置: fixed D8
- 成果物: `crates/server/src/backup/settings.rs:235`
- 根拠: `response_settings` は `refreshed_config` を直接呼ぶ。本番では効かないが、並走する試験で R40 と同じ揺れが残りうる
- kind: technical
- 提案: `response_settings` も `current_config` を通す
- 判定: NOT ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）: 返る設定は守られたが、response_settings は別の置き場の values を今も使う（settings.rs:235 で読み、:346,351 で表示、:295/:318 でこの App の controls.json に書く）。並走する試験の揺れが残る（本番では起きない）。足した試験は refreshed_config の戻り値だけを観る
- 判定: ADDRESSED（re-review 10 @9ea443e23cf3c13c62edd398cd64d1c5fe12fb26）
- 判定: ADDRESSED（re-review 13 @7168e959dfa2ecb94310d307955e61c0e26ae542）

## R52. `progress.finish_run()` は `run_to_with_origin` が戻った後にしか呼ばれないので、途中で panic すると `RUNNING_LIMIT` までの間「取っています」が残る（Minor。予定の回も同じ形）
- 処置: fixed 4.1
- 成果物: `crates/server/src/backup/mod.rs:125-129`
- 根拠: `begin_run` と `finish_run` が対になる守り（drop の guard）になっていない
- kind: technical
- 提案: drop で `finish_run` を呼ぶ guard にする
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）

## R53. `docs/openapi.json` で、take-now / send-now の 403 の説明（「API の合言葉では通らない」）が空になった（Minor）
- 処置: fixed 4.1
- 成果物: `docs/openapi.json` / 注釈の置き場 `crates/server/src/backup/now.rs:143,152`
- 根拠: R39 の作り直しで、注釈に description が無いまま生成された
- kind: technical
- 提案: 注釈の 403 に description を付けて作り直す
- 判定: ADDRESSED（re-review 9 @7d8fceb816908f213d89fcf5dcd703611a2ceda3）

## settle_review（re-review 11 @c2d8449）: 処置の直しが新しく壊したもの

## R54. D19 が `## Open Questions`（「（無し）」）の節の下に足されている。決定の節の外にあるので、未決の問いのように読める。
- 処置: fixed D19
- 成果物: openspec/changes/ch45-backup-controls-web/design.md
- 根拠: openspec/changes/ch45-backup-controls-web/design.md:171（re-review 11 の New Breakage。Minor）
- kind: technical
- 判定: ADDRESSED（re-review 12 @e230f654098a2094aac3ee63db52e27b27392587）
