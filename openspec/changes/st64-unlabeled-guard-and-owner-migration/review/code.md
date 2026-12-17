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

## R5. PC の収集アプリの「署名ファイルが通れば、いつもどおり収集を始める」は、収集を始めたことを観測していない
- 成果物: crates/collector-windows/tests/st64_label_guard.rs:186-199 / crates/collector-windows/src/main.rs:16
- 根拠: 作業木で `guard_official_startup(&args, channel)?;` の直後に `if std::env::var_os("ZZ_NEVER").is_none() { return Ok(()); }` を足し（守りを通った後は何もせずに終わる。実行後に戻した）、`cargo test -p ashiato-collector-windows --test st64_label_guard` → `8 passed; 0 failed`。この試験は rc=0 と `unlabeled_build` が無いことしか見ていない。「正式版の置き場でない置き場では確かめない」（225-236 行）も同じ観測。`--scheduled` で設定が無いので、もともと何も始めずに終わる形とみられる（推測。起動の中を追っていない）。Rig は常に `ASHIATO_CONFIG_FROM_ENV=1` と `ASHIATO_STATE_DIR` を渡すので（`st64_label_guard.rs:56-57`）、`st64_label_guard.rs` の試験は本番の置き場の決め方（`config.rs` の `resolve_state_dir`）を通らない。Windows の `runtime_windows.rs` が補うかは見ていない
- kind: technical
- 提案: 署名ファイルが通る場合に、収集の始まりの印（ログの行・未送信の置き場ができる・送り先への要求）を見る。印の無い起動（`--config-from-env` 無し）の 1 本を足す
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 1 @e7239a4e01c948e7d0f0f6c7142ceab159324647）
- 判定: ADDRESSED（re-review 4 @e4293fcb9cd848b548ce8c0d4ffca4ff9dfa05ab）

## R6. PC の収集アプリの守りは置き場を字面で比べるので、`..` を含む置き場の指定や `LOCALAPPDATA` の無い起動で外れる
- 成果物: crates/collector-windows/src/label_guard.rs:10-13 / crates/collector-windows/src/main.rs:92-110
- 根拠: `should_verify` は `state_dir == root.join("ashiato/collector")`（`Path` の比較は `..` を解かない）。st64_label_guard.rs に一時の試験を足し（実行後に戻した）、署名ファイルの無い試験の組み立ての実行ファイルを、正式版の置き場と同じフォルダを指す `ASHIATO_STATE_DIR=<root>/official/ashiato/x/../collector` で起こす → `PROBE dotdot rc=Some(0) guarded=false`（守りが掛からず通る）。`LOCALAPPDATA` を外して起こす → `PROBE no_localappdata rc=Some(0) guarded=false`。Windows の大文字小文字・短い名前・ジャンクションの違いも同じく外れる見込み（Windows で走らせていない）。D19「署名ファイルの確かめを外す起動の引数・環境変数・設定を足さない」の抜け道になる（どちらの起動でも、この試験では書き込みまでは観測していない）
- kind: technical
- 提案: 比べる前に両方を正規化する（Windows では `std::fs::canonicalize` か、`..` を解いて大文字小文字を区別しない比較）。`LOCALAPPDATA` が読めない正式版は止まる側に倒す。`..` を含む指定の試験を足す
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 1 @e7239a4e01c948e7d0f0f6c7142ceab159324647）
- 判定: ADDRESSED（re-review 4 @e4293fcb9cd848b548ce8c0d4ffca4ff9dfa05ab）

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

