<!-- 処置の判定: re-review -->
# ST64 code-verify（HEAD 72aad4b06。2026-12-16）

## 申告: 17/18（`[x]` の項目 17。未チェックは 15.1 の人間の確認待ち 1 つ）・検証コマンド一覧と実測

件数の欄は `cargo test <絞り> -- --list | grep -c ': test$'` を手元で数え直したもの。「CI」は tasks の「終了の条件: PR の CI の … が緑」。

| 項目 | 検証コマンド（要旨） | 実測 | 一致 |
|---|---|---|---|
| 1.1 | `cargo test --workspace st64_label_`（≥9）/ `check-licenses.sh` / `check-vulns.sh` | rc=0・12 本 / rc=0 / rc=0 | 一致 |
| 2.1 | `label-key.sh --self-test` / `check-artifacts.sh --self-test` / `st64_label_vectors`（≥1）/ `check-secrets.sh` | rc=0 / rc=0 / 1 本 / rc=0 | 一致 |
| 3.1 | `label.sh --self-test` / `check-guards.sh --self-test` / `check-guards.sh workflows` / actionlint（label.yml） | rc=0 / rc=0 / rc=0 / rc=0（docker の actionlint） | 一致（R7 は検査の外側） |
| 4.1 | `package.sh`・`check-artifacts.sh`・`build.sh`・`label-embed-check.sh` の `--self-test` / ci.yml の grep / `st64_keys_`（≥1） | 全部 rc=0 / rc=0 / 1 本 | 一致。CI `package-windows` は未観測（PR・push が無い） |
| 5.1 | `install-check`・`update-check-install`・`update-apply-install`・`soak-install` の `--self-test` / CH21 の grep | 全部 rc=0 / rc=0 | 一致。CI `install-windows` は未観測 |
| 6.1 | `st64_guard_`（ashiato-setup、≥14）/ Windows 向け clippy / `cargo test -p ashiato-setup` | 14 本 rc=0 / rc=0 / rc=0（全体の中で） | 一致 |
| 6.2 | `label-guard-install.sh --self-test` / ci.yml の grep と `--list` ≥15 | rc=0 / rc=0（15 行） | 一致。ただし R4（Scenario 4 件を観測していない）。CI は未観測 |
| 7.1 | `st64_guard_`（collector、≥8）/ collector 全体 / Windows 向け clippy / `label-embed-check.sh --self-test` / ci.yml の grep | 8 本 rc=0 / rc=0 / rc=0 / rc=0 / rc=0 | 一致。ただし R5・R6。CI は未観測 |
| 7.2 | Windows 向け clippy（--tests）/ `fn st64_` ≥4 と `-lt 23` | rc=0 / rc=0 | 一致。CI `collector-windows-runtime` は未観測 |
| 8.1 | `st64_update_`（≥3）/ `st58_pc_`（≥16）/ `st64_asset_`（≥1） | 3 / 16 / 1 本、rc=0 | 一致 |
| 9.1 | `check-released-migrations.sh --self-test` / 同（本体）/ `check-migrations.sh` | rc=0 / rc=0 / rc=0 | 一致 |
| 10.1 | `st64_rejected_`（≥16）/ `check-migrations` / `check-released-migrations` / `export_` / `app_role` | 18 本 rc=0 / rc=0 / rc=0 / rc=0（全体の中で） | 一致 |
| 10.2 | `st64_last_received_`（≥14）/ `st64_setup_last_received_`（≥1）/ `check-offsite.sh` | 14 本 / 1 本 / rc=0 | 一致。ただし R1・R2・R10 |
| 11.1 | `check-owner-migration-doc.sh` と `--self-test` / 文書の grep | rc=0 / rc=0 / rc=0 | 一致。ただし R3（手順書の 1 段目が 0.1.x で走らない） |
| 12.1 | `owner-migration-rehearsal.sh --self-test` / actionlint（ci.yml）/ ci.yml の grep | rc=0 / rc=0 / rc=0 | 一致。CI `owner-migration-windows` は未観測 |
| 13.1 | `quiet-run emu -- tools/android-st64-reinstall.sh` / `--self-test` / ci.yml の grep | rc=0（2004 秒。いまの HEAD）/ rc=0 / rc=0 | 一致。ただし R8（self-test が弱い） |
| 14.1 | `check_scenarios.py` / `cargo fmt --check`・`clippy --workspace -D warnings`・`cargo test --workspace` / 検査 7 本 | rc=0（scenarios: OK）/ rc=0・rc=0・rc=0 / 全部 rc=0 | 一致 |

`python3 scripts/story_deps.py included ST64 ST62` → `[OK] ST62 は archive 済み`。
**実測: 申告の検証コマンドは全部 rc=0 で一致。** 指摘は「コマンドは通るが、Scenario の主張・本人の決定を観測していない」型と、隙間の型（R1〜R10）。

- 手 1（固定値の再計算）: `docs/contracts/label-sig-vectors.json` を python の `cryptography`（Rust の ring・openssl と別の実装）で確かめた。鍵の指紋 = 生の 32 バイトの SHA-256 の先頭 8 バイト `53bad57844726dfa`（一致）、「通る署名」は署名が通り判定 true、ほか 3 件は false で、4 件とも期待値と一致。ただし R9。
- 手 2（ガードを壊す）: 複製（`git clone` を `$TMPDIR` に）と作業木の一時の変更で走らせ、全部元に戻した（毎回 `git status --porcelain` と `git diff` の sha256 が前と同じことを確かめた）。
  - 本人の機器の commit `de49710d1` にある移行 `202609111111_coverage_rebuild.sql` に 1 行足して commit → `check-released-migrations.sh` rc=1（落ちた）。`owner-installed.txt` を空にする → rc=1（落ちた）。あとで足した `202612141000_rejected_item.sql` を変える → rc=0（凍結の対象外。正しい）
  - `ci.yml` に `secrets['ASHIATO_LABEL_KEY']` を植える → `check-guards.sh workflows` rc=1（落ちた）。`toJSON(secrets)` を植える → rc=0（R7）
  - 手順書の「なら、携帯を入れ直しません」を消す → `check-owner-migration-doc.sh` rc=1。アンインストールの段を `last-received` より前へ動かす → rc=1（どちらも落ちた）
  - `install_guard.rs` の `|| self.collector_directory` を消す → `st64_guard_collector_directory_counts_as_installed` が FAILED。`!version.contains("-dev.")` を `true` にする → `st64_guard_development_build_does_not_require_a_signature` が FAILED
  - `main.rs`（collector）の `guard_official_startup(&args, channel)?;` を外す → `--test st64_label_guard` で 5 本が FAILED（守りの呼び出しは固定されている）
- 手 3: `check_scenarios.py` は `scenarios: OK`（rc=0）。印の先を読んだのは `label-guard-install.sh`・`st64_label_guard.rs`・`st64_tests.rs` の一部・インストーラの `st64_setup_last_received_` だけ（R4・R5・R10）。`st64_rejected_tests.rs` の 16 本は中身を読まず、`drops.rs` の控えを書く呼び出しを消す 1 通りだけ壊して確かめた（`st64_rejected_keeps_auxiliary_rejection` が FAILED。落ちた）
- 手 4: 作業木で壊して確かめた（毎回戻した）。`lib.rs:841` の `<= 10` を `<= 11` にする → `st64_last_received_eleven_minutes_not_caught_up` が FAILED。`< 10` にする → `st64_last_received_ten_minutes_caught_up` が FAILED。ただし分の粒度でしか固定していない（R1）。`rejected_item.rs` の `PERMANENT_ERRORS` から `id_reused` を外す → `st64_rejected_permanent_reasons_match_sender` が FAILED（`Sender.kt` との突き合わせが利く）。Q8（原本の欠けの報告の時刻の行は出さない）は `st64_last_received_hides_media_missing_received_row` が在ることを見ただけ（壊していない）。携帯の 1 分・5 分（P23）を固定しているのはエミュレータの実地だけ（R8）。
- 手 5: 上の表のとおり。`cargo test --test` 型の検証コマンドは無い。CI を終了の条件にした 4.1・5.1・6.2・7.1・7.2・12.1 は、ブランチが push されておらず PR も無いので（`git ls-remote --heads origin 'feat/st64*'` も `gh pr list --head …` も空）、Windows の job は未観測。
- 手 6: R1・R2・R3・R6。
- 手 7: 該当なし（`python3 scripts/plan_fix.py pending openspec/changes/st64-unlabeled-guard-and-owner-migration` → `[]`）。

## R1. `追いついた` の 10 分は分の切り捨てで比べており、10 分 59 秒前の記録まで `追いついた` になる
- 成果物: crates/server/src/lib.rs:841 / crates/server/src/st64_tests.rs:218-247
- 根拠: `(now - created).num_minutes().max(0) <= 10`（num_minutes は切り捨て）。`st64_tests.rs` に一時の試験を足し（実行後に戻した）、今を `2026-12-15T10:00:00Z`、位置の作られた時刻を `09:49:01Z`（10 分 59 秒前）にして `last_received_report` を呼ぶ → `PROBE 10m59s => 追いついた`。spec（distribution 311 行）は「今から 10 分以内（10 分ちょうどを含む）」。既存の試験は 9・10・11 分ちょうどしか当てないので、この境目は試験で固定されていない
- kind: technical
- 提案: 秒（か `Duration`）で `now - created <= Duration::minutes(10)` と比べ、10 分 1 秒前が `まだ` になる試験を足す
- 処置: fixed 10.2
- 判定: ADDRESSED（re-review 1 @e7239a4e01c948e7d0f0f6c7142ceab159324647）
- 判定: ADDRESSED（re-review 2 @ada362712749ed565af8e85adc91d309c0546e0d）
- 判定: ADDRESSED（re-review 4 @e4293fcb9cd848b548ce8c0d4ffca4ff9dfa05ab）
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 6 @890f4871f739382daa0bcdda69f09fd76f2d1a7f）
- 判定: ADDRESSED（re-review 7 @a14432293a8510876c7b92ad13bab540cf210b16）

## R2. 端末の時計が進んでいると、届かなくなった後も `追いついた` が出続け、手順書どおりに携帯を消すと未送信が戻らない
- 成果物: crates/server/src/lib.rs:822-848 / docs/owner-migration.md §4
- 根拠: 判定は端末が作った時刻（`event_time`）の最大を `now` と比べ、未来の時刻は `.max(0)` で 0 分になる。一時の試験（実行後に戻した）で、位置の作られた時刻を `2027-06-01T00:00:00Z`（本物の時計より約半年先）にして取り込みへ送る → 受け付けた（`location()` の `accepted` の assert が通った）。`now` を本物の時計（`chrono::Utc::now()`）にして `last_received_report` を呼ぶ → `PROBE far_future(now=real clock) => ["追いついた"]`。差し込んだ `now` より 1 日先の場合も `追いついた`。時計が進んだ携帯が送るのをやめても、その 1 件の時刻を今が追い越すまで `追いついた` のまま。手順書 §4-2 の「届いた時刻が控えた時刻より後」が利くのは、起動し直した後に届いた位置が 1 件でもあるときだけで、時計のずれは判定に出ない。消した未送信は復元できない（Q5 で受け入れた「最後の数分」の外）。spec は未来の時刻の扱いを決めていない
- kind: irreversible
- loss: discarded
- 提案: 作られた時刻が今より先（数分の許しを越える）なら `判定できない` にする。少なくとも届いた時刻（`ingest_time`）が今から 10 分以内であることも条件にする。どちらも試験を足す
- 処置: escalated —— D25（仮）で直したが、別の席（provisional-review.md の D25）が否とした。deep.md Q9（第 3 回）として本人に問う
- 判定: ADDRESSED（re-review 1 @e7239a4e01c948e7d0f0f6c7142ceab159324647）
- 判定: ADDRESSED（re-review 2 @ada362712749ed565af8e85adc91d309c0546e0d）
- 判定: ADDRESSED（re-review 3 @c0a669f4c227456b00331160d63909dd9edd0b38）

## R3. 手順書の 1 段目「移す前に `ashiato-setup.exe last-received` を控える」は、本人の 0.1.x のサーバでは走らない
- 成果物: docs/owner-migration.md:7（§1-1）/ crates/installer/src/main.rs:3869-3880 / tools/release/owner-migration-rehearsal.sh
- 根拠: `git show de49710d1:crates/server/src/main.rs` の 37-46 行は `migrate`・`update-history` だけを受け付け、ほかは `知らない引数: {other}` で bail する。`git grep -n 'last-received' de49710d1 -- crates` は 0 件で、0.1.0 にはインストーラにもサーバにもこのサブコマンドが無い。新しいインストーラの `last-received` は、入っているサーバの実行ファイル（`commands::server_executable(&selected)`）を呼ぶので、サーバを移す前は 0.1.x のサーバが呼ばれて失敗する（控えの表 `core.rejected_item` もまだ無い）。予行の台本は `last-received` を 1 回も呼ばず（`grep -n last-received tools/release/owner-migration-rehearsal.sh` は 0 件。件数は psql で数える）、この段はどこでも試されていない。本人が最初の本物のラベルの後に手順書どおりに進めると、1 段目で止まる。古い 0.1.0 の `ashiato-setup.exe` で走らせた場合も、`git show de49710d1:crates/installer/src/commands.rs` の 1085-1092 行の `parse_args` が `不明な引数: last-received` で先に断る（昇格の既定の枝の削除には進まない）ので、止まるだけで壊しはしない
- kind: technical
- 提案: §1-1 を 0.1.x で取れる控え（記録の件数・バックアップ）に替え、`last-received` はサーバを移した後（§2 の後）に置く。予行の台本でサーバを移した後に `last-received` を 1 回呼ぶ
- 処置: fixed 11.1
- 判定: ADDRESSED（re-review 1 @e7239a4e01c948e7d0f0f6c7142ceab159324647）
- 判定: ADDRESSED（re-review 2 @ada362712749ed565af8e85adc91d309c0546e0d）
- 判定: ADDRESSED（re-review 3 @c0a669f4c227456b00331160d63909dd9edd0b38）
- 判定: ADDRESSED（re-review 4 @e4293fcb9cd848b548ce8c0d4ffca4ff9dfa05ab）
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 6 @890f4871f739382daa0bcdda69f09fd76f2d1a7f）
- 判定: ADDRESSED（re-review 7 @a14432293a8510876c7b92ad13bab540cf210b16）
- 判定: ADDRESSED（re-review 8 @181ed5200f055f4c47b59da87b5de4c9cc0dc821）
- 判定: ADDRESSED（re-review 10 @c5097cd4a4503e00522b5ff4a825bd55126835db）