## R9. 共有の署名の材料の「番号違い」「SHA-256 違い」は署名も壊れており、番号と SHA-256 の比較を独立に固定していない
- 成果物: docs/contracts/label-sig-vectors.json / tools/release/label-key.sh:73-95
- 根拠: python の `cryptography` で 4 件の署名を確かめると、「番号違い」「SHA-256 違い」「署名違い」の 3 件はどれも署名が通らない（署名した後に番号の行・SHA-256 の行を書き換えた材料）。署名だけを見て番号・SHA-256 を比べない確かめでも、材料の 4 件は全部期待どおりになる。Rust の側は単体の試験（`st64_label_rejects_wrong_number` など。正しい署名で期待する番号を変える）が補っているが、作る側の `label-key.sh verify` は期待する番号を受け取らず、番号を何とも比べない。「規則は 1 つ」（Global Constraints）の材料が、番号の規則を両側で揃えていない
- kind: technical
- 提案: 材料に「署名は正しいが、期待する番号（実行ファイルの SHA-256）が違う」の 2 件を足す（`number`・`sha256` の欄だけを変える）。両方の試験で当てる
- 処置: fixed 2.1
- 判定: ADDRESSED（re-review 1 @e7239a4e01c948e7d0f0f6c7142ceab159324647）
- 判定: ADDRESSED（re-review 2 @ada362712749ed565af8e85adc91d309c0546e0d）
- 判定: ADDRESSED（re-review 4 @e4293fcb9cd848b548ce8c0d4ffca4ff9dfa05ab）

## R10. インストーラの `last-received` の試験は、昇格の命令を見ていない
- 成果物: crates/installer/src/main.rs:4446-4453（`st64_setup_last_received_builds_server_command`）/ main.rs:3862-3864
- 根拠: 作業木で `"last-received" => commands::elevation_script(&executable, &["last-received", "--elevated"])` を `commands::uninstall_elevation_command(&executable)` に替え（昇格すると削除が走る形。実行後に戻した）、`cargo test -p ashiato-setup st64_setup_last_received_` → `1 passed`。試験は `commands::last_received_command` の引数が `["last-received"]` であることしか見ていない。tasks 10.2 は「サブコマンドが昇格の命令と `ashiato-server last-received` の命令を組む」
- kind: technical
- 提案: 昇格の命令を組む部分を純粋な関数に出し、`last-received --elevated` を組むことを試験で見る
- 処置: fixed 10.2
- 判定: ADDRESSED（re-review 1 @e7239a4e01c948e7d0f0f6c7142ceab159324647）
- 判定: ADDRESSED（re-review 2 @ada362712749ed565af8e85adc91d309c0546e0d）
- 判定: ADDRESSED（re-review 4 @e4293fcb9cd848b548ce8c0d4ffca4ff9dfa05ab）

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

## R20. `label-embed-check.sh` は CI の配布物の zip を、使い捨ての鍵も信じる組み立てで上書きし、それが下書きのリリースまで流れる（Task 4 F20・F10。CI の赤では捕まらない）
- 成果物: tools/release/label-embed-check.sh, crates/collector-windows/build.rs, crates/installer/build.rs
- 根拠: `label-embed-check.sh:67` は `$dir`（CI では `ci.yml:703` が渡す `$RUNNER_TEMP/package-windows`）の収集アプリの zip を取り、87-90 行でその zip に直に `zip -d` と `zip -j` を走らせる。差し込む実行ファイルは、作業用の木に `label-keys/temporary.pub` を足して組んだもの（80-81 行）。この置き場は `package-windows-release`（ci.yml:734）→ `package-artifacts` の `release-package`（ci.yml:961-964）→ `tools/release/draft.sh:63` の `gh run download --name release-package` → `gh release create` と流れ、キャッシュ `windows-package-*` にも残る。配る収集アプリがリポジトリの外の鍵も信じることになり、`specs/distribution/spec.md:70` の「配る組み立ては、リポジトリに置いた PC の公開鍵だけを信じる」に反する。加えて `crates/collector-windows/build.rs` の `STAMP_SOURCES`（インストーラの `INPUTS` も）に `tools/release/label-keys` が無い（両方の build.rs に `label-keys` は 0 件）。そのため commit していない鍵を焼き込んでも `.dirty` が付かず、`check-artifacts.sh` でも見分けられない。今の HEAD では R21 の `/usr/bin/zip` が先に die するので赤になるだけだが、R21 だけを直すとこれが表に出る（確かさ 4。経路はコードで追った）
- kind: technical
- 提案: 2 つの zip を `$work` へ写し、差し替え・署名・起動は写しで行う。self-test に「入力の置き場の zip の SHA-256 が前後で変わらない」ことの確かめを足す。`STAMP_SOURCES` と `INPUTS` に `tools/release/label-keys` を足す
- 処置: fixed 4.1
- 判定: ADDRESSED（re-review 2 @ada362712749ed565af8e85adc91d309c0546e0d）
- 判定: ADDRESSED（re-review 4 @e4293fcb9cd848b548ce8c0d4ffca4ff9dfa05ab）

## R21. `label-embed-check.sh` が Windows に無い `/usr/bin/zip` を名前で呼んでおり、package-windows が赤になる（Task 4 F21）
- 成果物: tools/release/label-embed-check.sh, tools/release/label-key.sh
- 根拠: `label-embed-check.sh:87,89` は `/usr/bin/zip` を直に書いている。windows-latest の Git Bash には zip が無い（`tools/release/build.sh:256-273` は PowerShell の `Compress-Archive` に切り替えている）。同じ job で、`tools/release/label-key.sh:33` の `/usr/bin/zipinfo -1`（`package.sh --test-build` の署名と `label-embed-check.sh:100` が通る）と `label-embed-check.sh:86` の `strings` も、Windows で動くかが確かめられていない。Windows の CI で既に動いている形は `/usr/bin/unzip -Z1`（`install-check.sh:1808`・`check-artifacts.sh:300`）（確かさ 4 が zip、2 が zipinfo・strings）
- kind: technical
- 提案: zip の組み直しは build.sh と同じく PowerShell に寄せる（R20 の写しに対して行う）。`zipinfo -1` は `unzip -Z1` に替える。`strings` は Windows の runner で動く形（grep -c の生の比べなど）にするか、在ることを確かめる
- 処置: fixed 4.1
- 判定: ADDRESSED（re-review 2 @ada362712749ed565af8e85adc91d309c0546e0d）
- 判定: ADDRESSED（re-review 4 @e4293fcb9cd848b548ce8c0d4ffca4ff9dfa05ab）

## R22. `label-embed-check.sh --self-test` の否定の段は、どの理由で落ちても合格になり、「別の鍵を通したら止める」判定を一度も通らない（Task 4 F14・F18）
- 成果物: tools/release/label-embed-check.sh
- 根拠: 58 行の否定の例は出力を捨て、rc が 0 でなければ合格とする。別の鍵の署名を置いたうえで `LABEL_EMBED_SIGN_PRIVATE=$private2` で署名し直すので、偽の実行ファイルは 106 行の肯定の起動の段で落ちる。127-128 行の「別の鍵を通したら die」は self-test の中で一度も走らない。偽の実行ファイル（22-27 行・36-40 行）は SHA-256 も照らさない（F15 の self-test 側の残り）（確かさ 3）
- kind: technical
- 提案: 否定の例では die の理由の文を照らし、肯定の起動を通ったうえで別の鍵の段で止まる組み合わせを作る。127 行の die を外すと self-test が落ちることを確かめる
- 処置: fixed 4.1
- 判定: ADDRESSED（re-review 2 @ada362712749ed565af8e85adc91d309c0546e0d）
- 判定: ADDRESSED（re-review 4 @e4293fcb9cd848b548ce8c0d4ffca4ff9dfa05ab）

## R23. インストーラの repair の試験は `should_check` しか見ず、秘密を作り直す前に止まることを固定していない（D26）
- 成果物: crates/installer/src/lib.rs, crates/installer/src/main.rs
- 根拠: `crates/installer/src/lib.rs:86` の repair の試験は `should_check("repair", …)` が真であることだけを見る。`main.rs:3704` の呼び出し（サービスを止める・秘密を作り直す前の確かめ）を消しても、最後の `install(…, "repair")` が守るので試験は緑のまま。D26 の「書き換える前に止まる」が固定されていない（確かさ 3）
- kind: technical
- 提案: repair の入口の順（確かめ → 停止・秘密の作り直し）を純粋な関数に分けて試すか、確かめが失敗したときに秘密の作り直しの関数が呼ばれないことを見る試験を足す
- 処置: fixed 6.1
- 判定: ADDRESSED（re-review 2 @ada362712749ed565af8e85adc91d309c0546e0d）