## R4. `label-guard-install.sh` は、Scenario 4 件の THEN を観測していない（網に繋がない・別の番号・何も書かない・どの起動の引数でも）
- 成果物: tools/release/label-guard-install.sh:116-121,131,160-170 / .github/workflows/ci.yml:856-866
- 根拠:
  - 「署名ファイルの確かめは、網に繋がずに通る」: `case 1|2)`（120 行）で、Scenario 1 と同じ処理を走らせているだけ。`grep -c block-outbound tools/release/label-guard-install.sh` → 0。`ci.yml` で `block-outbound|Firewall|netsh` に当たるのは 853 行の `update-check-install.sh --block-outbound` の 1 つだけで、注記は「更新係だけ外向きを遮断する」（インストーラの外への通信は塞がない）。塞いだ通信の記録を読む段も無い。spec の GIVEN「外への通信を塞いだ PC」（インストーラの側）と THEN「塞いだ通信の記録に、インストーラからの外への接続の試みは無い」のどちらも観測していない
  - 「別の番号の署名ファイルでは止まる」: 131 行が置くのは `ashiato-label 1\nwrong-number\n` の 2 行で、別の番号の正しい署名ファイルではない。一時の試験でこのバイトを `verify_label_signature` に当てる → `Err(UnknownLine)`。番号の食い違い（`Mismatch("number")`）には届かない
  - 「…何も書かずに止まる」: 前後で比べているのは `find "$profile"`（117・119 行）だけ。インストーラが書く `C:/Program Files/ashiato`・`C:/ProgramData/ashiato`・サービスの状態は比べず、spec の THEN にあるコンソールの文（版・「ラベルを一度も付けていない組み立ては…」・署名ファイルの名前）も見ていない
  - 「どの起動の引数を付けても…」: 試しているのは rc≠0 だけで、止まった理由が署名ファイルの確かめかを見ていない（ほかの理由で落ちても緑）。162 行は `S-1-5-18` を単独の引数として渡している。インストーラが読む引数（`main.rs:3802-3830,3906` の `--elevated`・`--profile`・`--downloads`・`--owner-sid`）と 1 対 1 になっていない
  - 否定の場合の全部（0・4・5・6・8・9・10）が、rc≠0 だけを見ている
- kind: technical
- 提案: 否定の場合はコンソールの出力に `ラベルを一度も付けていない組み立ては` と理由の語（無い / 合わない）があることまで見る。「別の番号」は試験の鍵で別の番号の正しい署名ファイルを作り、名前だけを変えて置く。「網に繋がない」は `--block-outbound` の塞ぎの下で走らせ、記録を見る。「何も書かない」はプログラムの置き場・状態の置き場・`sc query` の前後を比べる
- 処置: fixed 6.2
- 判定: ADDRESSED（re-review 1 @e7239a4e01c948e7d0f0f6c7142ceab159324647）
- 判定: ADDRESSED（re-review 2 @ada362712749ed565af8e85adc91d309c0546e0d）
- 判定: ADDRESSED（re-review 3 @c0a669f4c227456b00331160d63909dd9edd0b38）
- 判定: ADDRESSED（re-review 4 @e4293fcb9cd848b548ce8c0d4ffca4ff9dfa05ab）
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 6 @890f4871f739382daa0bcdda69f09fd76f2d1a7f）
- 判定: ADDRESSED（re-review 8 @181ed5200f055f4c47b59da87b5de4c9cc0dc821）
- 判定: ADDRESSED（re-review 10 @c5097cd4a4503e00522b5ff4a825bd55126835db）

## R5. PC の収集アプリの「署名ファイルが通れば、いつもどおり収集を始める」は、収集を始めたことを観測していない
- 成果物: crates/collector-windows/tests/st64_label_guard.rs:186-199 / crates/collector-windows/src/main.rs:16
- 根拠: 作業木で `guard_official_startup(&args, channel)?;` の直後に `if std::env::var_os("ZZ_NEVER").is_none() { return Ok(()); }` を足し（守りを通った後は何もせずに終わる。実行後に戻した）、`cargo test -p ashiato-collector-windows --test st64_label_guard` → `8 passed; 0 failed`。この試験は rc=0 と `unlabeled_build` が無いことしか見ていない。「正式版の置き場でない置き場では確かめない」（225-236 行）も同じ観測。`--scheduled` で設定が無いので、もともと何も始めずに終わる形とみられる（推測。起動の中を追っていない）。Rig は常に `ASHIATO_CONFIG_FROM_ENV=1` と `ASHIATO_STATE_DIR` を渡すので（`st64_label_guard.rs:56-57`）、`st64_label_guard.rs` の試験は本番の置き場の決め方（`config.rs` の `resolve_state_dir`）を通らない。Windows の `runtime_windows.rs` が補うかは見ていない
- kind: technical
- 提案: 署名ファイルが通る場合に、収集の始まりの印（ログの行・未送信の置き場ができる・送り先への要求）を見る。印の無い起動（`--config-from-env` 無し）の 1 本を足す
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 1 @e7239a4e01c948e7d0f0f6c7142ceab159324647）
- 判定: ADDRESSED（re-review 4 @e4293fcb9cd848b548ce8c0d4ffca4ff9dfa05ab）
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 6 @890f4871f739382daa0bcdda69f09fd76f2d1a7f）

## R6. PC の収集アプリの守りは置き場を字面で比べるので、`..` を含む置き場の指定や `LOCALAPPDATA` の無い起動で外れる
- 成果物: crates/collector-windows/src/label_guard.rs:10-13 / crates/collector-windows/src/main.rs:92-110
- 根拠: `should_verify` は `state_dir == root.join("ashiato/collector")`（`Path` の比較は `..` を解かない）。st64_label_guard.rs に一時の試験を足し（実行後に戻した）、署名ファイルの無い試験の組み立ての実行ファイルを、正式版の置き場と同じフォルダを指す `ASHIATO_STATE_DIR=<root>/official/ashiato/x/../collector` で起こす → `PROBE dotdot rc=Some(0) guarded=false`（守りが掛からず通る）。`LOCALAPPDATA` を外して起こす → `PROBE no_localappdata rc=Some(0) guarded=false`。Windows の大文字小文字・短い名前・ジャンクションの違いも同じく外れる見込み（Windows で走らせていない）。D19「署名ファイルの確かめを外す起動の引数・環境変数・設定を足さない」の抜け道になる（どちらの起動でも、この試験では書き込みまでは観測していない）
- kind: technical
- 提案: 比べる前に両方を正規化する（Windows では `std::fs::canonicalize` か、`..` を解いて大文字小文字を区別しない比較）。`LOCALAPPDATA` が読めない正式版は止まる側に倒す。`..` を含む指定の試験を足す
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 1 @e7239a4e01c948e7d0f0f6c7142ceab159324647）
- 判定: ADDRESSED（re-review 4 @e4293fcb9cd848b548ce8c0d4ffca4ff9dfa05ab）
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 6 @890f4871f739382daa0bcdda69f09fd76f2d1a7f）

## R7. `check-guards.sh workflows` は `toJSON(secrets)` を見逃し、PC の署名の鍵が取り下げの手順にも渡る形を通す
- 成果物: tools/release/check-guards.sh:567-578 / .github/workflows/label.yml
- 根拠: 複製で `label.yml` の `apply` の job の直下に `env: ALL: ${{ toJSON(secrets) }}` を足す → `check-guards.sh workflows` rc=0。取り下げの step（`label.sh retract`）の env に同じ行を足す → rc=0。`ci.yml` の workflow 直下に足す → rc=0。どれも `ASHIATO_LABEL_KEY` を含む secrets の全部を、spec が「渡さない」とした取り下げの手順に渡す（`ASHIATO_LABEL_KEY` を `release` の Environment に置くとは `docs/release.md:219` に書いていないので、ci.yml にも届きうる）。検査は文字列の `ASHIATO_LABEL_KEY` を grep している
- kind: technical
- 提案: 全部の workflow で `toJSON(secrets)` と `secrets: inherit` を落とす植え付けを `--self-test` に足し、検査に加える
- 処置: fixed 3.1
- 判定: ADDRESSED（re-review 1 @e7239a4e01c948e7d0f0f6c7142ceab159324647）
- 判定: ADDRESSED（re-review 4 @e4293fcb9cd848b548ce8c0d4ffca4ff9dfa05ab）

## R8. 携帯の入れ直しの予行の `--self-test` は、実地の判定を何も試していない（1 分・5 分・重なりの閾値を消しても緑）
- 成果物: tools/android-st64-reinstall.sh:26-52,157-158,272 / tasks.md 13.1
- 根拠: 複製で `(( max_gap_s <= 120 )) || die`・`(( max_lag_s <= 600 )) || die`・`[[ "$dup" == 0 ]] || die` の 3 行を消す → `tools/android-st64-reinstall.sh --self-test` は `OK`・rc=0。self-test はスクリプトの中に書いた固定の文字列を自分で grep し、台本に語（`measure_intervals` など）があるかを見るだけ。本人の決定に乗る前提 P23（取る 1 分・送る 5 分）を固定しているのは、エミュレータの実地の実行だけ。
  実地の証跡（evidence.jsonl の最後の PASS）は head `6d1127946` のもので、その後の `8c20c7769` が `crates/server/src/lib.rs`・`drops.rs`・`media_missing.rs` を変えている（台本そのものは同じ blob `e6b93825`）。この席でいまの HEAD のまま `scripts/quiet-run emu -- tools/android-st64-reinstall.sh` を走らせた → rc=0（2004 秒）。出力は `== last-received: 追いついた`・`位置間隔_ms=60000`・`送信間隔_ms=199000`・`入れ直す前: 写真類=2 アプリ利用=21906`・`== Scenario: 鍵の違う版は、上書きでは入らない`・`別の端末の識別子で追いついた`・`== Scenario: 携帯は追いついたことを確かめてから入れ直すと、記録が届き続ける`・`入れ直した後: 写真類=2 アプリ利用=22682 同じ内容の組=0`。いまのコードで実地は通る。指摘は、閾値を守るのが 30 分かかる実地だけで、手元の `--self-test` が何も守っていないこと
- kind: technical
- 提案: 実地の判定を関数に分け、`--self-test` で欠けた出力・閾値を越えた測りの値を食わせて落ちることを見る
- 処置: fixed 13.1
- 判定: ADDRESSED（re-review 1 @e7239a4e01c948e7d0f0f6c7142ceab159324647）
- 判定: ADDRESSED（re-review 3 @c0a669f4c227456b00331160d63909dd9edd0b38）
- 判定: ADDRESSED（re-review 4 @e4293fcb9cd848b548ce8c0d4ffca4ff9dfa05ab）
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 10 @c5097cd4a4503e00522b5ff4a825bd55126835db）
- 判定: ADDRESSED（re-review 11 @18114da8ac34fb0f9dcdada4548b0bb2e4a28ffd）

## R9. 共有の署名の材料の「番号違い」「SHA-256 違い」は署名も壊れており、番号と SHA-256 の比較を独立に固定していない
- 成果物: docs/contracts/label-sig-vectors.json / tools/release/label-key.sh:73-95
- 根拠: python の `cryptography` で 4 件の署名を確かめると、「番号違い」「SHA-256 違い」「署名違い」の 3 件はどれも署名が通らない（署名した後に番号の行・SHA-256 の行を書き換えた材料）。署名だけを見て番号・SHA-256 を比べない確かめでも、材料の 4 件は全部期待どおりになる。Rust の側は単体の試験（`st64_label_rejects_wrong_number` など。正しい署名で期待する番号を変える）が補っているが、作る側の `label-key.sh verify` は期待する番号を受け取らず、番号を何とも比べない。「規則は 1 つ」（Global Constraints）の材料が、番号の規則を両側で揃えていない
- kind: technical
- 提案: 材料に「署名は正しいが、期待する番号（実行ファイルの SHA-256）が違う」の 2 件を足す（`number`・`sha256` の欄だけを変える）。両方の試験で当てる
- 処置: fixed 2.1
- 判定: ADDRESSED（re-review 1 @e7239a4e01c948e7d0f0f6c7142ceab159324647）
- 判定: ADDRESSED（re-review 2 @ada362712749ed565af8e85adc91d309c0546e0d）
- 判定: ADDRESSED（re-review 4 @e4293fcb9cd848b548ce8c0d4ffca4ff9dfa05ab）
- 判定: ADDRESSED（re-review 10 @c5097cd4a4503e00522b5ff4a825bd55126835db）

## R10. インストーラの `last-received` の試験は、昇格の命令を見ていない
- 成果物: crates/installer/src/main.rs:4446-4453（`st64_setup_last_received_builds_server_command`）/ main.rs:3862-3864
- 根拠: 作業木で `"last-received" => commands::elevation_script(&executable, &["last-received", "--elevated"])` を `commands::uninstall_elevation_command(&executable)` に替え（昇格すると削除が走る形。実行後に戻した）、`cargo test -p ashiato-setup st64_setup_last_received_` → `1 passed`。試験は `commands::last_received_command` の引数が `["last-received"]` であることしか見ていない。tasks 10.2 は「サブコマンドが昇格の命令と `ashiato-server last-received` の命令を組む」
- kind: technical
- 提案: 昇格の命令を組む部分を純粋な関数に出し、`last-received --elevated` を組むことを試験で見る
- 処置: fixed 10.2
- 判定: ADDRESSED（re-review 1 @e7239a4e01c948e7d0f0f6c7142ceab159324647）
- 判定: ADDRESSED（re-review 2 @ada362712749ed565af8e85adc91d309c0546e0d）
- 判定: ADDRESSED（re-review 4 @e4293fcb9cd848b548ce8c0d4ffca4ff9dfa05ab）
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 6 @890f4871f739382daa0bcdda69f09fd76f2d1a7f）
- 判定: ADDRESSED（re-review 10 @c5097cd4a4503e00522b5ff4a825bd55126835db）

## code-verify の結論
- 結論: 不一致（10 件。R1〜R10）。申告の検証コマンドは全部 rc=0 で通るが、Scenario の主張や本人の決定を観測していないもの（R1・R4・R5・R7〜R10）と、隙間（R2 は消した記録を復元できない型、R3 は手順書の 1 段目が本人のサーバで走らない、R6 は守りが外れる置き場の指定）がある
- 確かめた範囲: Task 1〜14 の検証コマンドを全部走らせた（cargo test・fmt・clippy に Windows 向けも含む、全部の self-test と検査、件数の下限）。署名の材料を python の cryptography で再計算した。ガードや判定を壊した複製・作業木で試した（移行の凍結・workflow の秘密・手順書・インストーラの判定・collector の守り・10 分・控えない理由・drops の控え）。一時の試験で last-received の境目と未来の時刻、collector の置き場の比べ方、別の番号のファイル、昇格の命令を試した。`de49710d1` のコードを読んだ。エミュレータの予行をいまの HEAD で 1 回走らせた（rc=0）
- 見ていない範囲: Windows の実機の CI job（package-windows・install-windows・collector-windows-runtime・owner-migration-windows。push も PR も無い）、`runtime_windows.rs` の中身、`st64_rejected_tests.rs` の 16 本と `label.sh --self-test` の 9 本と `st58_pc_update.rs` の st64 の 3 本と予行の台本の印の先の中身、移行の SQL と `.down.sql`、`rejected_item.rs` の書く・消す経路の細部、Windows の置き場の大文字小文字、通知の見え方（15.1）

## security review（e487f5b..33b173f）

見た経路:
- 署名ファイル（外から落とすファイル）→ `update-check/src/lib.rs` `verify_label_signature`（行の形・重複・番号・4 つの SHA-256・鍵の指紋・署名の範囲）→ 合否（4。`cargo test -p ashiato-update-check st64_label` 12 本 ok）
- 試験の鍵の環境変数 `ASHIATO_SETUP_TEST_LABEL_PUBKEY` / `ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY` → `installer/src/label_keys.rs:5-10`・`collector-windows/src/label_keys.rs:5-10` の `#[cfg(ashiato_test_build)]` → 配る組み立て（`ASHIATO_RELEASE=1`）では `None`（4。下の台本）
- インストーラ `install` → `main.rs:2760 verify_install_label` → 組み込み鍵で 3 つの実行ファイルを確かめる → 通れば置く（3）
- インストーラ `repair` → `main.rs:3774 install(…, "repair")` → `should_check` が偽 → `main.rs:2789` の Update 分岐 / `main.rs:3003 copy_program_files` → 実行ファイルを置き換える（3。R11）
- PC の収集アプリの起動 → `main.rs guard_official_startup` → 正式版の置き場なら実行ファイルの SHA-256 と横の署名を確かめる → 落ちたらログに版と固定文だけ（3。置き場の字面の比較は code-verify の R6）
- PC の収集アプリの入れ替え → `update_apply.rs:189` `select_label_signature_asset`（下書きを除き、配布元の URL の接頭辞に限る）→ 展開先へ書くだけ。確かめは次の起動の守り（3）
- 収集アプリの API キーで届いた拒否（`/ingest`・`/heartbeat`・`/drops`・`/media/missing`。既存の認証の後）→ `rejected_item.rs track` → `core.rejected_item` に端末・出どころ・時刻・理由・内容のハッシュだけ（本文・位置・URL は持たない）。書き出しは `export.rs` で Exclude（3）
- `ashiato-setup last-received`（昇格の後）→ 所有者の URL を子の環境変数で渡す → `lib.rs run_last_received` が `net_guard::db_host_is_local` で loopback に限る → 端末ごとの時刻と件数を標準出力へ（3）
- `label.yml` の `secrets.ASHIATO_LABEL_KEY` → `label.sh:383` が `umask 077` で一時の置き場へ書き、EXIT の trap で消す → `label-key.sh sign`（3。step への持ち出しの検査の穴は code-verify の R7）
- 依存: `ring 0.17`・`base64 0.22` は workspace に版を固定し、`Cargo.lock` の差分は既にある crate を直に使う形だけ（2。`Cargo.toml` の差分）
安全の決め手: 配る組み立て（`ASHIATO_RELEASE=1`）は試験の鍵の環境変数を読まず、リポジトリの公開鍵だけを信じる —— 確かさ 4。`CARGO_TARGET_DIR=/tmp/st64-sec-target scripts/quiet-run sec -- …` で `ASHIATO_RELEASE=1 cargo build --release -p ashiato-setup` の実行ファイルに `ASHIATO_SETUP_TEST_LABEL_PUBKEY` の文字列が 0 件、試験の組み立て（`cargo build -p ashiato-setup`）では 1 件。署名の確かめは `cargo test -p ashiato-update-check st64_label` が 12 本 ok（知らない鍵・SHA-256 違い・署名の改ざん・余分な行・重複を拒む）。ただし install 以外のサブコマンドが実行ファイルを置き換える経路は、この決め手でまとめて安全にはならない（R11）
見ていない範囲: Windows の実機での守り（CI の Windows job は走らせていない）、`soak-install.sh` が配る形から試験の組み立てに替わったことで配る形のサーバの外への送信先（`updater/src/lib.rs:105-109` は試験の組み立てだけ送信先を環境変数で決める）がどこで見られているか、`android-st64-reinstall.sh` と `owner-migration-rehearsal.sh` の出力の中身、`deletion.rs` が `core.rejected_item` の時刻の行を消すか

## R11. `repair` は守りを通らずに `install` を呼び、ラベルの無い組み立ての実行ファイルを正式版の上に置ける
- 成果物: crates/installer/src/main.rs
- 根拠: `install_guard.rs` の `should_check` は `command == "install"` のときだけ真。`repair`（`main.rs:3680`）は秘密と役割を作り直した後に `main.rs:3774` で `install(…, "repair")` を呼ぶので、`main.rs:2760 verify_install_label` は何もせず `Ok(None)` を返す。続く `install` の中で、入っている版より新しい番号なら `main.rs:2789` の `VersionAction::Update` → `update_install` → `update_install_attempt`（`main.rs:1782`）→ `copy_program_files`（`main.rs:1866`）、サーバの実行ファイルが無ければ `main.rs:3003 copy_program_files` がインストーラの横の実行ファイル（ラベル無し）を Program Files へ写す。design の表（`design.md` の「repair・password・update-check | 掛けない | 実行ファイルを置き換えない」と「install … 実行ファイルを置き換える唯一のサブコマンド（P21）」）とコードがぶつかる。入る条件は `state::repair_allowed`（DB があり、設定か役割の完了記録が欠けている）で、その状態の PC で `install` を叩くと `verify_install_label` がラベルの理由で止める（`main.rs:2760` は `RepairRequired` の判定 `main.rs:2819` より前）。repair の案内（`state::repair_message`）に従って同じ zip で `repair` を叩けば入る。2026-11-19 の「PR の組み立てが本人の PC に入った」と同じ形が、抜け道の引数無しで残る（確かさ 3。Windows のサービスを触るので走らせていない）
- kind: conflict
- 提案: `repair` が `install` を呼ぶ前に `verify_install_label(…, "install")` と同じ確かめを掛ける（実行ファイルを置き換える経路に守りを付ける）か、`repair` の中の `install` では実行ファイルを写さない・更新しないようにする。どちらにしても design の表の repair の行を実際の振る舞いに合わせ、spec の「repair は確かめない」の Scenario を見直す
- 処置: fixed D26 仮
- 判定: ADDRESSED（re-review 1 @e7239a4e01c948e7d0f0f6c7142ceab159324647）
- 判定: ADDRESSED（re-review 2 @ada362712749ed565af8e85adc91d309c0546e0d）
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 10 @c5097cd4a4503e00522b5ff4a825bd55126835db）

## /code-review（e487f5b..44d2d73）

見た: Claude Code の組み込みの `/code-review`（7 件）。写しは scripts/code_review_record.py

## R12. `apply` checks the new signature file only against the public key derived from `ASHIATO_LABEL_KEY`. That check always passes. Nothing compares the key with the `.pub` files in the number's commit (`tools/release/label-keys`), and those are the only keys the exe's build.rs embeds. `check_label_key_commit` would make that comparison, but it runs only in `plan`, and the plan job never receives `ASHIATO_LABEL_KEY` (check-guards.sh forbids it), so it returns early every time. Fix: in `apply`, extract the tag commit's tree and run `check_label_key_commit` (or compare `label_public_file` with the commit's `.pub` files) before signing and uploading.
- 成果物: tools/release/label.sh:425
- 根拠: The secret is rotated, or the commit holds a different `.pub`. `label.sh apply official 0.3.0` signs, self-verifies and publishes `ashiato-label-0.3.0-build.sig`. On every user PC, `install` and the collector's startup guard return `UntrustedKey`: the installer refuses to install over the existing version, and the collector exits on every launch.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: rejected: `apply` は書く前に `( plan move "$label" "$number" )`（tools/release/label.sh:367）を同じ環境で走らせ、移動の step には `ASHIATO_LABEL_KEY` が渡る（.github/workflows/label.yml:94）ので、plan の中の `check_label_key_commit "$tree"`（tools/release/label.sh:222）は鍵を持って走り、番号の commit の `tools/release/label-keys/*.pub` と比べる（「plan の job だけで走り、いつも早く返る」は誤り）。`tools/release/label.sh --self-test` は rc=0 で、その Scenario「番号の commit が今の署名の鍵の公開鍵を持たなければ、何も書かずに止まる」が別の鍵で `apply` を走らせ「今の署名の鍵を知らない」で止まり配布元へ書かないことを見ている。222 行の呼び出しを `:` で外すと、同じ self-test がその Scenario で落ちた（rc=1）
- 判定: ADDRESSED（re-review 1 @e7239a4e01c948e7d0f0f6c7142ceab159324647）

## R13. `update` downloads the label signature and writes it next to the new exe without verifying it, either against the downloaded exe's SHA-256 or against the embedded keys. It then hands off to the new version. docs/collector-setup.md says the opposite: `update` checks the signature and does not swap if it doesn't match. The asset is also downloaded with no digest check. Fix: before `extract_zip` and the handoff, call `label_keys::verify_label_signature` on the signature bytes, the number, `ashiato-collector-windows.exe` and the SHA-256 of the extracted exe, and abort without swapping on failure.
- 成果物: crates/collector-windows/src/update_apply.rs:486
- 根拠: A release has a signature that doesn't match the zip, or was made with a key this build doesn't know. The user runs `update`: the old collector stops, the new one hits `guard_official_startup`, logs `unlabeled_build` and calls `exit(1)`. The swap is already done, so the PC stops collecting until someone steps in, despite the docs.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: rejected: 正典の spec（specs/distribution/spec.md:271）と D7 が「署名ファイルが合うかは新しい版が自分の起動の確かめで決め、…前の版へ戻す（今動いている版の鍵では確かめない。鍵を替えた後の版へも入れ替えられる）」と決めている。今の版の組み込み鍵で確かめると、鍵を替えた後の版へ入れ替えられなくなる。「入れ替えた後に PC が収集を止めたままになる」も起きない: 新しい版が守りで止まり生存信号を書かなければ、`update` が前の版を起こし直す（crates/collector-windows/src/update_apply.rs:238 の `spawn_previous_collector`。`cargo test -p ashiato-collector-windows --test st58_pc_update` の `st58_pc_update_rollback_keeps_outbox_rows_of_both_versions` が Scenario「署名ファイルの合わない新しい版は起きず、前の版の署名ファイルで前の版が起き直す」を固定。20 本 ok）。食い違っていたのは文書 docs/collector-setup.md:78 の「自分で取得して確かめます」で、spec に合わせて直した（新しい版が起動のときに確かめ、合わなければ前の版へ戻す）
- 判定: ADDRESSED（re-review 1 @e7239a4e01c948e7d0f0f6c7142ceab159324647）

## R14. `update` on the dev channel now never swaps. A label signature is created only by `label.sh apply` (official/beta). Nightly dev releases have no `ashiato-label-<ver>-build.sig`, so `select_label_signature_asset` returns `None` and the function prints 'no signature file' and returns. The dev exe skips the label check at startup anyway (`should_verify` is Official only), so the signature isn't needed. Fix: require the signature only when `channel == Channel::Official`, or skip this step on Dev.
- 成果物: crates/collector-windows/src/update_apply.rs:467
- 根拠: On a PC running a dev build (`0.x.y-dev.N`), `ashiato-collector-windows.exe update` → after 'y', the zip download and digest check succeed, then it prints 「署名ファイル … が公開リリースに無いため、入れ替えません」 and never updates.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 8.1
- 判定: ADDRESSED（re-review 1 @e7239a4e01c948e7d0f0f6c7142ceab159324647）

## R15. With `--test-build`, the version in `ASHIATO_BUILD_VERSION` goes straight to `label-key.sh sign`. But `sign` accepts only `^[0-9]+\.[0-9]+\.[0-9]+$` (`check_number`). It also looks for `ashiato-collector-windows.exe` inside the collector zip, while a dev build's zip holds `ashiato-collector-windows-dev.exe` (build.sh `archive_collector`). CI builds dev test zips (`0.0.2-dev.20261115:dev-old`, `0.0.3-dev.20261116:dev-new`) through this path, so the build dies here. Fix: skip signing for dev versions, or make `sign` / `zip_file` accept the dev version format and the dev exe name.
- 成果物: tools/release/package.sh:30
- 根拠: `package-windows` job on a PR that misses the cache → `ASHIATO_BUILD_VERSION=0.0.2-dev.20261115 tools/release/package.sh windows … --test-build` → `NG: 番号の形が違う: 0.0.2-dev.20261115` (and if that passed, `zip に ashiato-collector-windows.exe が無い`) → `set -e` stops the step, and the dev-old/dev-new test zips and everything downstream (owner-migration-windows etc.) fail.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 4.1
- 判定: ADDRESSED（re-review 1 @e7239a4e01c948e7d0f0f6c7142ceab159324647）
- 判定: ADDRESSED（re-review 2 @ada362712749ed565af8e85adc91d309c0546e0d）

## R16. The guard decides whether a directory is the official default by comparing `state_dir == LOCALAPPDATA/ashiato/collector` with `Path` equality. NTFS treats different spellings of the same directory as one, but `Path` equality does not: case differences, `..`, 8.3 short names and junctions all compare as different. So an unlabeled official build pointed at the official data by such a path skips the label check. Fix: canonicalize both sides (e.g. `std::fs::canonicalize` / `dunce`) and compare case-insensitively, or make the decision independent of the state_dir spelling.
- 成果物: crates/collector-windows/src/label_guard.rs:200
- 根拠: Run `ASHIATO_CONFIG_FROM_ENV=1 ASHIATO_STATE_DIR=C:\Users\u\AppData\Local\Ashiato\Collector` or `...\ashiato\collector\..\collector`, or put an ASHIATO_STATE_DIR with different case in the startup script → `should_verify` returns false → an unlabeled exe starts collecting and writes to the same official state.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 1 @e7239a4e01c948e7d0f0f6c7142ceab159324647）

## R17. `track` / `track_in_tx` take `user_id`, `device_id` and `id` from the rejected item's untrusted JSON body as written, and insert one row per content hash. For heartbeat, drops and media_missing, permanent reasons such as malformed are recorded too. A row without a readable `id` is keyed by content hash, but the cleanup on acceptance deletes by the `id` key, so that row is never deleted. Fix: add a cap or retention period (e.g. by `last_rejected_at`), skip rows whose key can never be cleaned up, and check `user_id` against the authenticated caller.
- 成果物: crates/server/src/rejected_item.rs:666
- 根拠: A holder of the collector API key keeps POSTing malformed `/heartbeat` items with slightly different content and arbitrary `user_id`/`device_id` values → `core.rejected_item` grows without bound. `last-received` keeps showing other users and devices as 「まだ（断った記録が残っている）」.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: rejected: 上限・保持期間で控えを消すのは D23（仮）が退けている（携帯に残っている記録の控えも消えて `追いついた` を誤って出す。design.md の D23）。鍵の読めない控えを消えないものとして控え、判定に入れないのは D21（仮）の決定で、`last-received` は「判定に入れない控え」の 1 行に件数を出すだけ（他人の端末の判定は止めない。`st64_last_received_unknown_id_does_not_block`・`st64_last_received_unknown_device_does_not_block` が固定）。`user_id` を呼び手と照らす口は無い: 収集アプリの API キーの呼び手は利用者を持たない（crates/server/src/web_session.rs:54 の `Caller::ApiToken`）、受け付ける記録も本文の `user_id` をそのまま使う（crates/server/src/ingest.rs:22）。同じキーの持ち主は、控えを使わずとも受け付けられる記録（`id` を毎回替える）で表を際限なく増やせるので、控えの表は新しい能力を足さない
- 判定: ADDRESSED（re-review 1 @e7239a4e01c948e7d0f0f6c7142ceab159324647）
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）

## R18. The signed message is only the bytes before the `signature` line. The parser still accepts lines after it, unsigned, as long as they aren't duplicates. Any line with a known prefix can also have no trailing newline, and a missing newline isn't rejected either. That differs from the shell verifier (`label-key.sh verify` requires exactly 9 lines). Fix: reject any line after `signature`, and require the file to end with `signature ...\n`.
- 成果物: crates/update-check/src/lib.rs:87
- 根拠: Appending an unsigned line after `signature …` (e.g. a future field, or a line with a known prefix but a different value) still passes `verify_label_signature`. The Rust and shell verifiers disagree on the same file, and a later format change could open a signature bypass.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 1.1
- 判定: ADDRESSED（re-review 1 @e7239a4e01c948e7d0f0f6c7142ceab159324647）

## final review（e487f5b..a318213）