## R24. `last-received` の問い合わせは `core.event` 全体を端末ごとに配列へ積んでから先頭を取る（Task 10 F11）
- 成果物: crates/server/src/lib.rs
- 根拠: `crates/server/src/lib.rs:706` の `(array_agg(event_time ORDER BY …))[1]` は、端末ごとの全部の `event_time` を配列にしてから 1 つを取る。必要なのは最大値だけで、本人の DB の件数では一度きりの `last-received` に余計なメモリと時間がかかる（確かさ 3）
- kind: technical
- 提案: `max(event_time)`（と同じ行の `ingest_time` が要るなら `DISTINCT ON` か `ORDER BY … LIMIT 1` の側副問い合わせ）にする
- 処置: fixed 10.2
- 判定: ADDRESSED（re-review 2 @ada362712749ed565af8e85adc91d309c0546e0d）
- 判定: ADDRESSED（re-review 4 @e4293fcb9cd848b548ce8c0d4ffca4ff9dfa05ab）

## R25. 小さな残り（package.sh の秘密の鍵の後始末・インストーラの SHA-256 の失敗の文言・手順書の検査の `$TMPDIR`）
- 成果物: tools/release/package.sh, crates/installer/src/main.rs, tools/check-owner-migration-doc.sh
- 根拠: (1) `tools/release/package.sh` の `trap … RETURN` は die（exit）の経路では走らない。組み立てが落ちると使い捨ての秘密の鍵が `$TMPDIR` に残る（Task 4 F8）。(2) `crates/installer/src/main.rs:2686` の `executable_sha256` が失敗すると「… を読めない」がそのまま出て、D5 の形（版・定型文・理由）にならない（Task 6 F5）。(3) `tools/check-owner-migration-doc.sh:46` が素の `$TMPDIR` を使うので、`set -u` の下で未設定だと落ちる（Task 11 F6。CI からは呼ばれず、影響は手元だけ）（確かさ 3）
- kind: technical
- 提案: (1) `trap … EXIT` か、die の前に消す。(2) 失敗を D5 の文言の形で包む。(3) `${TMPDIR:-/tmp}` にする
- 処置: fixed 4.1
- 判定: ADDRESSED（re-review 2 @ada362712749ed565af8e85adc91d309c0546e0d）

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

## R27. 文書は「起動せず／前の版のままにしてください」と利用者に指示しているが、実際は収集アプリが自分で起動を拒み、前の版に戻す手順も抜けている（Task 11 F11 の残り）
- 成果物: docs/collector-setup.md, docs/owner-migration.md
- 根拠: `docs/collector-setup.md:93` は、収集アプリが自分で断る動き（D5）を利用者がする操作として書いている。`docs/owner-migration.md:21` では、その直前に `--install-autostart` で自動起動を新しい実行ファイルへ向けている。「前の版のまま」に戻すには、古い実行ファイルで `--install-autostart` を掛け直さなければならないが、その手順が無い（確かさ 4。読んだ）
- kind: technical
- 提案: 「署名を確かめられないと収集アプリは起動しません」と、起きることとして書く。owner-migration §3 には、古い実行ファイルで `--install-autostart` を掛け直して前の版に戻す手順を足す
- 処置: fixed 11.1
- 判定: ADDRESSED（re-review 3 @c0a669f4c227456b00331160d63909dd9edd0b38）

## R28. 携帯の入れ直しのエミュレータの証跡が R2 の直しより前の head のもので、上書きが断られた理由も照らしていない（Task 13 の ⚠️）
- 成果物: tools/android-st64-reinstall.sh
- 根拠: 13.1 の実地の証跡は 6d1127946・72aad4b06 のもので、R2 の直し（df3c481b7。`判定できない` と届いた時刻の条件）より前になる。`tools/android-st64-reinstall.sh:280` は `adb install -r` が失敗したことだけを見ていて、失敗の理由（`INSTALL_FAILED_UPDATE_INCOMPATIBLE` の鍵の違いか、版の下げか）は照らしていない。Scenario「鍵の違う版は、上書きでは入らない」は、別の理由の失敗でも緑になる（確かさ 3）
- kind: technical
- 提案: `adb install -r` の出力に `INSTALL_FAILED_UPDATE_INCOMPATIBLE` があることを確かめる。今の head で `scripts/verify-run 13.1` を走らせ直す
- 処置: fixed 13.1
- 判定: ADDRESSED（re-review 3 @c0a669f4c227456b00331160d63909dd9edd0b38）
- 判定: ADDRESSED（re-review 4 @e4293fcb9cd848b548ce8c0d4ffca4ff9dfa05ab）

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