final reviewer（`superpowers:requesting-code-review` の code-reviewer）が、ブランチ全体と Task 4 の parked（F2・F15〜F17・F19〜F23）、Task 6 の Ruling（D26）、全 Task の Minor と ⚠️ を見た。R1〜R18 は出し直していない。閉じていると確かめたもの（HEAD のコードを読んだだけで、Windows では観測していない）: Task 4 の F2・F15（ただし R20 の上書きが前提）・F17・F19・F22・F23・F24、Task 6 の Ruling（D26）。Windows の CI はまだ 1 回も走っていない（ブランチは push 前）。4.1・5.1・6.2・7.1・7.2・12.1 の終了の条件（package-windows・install-windows・collector-windows-runtime・owner-migration-windows が緑）は観測されていない。

## R19. 試験の zip の署名ファイルを、どの台本もインストーラや収集アプリの横に置かない。install-windows と soak が守りで止まる（Task 4 F16 の残り・D8）
- 成果物: tools/release/test-label-env.sh, tools/release/install-check.sh, tools/release/update-apply-install.sh, tools/release/update-check-install.sh, tools/release/soak-install.sh, tools/release/backup-install.sh
- 根拠: `package.sh --test-build` は署名ファイルを zip の外（`$out/ashiato-label-<v>-build.sig`）に書く。インストーラが探すのは `ashiato-setup.exe` の横とダウンロードの置き場（`crates/installer/src/install_guard.rs:40` `signature_candidates`）、収集アプリは自分の横（`label_keys.rs` `verify_current_executable`）。上の 5 本の台本は公開鍵の環境変数を渡す（`use_test_label_key_for`）だけで、`ashiato-label-` / `.sig` を含む行は 0 件（final で grep した）。止まる経路は 3 つある。(1) `update-apply-install.sh` の `install_zip`（235-242 行）は 0.0.2 を入れた後に 0.0.3 を入れる。2 回目は「入っている」の印があり、版に `-dev.` も無いので `should_check` が真になり「署名ファイルが無い」で止まる。compat の 0.0.4→0.0.5 も同じ。(2) `soak-install.sh:549-553` は試験の収集アプリを正式版の置き場 `$LOCALAPPDATA/ashiato/collector` で起こす。横に署名ファイルが無いので exit 1（Task 4 re-review 5 の F16 そのもの）。(3) `install-check.sh` の `check_release_zip`（1340-1352 行の repair、1405 行の入れ直し）は、状態が残った PC に配る形のインストーラで repair・install を走らせる。D26 で repair も守りの対象になったので両方止まる。配る形は試験の鍵を読まないので、試験の署名を置いても通らない。この Scenario を D8 の「配る形の zip は何も入っていない段でだけ入れる」へ移していない。署名ファイルを写す形は `label-guard-install.sh:185-217`・`owner-migration-rehearsal.sh:35-41` にある（確かさ 3。Windows では走らせていない）
- kind: technical
- 提案: 試験の zip を展開した後に、隣の `ashiato-label-*-build.sig` を `ashiato-setup.exe` の横（収集アプリは実行ファイルの横）へ写す処理を `test-label-env.sh` の共通の関数にまとめ、5 本から呼ぶ。配る形の zip で「入っている PC」を前提にする Scenario（install-check の repair・入れ直し）は試験の zip の側へ移す
- 処置: fixed 5.1
- 判定: ADDRESSED（re-review 2 @ada362712749ed565af8e85adc91d309c0546e0d）
- 判定: ADDRESSED（re-review 3 @c0a669f4c227456b00331160d63909dd9edd0b38）
- 判定: ADDRESSED（re-review 4 @e4293fcb9cd848b548ce8c0d4ffca4ff9dfa05ab）
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 10 @c5097cd4a4503e00522b5ff4a825bd55126835db）
- 判定: ADDRESSED（re-review 12 @2d49650a9505dd80f730a7cb6d49a541402d947b）
- 判定: ADDRESSED（re-review 13 @a1c06d249288f60de3ae58f37e578e4f2e390d29）

## R20. `label-embed-check.sh` は CI の配布物の zip を、使い捨ての鍵も信じる組み立てで上書きし、それが下書きのリリースまで流れる（Task 4 F20・F10。CI の赤では捕まらない）
- 成果物: tools/release/label-embed-check.sh, crates/collector-windows/build.rs, crates/installer/build.rs
- 根拠: `label-embed-check.sh:67` は `$dir`（CI では `ci.yml:703` が渡す `$RUNNER_TEMP/package-windows`）の収集アプリの zip を取り、87-90 行でその zip に直に `zip -d` と `zip -j` を走らせる。差し込む実行ファイルは、作業用の木に `label-keys/temporary.pub` を足して組んだもの（80-81 行）。この置き場は `package-windows-release`（ci.yml:734）→ `package-artifacts` の `release-package`（ci.yml:961-964）→ `tools/release/draft.sh:63` の `gh run download --name release-package` → `gh release create` と流れ、キャッシュ `windows-package-*` にも残る。配る収集アプリがリポジトリの外の鍵も信じることになり、`specs/distribution/spec.md:70` の「配る組み立ては、リポジトリに置いた PC の公開鍵だけを信じる」に反する。加えて `crates/collector-windows/build.rs` の `STAMP_SOURCES`（インストーラの `INPUTS` も）に `tools/release/label-keys` が無い（両方の build.rs に `label-keys` は 0 件）。そのため commit していない鍵を焼き込んでも `.dirty` が付かず、`check-artifacts.sh` でも見分けられない。今の HEAD では R21 の `/usr/bin/zip` が先に die するので赤になるだけだが、R21 だけを直すとこれが表に出る（確かさ 4。経路はコードで追った）
- kind: technical
- 提案: 2 つの zip を `$work` へ写し、差し替え・署名・起動は写しで行う。self-test に「入力の置き場の zip の SHA-256 が前後で変わらない」ことの確かめを足す。`STAMP_SOURCES` と `INPUTS` に `tools/release/label-keys` を足す
- 処置: fixed 4.1
- 判定: ADDRESSED（re-review 2 @ada362712749ed565af8e85adc91d309c0546e0d）
- 判定: ADDRESSED（re-review 4 @e4293fcb9cd848b548ce8c0d4ffca4ff9dfa05ab）
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 6 @890f4871f739382daa0bcdda69f09fd76f2d1a7f）

## R21. `label-embed-check.sh` が Windows に無い `/usr/bin/zip` を名前で呼んでおり、package-windows が赤になる（Task 4 F21）
- 成果物: tools/release/label-embed-check.sh, tools/release/label-key.sh
- 根拠: `label-embed-check.sh:87,89` は `/usr/bin/zip` を直に書いている。windows-latest の Git Bash には zip が無い（`tools/release/build.sh:256-273` は PowerShell の `Compress-Archive` に切り替えている）。同じ job で、`tools/release/label-key.sh:33` の `/usr/bin/zipinfo -1`（`package.sh --test-build` の署名と `label-embed-check.sh:100` が通る）と `label-embed-check.sh:86` の `strings` も、Windows で動くかが確かめられていない。Windows の CI で既に動いている形は `/usr/bin/unzip -Z1`（`install-check.sh:1808`・`check-artifacts.sh:300`）（確かさ 4 が zip、2 が zipinfo・strings）
- kind: technical
- 提案: zip の組み直しは build.sh と同じく PowerShell に寄せる（R20 の写しに対して行う）。`zipinfo -1` は `unzip -Z1` に替える。`strings` は Windows の runner で動く形（grep -c の生の比べなど）にするか、在ることを確かめる
- 処置: fixed 4.1
- 判定: ADDRESSED（re-review 2 @ada362712749ed565af8e85adc91d309c0546e0d）
- 判定: ADDRESSED（re-review 4 @e4293fcb9cd848b548ce8c0d4ffca4ff9dfa05ab）
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 6 @890f4871f739382daa0bcdda69f09fd76f2d1a7f）
- 判定: ADDRESSED（re-review 10 @c5097cd4a4503e00522b5ff4a825bd55126835db）

## R22. `label-embed-check.sh --self-test` の否定の段は、どの理由で落ちても合格になり、「別の鍵を通したら止める」判定を一度も通らない（Task 4 F14・F18）
- 成果物: tools/release/label-embed-check.sh
- 根拠: 58 行の否定の例は出力を捨て、rc が 0 でなければ合格とする。別の鍵の署名を置いたうえで `LABEL_EMBED_SIGN_PRIVATE=$private2` で署名し直すので、偽の実行ファイルは 106 行の肯定の起動の段で落ちる。127-128 行の「別の鍵を通したら die」は self-test の中で一度も走らない。偽の実行ファイル（22-27 行・36-40 行）は SHA-256 も照らさない（F15 の self-test 側の残り）（確かさ 3）
- kind: technical
- 提案: 否定の例では die の理由の文を照らし、肯定の起動を通ったうえで別の鍵の段で止まる組み合わせを作る。127 行の die を外すと self-test が落ちることを確かめる
- 処置: fixed 4.1
- 判定: ADDRESSED（re-review 2 @ada362712749ed565af8e85adc91d309c0546e0d）
- 判定: ADDRESSED（re-review 4 @e4293fcb9cd848b548ce8c0d4ffca4ff9dfa05ab）
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 6 @890f4871f739382daa0bcdda69f09fd76f2d1a7f）

## R23. インストーラの repair の試験は `should_check` しか見ず、秘密を作り直す前に止まることを固定していない（D26）
- 成果物: crates/installer/src/lib.rs, crates/installer/src/main.rs
- 根拠: `crates/installer/src/lib.rs:86` の repair の試験は `should_check("repair", …)` が真であることだけを見る。`main.rs:3704` の呼び出し（サービスを止める・秘密を作り直す前の確かめ）を消しても、最後の `install(…, "repair")` が守るので試験は緑のまま。D26 の「書き換える前に止まる」が固定されていない（確かさ 3）
- kind: technical
- 提案: repair の入口の順（確かめ → 停止・秘密の作り直し）を純粋な関数に分けて試すか、確かめが失敗したときに秘密の作り直しの関数が呼ばれないことを見る試験を足す
- 処置: fixed 6.1
- 判定: ADDRESSED（re-review 2 @ada362712749ed565af8e85adc91d309c0546e0d）
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 10 @c5097cd4a4503e00522b5ff4a825bd55126835db）

## R24. `last-received` の問い合わせは `core.event` 全体を端末ごとに配列へ積んでから先頭を取る（Task 10 F11）
- 成果物: crates/server/src/lib.rs
- 根拠: `crates/server/src/lib.rs:706` の `(array_agg(event_time ORDER BY …))[1]` は、端末ごとの全部の `event_time` を配列にしてから 1 つを取る。必要なのは最大値だけで、本人の DB の件数では一度きりの `last-received` に余計なメモリと時間がかかる（確かさ 3）
- kind: technical
- 提案: `max(event_time)`（と同じ行の `ingest_time` が要るなら `DISTINCT ON` か `ORDER BY … LIMIT 1` の側副問い合わせ）にする
- 処置: fixed 10.2
- 判定: ADDRESSED（re-review 2 @ada362712749ed565af8e85adc91d309c0546e0d）
- 判定: ADDRESSED（re-review 4 @e4293fcb9cd848b548ce8c0d4ffca4ff9dfa05ab）
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）

## R25. 小さな残り（package.sh の秘密の鍵の後始末・インストーラの SHA-256 の失敗の文言・手順書の検査の `$TMPDIR`）
- 成果物: tools/release/package.sh, crates/installer/src/main.rs, tools/check-owner-migration-doc.sh
- 根拠: (1) `tools/release/package.sh` の `trap … RETURN` は die（exit）の経路では走らない。組み立てが落ちると使い捨ての秘密の鍵が `$TMPDIR` に残る（Task 4 F8）。(2) `crates/installer/src/main.rs:2686` の `executable_sha256` が失敗すると「… を読めない」がそのまま出て、D5 の形（版・定型文・理由）にならない（Task 6 F5）。(3) `tools/check-owner-migration-doc.sh:46` が素の `$TMPDIR` を使うので、`set -u` の下で未設定だと落ちる（Task 11 F6。CI からは呼ばれず、影響は手元だけ）（確かさ 3）
- kind: technical
- 提案: (1) `trap … EXIT` か、die の前に消す。(2) 失敗を D5 の文言の形で包む。(3) `${TMPDIR:-/tmp}` にする
- 処置: fixed 4.1
- 判定: ADDRESSED（re-review 2 @ada362712749ed565af8e85adc91d309c0546e0d）
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 6 @890f4871f739382daa0bcdda69f09fd76f2d1a7f）
- 判定: ADDRESSED（re-review 7 @a14432293a8510876c7b92ad13bab540cf210b16）
- 判定: ADDRESSED（re-review 10 @c5097cd4a4503e00522b5ff4a825bd55126835db）

## final review（e487f5b..6ebe031。2 回目）

final reviewer（`superpowers:requesting-code-review` の code-reviewer）が、ブランチ全体と ada362712（R19〜R25 の直し）の全体、全 Task の ledger の deferred-minor・parked・Ruling、全 Task の Minor と ⚠️ を見た。R1〜R25 は出し直していない。R19〜R25 の直しは読んだ限り正しく、コードの退行は見つからなかった。走らせたもの（一時の worktree）: 台本の `--self-test` 9 本、`cargo test -p ashiato-setup st64_`（`st64_guard_` 18 本）、`-p ashiato-update-check st64_label`、`-p ashiato-collector-windows st64_`。どれも rc=0。server の試験・fmt・clippy は走らせていない。**Windows の CI はまだ 1 回も走っていない**（push 前）。package-windows・install-windows・collector-windows-runtime・owner-migration-windows の緑は観測されていない。

申し送り（`docs/handoff/ST64.md`）の 4 項目は、このブランチで受けていると確かめた（R の指摘ではない）:
- st61-auto-version-bump R9 — 版の検査は、番号の形の版番号を誰からでも受け取る: installer の install・repair と collector の起動の守りで受ける。署名には番号・commit・4 つの SHA-256 が入る
- st62-promote-labels review/deep.md R3・R13・review/spec.md R15 — 0.1.x の機器の入れ替えと FR-136 の記し: 移り方は `docs/owner-migration.md` と `owner-migration-windows` の job、記しは `ashiato-label-<v>-build.sig`。残るのは本人の作業 1 つ。今の `tools/release/label-keys/` には README しか無いので、最初の本物のラベルの前に `label-key.sh new` で鍵を作り、`.pub` を main へ入れる（`docs/release.md` §7）
- 2026-12-05 整合の確認 `docs/audit/2026-12-05-st64-fr136-fr137-consistency.md` の C5・C9: C9 は `docs/release.md` §7 を手順書へ向けて受けた。C5 は D8 のとおりで、`docs/handoff/CH21.md` と `tools/record-env.sh` で受けた（record-env の変更を走らせる検証は無い。R29）
- 2026-12-10 整合の確認 `docs/audit/2026-12-10-st64-fr137-consistency.md` の C1・C2・C4・C5・K1: 試験で受けている（K1 `st64_rejected_permanent_reasons_match_sender`、C4 は `record-envelope` の ADDED と 426 の試験、C5 は `st64_last_received_unknown_id_does_not_block`・`…unknown_device_does_not_block`）

## R26. soak のサーバを試験の zip に替えたので、更新係の確かめが `no_destination` で必ず落ち、install-windows が赤になる（どの席も挙げていない）
- 成果物: tools/release/soak-install.sh, .github/workflows/ci.yml
- 根拠: `.github/workflows/ci.yml:922` は soak に `package-windows-test-new` のサーバの zip を渡す（679a40e55 から）。試験の組み立ての更新係は、送り先を `ASHIATO_UPDATER_TEST_URL` かインストーラが書く `test-hooks.json` からしか取らない（`crates/updater/src/lib.rs:76-110`。`not(ashiato_test_build)` のときだけ `GITHUB_API`）。`soak_install_server`（`tools/release/soak-install.sh:391`）はどちらも渡さない。そのため更新係は `ok:false, reason:"no_destination"` を書き、`soak_check_records`（`:162-189`）は `rate_limited` 以外の失敗として die する（「確かめが成功せず、問い合わせの上限以外の理由があります」）。self-test は偽の `ok:true` を食わせるので、手元では緑になる。計画とのずれもある: tasks 5.1 は「試験の zip の **PC の収集アプリ**に替える」で、design D8 の表はサーバも替える読み方になっている。サーバは何も入っていない機械に入れるので、守りは掛からない（確かさ 4。コードで追った。Windows では走らせていない）
- kind: technical
- 提案: soak のサーバは配る形の zip に戻し、収集アプリだけ試験の zip にして、`use_test_label_key_for "$collector_zip"` で鍵を渡す。こうすれば、配る形の更新係が本当に問い合わせに成功したかの観測も残る。self-test には、更新係の記録に `no_destination` があると落ちる例を足す。D8 の表の読み方も tasks 5.1 にそろえる
- 処置: fixed 5.1
- 判定: ADDRESSED（re-review 3 @c0a669f4c227456b00331160d63909dd9edd0b38）
- 判定: ADDRESSED（re-review 4 @e4293fcb9cd848b548ce8c0d4ffca4ff9dfa05ab）
- 判定: ADDRESSED（re-review 6 @890f4871f739382daa0bcdda69f09fd76f2d1a7f）

## R27. 文書は「起動せず／前の版のままにしてください」と利用者に指示しているが、実際は収集アプリが自分で起動を拒み、前の版に戻す手順も抜けている（Task 11 F11 の残り）
- 成果物: docs/collector-setup.md, docs/owner-migration.md
- 根拠: `docs/collector-setup.md:93` は、収集アプリが自分で断る動き（D5）を利用者がする操作として書いている。`docs/owner-migration.md:21` では、その直前に `--install-autostart` で自動起動を新しい実行ファイルへ向けている。「前の版のまま」に戻すには、古い実行ファイルで `--install-autostart` を掛け直さなければならないが、その手順が無い（確かさ 4。読んだ）
- kind: technical
- 提案: 「署名を確かめられないと収集アプリは起動しません」と、起きることとして書く。owner-migration §3 には、古い実行ファイルで `--install-autostart` を掛け直して前の版に戻す手順を足す
- 処置: fixed 11.1
- 判定: ADDRESSED（re-review 3 @c0a669f4c227456b00331160d63909dd9edd0b38）
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 6 @890f4871f739382daa0bcdda69f09fd76f2d1a7f）
- 判定: ADDRESSED（re-review 7 @a14432293a8510876c7b92ad13bab540cf210b16）

## R28. 携帯の入れ直しのエミュレータの証跡が R2 の直しより前の head のもので、上書きが断られた理由も照らしていない（Task 13 の ⚠️）
- 成果物: tools/android-st64-reinstall.sh
- 根拠: 13.1 の実地の証跡は 6d1127946・72aad4b06 のもので、R2 の直し（df3c481b7。`判定できない` と届いた時刻の条件）より前になる。`tools/android-st64-reinstall.sh:280` は `adb install -r` が失敗したことだけを見ていて、失敗の理由（`INSTALL_FAILED_UPDATE_INCOMPATIBLE` の鍵の違いか、版の下げか）は照らしていない。Scenario「鍵の違う版は、上書きでは入らない」は、別の理由の失敗でも緑になる（確かさ 3）
- kind: technical
- 提案: `adb install -r` の出力に `INSTALL_FAILED_UPDATE_INCOMPATIBLE` があることを確かめる。今の head で `scripts/verify-run 13.1` を走らせ直す
- 処置: fixed 13.1
- 判定: ADDRESSED（re-review 3 @c0a669f4c227456b00331160d63909dd9edd0b38）
- 判定: ADDRESSED（re-review 4 @e4293fcb9cd848b548ce8c0d4ffca4ff9dfa05ab）
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 10 @c5097cd4a4503e00522b5ff4a825bd55126835db）

## R29. 小さな残り（record-env の警告の重複と未検証・移行の凍結の否定の試験・件数合わせの試験・使わない鍵の生成）
- 成果物: tools/record-env.sh, tools/check-released-migrations.sh, crates/collector-windows/tests/st58_pc_update.rs
- 根拠: (1) `tools/record-env.sh:232` で署名の用意が落ちると「ビルドが落ちた」の警告も重ねて出る（Task 5 F7）。録画の収集アプリは `C:\rec\out\state`（正式版の置き場でない）で起きるので、守りはそもそも確かめない。この変更を走らせる検証は無い。(2) `tools/check-released-migrations.sh:433` の否定の試験は rc しか見ず、どの理由で落ちたかを見ていない（Task 9 F7）。(3) `st64_update_signature_is_not_a_component_asset` は件数を揃えるための試験に見える（Task 8 F9）。`st58` 系の `Sandbox::new` が毎回作る鍵は使われていない（Task 7 F14）（確かさ 3）
- kind: technical
- 提案: (1) 署名の用意の失敗は別の警告で返す。録画の置き場では守りが掛からないことを注記する。(2) 否定の試験で、落ちた理由の文を照らす。(3) 中身の無い試験は消すか、意味のある主張に直す。使わない鍵は作らない
- 処置: fixed 5.1
- 判定: ADDRESSED（re-review 3 @c0a669f4c227456b00331160d63909dd9edd0b38）

## settle_review（re-review 4 @e4293fc）: 処置の直しが新しく壊したもの

## R30. 直しの報告が見出し 1 行だけで、覆う試験の名前も出力も無い。コードは各指摘の欠陥を直しているが、実装者が試験を走らせた証跡は読めない。
- 成果物: .superpowers/sdd/st64-settle/report.md
- 根拠: .superpowers/sdd/st64-settle/report.md:1（re-review 4 の New Breakage。Minor）
- kind: technical
- 処置: rejected: 成果物の `.superpowers/sdd/st64-settle/report.md` は commit で直せるファイルではない —— `.gitignore:52` の `/.superpowers/sdd/` で追跡の外にあり（`git check-ignore -v .superpowers/sdd/st64-settle/report.md` が `.gitignore:52` を返す）、グラフが disk から読んで re-reviewer に渡し、`finish` が片付けで消す作業ファイル。re-review 8 で見出し 1 行だったのは、`finish` の片付け（`fd5ab2611`）が消してグラフが置き直したため。この回、消える前の版（`git show a14432293:.superpowers/sdd/st64-settle/report.md`。R30〜R49 の節）を disk の report.md に戻し、この回の節（R30・R50・R51 の再現と出力）を追記した（`wc -l` は 130 行、`grep -c '^### R'` は 23）。指摘の中身（報告に試験の名前と出力が無い）はその節で満たす
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 7 @a14432293a8510876c7b92ad13bab540cf210b16）
- 判定: NOT ADDRESSED（re-review 8 @181ed5200f055f4c47b59da87b5de4c9cc0dc821）: 却下の根拠は「report.md の settle の節に R30〜R42 ごとの試験名と出力を書いた」だが、.superpowers/sdd/st64-settle/report.md は wc -l で 1 行、見出し '# ST64 の処置の fix report（settle が追記する）' だけで、その節は無い。この回の fix の試験名・出力も無い。追跡の外でも、中身が無いので満たしていない。
- 判定: ADDRESSED（re-review 9 @107f3ec5db048226031bca2ee943eda76b29ce15）

# ST64 code-verify（2 回目。HEAD 95ff34120。2026-12-18。Task 16（深掘り Q9・D25）の後）

## 申告: 20/21（`[x]` の項目 20。未チェックは 15.1 の人間の確認待ち 1 つ）・検証コマンドと実測

今回走らせたものだけを書く（前回 72aad4b06 の表の値は写していない）。本数は `cargo test <絞り> -- --list | grep -c ': test$'` をいまの HEAD で数えたもの。絞った試験の rc は、workspace の全体の試験（rc=0）の中で見た。「CI」は tasks の「終了の条件: PR の CI の … が緑」。
PR #528 は draft で、head は `e4293fcb9`（いまの HEAD より 7 commit 前。HEAD は push されていない）。その run 50074181082 の結果を写す。

| 項目 | 検証コマンド（要旨） | 実測（今回） | 一致 |
|---|---|---|---|
| 1.1 | `st64_label_`（≥9）/ `check-licenses.sh` / `check-vulns.sh` | 14 本（全体の中で rc=0）/ rc=0 / **rc=1**（`npm vite 7.3.7 GHSA-p4f5-76q4-ffq7 severity=9.1`。origin/main も vite 7.3.7 で、ST64 は vite を変えていない） | 不一致（R35） |
| 2.1 | `label-key.sh --self-test` / `st64_label_vectors`（≥1）/ `check-secrets.sh` / 署名の材料を python で再計算 | rc=0 / 1 本 / rc=0 / 6 件とも一致 | 一致 |
| 3.1 | `label.sh --self-test` / `check-guards.sh --self-test` / `check-guards.sh workflows` / actionlint（label.yml、docker） | rc=0 / rc=0 / rc=0 / rc=0 | 一致 |
| 4.1 | `st64_keys_`（≥1）/ `package.sh`・`check-artifacts.sh`・`label-embed-check.sh` の `--self-test` | 1 本 / rc=0 / rc=0（APK を組むので、900 秒で切ったときは rc=124。時間制限なしで走らせ直して rc=0）/ rc=0 | 一致。CI `package-windows` は pass（e4293fcb9） |
| 5.1 | `install-check`・`update-check-install`・`update-apply-install`・`soak-install` の `--self-test` | 全部 rc=0 | self-test は一致。**CI `install-windows` は fail**（R31） |
| 6.1 | `st64_guard_`（ashiato-setup、≥14）/ Windows 向け clippy（`-p ashiato-setup -p ashiato-collector-windows --target x86_64-pc-windows-gnu --all-targets -- -D warnings`） | 18 本 / rc=0 | 一致 |
| 6.2 | `label-guard-install.sh --self-test` | rc=0 | self-test は一致。**CI `install-windows` は fail**（R31） |
| 7.1 / 7.2 | `st64_guard_`（collector、≥8）/ Windows 向け clippy（上と同じ） | 12 本 / rc=0 | 一致。CI `collector-windows`・`collector-windows-runtime` は pass（e4293fcb9） |
| 8.1 | `st64_update_`（≥3）/ `st58_pc_`（≥16）/ `st64_asset_`（≥1） | 4 本 / 16 本 / 1 本（全体の中で rc=0） | 一致 |
| 9.1 | `check-released-migrations.sh --self-test` / 同（本体）/ `check-migrations.sh` | rc=0 / rc=0 / rc=0 | 一致 |
| 10.1 | `st64_rejected_`（≥16） | 18 本（全体の中で rc=0） | 一致 |
| 10.2 | `st64_last_received_`（≥14）/ `st64_setup_last_received_`（≥1）/ `check-offsite.sh` | 21 本 / 1 本 / rc=0 | 一致 |
| 11.1 | `check-owner-migration-doc.sh` / `--self-test` | rc=0 / rc=0 | 一致 |
| 12.1 | `owner-migration-rehearsal.sh --self-test` / actionlint（ci.yml、docker） | rc=0 / rc=0 | self-test は一致。**CI `owner-migration-windows` は fail**（R32） |
| 13.1 | `android-st64-reinstall.sh --self-test` / `quiet-run emu -- tools/android-st64-reinstall.sh` | rc=0 / **rc=1 を 2 回**（1 回目 `debug 鍵の携帯が追いついていない`、2 回目 `位置の記録が 0 件しか無く、間隔を測れない`） | 不一致（R36） |
| 14.1・16.3 | `check_scenarios.py` / `cargo fmt --check`・`clippy --workspace --all-targets -D warnings`・`quiet-run all -- cargo test --workspace` / 検査 7 本 | `scenarios: OK` rc=0 / rc=0・rc=0・rc=0（3986 passed・0 failed、1351 秒）/ 7 本とも rc=0 | 一致。ただし **CI `chain` は fail**（R33。検査 7 本の外） |
| 16.1 | `cargo test -p ashiato-server st64_last_received_` と `--list` ≥21 / clippy | 21 passed rc=0・21 本 / rc=0（workspace の clippy の中） | 一致 |
| 16.2 | `check-owner-migration-doc.sh` / `--self-test` / `== Scenario: 手順書の携帯の段は、判定できないときは…` の grep | rc=0 / rc=0 / rc=0 | 一致 |

`python3 scripts/plan_fix.py pending …` → `[]`。

**実測: 手元の検証コマンドは `check-vulns.sh` と 13.1 のエミュレータの予行を除いて rc=0 で一致。不一致は 5 件（R31〜R33・R35・R36）。3 件は CI を終了の条件にした `[x]` の項目で CI が赤いもの、1 件は 13.1 のエミュレータの予行がいまの HEAD で 2 回とも rc=1、1 件は依存の勧告。** 隙間が 1 件（R34）。

- 手 1（固定値の再計算）: `docs/contracts/label-sig-vectors.json` を python の `cryptography` 50.0.1（Rust の ring とも openssl とも別の実装）で確かめた。鍵の指紋（生の 32 バイトの SHA-256 の先頭 8 バイト）は `53bad57844726dfa`。6 件（通る署名・番号違い・SHA-256 違い・署名違い・期待する番号違い（署名は正しい）・期待する SHA-256 違い（署名は正しい））について、署名の検証・番号の一致・SHA-256 の一致から判定を組んだ。6 件とも `expected` と一致した。番号と SHA-256 は、署名が正しい材料の上で独立に固定されている（前回 R9 の直し）
- 手 2（ガードを壊す）: Task 16 の守りを壊した。作業木の `docs/owner-migration.md` の判定できないの段から「携帯のアプリを消さず、」を消すと、`check-owner-migration-doc.sh` は rc=1。その段をアンインストールの段の後へ動かしても rc=1。どちらも落ちた（毎回元に戻した。`git status --porcelain` は空、`git diff | sha256sum` は前後とも `e3b0c442…`）。CI `chain` の `check-db-secret.sh` は、守りが利いて落ちている（R33）
- 手 3: `check_scenarios.py` は `scenarios: OK`（rc=0）。Task 16 の新しい Scenario 6 本は、spec 364〜385 行の GIVEN/THEN と試験の中身を突き合わせた:
  - `st64_last_received_future_created_cannot_judge`: 半年先と 1 分 1 秒先
  - `…catches_up_after_clock_fixed`: 半年先に作られて 30 分前に届いた位置と、3 分前に作られて 2 分前に届いた位置。`ingest_time` は INSERT で固定
  - `…one_minute_ahead_is_used`: ちょうど 1 分先
  - `…far_future_minutes_ago_is_saki`: 1 分 1 秒先で `"先"`
  - `…within_one_minute_ahead_minutes_ago_is_zero`: 30 秒先で数の 0

  どれも主張と同じ階層で観測している。注: 試験の `now` は固定（`2026-12-15T10:00:00Z`）で、取り込みの `ingest_time` は本物の時計。だから `届いた時刻も 10 分以内` の条件は、この 5 本では常に満たされる（それを見るのは `…stale_arrival_not_caught_up` だけ）。`minutes_ago` を数として読む台本は無い（`grep -rn minutes_ago` は lib.rs と st64_tests.rs だけ）。`run_last_received` は JSON の行をそのまま出す
- 手 4: Q9 の決定を、複製（`git clone` で `$TMPDIR/st64-mut` に作り、`ASHIATO_DB_PORT=55564`）で壊して確かめた（毎回 `git checkout` で戻した）。壊す前は 21 passed。
  - M1: 問い合わせの `AND event_time <= $3` を外す（先の記録を除かない）→ `…catches_up_after_clock_fixed`・`…future_created_cannot_judge` が FAILED（19 passed; 2 failed）
  - M2: `CLOCK_AHEAD_ALLOWANCE` を 2 分にする → `…far_future_minutes_ago_is_saki`・`…future_created_cannot_judge` が FAILED
  - M3: 0 分にする → `…within_one_minute_ahead_minutes_ago_is_zero`・`…one_minute_ahead_is_used` が FAILED

  1 分の値・先の記録を除くこと・`先` の表示は固定されている。手順書の `判定できない` の段は手 2 のとおり。Q1〜Q8 の決定は今回は壊していない（workspace の全体の試験が通ることだけを見た）
- 手 5: 上の表のとおり。`cargo test --test` 型の検証コマンドは無い。CI を終了の条件にした 5.1・6.2・12.1・14.1 は、最後に push した head（e4293fcb9）で CI が赤い（R31〜R33）。いまの HEAD の CI は未観測。`git diff --stat e4293fcb9 HEAD -- tools crates .github` に出るのは `crates/server/src/lib.rs`・`crates/server/src/st64_tests.rs`・`tools/check-owner-migration-doc.sh` の 3 つだけ。赤い 3 つの job が走らせる台本（`label-guard-install.sh`・`owner-migration-rehearsal.sh`・`android-st64-reinstall.sh`）も、インストーラ・収集アプリの crate も変わっていない。サーバの差分は `last-received` の判定と表だけで、原本の受け取りの経路には触れていない
- 手 6: R34
- 手 7: 該当なし（`python3 scripts/plan_fix.py pending openspec/changes/st64-unlabeled-guard-and-owner-migration` → `[]`）

## R31. 6.2・5.1 は `[x]` だが、CI `install-windows` が赤い。中断した更新の段で、署名ファイルつきの install が「鍵を信じられない」で断られ、中断の印が作られない
- 成果物: tools/release/label-guard-install.sh / tools/release/test-label-env.sh / .github/workflows/ci.yml
- 根拠: PR #528 の checks → `install-windows fail`（run 50074181082・job 154408774744、head e4293fcb9）。ログの要点は次の 3 行: `== Scenario: 中断した更新が残っていても、再開より前に止まる` の直後に `正式版 0.0.3 は入りませんでした。ラベルを一度も付けていない組み立ては、正式版の上に入れません。理由: 合わない（ashiato-setup.exe: 署名ファイルの鍵を信じられない）`、続いて `NG: 中断した更新の印が残っていない`、`Process completed with exit code 1`。この段（`label-guard-install.sh:242-248`）は、試験の署名ファイルを置き、`use_test_label_key_for "$test_zip"` を呼んでから、`ASHIATO_SETUP_TEST_CRASH_AT=migrating` で install を走らせる。中断させるはずのその install が、守りで断られている。`&& die … || true` なので rc≠0 はそのまま通り、次の印の確かめで落ちる。手元の `label-guard-install.sh --self-test` は rc=0 で、この食い違いを再現しない。e4293fcb9 から HEAD までに、この台本も `crates/installer` も変わっていない（手 5）。原因（鍵が渡らないのか、署名ファイルと鍵の組が違うのか）は、Windows で走らせていないので確かめていない
- kind: technical
- 提案: 段 10 の前に、渡した `ASHIATO_SETUP_TEST_LABEL_PUBKEY` と署名ファイルの鍵が同じかを台本で確かめて出す。中断させる install が守りで断られたら、印の確かめより前に「守りで断られた」と落とす。`--self-test` に、鍵の組が違うと段 10 が落ちる場合を足す。CI の `install-windows` が緑になるまで、5.1・6.2 は終わっていない
- 処置: fixed 6.2
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 6 @890f4871f739382daa0bcdda69f09fd76f2d1a7f）
- 判定: ADDRESSED（re-review 8 @181ed5200f055f4c47b59da87b5de4c9cc0dc821）
- 判定: ADDRESSED（re-review 10 @c5097cd4a4503e00522b5ff4a825bd55126835db）
- 判定: ADDRESSED（re-review 13 @a1c06d249288f60de3ae58f37e578e4f2e390d29）

## R32. 12.1 は `[x]` だが、CI `owner-migration-windows` が赤い。0.1.0 のサーバへ原本を積む段で 503 `storage_unavailable`
- 成果物: tools/release/owner-migration-rehearsal.sh / .github/workflows/ci.yml
- 根拠: PR #528 の checks → `owner-migration-windows fail`（job 154408774728）。ログでは `OK: 署名ファイルの無い組み立てを拒否した` の後に `NG: 原本の受け取り が HTTP 503 を返した: {"error":"storage_unavailable"}` が出ている。この要求は `owner-migration-rehearsal.sh:166` の `seed_request … '原本の受け取り' … -X PUT "$base/media/originals/$sha?…"`。この要求は `seed_server`（137 行〜）の中にあり、263 行で 0.1.0 のサーバを入れた（`run_setup "$old_server_dir/ashiato-setup.exe"`）直後に呼ばれる。ログの NG より前に出ている `OK: 記録・原本・未送信を保持した`（15:03:02）は、同じ step で先に走る `--self-test`（ci.yml 827 行。偽の HTTP。`REHEARSAL_FAKE`）の出力で、実地の出力ではない。実地では原本を積めずに止まったので、予行の本体の Scenario「0.1.0 のサーバと PC の収集アプリから移しても、記録と原本と未送信を失わない」は観測されていない。台本は e4293fcb9 から変わっていない（手 5）
- kind: technical
- 提案: 0.1.0 のサーバに原本の置き場を設定してから積む（0.1.0 のインストーラが原本の置き場を作るかを、`de49710d1` の木で確かめる）。予行の `--self-test` に、原本の受け取りが 503 を返したら理由を出して落ちる場合を足す。CI の job が緑になるまで、12.1 は終わっていない
- 処置: fixed 12.1
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 6 @890f4871f739382daa0bcdda69f09fd76f2d1a7f）
- 判定: ADDRESSED（re-review 7 @a14432293a8510876c7b92ad13bab540cf210b16）
- 判定: ADDRESSED（re-review 8 @181ed5200f055f4c47b59da87b5de4c9cc0dc821）

## R33. 13.1 の台本に DB の合言葉の形の文字列が字面で書かれ、`check-db-secret.sh` が落ちる（CI `chain` の赤。14.1 の検査 7 本の外）
- 成果物: tools/android-st64-reinstall.sh / openspec/changes/st64-unlabeled-guard-and-owner-migration/tasks.md
- 根拠: いまの HEAD で `bash -c 'set -a; . ./.env; set +a; ./tools/check-db-secret.sh'` → `NG tools/android-st64-reinstall.sh:104`・`error: DB の合言葉が字面で書かれている`、rc=1。CI の `chain`（job 154377345414）も同じ行で落ちている。当たっているのは 104 行の `local unsigned=… password=st64-rehearsal`。使い捨ての keystore の合言葉で DB の合言葉ではないが、検査の型に当たる。14.1 の検証の検査 7 本（`check-offsite`〜`check-migrations`）に `check-db-secret.sh` は入っておらず、tasks の検証では見えない
- kind: technical
- 提案: keystore の合言葉を、検査の型に当たらない書き方にする（例: 実行のたびに `openssl rand` で作る）か、検査の許しの一覧に理由つきで足す。14.1 の検査に `check-db-secret.sh` を加える
- 処置: fixed 13.1
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 10 @c5097cd4a4503e00522b5ff4a825bd55126835db）

## R34. 時計の遅れた携帯は送り続けていても `まだ` のままで、手順書の携帯の段にその出口が無い
- 成果物: crates/server/src/lib.rs:874-886 / docs/owner-migration.md §4
- 根拠:
  - 一時の試験: 複製に試験を足して走らせた（実行後に `git checkout` で戻した）。本物の時計で、時計が 20 分遅れた携帯が、作られた時刻が 22・21・20 分前の位置をいま送る。`last_received_report(&pool, Utc::now())` の出力は `{"kind":"record",…,"minutes_ago":20,"last_received_at":"…01:30:27Z","last_created_at":"…01:10:27Z"}` と `{"kind":"status","status":"まだ"}`
  - 判定の式: `now - created <= 10 分` を求めるので、遅れが 10 分を越える携帯は届き続けても `追いついた` にならない
  - 手順書 §4: 2 は「`追いついた` になるまで待ちます」だけで、ただの `まだ` の段は無い（3 は `まだ（断った記録が残っている）`、4 は `判定できない`）
  - §4 の 4: `判定できない` の原因を「今より 1 分を越えて先に作られたものしか無い」とだけ書く。だが位置の記録が 1 件も無い端末も `判定できない` になる（spec 429 行の Scenario。`st64_last_received_without_position_is_unknown` が固定）。その端末で時計を直して待っても、判定は変わらない
  - 受け入れの記述: `deep.md`・`defaults.md`・`premises.md`・`design.md` に、時計の遅れを受け入れた記述は無い（`grep -n 遅れ` は 0 件）
  - Q9 が問題にした「待ち続けるか、判定なしで消すか」と同じ形の行き止まりになる。ただし手順書は消せとは書いていないので、観測できたのは行き止まりまで
- kind: technical
- 提案: 手順書 §4 に段を足す: ただの `まだ` が続き、表の位置の行の届いた時刻は新しいのに今からの分が 10 を越えるときは、携帯の時計の遅れを疑う。時計を直し、起動し直して待つ。`判定できない` の段には、位置の記録が無いときの原因（位置の権限が無い・位置の収集が止まっている）を足す。どちらも `check-owner-migration-doc.sh` で確かめる
- 処置: fixed 16.2
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 6 @890f4871f739382daa0bcdda69f09fd76f2d1a7f）
- 判定: ADDRESSED（re-review 7 @a14432293a8510876c7b92ad13bab540cf210b16）

## R35. `check-vulns.sh` が `npm vite 7.3.7` の新しい勧告で落ちる（1.1 の検証。main も同じ版）
- 成果物: web/package-lock.json / tools/check-vulns.sh
- 根拠: `tools/check-vulns.sh` → `npm vite 7.3.7 GHSA-p4f5-76q4-ffq7 aliases=CVE-2026-140097,GHSA-p4f5-76q4-ffq7 severity=9.1`、rc=1。`git show origin/main:web/package-lock.json` の `node_modules/vite` も `7.3.7` で、ST64 は vite を変えていない（merge-base から HEAD への `web/package.json` の差分は `typescript-eslint` だけ）。CI の `vulns` は e4293fcb9 で pass しているので、勧告はその後に出たとみられる（推測）。HEAD を push すると `vulns` が赤になる見込み
- kind: daily
- 提案: AGENTS.md の「依存の脆弱性」のとおり、互換の範囲で vite を上げてロックを更新する。上げられなければ、例外の表に `上げる予定:` か `届かない:` と、90 日以内の期限を書く。main でも同じなので、別の change で直して取り込んでもよい
- 処置: fixed D27 仮
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）

## R36. 13.1 のエミュレータの予行が、いまの HEAD で 2 回とも rc=1（`debug 鍵の携帯が追いついていない` / `位置の記録が 0 件しか無く、間隔を測れない`）
- 成果物: tools/android-st64-reinstall.sh / openspec/changes/st64-unlabeled-guard-and-owner-migration/evidence.jsonl
- 根拠:
  - 1 回目（`.superpowers/sdd/logs/20261218-104045-emu.log`。同じ時間に、自分で起こした clippy・check-vulns・actionlint を並べて走らせていた）: `error: debug 鍵の携帯が追いついていない`、rc=1。その時の `last-received` では `c01-location` の `last_created_at` が `01:45:07Z`、`last_received_at` が `01:50:23Z`、`minutes_ago` が 15 で、判定は `まだ`。端末の時計とサーバの時計は合っていた（logcat の 10:58 JST とサーバの 01:58Z）。logcat の末尾にはアプリ利用の `kind=send` が `10:58:45` まで続き、位置の `kind=send` の行は無い（`grep -n source=c01-location` で出るのは `kind=fix` の 2 行だけ）
  - 2 回目（`…/20261218-110051-emu.log`。自分が起こしたものは無い。別の作業木の負荷は見ていない）: `== last-received: 追いついた` は通った。その後に `error: 位置の記録が 0 件しか無く、間隔を測れない（…P23 が崩れた。上流へ返す）`、rc=1。logcat では位置は 1 分ごとに取れている（`11:09:12`・`11:10:12`・`11:11:12` の `kind=fix`）が、位置の `kind=send` の行は無い。サーバのログは `02:09:09Z`〜`02:09:39Z` に 200 件ずつの取り込みが続いている。ログの終わりは `11:11:29`
  - 台本の形: `wait_drained` は、写真類とアプリ利用の最後の `ingest_time` から 90 秒届かなければ送り切ったとみなす（`waited >= 120 && idle >= 90`）。その後に `measure_from` を取り、400 秒位置を流してから、`measure_intervals` で `event_time >= measure_from` の位置を数える
  - 原因の見立て（**推測。確かめていない**）: 読み直したアプリ利用の送りが `wait_drained` を抜けた後も続き、その間に作られた位置が測りの窓のうちに届かなかった。logcat の `kind=drained` は 1 回の送りで束を 2 回以上送ったという印（`Retention.kt:306`）で、送り切ったことを示す印ではない
  - 変わっていないもの: この台本は e4293fcb9 から変わっていない（`git diff --stat e4293fcb9 HEAD -- tools` に出ない）。それを走らせる CI の `android-instrumented`（ci.yml 545 行）は、e4293fcb9 の run 50074181082 で success。前回の証跡（`evidence.jsonl` の 13.1、head `ec8d03f89`、2026-12-17）も通っている。2 回目の失敗の箇所（`measure_intervals` の SQL の件数）は `last-received` を通らないので、Task 16 の差分が原因とは見ていない
- kind: technical
- 提案: 原因を切り分けてから直す（`wait_drained` を抜けた時刻と、位置の `kind=send` の時刻をログに出す）。読み直しの送りが続くことが原因なら、「送り切った」を件数が増えなくなったことで決め、間隔の測りの窓はその後から取る。13.1 の証跡は、いまの HEAD で取り直す
- 処置: fixed 13.1
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 10 @c5097cd4a4503e00522b5ff4a825bd55126835db）

## code-verify の結論
- 結論: 不一致（5 件。R31・R32・R33・R35・R36）と隙間 1 件（R34）。手元の検証コマンドは `check-vulns.sh` と 13.1 のエミュレータの予行（2 回とも rc=1）を除いて rc=0。Task 16（Q9・D25）の判定・表・手順書は試験と検査で固定されている
- 確かめた範囲: workspace の fmt・clippy・全体の試験（3986 passed）、Windows 向け clippy、検査と道具の self-test 26 本、actionlint 2 本、エミュレータの入れ直しの予行 2 回（どちらも rc=1）、署名の材料の python での再計算、複製で Task 16 の判定を 3 通り壊したこと、手順書の検査を 2 通り壊したこと、時計の遅れの一時の試験、PR #528 の CI の 3 つの赤のログ、`plan_fix.py pending`（`[]`）
- 見ていない範囲: いまの HEAD での Windows の CI の job（install-windows・owner-migration-windows・collector-windows-runtime。HEAD は push されていない）。R31・R32 の原因。Q1〜Q8 の決定（今回は壊しておらず、前回の手 4 の結果に頼る）。15.1 の通知の見え方（実機）

## security review（3332fb4..d7c604d）

見た経路:
- 収集アプリの API キーで届いた拒否（`/ingest`・`/heartbeat`・`/drops`・`/media/missing`。どれも既存の `authorize` の後）→ `rejected_item::track` → `core.rejected_item` に端末・出どころ・送った id・作られた時刻・理由・内容のハッシュだけ（本文・位置・URL は持たない）。書き出しは `export.rs:889` で Exclude（3）。控える値に NUL があると INSERT が落ち、束の全体が 500 になる（4。R37）
- 削除（`deletion.rs`）は `core.rejected_item` に触れない（`grep rejected_item crates/server/src/deletion.rs` は 0 件）。控えは受け付けなかった記録の時刻と id だけで、消した記録の中身を戻す経路は無い（2）
- 新しい HTTP の口は無い（差分の `+.*\.route(` は 0 件）。`last-received` は CLI だけ（`main.rs:45`）（2）
- インストーラ `last-received` → 昇格（`main.rs:3877`）→ 設定から作った所有者の URL を子の環境変数で渡す（`main.rs:3918-3940`）→ `lib.rs run_last_received` が `net_guard::db_host_is_local` で loopback に限る → 標準出力だけ。ファイルとログには書かない（3）
- 試験の鍵の環境変数（`ASHIATO_SETUP_TEST_LABEL_PUBKEY` / `ASHIATO_COLLECTOR_TEST_LABEL_PUBKEY`）→ 両方の `label_keys.rs` の `#[cfg(ashiato_test_build)]` → 配る組み立てでは `None`（4。下の台本）
- `build.rs` → `build-stamp/src/lib.rs:82-96 emit_label_public_keys` は、鍵が 0 個でも `ASHIATO_LABEL_PUBLIC_KEYS` を必ず出す。組み立てる側の環境にある同じ名前の変数は `option_env!` に入らない（2）
- 署名ファイル → `update-check/src/lib.rs:36-152 verify_label_signature`（署名の行より後の行と、改行で終わらない行を断る。番号・4 つの SHA-256・組み込み鍵の指紋・Ed25519）（3）
- PC の収集アプリの `update` → `select_label_signature_asset`（下書きを除き、配布元の URL の接頭辞に限る）→ 展開先へ書くだけ。確かめるのは新しい版の起動の守り（`update_apply.rs:189-219`）（2）
- `label.yml` の move → `ASHIATO_LABEL_KEY` → `label.sh apply` が `plan` を走らせ直す（`check_label_key_commit` が番号の commit の `.pub` と照らす。`label.sh:42-57,222,368`）→ `umask 077` の一時の置き場に置き、EXIT で消す → `label-key.sh sign`。`set -x` は無い（3）
- 依存: `ring 0.17`・`base64 0.22` は workspace で版を固定している。npm は `typescript-eslint` を上げたので、minimatch 11 が `@isaacs/nonrecursive-glob-match 1.1.0` を連れてくる。取得元は registry.npmjs.org で integrity 付き、dev 依存、install script は無い（2）
安全の決め手: 配る組み立て（`ASHIATO_RELEASE=1`）は試験の鍵の環境変数を読まず、リポジトリの公開鍵だけを信じる —— 確かさ 4。いまの HEAD で `CARGO_TARGET_DIR=/tmp/st64-sec-target ASHIATO_RELEASE=1 scripts/quiet-run secrel -- cargo build --release -p ashiato-setup -p ashiato-collector-windows` を走らせた。できた実行ファイルの `grep -c -a TEST_LABEL_PUBKEY` は、`ashiato-setup` も `ashiato-collector-windows` も 0。試験の組み立て（同じ置き場で `cargo build -p …`）では、どちらも 1
見ていない範囲: Windows の実機（CI の Windows の job。PC の収集アプリの起動の守りのうち `canonicalize` の段と、インストーラの守りを実地で）。インストーラが `current_exe` でなく同じ置き場の `ashiato-setup.exe` の SHA-256 を確かめる点（`main.rs:2725-2741`）は、名前を変えた組み立てを手で横に置いたときだけ外れる。事故として起きる経路は辿れていない。`content_hash` から内容を推し量れるか（id の無い項目だけ）

## R37. 拒否の控えに書く値（`logical_source`・`device_id`）に NUL があると INSERT が落ち、`/ingest` の束全体が 500 になる。携帯の送信はその束で止まり続ける
- 成果物: crates/server/src/rejected_item.rs / crates/server/src/lib.rs:1928-1948 / drops.rs:430 / media_missing.rs:268 / lib.rs:4302
- 根拠:
  - 一時の試験を `st64_rejected_tests.rs` に足して走らせ、走らせた後に `git checkout` で戻した（`set -a; . ./.env; set +a; scripts/quiet-run secrev -- cargo test -p ashiato-server zz_secreview -- --nocapture`）。束は `[正しい位置の記録, logical_source="unknown\u0000source" の記録]` で、`Bearer` の API キーを付けた。結果は `SECREVIEW status=500 Internal Server Error body=internal error`・`stored_events=1 rejected_rows=0`。悪い 1 件だけの束も `status=500`。`device_id="phone\u0000a"` で登録簿に無いソースの束も `status=500`（確かさ 4）
  - 経路: 登録簿に無いソースは `unknown_source` で拒否する（恒久の理由ではない）→ `lib.rs:1945 rejected_item::track(…).map_err(internal_at)?` → `rejected_item.rs:128-157` の INSERT が NUL を含む text を bind する → PostgreSQL が断る → `?` で関数を抜け、束の残りを処理しないまま 500 を返す。ST64 より前は、同じ項目が 1 件ずつの拒否として返っていた（`track` の呼び出しはこの差分で足した）。`heartbeat`・`drops`・`media_missing` の `track` も同じ `?` の形（確かさ 3）
  - 携帯の扱い: 5xx は一時的な失敗として、1 件も取り除かずに送り直す（`Sender.kt:645-646`）。そのため、同じ束を送るたびに 500 が返り、その項目より後ろの未送信が届かない（確かさ 2）
  - ST64 が守ろうとしている「携帯に残った未送信がサーバへ届く」を、診断のための控えの書き込みが止める形になっている。項目の値は鍵を持つ収集アプリからしか来ないので、外の誰かが起こせるものではない
- kind: technical
- 提案: 控えは診断のためのものなので、`track` の失敗で要求を落とさない（ログに `op` と sqlstate だけ残して続ける）か、書く前に NUL を除くか形を確かめる。値に NUL を含む項目の試験を `st64_rejected_tests.rs` に足す
- 処置: fixed 10.1
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 10 @c5097cd4a4503e00522b5ff4a825bd55126835db）

## /code-review（3332fb4..f27f756）

見た: Claude Code の組み込みの `/code-review`（5 件）。写しは scripts/code_review_record.py

## R38. Scheduled launches that used to exit quietly can now fail. The new `guard_official_startup` runs before `scheduled_is_idle` and uses `?` on `read_startup_script` and `read_state_dir`, for every channel including Dev. `scheduled_is_idle` treated those errors as not idle, and a never-collected scheduled launch exited 0. On an Official PC with no signature file, every scheduled launch now writes an `unlabeled_build` error, sends a not-started notice and exits 1. Fix: return `Ok(())` at once when `channel != Official`, swallow read errors in the guard the way `scheduled_is_idle` does, and run the never-collected scheduled check before the signature check.
- 成果物: crates/collector-windows/src/main.rs:276
- 根拠: Official build, task-scheduler `--scheduled` launch on a PC that never collected and has no `.sig` (or an unreadable startup script returns an I/O error). Before: `NeverCollected`, exit 0 with no output. Now: an error with no log file (if the read failed), or `unlabeled_build` plus `report_not_started` plus exit 1 on every scheduled tick.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 6 @890f4871f739382daa0bcdda69f09fd76f2d1a7f）

## R39. An interrupted update can no longer be finished or rolled back unless the signature file is found. `install()` now calls `verify_install_label` before the `update_stage_path(layout).exists()` branch, which runs `finish_update` or `rollback`. Fix: run the resume/rollback branch first and verify only before steps that replace the executables, or skip the check when only resuming.
- 成果物: crates/installer/src/main.rs:2768
- 根拠: A release-to-release update stops halfway (the stage file exists). The user runs `ashiato-setup.exe` again from a folder with no `ashiato-label-<ver>-build.sig` and none in Downloads. Setup refuses with "正式版 … は入りませんでした" and the half-applied update is neither finished nor rolled back.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: rejected: 守りを中断した更新の再開より前に掛けるのは、合意した正典の決定そのもの。spec（specs/distribution/spec.md:105）は「何かを書く前（サービスを止める・プログラムを置く・中断した更新を再開する前）に…確かめる」と書き、Scenario「中断した更新が残っていても、再開より前に止まる」（同 spec.md:167）と design の D5 の表（design.md:80「中断した更新の再開も新しい実行ファイルを置くので、再開より前に確かめる」）が同じことを固定している。`install()` の 2768 行で `verify_install_label` を `update_stage_path(layout).exists()` の枝より前に呼ぶのはその実装で、`tools/release/label-guard-install.sh` の段 10 が実地で見ている。再開できないまま残るわけでもない: 断る文言は署名ファイルの名前を挙げ「配布元から zip と一緒に … を落としてください」と出口を示す（crates/installer/src/main.rs の `find_verified_label`）ので、同じ番号の署名ファイルを横かダウンロードに置けば再開・戻しが進む。署名ファイルが無くても前の版へ戻すだけなら `ashiato-setup.exe rollback` は守りを掛けない（D5 の表の rollback の行。`label-guard-install.sh` の段 12「戻しは、署名ファイルが無くても止めない」）
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 10 @c5097cd4a4503e00522b5ff4a825bd55126835db）

## R40. After a first install, the program folder has no signature file. `verify_install_label` returns `None` when no install markers exist, so `install_label_after_success` copies nothing. A later rerun or `repair` that uses `C:\Program Files\ashiato\ashiato-setup.exe` is then refused by the label guard, even for a properly labeled release. The CI scripts hide this by copying the test `.sig` into `$PROGRAM` by hand (`update-check-install.sh`). Fix: on a fresh install, if a matching `.sig` is next to setup or in Downloads, verify it and copy it to `program_dir` anyway.
- 成果物: crates/installer/src/main.rs:3166
- 根拠: The owner installs a labeled 0.2.5 on a clean PC, then later runs `ashiato-setup.exe repair` from the program folder after Downloads was cleaned. The guard finds no `.sig` and refuses with "正式版 0.2.5 は入りませんでした…署名ファイルが無い", so the repair is blocked.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 6.1
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 10 @c5097cd4a4503e00522b5ff4a825bd55126835db）

## R41. On a Japanese Windows PC, `ashiato-setup last-received` prints garbled text. The server writes UTF-8 JSON containing Japanese values (`追いついた`, `まだ（断った記録が残っている）`, `判定できない`, `先`, `判定に入れない控え`). The installer decodes it with `console::decode_child_output`, which reads strictly in the console code page (cp932) first and tries UTF-8 only if that fails. Fix: use `console::decode_tail_output`, which tries UTF-8 first for Rust children, or pass the bytes through unchanged.
- 成果物: crates/installer/src/main.rs:3940
- 根拠: Japanese Windows (code page 932) runs `ashiato-setup.exe last-received`. The UTF-8 bytes of `追いついた` happen to decode strictly as cp932, so the status shows as mojibake. The owner following the migration guide cannot read `追いついた` or `まだ`.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 10.2
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）
- 判定: ADDRESSED（re-review 10 @c5097cd4a4503e00522b5ff4a825bd55126835db）

## R42. An ingest item can stay in the rejection table forever and hold its device at `まだ（断った記録が残っている）`. This happens when an earlier rejection had a non-permanent reason and a later one has a permanent reason. `track_in_tx` returns early for permanent ingest reasons (`should_record_for_endpoint` is false), so the existing row is neither updated nor deleted. The phone discards the item on the permanent rejection and never resends it. Fix: for ingest with a permanent reason, DELETE the row for that content key instead of returning early.
- 成果物: crates/server/src/rejected_item.rs:689
- 根拠: An item is first rejected with `unknown_field` or a place-state error, which records a row. After a server update, its retry is rejected with `id_reused` or `invalid_raw`. The phone drops it, the row remains, and `last-received` never reaches `追いついた` for that device.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 10.1
- 判定: ADDRESSED（re-review 5 @af8ae2edcadcd3b248ca289d493b2fa1df2ac1a6）

## final review（3332fb4..57a4694。3 回目）

final reviewer（`superpowers:requesting-code-review` の code-reviewer）が、ブランチ全体を見た。重点は 6ebe031 の後のコードの commit 6 本（a176497ed・0df36637b・e4293fcb9・b2bd0f1c3・6e6c1fc02・af8ae2edc）と、main の取り込み f1ad45c2b の衝突の解き方。task-16-findings.md の Minor と ⚠️ も見た。R1〜R42 は出し直していない。R17・R39 の却下は理由を読んで妥当とした。R26〜R42 の直しは読んだ限り欠陥に当たっていた（D25 の 1 分の境界は判定と表で同じ定数を使う。R42 は狭い直し。R37 は二重の守り。R31・R32 は原因の読みが正しい）。task-16 の ⚠️「`core.event.ingest_time` は更新で書き換えられない」は、`migrations/202609120944_gates.sql:30`（45 行の `ingest_time` の比較）で正しいと確かめた。
走らせたもの: `cargo test -p ashiato-server st64`（41 passed）、`-p ashiato-collector-windows st64`、`-p ashiato-build-stamp st64`、`-p ashiato-setup -p ashiato-update-check st64`（どれも pass）、台本の `--self-test` 8 本と `check-db-secret.sh`（rc=0）。
走らせていないもの: Windows の job、エミュレータの 13.1、workspace 全体の試験・fmt・clippy。**HEAD の Windows の CI は一度も走っていない**（PR の head は `e4293fcb9` のまま）。R31・R32・R36・R38・R40・R41 の直しは本物の Windows で観測されていない。tasks 5.1・6.2・12.1 の終わりの条件（`install-windows`・`owner-migration-windows`・`collector-windows-runtime`・`package-windows` の緑）は、push 後に観測する。これはコードの指摘ではないので R にしない。
申し送り（`docs/handoff/ST64.md`）は、2 回目の final から増えていない（最後の変更は 2026-12-11 の df3233692）。4 項目は 2 回目の final の節で受けていると確かめてある。

## R43. R41 の試験 `st64_last_received_line_is_kept_on_932` はどこでも走らない（Windows の CI の `ashiato-setup` の試験は `ch14_` だけ）
- 成果物: .github/workflows/ci.yml, crates/installer/src/console.rs
- 根拠: `crates/installer/src/console.rs:478` の試験は `#[cfg(windows)]` の `windows_tests` の中にある。Linux の `cargo test` ではコンパイルもされない。Windows の CI で `ashiato-setup` の試験を走らせる step は `.github/workflows/ci.yml:701` の `cargo test -p ashiato-setup ch14_` だけで、名前の絞りで外れる。windows-gnu の clippy `--all-targets` はコンパイルするだけ。2 つ目の assert（cp932 を先に読むと `まだ` が化ける）は、cp932 の厳密な読みが 0xA0 を通すかどうかに依存する。実行されていないので、主張が正しいかは誰も見ていない。`main.rs:3954` の呼び出しを `decode_tail_output` にした変更そのものは、読んだ限り正しい（確かさ 4。コードを読んだだけ）
- kind: technical
- 提案: ci.yml:701 の絞りに `st64_last_received_line` を足す（下限の本数の検査も合わせる）か、`ch14_` と `st64_` の両方を走らせる。走らせて 2 つ目の assert が成り立たなければ、試験を直す
- 処置: fixed 10.2
- 判定: ADDRESSED（re-review 6 @890f4871f739382daa0bcdda69f09fd76f2d1a7f）

## R44. 時計が進む前の位置の履歴がある携帯は、`判定できない` でなく `まだ` になり、手順書にその出口が無い（Task 16・D25 の隙間）
- 成果物: docs/owner-migration.md, tools/check-owner-migration-doc.sh, crates/server/src/lib.rs
- 根拠: `crates/server/src/lib.rs:840-860`（`query_last_received_statuses`）は、1 分を越えて先の位置を除いた残りの最新で判定する。時計が進む前の古い位置が残っていればそれが使われ、`now - created > 10分` で `まだ` になる。`判定できない` になるのは、位置がすべて未来の端末だけ。本人の携帯には何か月分もの履歴があるので、現実に出るのは「判定は `まだ`、位置の行は `先`」の形。`docs/owner-migration.md` §4 の 3（ただの `まだ`）は「今からの分が 10 を越える」、つまり時計の遅れだけを扱う。§4 の 5 は `判定できない` のときだけで、`先` の説明もその段の中にしか無い。そのため本人は 2 の「待つ」に留まり、出口が無い（消す方へは導かないので、データは失わない）。深掘り Q9 は「`判定できない` が出る」前提で答えが組まれており、spec の手順書の Requirement（specs の 443 行あたり）も `判定できない` の段だけを求めている（確かさ 4。D25 の SQL と判定の式から導いた。試験は走らせていない）
- kind: daily
- 提案: §4 の 3 に「判定が `まだ` で、位置の行の今からの分が `先` なら、携帯の時計が進んでいる。消さずに時計を直し、強制停止して開き直してから `追いついた` まで待つ」を足し、`check-owner-migration-doc.sh` で確かめる。この組み合わせのサーバの試験（古い位置と先の位置が両方ある端末で `まだ` と `先` になる）を足す。spec の手順書の Requirement に 1 文足すのは、言い換えの範囲なら仮（design の D に反転条件を書く）でよい
- 処置: fixed D28 仮
- 判定: ADDRESSED（re-review 6 @890f4871f739382daa0bcdda69f09fd76f2d1a7f）
- 判定: ADDRESSED（re-review 7 @a14432293a8510876c7b92ad13bab540cf210b16）

## R45. 守りの関数の doc コメントが R38 の後の順と逆で、R38 で生まれた D6 の例外が design・spec に書かれていない
- 成果物: crates/collector-windows/src/main.rs, openspec/changes/st64-unlabeled-guard-and-owner-migration/design.md
- 根拠: `crates/collector-windows/src/main.rs:92` の doc コメントは「設定の読み込み・引数の振り分け・定期起動の判定より前に」のまま。R38 の直しで、定期起動の判定が守りより前に来た。D6 の「どの起動の引数でも」「何も入っていない PC でも確かめる」には、R38 で次の例外ができた。一度も収集していない置き場の `--scheduled` は、守りより前に何もせず 0 で終わる。StoppedByUser のときは、守りより前に置き場へログを 1 行書く。spec の Requirement が挙げる引数に `--scheduled` は無いので直接は矛盾しない。ただし design D6 にも spec にも R38 の記述は無い（grep で 0 件）（確かさ 4）
- kind: conflict
- 提案: doc コメントを今の順に直す。design D6 に R38 の例外（一度も収集していない `--scheduled` は確かめずに静かに終わる）を 1 行、（仮）と反転条件つきで足す
- 処置: fixed D29 仮
- 判定: ADDRESSED（re-review 6 @890f4871f739382daa0bcdda69f09fd76f2d1a7f）
- 判定: ADDRESSED（re-review 7 @a14432293a8510876c7b92ad13bab540cf210b16）

## R46. 小さな残り（予行の `icacls /remove:g`・Task 16 の Minor F1〜F3・`label-embed-check.sh` の `export`）
- 成果物: tools/release/owner-migration-rehearsal.sh, tools/check-owner-migration-doc.sh, crates/server/src/st64_tests.rs, tools/release/label-embed-check.sh
- 根拠: (1) `tools/release/owner-migration-rehearsal.sh:177-186`（`prepare_old_media_dir`）の `/remove:g '*S-1-5-32-544'` は、Administrators に明示的に付いた許可をすべて外す。コメントは「0.1.0 の状態の置き場は管理者に何も付けない」を前提にしているが、0.1.0 のインストーラの ACL は見ていない（試験だけの話。確かさ 2）。(2) Task 16 の reviewer の Minor（`.superpowers/sdd/st64-task-16/task-16-findings.md`）は残っている。F1: 試験が `core.event` へ直に INSERT する（⚠️ の確かめのとおり、届いた時刻を固定する理由はある）。F2: 手順書の検査が `判定できない` を含む最初の 1 行だけを見るので、段落を折り返すと正しい手順書でも落ちる。6e6c1fc02 の `時計が遅れ` の段の検査も同じ型。F3: 試験の名前 `…_future_created_cannot_judge` が新しい Scenario の意味と少しずれる。(3) `tools/release/label-embed-check.sh:144` は `ASHIATO_BASE_URL` などを `export` しており、`check_embedded` の後にも残る。今は後に処理が無いので害は無い（確かさ 3〜4）
- kind: technical
- 提案: (1) 外す前の ACL を控えて戻すか、付いていないことを確かめてから外す。(2) 検査は段落の単位（空行で区切った塊）で照らす。試験の名前を Scenario に合わせる。(3) `export` を関数の中の `local` か、サブシェルに閉じる
- 処置: fixed 16.2
- 判定: ADDRESSED（re-review 6 @890f4871f739382daa0bcdda69f09fd76f2d1a7f）
- 判定: ADDRESSED（re-review 7 @a14432293a8510876c7b92ad13bab540cf210b16）
- 判定: ADDRESSED（re-review 8 @181ed5200f055f4c47b59da87b5de4c9cc0dc821）

## final review（3332fb4..a747adc。4 回目）

final reviewer（`superpowers:requesting-code-review` の code-reviewer）が、ブランチ全体を見た。settle の直し 890f4871f（R43〜R46）は全部の hunk を読み、走らせて確かめた。それより前は抜き取りで読み、前の席の判定に頼った（1.6MB の diff は通して読んでいない）。R43〜R46 の直しは指摘に当たっており、壊したものは見つからなかった。R43 の化ける例 `ま` は、python の cp932 でも試験の期待値 `縺ｾ` になる。R44 のサーバの試験は走らせて ok。R46 (1) は `/save`・`/restore` の形になった。R1〜R46 は出し直していない。
走らせたもの: `tools/check-owner-migration-doc.sh` と `--self-test`（rc=0）、`cargo test -p ashiato-server st64_`（42 passed）、`owner-migration-rehearsal.sh --self-test`・`label-embed-check.sh --self-test`（ok）、windows-gnu の `cargo clippy -p ashiato-setup -p ashiato-collector-windows --all-targets -D warnings`（通る）、`cargo fmt --all --check`、`openspec validate`、`check_scenarios.py`（ok）。`provisional.py check` は D28・D29 で rc=1（別の席の確かめはグラフの provisional_review が書く。コードの指摘ではないので R にしない）。
走らせていないもの: Windows の job、エミュレータの 13.1、workspace 全体の試験と clippy、shellcheck。**PR #528 の head は e4293fcb9 のまま**で、R31・R32・R36〜R43・R46 (1) の直しは本物の Windows とエミュレータで観測されていない。`install-windows`・`owner-migration-windows`・`package-windows`・`collector-windows-runtime`・`android-instrumented` の緑は push 後に観測する（コードの指摘ではないので R にしない）。
申し送り（`docs/handoff/ST64.md`）は、3 回目の final から増えていない（最後の変更は 2026-12-11 の df3233692）。

## R47. 手順書の検査が、3 つの段のどれでも「携帯の時計を直す」を観測していない（R34・R44 の Scenario の THEN）
- 成果物: tools/check-owner-migration-doc.sh
- 根拠: `tools/check-owner-migration-doc.sh:71` の時計の進みの段の `grep -qF '時計'` は、段を探す語 `時計が進んでいます` そのものに当たるので必ず通る。`:63-66` の時計の遅れの段は `時計` を何も照らさない。`:57` の判定できないの段も、段の中の別の文（「携帯の時計が進んでいた間」など）に当たる。reviewer が一時のファイルで、各段から「携帯の時計（設定の日付と時刻の自動設定）を直します。」を消した手順書を通したところ、§4 の 3・§4 の 4・§4 の 6 のどれから消しても rc=0 だった。spec の手順書の Scenario（判定が `まだ` で位置の行が `先` のとき／判定できないとき）の THEN には「携帯の時計を直す」があり、検査はその Scenario の印を出しているのに観測していない。その文が消えると、本人は待ち続けるだけになる（R44 の行き止まりに戻る。消す方へは導かないので記録は失わない）（確かさ 5。走らせた）
- kind: technical
- 提案: 3 つの段で、段を探す語と別の「直す」の文（`時計.*直|日付と時刻`）を照らす。`--self-test` に、その文を消すと落ちる例を 3 段ぶん足す
- 処置: fixed 16.2
- 判定: ADDRESSED（re-review 7 @a14432293a8510876c7b92ad13bab540cf210b16）

## R48. R46 (2)（Task 16 F2）の直しが半分: `block_of` が段の 1 行目でなく、探す語の行から読む
- 成果物: tools/check-owner-migration-doc.sh
- 根拠: `tools/check-owner-migration-doc.sh:10-12` の `block_of` は、渡された行（探す語 `時計が遅れ`・`時計が進んでいます`・`判定できない` の当たった行）から下だけを読む。探す語の前で段を折り返すと、段の 1 行目に残った `` `まだ` `` を読まない。reviewer が「携帯の時計が進んでいます。」の前で折り返した正しい手順書を通すと `NG: 時計の進みの段に、ただの まだ の判定が無い`（rc=1）、「携帯の時計が遅れています。」の前で折り返すと `NG: 時計の遅れの段に、ただの まだ の判定が無い`（rc=1）になった。`--self-test` の折り返しの例は「直します。」の後でしか折り返さないので見逃す（確かさ 5。走らせた）
- kind: technical
- 提案: 探す語の行から上へ、番号つきの項目の行（か空行の次の行）まで戻ってから段を読む。`--self-test` に、探す語の前で折り返す例を足す
- 処置: fixed 16.2
- 判定: ADDRESSED（re-review 7 @a14432293a8510876c7b92ad13bab540cf210b16）

## R49. 小さな残り（試験のコメントの段の番号・§4 の 4 の待つ目安・予行の ACL の控えの後始末）
- 成果物: crates/server/src/st64_tests.rs, docs/owner-migration.md, tools/release/owner-migration-rehearsal.sh
- 根拠: (1) `crates/server/src/st64_tests.rs:282` のコメントは「手順書の §4 の 3」と書くが、R44 の段は §4 の 4 に入った。§4 の 3 はいま時計の遅れの段（確かさ 5。grep で他に §4 の段の番号を引く所は 0 件）。(2) `docs/owner-migration.md` §4 の 4 は「変わらず」とだけ書き、§4 の 3 の「15 分待っても」のような目安が無い。時計を直した後に携帯が送るのをやめた端末では、位置の行は `先` のまま判定も `まだ` が続くので、§4 の 4 に戻り続けて、送れていない原因（位置の権限・収集が止まっている）に行き着かない。消す方へは導かない（確かさ 3。読んだだけ）。(3) `tools/release/owner-migration-rehearsal.sh:184-191` は、`/grant` や `/restore` の失敗で die すると、`mktemp -d` で作った ACL の控えの置き場が残る。CI の runner の中だけの話（確かさ 4。読んだだけ）
- kind: technical
- 提案: (1) 「§4 の 4」に直す。(2) §4 の 4 に待つ時間の目安と「時計を直した後も変わらないときは、位置の権限・収集を確かめる」を 1 文足し、検査で照らす。(3) 控えの置き場を trap で消すか、die の前に消す
- 処置: fixed 16.2
- 判定: ADDRESSED（re-review 7 @a14432293a8510876c7b92ad13bab540cf210b16）
- 判定: ADDRESSED（re-review 8 @181ed5200f055f4c47b59da87b5de4c9cc0dc821）

## settle_review（re-review 8 @181ed52）: 処置の直しが新しく壊したもの

## R50. already_running の起こし直しは 240 秒の期限まで続く。収集アプリが already_running 以外の理由で毎回落ちる場合は、期限まで待ってから最後の 1 回の rc で判定する。害は無いが、失敗が分かるまでに時間がかかる。
- 成果物: tools/release/owner-migration-rehearsal.sh
- 根拠: tools/release/owner-migration-rehearsal.sh:113-135（re-review 8 の New Breakage。Minor）
- kind: technical
- 処置: rejected: 再現しない。ループが続くのは、その起動で `kind=already_running` の行が増え（`after > before`）、かつ期限前のときだけ（125 行）。別の理由の失敗では行が増えないので 1 回目で `break` し、その rc を返す。`run_collector` と `already_running_count` を台本から切り出して偽の exe で走らせると、`kind=startup_failed` を書いて rc=3 で終わる exe は起動 1 回で `rc=3`、`elapsed=0.01s`、起こし直しは 0 回。2 回 already_running の後に rc=3 で終わる exe は、起動 3 回・起こし直し 2 回で `rc=3`。期限まで待つのは、already_running で断られ続けるときだけ（report.md の R50 の節）
- 判定: ADDRESSED（re-review 9 @107f3ec5db048226031bca2ee943eda76b29ce15）

## R51. report_delivery_failure の healthz の確かめが ASHIATO_BASE_URL の既定 http://127.0.0.1:18700 を前提にしている。実際の待ち受けと違うと診断の healthz が不正確になる。診断だけの話。
- 成果物: tools/release/owner-migration-rehearsal.sh
- 根拠: tools/release/owner-migration-rehearsal.sh:312（re-review 8 の New Breakage。Minor）
- kind: technical
- 処置: rejected: 本物の経路では既定に落ちない。`report_delivery_failure` の呼び手は `check_pending_ids_delivered` の本物の経路（270・281 行）だけで、それを呼ぶ `rehearse` の 379 行より前の 346 行が `export ASHIATO_BASE_URL="${ASHIATO_MIGRATION_BASE_URL:-http://127.0.0.1:18700}"` で送り先を決める。収集アプリは `--config-from-env` でこの値へ送るので、healthz を確かめる番地は送り先と同じ。312 行の `:-…18700` は未設定のときの控えにすぎない（151 行の `http://127.0.0.1:1` は 1 つのコマンドだけの環境で export しない）。self-test（505 行）は偽の経路で `die` の文だけを見る（`grep -n 'check_pending_ids_delivered\|ASHIATO_BASE_URL'` の出力は report.md の R51 の節）
- 判定: ADDRESSED（re-review 9 @107f3ec5db048226031bca2ee943eda76b29ce15）
