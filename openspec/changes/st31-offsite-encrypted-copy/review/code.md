<!-- 処置の判定: re-review -->
# code-verify — st31-offsite-encrypted-copy

検証した木: `870a8bf3b`（`feat/st31-offsite-encrypted-copy`。origin/main より 61 先・7 後ろ）。作業ツリーで一時に変えたものはすべて戻した。前後で `git status --porcelain` は空、`git diff` の sha256 も同じだった。

## 申告

- 申告: **22/22**（`tasks.md` の `[x]` は 1.1〜11.1 の 22 件。`[ ]` は 12.1 の 1 件で、物理の確認待ち）。`evidence.jsonl` でも、22 件すべての最後の記録が PASS
- 検証コマンド: 各 Task の本文のとおり。restic の lock と自己検査、`st31-offsite-env.sh --self-test`、`check-vulns` / `check-licenses`、`check-offsite.sh`（`--self-test` と本番の走り）、`cargo test -p ashiato-server|ashiato-setup st31_*` と `-- --list` の本数、`st30_`、Windows 向けの `cargo clippy`、`check-openapi` / `check-log-private`、`install-check.sh --self-test` / `--check-coverage`、文書の grep と `check_chain.py`、`ci.yml` の grep、`check_scenarios.py`、`cargo test --workspace`

## 実測

| 項目 | 検証コマンドの rc（実測） | 主張と実体 | 指摘 |
|---|---|---|---|
| 1.1 | `restic.sh --self-test` 0、lock の grep 0。指紋 3 件は GitHub から独立に落として計算し、公式の SHA256SUMS とも一致 | 一致 | — |
| 1.2 | `st31-offsite-env.sh --self-test` 0 | 一致 | — |
| 1.3 | `check-vulns.sh --self-test` 0、`check-licenses.sh` 0 | 一致 | — |
| 2.1 | `st31_spawn_` 2 本、全体で 0 | **不一致**（`curl` を拒まない） | R5 |
| 2.2 | `check-offsite.sh --self-test` 0、**`check-offsite.sh` は 1** | **不一致** | R6 |
| 3.1 | `st31_key_` 6 本（下限 4）、Windows 向けの clippy 0 | 一致 | — |
| 4.1〜4.4 | setup の `st31_key_` 5、`st31_dest_` 10、`st31_lifecycle_` 2、`st31_repo_new_` 1（どれも下限ちょうど）、全体で 0 | 4.2 の `backup-encrypt` で**不一致** | R3 |
| 5.1 | `st31_restic_` 3 本、全体で 0 | **不一致**（受け口が無くても通る。引数を見ていない） | R7・R9 |
| 5.2 | `st31_target_` 9 本、全体で 0 | **不一致**（確かめが送る経路に無い） | R2 |
| 6.1 | `st31_local_enc_` 16 本、`st30_` 256 本、全体で 0 | **不一致**（組を取る流れを通らない） | R8 |
| 6.2 | `st31_decrypt_` 2 本、全体で 0 | **不一致**（解いた組の目録が暗号文のまま） | R4 |
| 7.1 | `st31_send_` 29 本、全体で 0 | **不一致**（本番から起きない） | R1・R9・R10 |
| 8.1 | `st31_retention_` 20 本、全体で 0 | 値が固定されていない | R9・R10 |
| 9.1 | `st31_status_` 10 本、`check-openapi` 0、`check-log-private` 0 | 状態を書く `Sender` が本番に無い | R1 |
| 10.1 | `install-check.sh --self-test` 0 | 一致 | — |
| 10.2 | `--self-test` 0、`--check-coverage` 0（114 Scenario） | **Windows の通しは未実測（実装者の報告でも未実行）** | R11 |
| 10.3 | 文書の grep 0、`check_chain.py` 0 | 一致 | — |
| 10.4 | `ci.yml` の grep 0 | 一致 | — |
| 11.1 | `check_scenarios.py` 0、`cargo test --workspace` 0（859 秒、`.superpowers/sdd/logs/20261212-091908-ct.log`）、Windows 向けの clippy 0 | 2.2 の検査が今は落ちる | R6 |

**検証コマンドの rc は 21/22 が申告と一致する。** ただし Scenario の主張まで見ると、不一致は 12 件ある（R1〜R12）。捏造や空の試験は無い。ずれの大半は「試験は部品の純粋な関数を見ているが、主張は本番の経路のこと」という階層の違いから出ている。

---

## R1. 拠点外へ送る仕事がサーバの本番から一度も起きない（`Sender` がどこからも作られていない）
- 成果物: crates/server/src/offsite/sender.rs / crates/server/src/service.rs / crates/server/src/backup/run.rs / tools/release/install-check.sh
- 根拠:
  - **配線を grep した。** `grep -rn "BackupNotice\|SenderConfig\|offsite::sender\|sender::Sender\|OFFSITE_URL\|OFFSITE_PASSWORD\|OFFSITE_DAY_LIMIT" crates/server/src`（`sender.rs` を除く）の当たりは、`backup/status.rs:156`（`ASHIATO_OFFSITE_YEN_PER_GB_MONTH`）の 1 件だけだった。サーバは `ASHIATO_OFFSITE_URL` も `ASHIATO_OFFSITE_PASSWORD` も読まない。`Sender::new` を呼ぶのは `sender.rs` の試験だけで、ST30 の回の終わり（`backup/run.rs`）から `BackupNotice` も出ていない
  - **状態と控えを書く所。** `offsite/status.json` と `offsite/state.json` を書くのは、`Sender::persist_status`（`sender.rs:100〜302`）と `target::record_repository`（呼び出し元は `sender.rs:226`）と `write_receipt` だけ。本番の起動 `service.rs:833〜851` がするのは、鍵の取り込みと控えを外すことだけだった
  - **起きること。** 組を取っても拠点外へは何も届かない。`GET /backup-status` の `offsite` も書かれないまま残る
  - **Windows の通しも通らない。** `install-check.sh:1561` は `status.json` の `repo_missing` を見るが、これを書く経路が無い（R11）
  - **試験の形。** `st31_send_*` は試験の中で `Sender` を組み、`receive` を直に呼んでいる（`sender.rs:713〜1121`）
- kind: technical
- 提案:
  - サーバの起動で設定から `SenderConfig` を組み、ST30 の回の終わりから `BackupNotice` を渡す
  - 配線を通る試験を 1 本以上置く（設定だけでサーバを起こし、完全を 1 回取ると rest-server にスナップショットができる）
  - 「確かめの通った完全の組が拠点外の保管庫に届く」の印はその試験へ移す
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 4 @f5b2866fe7624f56bf51f7a30cb7ac3e181cab2f）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）
- 判定: ADDRESSED（re-review 15 @db908834501377f37280b50dd1e6e9d7a0f8bd68）
- 判定: ADDRESSED（re-review 16 @64a43a50caeafe5069d17bc7d9ef2517df12e190）
- 判定: ADDRESSED（re-review 17 @89490edd490da564728288b231d39d571335aaeb）

## R2. 私設網の確かめ・保管庫の id の照合・URL を替えたときの扱いが、送る経路に無い（id の違う保管庫へ送り、状態は `ok`）
- 成果物: crates/server/src/offsite/target.rs / crates/server/src/offsite/sender.rs:219〜227 / crates/server/src/st31_offsite_tests.rs:203〜340
- 根拠:
  - **ガードの呼び出し元が無い。** `grep -rn "addresses_are_private\|is_ip_allowed\|repository_action\|receipt_matches" crates/`（試験を除く）の当たりは、`target.rs` の定義だけだった。`send_set` は控えが無ければ `init` して控えるだけで、名前解決も id・URL の照合もしない
  - **私設網の外へ送れている。** `ASHIATO_OFFSITE_ALLOWED_NETS` を設定しないまま（`$TMPDIR/st31-offsite.env` に無い）、`127.0.0.1` の rest-server へ送る `st31_send_verified_full_is_selected` が全体の試験で ok だった
  - **id の違う保管庫へ送る。** 一時の試験（`sender.rs` の試験の mod に足して走らせ、戻した）で確かめた。1 回送って控え（id `0e6134ca…`）を作り、保管先を別の保管庫（id `3ab14c7b…`）へ替えて完全を渡した。結果は `receive = Ok(())`、別の保管庫のスナップショット 1、`status = ok` だった。`repo_mismatch` が起きない
  - **URL を替えたとき。** 控えが残るので `init` を飛ばす（`sender.rs:224`）。spec の「新しい場所に初めて繋ぐのと同じに扱う」と違う
  - **印の先。** `st31_offsite_tests.rs:253・267・288・326` は純粋な関数 `repository_action` の戻り値しか見ていない
- kind: irreversible
- loss: exported
- 提案:
  - `send_set` の初めに、名前解決と範囲の確かめ（`addresses_are_private`）を入れる
  - 続けて、`repository_action(控え, URL, 見えた id)` で `Use` / `Create` / `Mismatch` / `Missing` に分ける
  - 印は本物の rest-server を使う試験（id の違う保管庫・URL の差し替え・許していないアドレス）へ移す
- 処置: escalated

## R3. `backup-encrypt on|off` が `server.json` に真偽値を書き、サーバは `settings_malformed` で起動を拒む
- 成果物: crates/installer/src/offsite.rs:196〜199 / crates/installer/src/main.rs:3889〜3890 / crates/server/src/service.rs:218〜234 / crates/server/src/main.rs:22〜27 / tools/release/install-check.sh:400・1525
- 根拠:
  - **一時の試験で確かめた**（installer と server に足して走らせ、戻した）。`set_encryption(&{"OTHER":"x"}, true)` は `{"ASHIATO_BACKUP_ENCRYPT":true,"OTHER":"x"}`（JSON の真偽値）を書いた。そのファイルをサーバの `load_settings` で読むと `Err("settings_malformed")` になった
  - **サーバが止まる経路。** `load_settings` は文字列でない値を `Malformed` にする（`service.rs:229`）。`main.rs:22〜27` は `prepare_service` が失敗すると `SETTINGS_REFUSED` を立て、SCM に「止まった」を返して終わる。`off` も `false` を書くので同じ。仮に読めても、`run.rs:265` は `== Some("true")` で比べている
  - **Windows の通しも通らない。** `python3 -c 'import json; print(json.loads("{\"A\": true}").get("A",""))'` は `True` を出す。`install-check.sh:400` の `setting` も同じ形なので、`:1525` の `== true` は通らない
  - **印の先の試験**（`st31_dest_encryption_can_be_disabled`・`st31_dest_rerun_keeps_encryption_setting`）は JSON の値を比べるだけで、サーバが読めるかは見ていない
- kind: irreversible
- loss: uncaptured
- 提案:
  - `Value::String("true"/"false")` で書く
  - installer が書いた `server.json` をサーバの `load_settings` に通す試験を置く（ST59 の `st59_settings_writes_a_file_loadable_by_load_settings` と同じ形）
  - `install-check.sh` の比べ方と、encrypt-on の後の `wait_healthz` も直す
- 処置: escalated

## R4. `backup-decrypt` で解いた組の `manifest.json` が暗号文のまま残り、ST30 の組の形にならない
- 成果物: crates/installer/src/offsite.rs:101〜120 / crates/server/src/backup/run.rs:2137 / docs/backup-restore.md
- 根拠:
  - **両側の扱いが合わない。** サーバは目録を `encrypt_bytes(&bytes, &part.join("manifest.json"), key)` で暗号化して書く（`run.rs:2137`）。installer の `decrypt_tree` は、`encryption.json` と `manifest.json` を解かずにそのまま写す
  - **一時の試験で確かめた。** サーバの `encrypt_bytes` / `encrypt_file` / `EncryptionMark::new` で作った組を、installer の `decrypt_backup_set` に渡した。結果は `Ok(())` で、`record` は `"private activity"` に戻った。しかし `manifest.json` の先頭は `"age-encryption.org/v1\n->"` のままで、出力には `encryption.json` も残った
  - **印の先の試験がずれを隠している。** `st31_decrypt_correct_paper_key_is_accepted` は平文の `manifest.json` を置いている。tasks の「Task 6.1 で作った暗号化した組の材料を使う」も守られていない。もう 1 つの印の `encryption_tests.rs:42〜52` は、1 つのファイルの往復だけを見る
  - **起きること。** 火事の後に紙の鍵で解いても、ST30 の手順は目録を読めない
- kind: technical
- 提案:
  - `manifest.json` も解き、`encryption.json` は出力に写さない
  - 印の先の試験は、組を取る流れで作った暗号化した組を材料にする。出力は、暗号化していない組とファイルの一覧・目録の中身で比べる
- 処置: fixed 6.2
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 4 @f5b2866fe7624f56bf51f7a30cb7ac3e181cab2f）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 6 @d3732926eef4b6638abeb6cdee807919bcf043b1）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 14 @19b21b4aed1f8a5dc6660aacdf7760e180529319）
- 判定: ADDRESSED（re-review 15 @db908834501377f37280b50dd1e6e9d7a0f8bd68）

## R5. `spawn.rs` は一覧の外の実行ファイルを拒まない。印の先の試験も `curl` を渡していない
- 成果物: crates/server/src/spawn.rs:17〜23 / crates/server/src/st31_tests.rs:12〜17
- 根拠:
  - **コードの形。** `command` は `let _ = executable; Ok(Command::new(path))` で、どのパスでも受ける
  - **一時の試験で確かめた。** `command(Executable::Restic, Path::new("curl"))` は `is_ok = true` だった
  - **印の先の試験。** spec の Scenario は「`curl` を渡すと起こさずに誤り」だが、試験は `pg_dump` を渡して通ることしか見ていない
- kind: technical
- 提案: 次のどちらかにする（どちらかは spec の主張で決まる）
  - 列挙ごとに許すファイル名を照らし、外れれば誤りにする
  - D13 と Scenario の文を、列挙型で担保する形に書き直す
- 処置: fixed 2.1
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）

## R6. Task 2.2 の `tools/check-offsite.sh` が今の木では rc=1。見る範囲に、サーバの依存の `crates/offsite-key` が入っていない
- 処置: fixed 2.2
- 成果物: tools/check-offsite.sh:37〜51 / crates/server/src/offsite/restic.rs:335 / .github/workflows/ci.yml:235
- 根拠:
  - **今の木で落ちる。** `tools/check-offsite.sh` は rc=1 で「NG ./crates/server/src/offsite/restic.rs」を出す。当たっているのは `fn command(&self) -> Result<std::process::Command>` の型の名前
  - **証跡が古い。** この行は `0833bdf54`（2026-12-12 03:24 +0900）で入った。2.2 の最後の PASS（2026-12-11T12:00Z）より後で、11.1 も `check-offsite` を走らせ直していない。CI では `ci.yml:235` で落ちる
  - **範囲の外を複製で確かめた**（`git ls-files` の複製）。`restic.rs` の型の名前だけを直した複製は rc=0 になる。そこで `crates/offsite-key/src/lib.rs` に `Command::new("curl")` を足しても、rc=0 のままだった。`crates/server/src/offsite/target.rs` に足すと rc=1 になる。検査の `find` の対象は server・build-stamp・update-check・winsvc で、`offsite-key` が入っていない
- kind: technical
- 提案:
  - `restic.rs` は `spawn` の型の別名を返すか、検査が `Command::new` だけを見る形にする
  - 見る範囲は、サーバの依存の workspace の crate を `cargo metadata` から組む
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）

## R7. 受け口を使う拠点外の試験 22 本が、rest-server の受け口が無いと黙って通る（tasks.md の「無ければ落ちる（飛ばさない）」に反する）
- 処置: fixed 7.1
- 成果物: crates/server/src/offsite/sender.rs:583〜616 / crates/server/src/st31_offsite_tests.rs:25〜30 / openspec/changes/st31-offsite-encrypted-copy/tasks.md:10
- 根拠:
  - **受け口の環境を外して走らせた。** `ASHIATO_TEST_RESTIC` / `_REST_URL` / `_REST_PASSWORD` / `_REST_DATA` を外し、`cargo test -p ashiato-server -- st31_send_ st31_restic_ st31_status_ st31_target_ st31_retention_` を走らせた。rc=101 だったが、落ちたのは `expect` で止まる `st31_retention_` の 19 本だけ。`st31_send_` / `st31_restic_` / `st31_status_` の 42 本はすべて ok だった
  - **黙って抜けた本数。** そのうち `integration_sender` を呼ぶ 20 本（send 11・status 9）と、`test_restic_target` を呼ぶ 2 本は、`let Some(...) = ... else { return; }` で何も確かめずに抜けている。数えた結果は、ソースから試験ごとに呼び出しを拾ったもの
- kind: technical
- 提案: retention と同じく `expect` で落とす。CI の `rust` の job は受け口を起こす（Task 10.4）ので、落としても CI は赤くならない
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R8. `st31_local_enc_` の 16 本は、組を取る流れを通らない（設定の暗号化を効かなくしても全部通る）
- 処置: fixed 6.1
- 成果物: crates/server/src/backup/encryption_tests.rs / crates/server/src/backup/run.rs:265・2137
- 根拠:
  - **壊して走らせた**（作業ツリーで一時に変え、戻した）。`run.rs:265` を `let encryption_requested = false && …` にし、`run.rs:2137` の目録を平文で書くようにした。この状態で `cargo test -p ashiato-server -- st31_local_enc_ …` を走らせると、16 本すべてが ok だった
  - **暗号化した組を取る試験が無い。** `grep -rn "local_encryption" crates/server/src` の当たりは、`run.rs` の欄と、その使い方・設定から組む所（`:151〜153・266〜289`）、`sender.rs:102`、`offsite/status.rs` だけ。試験の側には無い
  - **階層の違い**（読んだ結果。上の実行と合わせて示す）:
    - `:63〜71`「既定では暗号化しない」は `fs::copy` の結果を比べるだけ
    - `:120〜130`「共有する」は指紋が同じかどうかだけ
    - `:93〜118`「空きが組より小さくても」に空きの差し込みは無い
    - `:132〜142`「増分を順に組み直すと DB になる」は 1 つのファイルの往復だけ
    - `:232〜245`「鍵を読めない回」は自分で組んだ struct の値を見るだけ
- kind: technical
- 提案:
  - ST30 の組を取る試験（DB つき）に `local_encryption: Some(key)` の形を足し、15 本の Scenario をその流れで確かめる
  - 暗号化の部品の往復の試験は、印を外して下支えにする
- 判定: NOT ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）: encryption_tests.rs の 16 本は部品を直に呼ぶままで、run_to や設定の暗号化を通す試験が無い
- 判定: NOT ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）: encryption_tests.rs の差分は指紋 assert 2 行のみ。暗号化を効かなくして落ちる試験は無い
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 4 @f5b2866fe7624f56bf51f7a30cb7ac3e181cab2f）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R9. 送る・保持・restic の Scenario の多くで、印の先の試験が主張を見ていない
- 処置: fixed 7.1
- 成果物: crates/server/src/offsite/sender.rs / crates/server/src/offsite/retention.rs / crates/server/src/st31_offsite_tests.rs
- 根拠:
  - **受け口が無くても通る純粋な関数の試験。** R7 の受け口なしの走りで、次の印の先の試験はすべて ok だった。どれも、送り直し・重複の除去・`pg=17` のスナップショット・区切りを外すことを起こしていない
    - `sender.rs:995` 送り直さない（`part_plan`）
    - `:1041` 重複の除去（`part_plan`）
    - `:1081` DB の大きな版の印（自分で書いたタグの列を読み直すだけ）
    - `:1091` 区切りが外れる（`snapshot_has_set`）
    - `:865` 拠点外は暗号化（`configuration_status`）
    - `:887` 鍵が無ければ未設定（`materialize`）
    - `:1060` 一時の写しは次の起動で消える（ディレクトリがあることだけ）
  - **値を変えても通る。** R10 で、`:1021`（1 時間）と `retention.rs:590`（中身が消える。`--max-unused 0` を `5%` にしても ok）は値を変えても通った
  - **同じ入力の 3 本。** retention の 3 本（`retention.rs:628・651・667`）は入力が同じ（`["2025-11-16","2026-11-20"]`・`Ahead`・`2025-11-10`）。延ばす日数の −1 を外しても 3 本とも ok だった（R10）。2 回目の停止を作っていない
  - **507 の差し込みが無い。** `grep -c 507 crates/server/src/offsite/retention.rs` は 0 だった。tasks 8.1 の差し込みが無いまま、`:817` に印が付いている
  - **引数を見ていない。** `st31_offsite_tests.rs:122`「restic の引数にパスワードと鍵が無い」は、受け口なしで ok だった。中身は `init` と `snapshots` を呼ぶだけで、引数を見ていない
- kind: technical
- 提案:
  - 印を、主張を観測する試験へ移す
  - restic は、`spawn` の `Command` の `get_args()` に鍵と合言葉が無いことを見る
  - retention は、2 回目の停止・507・pack が減ることを rest-server で作る
  - sender は、途中で止めた後に確定した区切りのスナップショットが増えないことを見る
- 判定: NOT ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）: 送り直し・重複の除去・pg=17・区切りを起こす試験の追加が diff にも報告にも無い
- 判定: NOT ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）: 送り直し・重複除去・pg=17・区切りを起こす試験の追加が差分に無い
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R10. 本人の決定と design の値を書き換えても、通る試験がある
- 処置: fixed 8.1
- 成果物: crates/server/src/offsite/sender.rs:13・154・530〜534 / crates/server/src/offsite/restic.rs:133・137 / crates/server/src/offsite/retention.rs:287
- 根拠:
  - **値を変えて走らせた**（作業ツリーで一時に変え、全部戻した）。`st31-offsite-env.sh up` の rest-server に対して `cargo test -p ashiato-server -- st31_retention_ st31_send_ st31_status_` を走らせた結果は、**59 passed / 0 failed** だった
  - **変えた値。** 次の 5 つ
    - 試し直しの間: 1 時間 → 2 時間（`sender.rs:154`）
    - 昼の終わり: 24 時 → 23 時（`:533`。Q11 の 8:00〜24:00）
    - 区切り: 2 GB → 1 GB（`:13`。D7）
    - prune: `--max-unused 0` → `5%`（`restic.rs:133`。D10）
    - 延ばす日数: 「P から J までの日数 − 1」→「− 0」（`retention.rs:287`。Q14・Q15・D23）
  - **`/12` は別。** `/12` → `/6`（D11）では 5 本が `SendFailed` で落ちた。k は ISO 週から 1〜12 で出す（`retention.rs:196`）ので、k>6 の週で restic の引数が不正になったと読む（推定）。12 分の 1 という値そのものを見る試験ではない
- kind: technical
- 提案: 次を確かめる試験を足す
  - `retry_after` が 3600 秒であること
  - 23:59 と 0:00 の `upload_limit`
  - `default_part_bytes()` が 2 GiB であること
  - `prune` の引数
  - P と J が 10 日離れたとき、境目をまたぐ写しが 9 日だけ長く残り、10 日目に外れること（rest-server で）
- 判定: NOT ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）: 2 GiB の既定を固定する assert 1 件のみ。restic.rs:133・137、retention.rs:287 の値を固定する試験が無い
- 判定: NOT ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）: 足したのは定数 READ_DATA_SUBSET_DENOMINATOR（restic.rs:552）と 2 GiB の assert のみ。format! の結果や 12 か月の境目（retention.rs:287）は固定されず、値を変えて走らせた証跡も無い
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R11. Task 10.2 の Windows の通しは実測が無く、今の木では R1・R3 で落ちる見込み
- 処置: escalated
- 成果物: tools/release/install-check.sh:1475〜1609 / openspec/changes/st31-offsite-encrypted-copy/tasks.md:121〜123
- 根拠:
  - **CI も PR も無い。** `gh run list --branch feat/st31-offsite-encrypted-copy` は空で、`gh pr list --head feat/st31-offsite-encrypted-copy` も `[]` だった
  - **実装者も未実行と書いている。** `.superpowers/sdd/st31-task-10/task-10-report.md:49・63` は「未実行: Windows runner 上の実地通し（CI 専用）」と書く。`task-10-re-review-1.md:17` も「CI の初回が実測になる」と書く。題が「実測する」のコミット `147e8041b` も、変えたのは `install-check.sh`・`ci.yml`・文書だけ
  - **[x] の根拠。** 10.2 の `[x]` の根拠は、`--self-test` と `--check-coverage`（印の名前があるかを見る）の rc=0 だけ
  - **今の木で落ちる所。** `install-check.sh:1525` の `== true` は R3 で、`:1561` の `repo_missing` は R1 で通らない
- kind: premise
- 提案: R1・R3 を直してから PR の CI の `install-windows` を走らせ、その結果を 10.2 の証跡にする。それまで 10.2 は `[ ]` に戻す

## R12. 拠点内の組の鍵の導き方（HKDF の後の指紋）は server と installer の 2 か所に別々にあり、固定する試験が無い
- 処置: fixed 6.1
- 成果物: crates/server/src/backup/encryption.rs:13〜32 / crates/installer/src/offsite.rs:45〜100
- 根拠:
  - **独立に計算した値と一致した。** Python（`hashlib` と `hmac` で HKDF-SHA256、`python3 -I`）で、試験鍵 `0123456789ABCDEFGHJKMNPQRSTVWXYZ` の値を出した。拠点外の鍵の指紋 `28f0d853`、導いた鍵の指紋 `e8822aff` で、一時の試験で出した Rust の `fingerprint()` と `key_fingerprint(key_from_text(..))` の値とも一致した
  - **2 か所の実装は今は合っている。** サーバで暗号化したファイルを installer が解けることは、R4 の一時の試験で確かめた
  - **固定値を置いた試験は無い。** `INFO`（`ashiato-local-sets-v1`）と bech32 を組む処理は 2 か所に別々に書かれている。installer の試験は自分の `age_identity` で暗号化した材料を使うので、片側を変えても試験は落ちない
  - age の受け手（Python で出した `age1x3nckud4…`）は、Rust の値と照合していない
- kind: technical
- 提案:
  - 導き方を共有の部品（`crates/offsite-key` など）に 1 つだけ置く
  - 2 つの指紋を固定値として試験に置く（受け手は Rust の値と照合してから置く）

---
- 判定: NOT ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）: 28f0d853/e8822aff など導いた鍵・指紋の固定値の assert が crates/ に無い
- 判定: NOT ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）: 固定値は server 側の試験（encryption_tests.rs:124〜127）だけ。installer 側（offsite.rs:45〜100）の導き方は固定されていない
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 6 @d3732926eef4b6638abeb6cdee807919bcf043b1）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 15 @db908834501377f37280b50dd1e6e9d7a0f8bd68）

## 手ごとの記録

- 手 1:
  - restic の lock の指紋 3 件は、GitHub から落とした `sha256sum` と公式の SHA256SUMS の両方に一致した
  - 鍵の指紋 2 つは、Python で独立に計算した値が Rust の値と一致した（R12）
  - 期待値を直書きした ST31 の固定値の試験は、`st31_key_parser_accepts_case_and_separators_but_rejects_confusables`（正規化の文字列）だけだった
- 手 2:
  - `restic.sh fetch` は、指紋を潰した lock で rc=1「指紋が違う」、正しい lock で rc=0 だった
  - `check-offsite.sh` は今の木で rc=1 だった。複製で `offsite-key` に `Command::new` を足しても rc=0 のままだった（R6）
  - `spawn` が守るはずの分岐は、そもそもコードに無い（R5）
  - 私設網と id の照合のガードは、送る経路に無い（R2）
- 手 3: `check_scenarios.py . st31-offsite-encrypted-copy` は rc=0（`scenarios: OK`）だった。ST31 の warn は sender の「区切りの大きさは試験で差し替えられる」1 件で、spec に無い印。印の先は、R4・R5・R7・R8・R9 の実行で確かめた
- 手 4:
  - **変えて走らせた値**: 次の 8 つ（R8・R10）
    - Q11 の 24 時
    - D7 の 1 時間と 2 GB
    - D10 の `--max-unused 0`
    - D11 の `/12`
    - Q14・Q15・D23 の「− 1 日」
    - Q1 の暗号化の切り替え（設定を効かなくする）
    - D5 の目録の暗号化
  - **読んで、固定されていると判断した値**（変えて走らせてはいない）:
    - Q4 の 12 か月の境（前日と同じ日を分ける 2 本）
    - Q11 の 8:00（7:59 と 8:00）
    - Q6 の 32 文字
  - **本番の経路に無いもの**: Q12（`repo_missing`）、Q16（URL の差し替え）、Q7・Q8・Q10 の送る側（R1・R2）
  - **見ていないもの**: Q6 の打ち直し 3 回（試験を読んだだけ）、Q9 の 100 円（状態の試験が通ることだけ）
- 手 5:
  - 22 件の検証コマンドを走らせた。`cargo test` の分は `--workspace` の 1 回と、接頭辞ごとの `-- --list` の本数で見た
  - rc≠0 は、2.2 の `check-offsite.sh` だけだった（R6）
  - 本数はどれも下限以上だった。server は spawn 2・key 6・restic 3・target 9・local_enc 16・send 29・retention 20・status 10・st30 256。setup は key 5・dest 10・lifecycle 2・repo_new 1・decrypt 2
  - 10.2 は実測が無い（R11）
- 手 6:
  - 他の手で見つけた経路のうち、記録や写しを失うもの:
    - 設定の型の違いでサーバが起きない（R3。uncaptured）
    - 取り違えた保管庫や私設網の外へ送る（R2。exported）
    - 早く外す誤りが入っても試験が止めない（R10）
    - 解いた組の目録が読めない（R4）
  - Q5 の申し送りは、`docs/handoff/ST32.md:3〜6` と `docs/stories/ST32.md` があることを確かめた
  - これらとは別に、隙間を独立に探しきってはいない。再起動をまたぐ時計の控え、応答が読めないとき、件数が合わないときは見ていない
- 手 7: 該当なし（`python3 scripts/plan_fix.py pending openspec/changes/st31-offsite-encrypted-copy` は `[]`、rc=0）

## code-verify の結論
- 結論: 申告と実測が不一致（12 件。R1〜R12）。検証コマンドの rc が違うのは R6 の 1 件で、ほかは rc=0 のまま主張を確かめていないか、本番の経路に無い。重いのは R1（送る仕事が本番から起きない）・R2（id の違う保管庫や私設網の外へ送る）・R3（`backup-encrypt` の後にサーバが起きない）
- 確かめた範囲: 22 件の検証コマンド（rest-server つきの `cargo test --workspace`・Windows 向けの clippy・各 `--self-test`・`check-*`・`check_scenarios`・`check_chain`）、restic の指紋と鍵の指紋の独立の計算、守るものを潰した複製での `restic.sh` と `check-offsite.sh`、受け口を外した拠点外の試験、作業ツリーで 8 つの値と分岐を一時に変えた ST31 の試験、一時の試験 5 本（spawn に `curl`・指紋・installer が書いた設定をサーバで読む・サーバの組を installer で解く・id の違う保管庫へ送る）、送る経路と設定の配線の grep
- 見ていない範囲: Windows の実機と CI の `install-windows`（資格情報ストア・ACL・サービスの起こし直し）、本人の機器の rest-server と Tailscale（12.1）、年をまたぐ保持の実時間の走り、2 GB を超える区切りの実際の送り、手 6 の再起動・応答が読めない・件数が合わない経路

## security review（9b644ff..d8d2ec4）

見た経路:
- `GET /backup-status`（既存の口に `offsite` の欄を足した）→ `backup::status::read_offsite` → `offsite/status.json`・`offsite/key.json` の決まった欄だけを返す。未ログインは 401、収集の token は 403 で欄が出ない（4）
- 起動時 `service.rs:833` → `offsite::key::load_or_import`（`settings\offsite-key.handoff` を読み、資格情報ストアへ）・`consume_new_repository_request`。ログは決まった語だけで鍵・URL・パスを載せない（3）
- 拠点内の暗号化を入れた回 `backup/run.rs:1303` → DB の平文の写しを `backups\staging\<組>` に置く → 確かめ・暗号化 → `run.rs:1442` で消す。途中で失敗すると消さない（R13。4）
- 拠点外へ送る・保持・restic（`offsite/sender.rs` `retention.rs` `restic.rs`）→ 本番のコードからどこからも呼ばれない（`grep 'Sender::\|offsite::sender\|offsite::retention\|offsite::restic'` が試験の外で 0 件。既出の R1）。秘密は引数でなく環境変数（`restic.rs:349`）（3）
- インストーラ `offsite-key new|enter` → 空のファイルを作って `icacls /inheritance:r`（サービスと Administrators だけ）→ 鍵を書いて rename → サーバが取り込んで消す。`test_hook!("KEY")` は `cfg(ashiato_test_build)` の外では `None`（`main.rs:18`）（3）
- `offsite-dest` → rest-server のパスワードは `rpassword` で読み、既存の `server.json`（ST55 の ACL）へ。端末に出すのは URL だけ（3）
- `backup-decrypt <組> <出力>` → `read_dir` で辿るので組の中の名前が出力の外へ出ない。出力先は本人が選ぶ（3）
- `winsvc::write_offsite_key` → `CRED_PERSIST_LOCAL_MACHINE`（移動プロファイルへ載らない）（2）
- 依存: `age 0.11.5`・`hkdf 0.12` と、その推移の 57 件はどれも crates.io（`Cargo.lock` の `source` が全件 registry）。名前の取り違えは見当たらない。restic は `tools/release/restic.sh` が lock の SHA-256 と照合してから置く（2）
- 開発用の `tools/st31-offsite-env.sh` は rest-server の docker を `-p $ASHIATO_REST_PORT:8000`（全アドレス）・既定のパスワードで起こすが、中身は試験の作り物だけ（2）
安全の決め手: 新しく外へ見える口は既存の `/backup-status` の欄の追加だけで、既存の画面のログインを必ず通る —— 確かさ 4。一時の試験（`st30_tests::status` に置き、走らせた後に戻した）で `offsite/status.json` に `key_fingerprint:"abcdef12"` を置き、ログインなし → `401 unauthorized`、`Bearer <収集の token>` → `403 forbidden`、どちらも本文に指紋が無い。ログインした cookie でだけ `offsite={…"key_fingerprint":"abcdef12"…}` が返った。外への送信先（rest-server・私設網の確かめ）は本番から起きないので、この差分では外へ出る経路そのものが無い（確かさ 3。R1 を直すと D2 の私設網の確かめと R2 がこの席の見る経路になる）
見ていない範囲: Windows の実機での ACL（`icacls` の結果・資格情報ストアをサービスのアカウントが読めること）、R1 を直した後の送る経路（平文の `offsite/staging` の後始末・`ASHIATO_OFFSITE_ALLOWED_NETS` の扱い）、`elevation_script` に渡す引数の引用

## R13. 拠点内の暗号化を入れた回が途中で失敗すると、DB の平文の写しが `backups\staging\<組>` に残り続ける（次の成功の回も、保持も消さない）
- 処置: fixed 6.1
- 成果物: crates/server/src/backup/run.rs
- 根拠: `run.rs:1303〜1313` で暗号化を入れた回は DB を `config.state_dir.join("staging").join(name)` へ平文で写す。消すのは最後まで進んだときの `run.rs:1442` の `remove_tree(&cleanup_stage)` だけで、その手前の早い戻り —— 増分の元を解けない（`:1328`）、`copied != Tool::Done`（`:1395`）、`pg_verifybackup` が通らない（`:1408`）、目録を読めない（`:1416`）、暗号化の途中の停止・失敗（`:1428` の `MediaCopyFailed`）—— はどれも消さない。`staging` を掃く処理は他に無い（`grep -rn '"staging"' crates/server/src` で試験の外は `run.rs:1305` の 1 件）。組の名前は回ごとに違うので、失敗するたびに写しが 1 つずつ増え、組の保持（ST30）の数える対象でもない。
  一時の試験（`st30_tests::run` に置き、走らせた後に戻した）で、`local_encryption` を入れた設定と偽の `pg_verifybackup` の `verify-fail` で 2 回取り、その後に成功の回を 1 回取った: `RESULT Err(VerifyFailed)` → `LEFT ["db/backup_manifest"]` → 2 回目の後 `LEFT2` が 2 件 → 成功の後も `LEFT3` が 2 件のまま（偽の道具なので中身は目録だけ。本物の `pg_basebackup` ならここに DB の全体が平文で残る）（確かさ 4）
  本人が拠点内の暗号化を入れる（Q1・D5「状態の置き場で扱う平文は DB の写しだけ」・手順 5「DB の一時の写しを消す」）のは平文を置かないためなので、入れているのに行動の履歴の全体が平文で期限なく残る。後で消した記録もこの写しには残り、端末やドライブを拾った人には暗号化した組より先にこちらが読める
- kind: technical
- 提案: `db_stage` を守る guard（`Drop` で `remove_tree`）にして、どの戻りでも消す。加えて、回の初めに `backups\staging` の下の前の回の残りを掃く（落ちた・止まった回の分）。失敗の分岐ごとに「`staging` が空」を見る試験を置く
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 4 @f5b2866fe7624f56bf51f7a30cb7ac3e181cab2f）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## /code-review（9b644ff..8832785）

見た: Claude Code の組み込みの `/code-review`（10 件）。写しは scripts/code_review_record.py

## R14. With local encryption on, every backup run is a full set. Incrementals never happen. `chain_end` reads `<set>/db/backup_manifest` raw and compares its SHA-256 to `db_manifest_sha256`, but `encrypt_db_tree` has replaced that file with age ciphertext and the stored hash is of the plaintext. The hashes never match, so `extendable` is always false. Fix: when the set has `encryption.json`, decrypt the manifest (`decrypt_bytes`) before hashing it and reading the end LSN.
- 処置: fixed 6.1
- 成果物: crates/server/src/backup/run.rs:1806
- 根拠: ASHIATO_BACKUP_ENCRYPT=true plus a stored key. A full set is taken on Sunday. On Monday an incremental is requested: chain_end hashes the ciphertext, gets a mismatch and returns None, so parent=None and a full set is taken. Every day writes a full DB copy, which uses up disk and breaks D11.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 4 @f5b2866fe7624f56bf51f7a30cb7ac3e181cab2f）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R15. The decrypted parent manifest handed to pg_basebackup is at the wrong path. `decrypt_db_tree(parent/db, db_stage/parent)` writes files directly under `db_stage/parent/` (for example `db_stage/parent/backup_manifest`). The code then passes `db_manifest_path(db_stage/parent)`, which is `db_stage/parent/db/backup_manifest` and does not exist. It also decrypts the whole parent DB tree when only the manifest is needed. Fix: decrypt only `backup_manifest` to `db_stage/parent/backup_manifest` and pass that path.
- 処置: fixed 6.1
- 成果物: crates/server/src/backup/run.rs:1321
- 根拠: Once the chain_end bug is fixed and an encrypted parent is chosen, pg_basebackup --incremental is given a manifest path that does not exist. It fails and the run always falls back to a full copy. Meanwhile a plaintext copy of the whole parent DB sits in staging, and ensure_room does not count its size.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 4 @f5b2866fe7624f56bf51f7a30cb7ac3e181cab2f）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R16. This change deletes the adopted media and archive originals when there is no room for the fallback full copy. Before, this branch called `fs::remove_dir(part)`, which removes only an empty directory: the code comment says "引き継いだ原本があれば残り" (adopted originals are kept). It now calls `remove_tree(db_stage)`, and with encryption off `db_stage == part`, so the whole `.part` is removed, including the adopted media and archive copies that `*written` still points to. Fix: with encryption off, keep `fs::remove_dir(part)`; with encryption on, remove only the staging tree.
- 処置: fixed 6.1
- 成果物: crates/server/src/backup/run.rs:1356
- 根拠: Encryption off. A `.part` holding media originals is adopted. The incremental fails, the full falls back, and ensure_room returns NoSpace. remove_tree(part) deletes the adopted originals, so the next run has to copy all media again, and the status still points at a `.part` that is gone.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 4 @f5b2866fe7624f56bf51f7a30cb7ac3e181cab2f）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R17. A plaintext DB copy is left in `backups/staging/<name>` whenever an encrypted run fails part-way. Cleanup happens only on the success path after `encrypt_db_tree`. Every early return leaves it behind: DbCopyFailed, VerifyFailed, the `copied != Done` check, an encryption failure, or a stop request. Nothing else ever cleans `staging`. The decrypted `parent` tree also stays there. Fix: remove `db_stage` on every exit when encrypted (for example with a drop guard), and clear `staging` at startup.
- 処置: fixed 6.1
- 成果物: crates/server/src/backup/run.rs:1305
- 根拠: pg_verifybackup fails, or the service stops during encryption. The plaintext DB files in state_dir/staging/<name>/db stay on C: indefinitely. That defeats local encryption and adds about one DB size of disk use for each failed run.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 4 @f5b2866fe7624f56bf51f7a30cb7ac3e181cab2f）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R18. Nothing is ever sent off-site in production. `Sender` / `SenderConfig` are only built in tests. No ST30 run and no service startup creates a Sender or calls `receive`. The private-network check (`target::addresses_are_private`) and `repository_action` are also never called outside tests. The status API reports `not_configured`/`ok` from a record nobody writes. Fix: build a Sender from server.json (ASHIATO_OFFSITE_*) and the stored key, feed it notices at the end of `run_to` (Task 7.1), and run the private-network check before connecting.
- 処置: fixed 7.1
- 成果物: crates/server/src/offsite/sender.rs:120
- 根拠: The user runs `offsite-key new` and `offsite-dest`, and a full set completes. No restic process starts, the repository stays empty, and `GET /backup-status` offsite.status never becomes `ok`.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R19. `backup-decrypt` output still has an encrypted `manifest.json`, so ST30 cannot read the restored set. `decrypt_tree` copies any file named `manifest.json` as-is, but the server writes the set manifest with `encrypt_bytes` (age). It also matches `manifest.json` at any depth, so a user media file with that name is copied as ciphertext. The test only passes because it writes a plaintext manifest. Fix: decrypt the top-level manifest.json too, skip only the top-level `encryption.json`, and build the test input from the server's real encryption path.
- 処置: fixed 6.2
- 成果物: crates/installer/src/offsite.rs:134
- 根拠: A set encrypted by the server is decrypted with the paper key. output/manifest.json is still age ciphertext, so ST30's scan treats the set as unreadable and the restore steps cannot use it, which breaks the Scenario 紙の鍵で解いた組は、暗号化しない組と同じ形になる.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 6 @d3732926eef4b6638abeb6cdee807919bcf043b1）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 15 @db908834501377f37280b50dd1e6e9d7a0f8bd68）

## R20. The sender only checks whether a receipt exists. It ignores the receipt's URL and id. After `offsite-dest` changes the URL, the old receipt is still there, so no `init` runs on the new URL and every send fails. A repository whose id differs from the receipt is never reported as `repo_mismatch`. Fix: use `repository_action(receipt, url, restic.repository_id().ok())`: Create triggers init and records the receipt, Missing maps to repo_missing, Mismatch maps to repo_mismatch.
- 処置: fixed 7.1
- 成果物: crates/server/src/offsite/sender.rs:223
- 根拠: The receipt is for rest:http://old/... and the user sets rest:http://new/.... read_receipt returns Some, so init is skipped. `snapshots` on the new URL fails (exit 10 or 'repository does not exist'), and every send ends as failing/repo_missing indefinitely.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R21. Snapshot times are off by the machine's UTC offset. `--time` is given `at` (UTC) formatted without a timezone, and restic reads that string as local time. On a JST Windows PC every snapshot is stored 9 hours earlier than the set's real time. The retention's japan_date, its 12-month boundary and its `time <= taken_at` checks then work on shifted dates. Fix: format with `at.with_timezone(&Local)`, or include the offset.
- 処置: fixed 8.1
- 成果物: crates/server/src/offsite/restic.rs:229
- 根拠: A set taken at 2026-12-13 01:00 JST (16:00Z on 12-12) is sent as "2026-12-12 16:00:00", which restic stores as 12-12 16:00 JST. japan_date gives 12-12 instead of 12-13, so the snapshots that land on the 12-month boundary day are removed a day early or kept a day late.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: NOT ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）: restic.rs:235: DateTime<Utc> を %Y-%m-%d %H:%M:%S に整形するだけで Local へ変換せず、restic が現地時刻として読んで UTC オフセット分ずれる
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）

## R22. Plaintext sets from before encryption was turned on become 'unreadable' as soon as a key is configured. `scan_sets_with_key` always runs `decrypt_bytes` on manifest.json when a key is given, so a plaintext JSON manifest fails, and the plaintext fallback only exists for `key.is_none()`. Unreadable sets are never pruned by retention and never chosen by the sender. Fix: when a key is present but the set has no `encryption.json`, parse the manifest as plaintext.
- 処置: fixed 6.1
- 成果物: crates/server/src/backup/run.rs:593
- 根拠: The user runs `backup-encrypt on` while plaintext sets exist. Those sets drop out of `scan.sets`, so retention never deletes them and the place fills up. The status reports them as unreadable. The off-site sender also cannot send the latest plaintext full.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 4 @f5b2866fe7624f56bf51f7a30cb7ac3e181cab2f）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R23. `encrypt_key_missing` reaches only the log, not the status record. Spec data-durability line 402 requires it in both ("状態とログに `encrypt_key_missing` を残す"). `run_to` emits a tracing::warn but writes nothing to `status`. `/backup-status` also reports `local_encryption: true` (from `local_encryption_requested`) while the sets are being written unencrypted. Fix: persist an `encrypt_key_missing` marker in StatusRecord, show it in BackupStatus, and report local_encryption as effective, not just requested.
- 処置: fixed 9.1
- 成果物: crates/server/src/backup/run.rs:859
- 根拠: Encryption is on and the credential store is lost. Each run silently writes plaintext sets to the default place. GET /backup-status shows no encrypt_key_missing and claims local_encryption=true, so the user cannot see from the status that backups are no longer encrypted.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）

---
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 4 @f5b2866fe7624f56bf51f7a30cb7ac3e181cab2f）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

# code-verify（2 回目）— st31-offsite-encrypted-copy

検証した木: `08fa5f092`（前回の `870a8bf3b` の後に、直しの commit `af809219a`・`610ad5d2b`・`e39c41f55`・`0af89d92d`・`d814c0aea` と、Task 13 が入った）。作業ツリーで一時に変えたのは 4 回で、どれも戻した。4 回は次のとおり。前後で、`crates`・`tools` の `git status --porcelain` は空、`git diff` の sha256 も同じ（`e3b0c442…`）だった
- `--time` の形を戻す
- 一時の試験を 1 本足す（置き場の選択・`encrypt_key_missing`）
- 決定の値を 4 つ変える
- 拒む分岐を 3 つ外し、一時の試験を 2 本足す（本番と同じ時計の入力・`status.json` の場所）

ほかに、`git ls-files` の複製を 1 回壊した（`check-offsite.sh`）。

rest-server は、この席が起こしたものではない既存の `ashiato-st31-rest-server-19462`（`$TMPDIR/st31-offsite.env`）を使った。7.1〜9.1・11.1 の本文のコマンドは `st31-offsite-env.sh up`（既存の container を `docker rm -f` する）と `down`（環境ファイルと置き場を消す）を含むので、そのままは走らせていない。走らせたのは、同じ環境ファイルと同じ絞りで、`up` / `down` を外したもの。`.env` に `ASHIATO_OFFSITE_ALLOWED_NETS` は無い（`grep -c ALLOWED_NETS .env` は 0）ので、本文のコマンドでも同じ結果になる。rest-server は `ashiato-st31-rest-server-19462`（`$TMPDIR/st31-offsite.env`）を使った。

## 申告

- 申告: **23/24**（`[x]` は 1.1〜11.1 と 13.1 の 23 件。`[ ]` は 12.1 の 1 件で、物理の確認待ち）
- 検証コマンド: 各 Task の本文のとおり。今回走らせたのは次のとおり
  - server: `cargo test -p ashiato-server st31_` と `-- st31_local_enc_ st31_key_ st31_decrypt_ st30_`
  - setup: `cargo test -p ashiato-setup st31_` と、接頭辞ごとの `-- --list` の本数
  - Task 2.1 の検証コマンドそのもの
  - `check-offsite.sh`（`--self-test` と本番の走り）・`check_scenarios.py`
  - `install-check.sh --self-test` / `--check-coverage`
  - 13.1 の `ci.yml` の grep と、Windows 向けの clippy

## 実測

| 項目 | 検証コマンドの rc（実測） | 主張と実体 | 指摘 |
|---|---|---|---|
| 1.1〜1.3 | 今回は走らせていない（`git diff --stat 870a8bf3b..HEAD` で lock・`restic.sh`・`st31-offsite-env.sh`・`check-vulns.sh`・`tools/licenses` は変わっていない。前回は rc=0） | — | — |
| 2.1 | **101**（`st31_spawn_accepts_configured_tool_paths_without_filename_rewriting` が「許可されていない子プロセスです」で落ちる） | **不一致** | R26 |
| 2.2 | `check-offsite.sh` 0、`--self-test` 0。複製で `offsite-key` に `Command::new` を足すと rc=1 | 一致（前回の R6 は直っている） | — |
| 3.1 | `st31_key_` 6 本が通る | 一致 | — |
| 4.1〜4.4・6.2 | setup の `st31_` 20 本が通る（key 5・dest 10・lifecycle 2・repo_new 1・decrypt 2） | 一致 | — |
| 5.1・5.2 | `st31_restic_` 3 本・`st31_target_` 9 本が通る | 一致 | — |
| 6.1 | `st31_local_enc_` 16 本と `st30_` を合わせて 278 本が通る | 試験は変わっていない（前回の R8） | R31 |
| 7.1 | **落ちる**。`st31_send_` は 6 本が `not_private_network` で落ちる。許す網を足しても 6 本が `SendFailed` で落ちる | **不一致** | R24・R25・R27・R28・R29 |
| 8.1 | **落ちる**。`st31_retention_` は 20 本のうち 19 本が `SendFailed` で落ちる | **不一致** | R24・R27・R31 |
| 9.1 | **落ちる**。`st31_status_` は 6 本が `not_private_network` で落ちる（そのうち `maps_auth_failure` は `auth_failed` を期待して `not_private_network` を受けた）。許す網を足しても 5 本が `SendFailed` で落ちる | **不一致** | R24・R25 |
| 10.1・10.2 | `install-check.sh --self-test` 0、`--check-coverage` 0（114 Scenario） | 通しそのものは未実測（PR も CI の run も無い） | R25 |
| 10.3・10.4 | 今回は走らせていない（`docs`・`.github` は前回から変わっていない） | — | — |
| 11.1 | `check_scenarios.py` 0。`cargo test --workspace --no-fail-fast` は **101**（`up`/`down` を外し、同じ環境ファイルで 1005 秒。2846 passed / 33 failed）。落ちたのは `st31_` の 32 本と `ch34_body_over_limit_is_413_and_stores_nothing`（行数 388 対 387。ST31 の差分は触れておらず、共有の試験 DB の数え違いと読む。原因は追っていない） | **不一致** | R26 |
| 13.1 | 4 つのコマンドがどれも rc=0 | 検証コマンドの rc は一致する。台本が前提にする「Sender が送り終える」は今の木では起きない | R25 |

**検証コマンドの rc が申告と違うのは 5 件（2.1・7.1・8.1・9.1・11.1）。** どれも前回の code-verify の後の直しの commit で壊れ、その後に走らせ直していない。`evidence.jsonl` で 2.1〜9.1 の最後の PASS は 2026-12-11 で、直しの commit（2026-12-12 10:11〜10:34 +0900）より前だった。捏造は無い。直しの commit が主張している「直った」は、試験で確かめられていない。

---

## R24. 本番で拠点外へ送ると、毎回 restic が `--time` を拒んで落ちる（RFC3339 の形を restic 0.18.1 は読まない）
- 成果物: crates/server/src/offsite/restic.rs:229 / crates/server/src/offsite/sender.rs:275・294 / crates/server/src/offsite/retention.rs:425
- 根拠:
  - **restic に直に渡した。** lock の restic 0.18.1 で `backup --time "2026-12-12T16:00:00+00:00"` は rc=1 で、`Fatal: error in time option: parsing time "2026-12-12T16:00:00+00:00" as "2006-01-02 15:04:05"` を出した。`--time "2026-12-12 16:00:00"` は rc=0 で、`TZ=Asia/Tokyo` の下ではスナップショットの時刻が `2026-12-12T16:00:00+09:00` になった
  - **入った commit。** `af809219a`（R21 の直し）が `at.format("%Y-%m-%d %H:%M:%S")` を `at.to_rfc3339()` に変えた。`backup_with_options` は区切りの送り・全体の送り・保持の試験の材料作りの 3 か所から呼ばれる
  - **試験で確かめた。** 今の木のまま、許す網を足して `-- st31_send_ st31_status_` を走らせると、11 本が `SendFailed` で落ちる。retention は 19 本が `retention.rs:436` の `SendFailed` で落ちる。この 1 行だけを一時に元の形へ戻すと、`-- st31_send_ st31_status_ st31_retention_ st31_restic_` の 62 本がすべて通った（戻した）
  - **起きること。** 本番の送りは、区切りの最初の `backup` で必ず `send_failed` になる。拠点外の写しは 1 つもできない。状態は `failing` になる
  - **R21 も閉じていない。** R21 の指摘（UTC を日本時間の時刻として読ませている）は、形を変えただけでは閉じない。restic が `--time` を手元の時間帯で読むことは、上の実測で確かめた
- kind: technical
- 提案:
  - `at.with_timezone(&Local).format("%Y-%m-%d %H:%M:%S")` で渡す
  - `backup_with_options` の引数を見る試験を置く（`--time` の値が restic に読める形で、組の時刻を日本時間で表すこと）
  - 直したら 7.1・8.1・9.1 を走らせ直し、証跡を取り直す
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R25. 私設網の確かめを本番の経路に入れた結果、Linux の CI と Windows の通しの両方で、試験の rest-server へ送れなくなった
- 成果物: crates/server/src/offsite/sender.rs:216〜218 / crates/server/src/offsite/target.rs:159〜175 / tools/st31-offsite-env.sh:17〜25 / .github/workflows/ci.yml:160〜164・797 / tools/release/install-check.sh:586〜612
- 根拠:
  - **許す網は環境変数だけから読む。** `allowed_networks` が読むのは、プロセスの環境変数 `ASHIATO_OFFSITE_ALLOWED_NETS` だけ（`target.rs:160`）。既定は `100.64.0.0/10` と `fd7a:115c:a1e0::/48` で、loopback は入らない
  - **Linux の CI。** `st31-offsite-env.sh` が `$TMPDIR/st31-offsite.env` に書く 5 つの変数に、この値が入っていない。`ci.yml:160〜164` の `rust` の job は、そのファイルをそのまま `$GITHUB_ENV` に写す
  - **手元で確かめた。** そのファイルだけで `cargo test -p ashiato-server st31_` を走らせると、`st31_send_` 6 本と `st31_status_` 6 本が `not_private_network` で落ちた。`ASHIATO_OFFSITE_ALLOWED_NETS=127.0.0.0/8` を足すと、その 12 本はこの理由では落ちなくなった（残りは R24）
  - **Windows の通し（読んだもの。Windows では走らせていない）。** `ci.yml:797` は `ASHIATO_OFFSITE_ALLOWED_NETS=127.0.0.0/8` を `$GITHUB_ENV` に書く。しかし、サービスのサーバの環境は SCM と `server.json` から来る（`service.rs:337〜343` の `apply_settings_for_service`）。`take_a_full_set` は、サービスのレジストリの `Environment` を `ASHIATO_SERVER_TEST_BACKUP_NOW=1` の 1 つだけで上書きする（`install-check.sh:589〜592`）。インストーラにも台本にも、この値を `server.json` へ書く所は無い。`grep -rn ALLOWED_NETS crates tools .github docs` の当たりは、`target.rs` を除けば `ci.yml:797` の 1 件だけだった。そのため、サービスは `127.0.0.1` を拒み、`install-check.sh:608〜611` の「Sender が 10 分で送信を完了しない」で落ちる見込み。R24 が直っていても同じ
  - **直し方の落とし穴（実測）。** この値はプロセス全体の環境変数なので、`127.0.0.0/8` を入れると既定の範囲を置き換える。許す網を `127.0.0.0/8` にして走らせると、`st31_target_accepts_an_address_inside_the_private_network`（`st31_offsite_tests.rs:224`。既定の `100.64.0.0/10` の内を受けることを見る）が落ちた。環境ファイルに足すだけでは、別の 1 本が赤になる
  - **CI の run が無い。** `gh pr list --head feat/st31-offsite-encrypted-copy --state all` は `[]` で、`gh run list --branch …` も空だった。Q17 が完了の証跡と決めた `install-windows` の緑は、まだ一度も無い
- kind: technical
- 提案:
  - 許す網を試験ごとに渡せる形にする（`SenderConfig` に持たせるなど）。環境ファイルに `ASHIATO_OFFSITE_ALLOWED_NETS` を書くだけだと、既定の範囲を見る試験が落ちる
  - Windows の通しでは、その値を `server.json`（またはサービスの `Environment`）に入れてからサーバを起こし直す
  - そのうえで PR の CI を走らせ、`install-windows` の結果を 13.1 の証跡にする
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）
- 判定: ADDRESSED（re-review 15 @db908834501377f37280b50dd1e6e9d7a0f8bd68）
- 判定: ADDRESSED（re-review 16 @64a43a50caeafe5069d17bc7d9ef2517df12e190）
- 判定: ADDRESSED（re-review 17 @89490edd490da564728288b231d39d571335aaeb）

## R26. `[x]` の 2.1・7.1・8.1・9.1・11.1 は、今の木では検証コマンドが rc≠0 になる。直しの commit の後に走らせ直していない
- 処置: fixed D13
- 成果物: openspec/changes/st31-offsite-encrypted-copy/tasks.md:40〜43・97〜131 / openspec/changes/st31-offsite-encrypted-copy/evidence.jsonl / crates/server/src/st31_tests.rs:20〜33 / crates/server/src/spawn.rs:21〜41
- 根拠:
  - **2.1。** Task 2.1 の検証コマンドをそのまま走らせると rc=101 だった。`st31_spawn_accepts_configured_tool_paths_without_filename_rewriting` は `r"C:\Program Files\PostgreSQL\bin\pg_dump.exe"` を渡す。Linux では `\` はパスの区切りでないので、`Path::file_name` は文字列の全体になり、`spawn.rs` の名前の照合を通らない（`610ad5d2b` で照合を入れた後に、この試験を直していない）
  - **7.1・8.1・9.1。** R24・R25 の実行で落ちる
  - **11.1。** `cargo test --workspace --no-fail-fast` を走らせ、rc=101（33 failed。そのうち 32 本が `st31_`）だった
  - **証跡の日付。** `evidence.jsonl` で、項目ごとの最後の記録は次のとおり
    - 2.1: 2026-12-11T11:59Z（`c4e0404d8`）
    - 7.1: 2026-12-11T19:17Z（`a9b3f2b5e`）
    - 8.1: 2026-12-11T21:29Z（`fe72c0a73`）
    - 9.1: 2026-12-11T22:59Z（`def719b23`）
    - 11.1: 2026-12-12T00:16Z（`4bff1fba0`）
    - どれも直しの commit `af809219a`（2026-12-12T01:11Z）より前。13.1 だけが 12-15 に取り直されている
- kind: technical
- 提案:
  - 試験の Windows のパスは `#[cfg(windows)]` に分ける
  - R24・R25 を直した後に、2.1〜11.1 の検証コマンドを走らせ直し、証跡を取る
  - それまでは、落ちる項目を `[ ]` に戻す
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R27. 時計が先へ進んだ回の守り（D23）が、本番では効かない。時計が 1 年先へ進むと、拠点外の 12 か月分の写しが消える
- 処置: escalated
- 成果物: crates/server/src/backup/mod.rs:227〜239 / crates/server/src/offsite/retention.rs:144〜174・280 / crates/server/src/backup/run.rs:288〜289
- 根拠:
  - **知らせの側。** 本番で `Sender` に知らせを渡すのは `mod.rs:231〜238` の 1 か所だけで、いつも `clock: ClockDecision::Normal`・`previous_started_at: None` を渡す。`grep -rn "ClockDecision::Ahead\|ClockDecision::Behind" crates/server/src`（試験を除く）の当たりは、`sender.rs` と `retention.rs` の比べる所だけだった。ST30 の時計の判断を渡す所は無い
  - **取りこぼしの側。** 控えに無い件を `status.json` の `clock_jumps` から足す `status_jumps` も、本番では空になる。読むのは `state_dir.join("status.json")`（`retention.rs:145`）で、本番の `state_dir` は状態の置き場の根（`run.rs:289` の `state_dir: state_root.clone()`）。ST30 の状態のファイルは `<根>/backups/status.json` にある（`st30_tests.rs:1653〜1656` の `status_file()` の期待値。この試験は今回の 278 本の中で通った）
  - **試験の形。** 守りを確かめる `st31_retention_year_jump_keeps_crossing_only` などは、`ClockDecision::Ahead` を直に渡している（`retention.rs:628・651・667`）。本番の経路から Ahead が届くかは見ていない
  - **一時の試験で確かめた**（`--time` を一時に戻し、`retention.rs` の試験の mod と `st31_tests.rs` に足して走らせ、戻した）
    - `st31_retention_year_jump_keeps_crossing_only` と同じ写し（`2025-11-16`・`2026-11-20`）で、本番が渡す `ClockDecision::Normal`・`None` を与えた。残ったのは `[2026-11-20]` だけで、境目をまたぐ `2025-11-16` は外れた。印の先の試験（`Ahead`・`2025-11-10`）では 2 つとも残る
    - `BackupConfig::from_values`（`ASHIATO_STATE_DIR=/srv/ashiato`）の出力は、`status_file()=/srv/ashiato/backups/status.json`、`status_jumps` が読む場所 `=/srv/ashiato/status.json` だった。2 つは一致しない
  - **起きること。** 時計が先へ進んだ回の完全を送ると、境目をまたぐ写しは守られずに外れる。続く `prune --max-unused 0` で中身も消える。spec の「時計が 1 年先へ進んだ回でも、12 か月分の写しはまとめて外れない」の主張が、本番では成り立たない（スケジューラから送りまでを通す実行はしていない。上の 2 つの一時の試験と配線の grep を合わせた結論）
- kind: irreversible
- loss: discarded
- 提案:
  - ST30 の回の時計の判断と、1 つ前の回の始まりの時刻を `BackupNotice` に載せて渡す（D20）
  - `status_jumps` は ST30 の `status_file()` の場所を読む
  - 予定の仕事から送りまでを通す試験を置く（時計を 1 年進めた回を取り、拠点外の古い写しが残ること）

## R28. 送りは予定の仕事の中で、ST30 のロックを握ったまま同期で走る。送っている間は増分も消去の後始末も走らない。試し直しの 1 時間も効かない
- 成果物: crates/server/src/backup/mod.rs:89〜93・224〜239 / crates/server/src/purge_compaction.rs:40・122 / crates/server/src/offsite/sender.rs:150〜154
- 根拠:
  - （この R の根拠は読んだ結果と grep。実行はしていない）
  - **ロックと流れ。** `review` は `let Ok(_held) = self.lock.try_lock()` で `MaintenanceLock` を取り、その範囲の中で `Sender::receive` を呼ぶ（`mod.rs:224〜239`）。`receive` の中の restic は `Command::output()` で、終わるまで戻らない
  - **止まるもの。** 予定の仕事の `loop` は `review(...).await` を待つ（`mod.rs:89〜93`）。送り終えるまで次の見直しは来ず、増分の回は取れない
  - **同じロックの他の仕事。** 消去の後始末（`purge_compaction.rs:122`）も同じロックを `try_lock` するので、その間は走らない
  - **tasks と spec に反する。** Task 7.1 の「ST30 のロックを握らない」と、Scenario「送っている間も増分の組が取れ、記録を受け取る」に反する。印の先の試験（`sender.rs` の `st31_send_does_not_hold_local_backup_lock` ほか）は `Sender` を単独で呼ぶので、この配線を通らない
  - **試し直し。** `Sender` は回ごとに `Sender::new` で作り直し、`receive` の後に捨てる。そのため `retry_after`（`sender.rs:154` の 1 時間）は、読まれはするが、本番ではいつも `None` になる。送れなかった組は、次の完全が取れるまで試し直さない
- kind: technical
- 提案:
  - 送りは別の仕事（`spawn_blocking` か専用の task）にして、ST30 の回の後に知らせだけを渡す
  - `Sender` はサーバの寿命の間 1 つに保ち、1 時間後の試し直しを自分で起こす
  - 配線を通る試験で、送っている間に増分が取れることを見る
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R29. 置き場を選んでいる（`ASHIATO_BACKUP_CHOSEN_DIR`）と、送りは既定の置き場しか見ない。新しい完全を送らないまま、状態は `ok` になる
- 処置: fixed 7.1
- 成果物: crates/server/src/backup/run.rs:230〜239・287〜289 / crates/server/src/backup/mod.rs:229〜236 / crates/server/src/offsite/sender.rs:170〜187
- 根拠:
  - **一時の試験で確かめた**（`st31_tests.rs` に足して走らせ、戻した）。`ASHIATO_BACKUP_CHOSEN_DIR=<tmp>/drive` で `BackupConfig::from_values` を組んだ。出力は `config.offsite.sets_dir=<tmp>/state/backups/sets`（既定の置き場）で、選んだ置き場 `<tmp>/drive/ashiato-backups/sets` ではなかった
  - **知らせの組の場所も同じ。** `mod.rs:232` の `set_dir` も `self.config.sets_dir.join(...)` で組むので、既定の置き場を指す
  - **起きること（読んだ結果）。** 選んだ置き場に取れた完全を、`send_latest` は見つけない。既定の置き場に古い完全があればそれを送り、無ければ `Ok(())` で戻る。`receive` は状態を `ok` にする（`sender.rs:159`）
  - **気づけない。** 拠点外の写しは選んだ日から進まないが、状態は失敗を出さない。`last_sent` の日付が古いままになるだけ
- kind: technical
- 提案:
  - 回が書いた置き場（`run_to` の戻りの組と `destination`）を知らせに載せる
  - `Sender` は、その置き場（と既定の置き場の両方）から最新の完全を選ぶ
  - 選んだ置き場で取った完全が届く試験を置く
- 判定: NOT ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）: backup/mod.rs:251 が常に self.config.sets_dir（既定の置き場）から set_dir を作る。run_to が選んだ置き場に取った組でも、sender.rs:134 が親で sets_dir を上書きして既定の置き場を見続ける。追加の試験は set_dir を手で渡すので、この配線を通らない
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 4 @f5b2866fe7624f56bf51f7a30cb7ac3e181cab2f）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R30. `encrypt_key_missing` は、同じ回の直後に `Sender::new` が上書きして消す（R23 の直しが効いていない）
- 成果物: crates/server/src/backup/run.rs:899〜910 / crates/server/src/backup/mod.rs:229〜231 / crates/server/src/offsite/sender.rs:86〜106
- 根拠:
  - **一時の試験で確かめた**（R29 と同じ試験。戻した）。拠点外の状態に `status="encrypt_key_missing"` を書いて `Sender::new(config.offsite)` を呼んだ。出力は `before=encrypt_key_missing`、`after=not_configured` だった
  - **本番の順。** 鍵が読めない回でも、組は暗号化せずに取れて `Ok` で戻る。続けて `mod.rs:229` が `Sender::new` を呼び、`persist_status` で `status` を `configuration_status()`（`ok` か `not_configured`）に書き換える
  - **起きること。** spec の「状態とログに `encrypt_key_missing` を残す」の「状態」は、回の終わりには残らない。ログの 1 行だけになる
  - **試験の形。** この状態を確かめる試験は無い（R23 の直しの commit で試験は足されていない）
- kind: technical
- 提案:
  - `encrypt_key_missing` は ST30 の `StatusRecord`（拠点内の状態）に置く。拠点外の `status` と同じ欄を共有しない
  - 組を取る流れで鍵を消した回を取り、`GET /backup-status` に出ることを見る試験を置く
- 処置: fixed 6.1
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 4 @f5b2866fe7624f56bf51f7a30cb7ac3e181cab2f）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R31. 前回 fixed とした R8・R9・R10・R12 は、試験が 1 本も変わっていない。値を変えても全部通るまま
- 処置: fixed D7
- 成果物: crates/server/src/backup/encryption_tests.rs / crates/server/src/offsite/sender.rs / crates/server/src/offsite/retention.rs / crates/server/src/offsite/restic.rs:133 / crates/server/src/backup/encryption.rs:13 / crates/installer/src/offsite.rs:45
- 根拠:
  - **試験の差分。** `git diff --stat 870a8bf3b..HEAD` に `encryption_tests.rs` は無い。`sender.rs` の試験の差分は、受け口の `expect` の 3 行だけだった（`fn st31_` も `Scenario` も増減 0）。`retention.rs` の試験の差分は整形だけだった
  - **値を変えて走らせた**（作業ツリーで一時に変え、戻した）。R24 を一時に戻し、許す網を足したうえで、次の 4 つを変えた
    - 試し直しの間: 1 時間 → 2 時間（`sender.rs:154`）
    - 昼の終わり: 24 時 → 23 時（`sender.rs:543`。Q11）
    - prune: `--max-unused 0` → `5%`（`restic.rs:133`。D10）
    - 区切りの大きさ: `DEFAULT_PART_BYTES` を 2 GiB → 1 GiB（`sender.rs:13`。D7）
  - **結果。** `-- st31_send_ st31_status_ st31_retention_` は **59 passed / 0 failed**
  - **拒む分岐を外して走らせた**（手 2。一時に変え、戻した）。土台は上と同じ（`--time` を戻し、許す網を足す）。外したのは、直しで送る経路に入った次の 3 つの `bail!`（`sender.rs` の `not_private_network`・`repo_missing`・`repo_mismatch`）
    - `-- st31_send_ st31_status_ st31_target_` は 49 passed / 1 failed だった
    - 落ちた 1 本は `st31_target_accepts_an_address_inside_the_private_network` で、外した分岐とは関係なく、許す網の環境変数で落ちた（R25）
    - 3 つの分岐を外しても、落ちる試験は無い。前回 escalated の R2 の主張（id の違う保管庫・私設網の外へ送らない）は、まだどの試験も観測していない
  - **R12 の固定値も無いまま。** `grep -rn "e8822aff\|28f0d853" crates` は 0 件で、`ashiato-local-sets-v1` は `encryption.rs:13` と `installer/src/offsite.rs:45` の 2 か所に残る
  - **R4 の試験。** 直した試験（`st31_decrypt_correct_paper_key_is_accepted`）は、目録を試験の中で age で暗号化している。サーバの組を取る流れで作った組ではない
- kind: technical
- 提案: 前回の R8・R9・R10・R12 の提案のとおり、値と経路を観測する試験を足す。前回の指摘の処置は、試験が入るまで fixed にしない

---
- 判定: NOT ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）: R8・R9・R10・R12 の試験が増えていない（上記）
- 判定: NOT ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）: R8・R9・R10・R12 と同じ。試験は意味のある形で変わっていない
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 4 @f5b2866fe7624f56bf51f7a30cb7ac3e181cab2f）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 6 @d3732926eef4b6638abeb6cdee807919bcf043b1）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）
- 判定: ADDRESSED（re-review 15 @db908834501377f37280b50dd1e6e9d7a0f8bd68）

## 手ごとの記録（2 回目）

- 手 1:
  - 期待値を直書きした試験で、前回から新しいものは無い
  - 新しく入った固定値は、`st31_dest_encryption_can_be_disabled` の `"false"`（文字列）だけ。サーバの `run.rs` が `== Some("true")` で比べることと照らした
  - restic の `--time` の形は、restic 0.18.1 そのものに渡して独立に確かめた（R24）
- 手 2:
  - `check-offsite.sh` は、`git ls-files` の複製の `crates/offsite-key/src/lib.rs` に `Command::new("curl")` を足すと rc=1「NG ./crates/offsite-key/src/lib.rs」、足す前は rc=0 だった（前回の R6 は閉じた）
  - `spawn.rs` の照合は `curl` を拒む（`st31_spawn_rejects_an_executable_outside_the_allowlist` が通る）
  - 私設網の確かめは、本番の送りの経路に入った。ただし試験と CI の環境が追いついていない（R25）
  - 送る経路の 3 つの拒む分岐（`not_private_network`・`repo_missing`・`repo_mismatch`）を外しても、落ちる試験は無かった（R31）
- 手 3:
  - `python3 scripts/check_scenarios.py . st31-offsite-encrypted-copy` は rc=0（`scenarios: OK`）
  - 印の先は、次の 3 つについて実行で確かめた
    - 送り・保持・状態（R24・R25 で今は落ちる）
    - D23 の守り（試験は Ahead を直に渡す。R27）
    - 送っている間の増分（`Sender` を単独で呼ぶ。R28）
- 手 4:
  - **変えて走らせた値**: 試し直しの 1 時間、昼の終わりの 24 時、`--max-unused 0`、区切りの 2 GiB の 4 つ。59 本すべて通った（R31）
  - **本番の経路に届かない決定**: D20・D23 の時計の判断（R27）、試し直しの 1 時間（R28）、Q1 の `encrypt_key_missing` の状態（R30）
- 手 5:
  - 23 件のうち、今回は 1.x・10.3・10.4 を除いて走らせた
  - rc≠0 は 2.1・7.1・8.1・9.1・11.1 の 5 件（R26）
  - 本数はどれも下限以上
    - server: spawn 3・key 6・restic 3・target 9・local_enc 16・send 29・retention 20・status 10
    - setup: key 5・dest 10・lifecycle 2・repo_new 1・decrypt 2
  - 13.1 は 4 つとも rc=0
- 手 6: 他の手で見つけた経路のうち、写しや記録の印を失うもの
  - 時計が先へ進んだ回に、12 か月分を外す（R27。discarded）
  - 置き場を選ぶと、拠点外の写しが黙って進まない（R29）
  - 送っている間は増分が取れない（R28）
  - 鍵が読めない印が消える（R30）
  - 再起動をまたぐ送りの途中の状態、応答が読めないとき、件数が合わないときは今回も見ていない
- 手 7: 該当なし（`python3 scripts/plan_fix.py pending openspec/changes/st31-offsite-encrypted-copy` は `[]`、rc=0）

## code-verify の結論
- 結論: 申告と実測が不一致（8 件。R24〜R31）。検証コマンドが rc≠0 なのは、実測で 2.1・7.1・8.1・9.1・11.1 の 5 件。どれも前回の指摘の直しの commit が壊し、その後に走らせ直していない。重いのは R24（本番の送りが毎回 restic に `--time` を拒まれる）・R27（時計が先へ進んだ回の守りが本番に届かず、境目をまたぐ写しが外れる。irreversible）・R25（Linux の CI と Windows の通しが試験の rest-server へ送れない）
- 確かめた範囲: rest-server つきの `st31_` の全部（server 97 本・setup 20 本）と `st31_local_enc_`・`st30_` の 278 本、Task 2.1 の検証コマンド、`check-offsite.sh`（複製で壊した走りを含む）・`check_scenarios`・`install-check.sh --self-test` / `--check-coverage`・13.1 の grep と Windows 向けの clippy、restic 0.18.1 への `--time` の直の実行、作業ツリーで一時に変えた 4 回の走り（`--time` を戻す・決定の値 4 つ・拒む分岐 3 つを外す・一時の試験 3 本）、本番の配線の grep（ロック・時計の判断・`status.json` の場所・`ALLOWED_NETS`）、CI と PR の有無、`cargo test --workspace --no-fail-fast`（rc=101）
- 見ていない範囲: Windows の実機と CI の `install-windows`（PR も run も無く、R25 の Windows の部分は読んだ結果）、R28 の実行（読んだ結果だけ）、1.x・10.3・10.4 の走らせ直し、7.1〜9.1・11.1 の本文のコマンドそのもの（`up` / `down` を外して同じ絞りで走らせた）、`ch34_` の 1 本の落ちた原因、本人の機器と Tailscale（12.1）、再起動をまたぐ送りの途中・応答が読めない・件数が合わない経路

---

# code-verify（3 回目）— st31-offsite-encrypted-copy

検証した木: `a537c928b`。2 回目の `08fa5f092` からの差分は 3 commit で、`git diff --stat 08fa5f092..HEAD -- crates tools .github docs migrations web` の当たりは `tools/check-private.sh`（+5 −1）の 1 件だけだった。残りは `review/code.md` に 2 回目を記録した commit。

**2 回目の R24〜R31 への直しの commit は無い。** どの節にも `処置:` が無い。製品のコード（`crates`）は 2 回目と同じ。

作業ツリーで一時に変えたのは 2 回で、どちらも戻した。前後の `git status --porcelain` の sha256 は同じだった。
- check-private の検査の入力（追跡していない試しのファイルと、index の複製）
- 1 つ前の版の `check-private.sh` の写し（`tools/.cv3-prev.sh`）

rest-server は、2 回目と同じ既存の `ashiato-st31-rest-server-19462`（この席が起こしたものではない）と `$TMPDIR/st31-offsite.env` を使った。Task 7.1〜9.1・11.1 の本文にある `st31-offsite-env.sh up` / `down` は、他の container と置き場を消すので今回も走らせていない。

## 申告

- 申告: **23/24**（`[x]` は 1.1〜11.1 と 13.1 の 23 件。`[ ]` は 12.1 の 1 件で、物理の確認待ち）。`evidence.jsonl` の最後の記録は 13.1 の 2026-12-15 で、2.1〜11.1 の証跡は 2 回目のときから増えていない
- 今回走らせた検証コマンド
  - Task 2.1 の本文のコマンドそのもの
  - `cargo test -p ashiato-server st31_`（rest-server の環境ファイルつき。許す網を足した走りも）
  - `cargo test -p ashiato-setup st31_`
  - `check-offsite.sh`（本番と `--self-test`）
  - `install-check.sh --self-test` / `--check-coverage`
  - `check_scenarios.py`
  - `check-private.sh`（本番と `--self-test`。壊した複製も）
  - restic 0.18.1 への `--time` の直の実行
  - `plan_fix.py pending`

## 実測

| 項目 | 検証コマンドの rc（実測） | 主張と実体 | 指摘 |
|---|---|---|---|
| 1.1〜1.3・10.3・10.4 | 走らせていない（2 回目からの差分が無い） | — | — |
| 2.1 | **101**（`st31_spawn_accepts_configured_tool_paths_without_filename_rewriting` が `st31_tests.rs:8:23` で「許可されていない子プロセスです」。2 passed / 1 failed） | **不一致** | R26 |
| 2.2 | `check-offsite.sh` 0、`--self-test` 0 | 一致 | — |
| 3.1〜4.4・6.2 | server の `st31_key_` 6 本（今回のログで数えた）と、setup の `st31_` 20 本が通る | 一致 | — |
| 5.1・5.2 | `st31_restic_` 3 本・`st31_target_` 9 本は、環境ファイルだけで通る | 一致（許す網を `127.0.0.0/8` にすると `st31_target_accepts_an_address_inside_the_private_network` が落ちる。R25） | R25 |
| 6.1 | `st31_local_enc_` 16 本が通る（`st30_` は今回走らせていない） | 試験は 2 回目と同じ | R31 |
| 7.1・8.1・9.1 | **101**。`cargo test -p ashiato-server st31_` は 65 passed / 32 failed。ログの `not_private_network` は 12 行、`SendFailed` は 19 行。落ちたのは retention 19 本・send 6 本・status 6 本・spawn 1 本 | **不一致** | R24・R25 |
| 10.1・10.2・13.1 | `install-check.sh --self-test` 0、`--check-coverage` 0、13.1 の `ci.yml` の grep 0。13.1 の Windows 向けの clippy は走らせていない（`crates` の差分 0） | Windows の通しは未実測。`gh pr list --head feat/st31-offsite-encrypted-copy --state all` は `[]`、`gh run list --branch …` は空 | R25 |
| 11.1 | `check_scenarios.py` 0（`scenarios: OK`）。`cargo test --workspace` は走らせていない。同じ環境で `st31_` が 32 本落ちるので、rc≠0 は確か | **不一致** | R26 |

**検証コマンドの rc が申告と違うのは、2 回目と同じ 5 件（2.1・7.1・8.1・9.1・11.1）。** 製品のコードが変わっていないので、2 回目の R24〜R31 はすべて開いたまま。新しい指摘は 1 件（R32。今回の直しの `check-private.sh` が持つ性質を、どの検査も固定していない）。

### 2 回目の指摘の今

- **走らせ直して同じだった**
  - R24: restic 0.18.1 の `backup --time "2026-12-12T16:00:00+00:00"` は rc=1 で、`Fatal: error in time option: parsing time … as "2006-01-02 15:04:05"` を出した。`--time "2026-12-12 16:00:00"` は rc=0 で、`TZ=Asia/Tokyo` の下の時刻は `2026-12-12T16:00:00+09:00` だった。`crates/server/src/offsite/restic.rs:230` は `at.to_rfc3339()` のまま
  - R25: `$TMPDIR/st31-offsite.env` の `ALLOWED_NETS` は 0 行。環境ファイルだけの走りで `not_private_network` が 12 行出た。`ASHIATO_OFFSITE_ALLOWED_NETS=127.0.0.0/8` を足して `-- st31_send_ st31_status_ st31_target_` を走らせると 36 passed / 12 failed だった。`not_private_network` は 0 行、`SendFailed` は 11 行（R24）。残りの 1 本は `st31_target_accepts_an_address_inside_the_private_network`（既定の範囲が置き換わる）。PR と CI の run は無い
  - R26: 2.1 は上の表のとおり rc=101。7.1・8.1・9.1 も上の表のとおり
- **引き継ぎ（今回は走らせ直していない）**: R27・R28・R29・R30・R31
  - 根拠は、`crates` の差分が 0 であること（上の `git diff --stat`）
  - 2 回目の一時の試験と値の書き換えは、同じコードに対するものなので、そのまま有効と読む

---

## R32. `check-private.sh` の「範囲の表記だけを消し、同じ行の実番地では止まる」を固定する検査が無い。1 つ前の行ごとの許しに戻しても `--self-test` は緑のまま
- 処置: fixed 10.1
- 成果物: tools/check-private.sh:69〜73・101 / .github/workflows/ci.yml:239・931
- 根拠:
  - **今の木は効いている。** index の複製に試しのファイルを 1 つ stage して `--staged` で走らせた。入力は言葉で書く（番地の形はこのファイルに写さない）
    - 範囲の表記だけの行: rc=0
    - 範囲の表記と、同じ行に CGNAT の範囲内の実番地の形: rc=1
    - 範囲の表記に続けて、カンマで範囲内の実番地: rc=1
    - `/100` と書き誤った表記: rc=1
  - **壊して走らせた。** `git show 59927955e:tools/check-private.sh` を `tools/.cv3-prev.sh` に写した。これは 1 つ前の版で、`allow` に `\b100\.64\.0\.0/10\b` を足し、**行ごと**通していた
    - `--self-test` は rc=0（「OK check-private の自己検査」）
    - 同じ行に実番地を持つ入力は **rc=0 で通った**。今の木では rc=1
    - 写しは消した
  - **自己検査の中身。** `--self-test` が見るのは、`CHECK_PRIVATE_EXTRA` に差し込んだ語で落ちることだけ（`check-private.sh:32〜45`）。番地の形の許しは見ていない。CI は `ci.yml:239` で `--self-test`、`:931` で本番の走りをするだけ
  - **小さな抜け（実測）。** 範囲の表記の直後に `.` で番地が続く書き方（表記の `/10` が RFC1918 の `10.` の番地の頭を兼ねる形）は、今の木で rc=0 だった。`strip` の後ろの `([^0-9]|$)` が `.` を区切りとみなし、続く番地の頭まで消すため。不自然な書き方なので、これだけでは指摘にしない
- kind: technical
- 提案:
  - `--self-test` に 2 つの入力を足す。範囲の表記だけの行は通ること、同じ行に範囲内の実番地があれば落ちること
  - 入力の番地は、試験の中で組み立てる（この検査が自分の台本を飛ばすのと同じ扱い）

---
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## 手ごとの記録（3 回目）

- 手 1: 新しい期待値の直書きは無い（`crates` の差分 0）。restic の `--time` の形は、restic 0.18.1 そのものに渡して、もう一度確かめた（R24）
- 手 2:
  - `check-private.sh` は、壊した 1 つ前の版で `--self-test` が緑のまま、実番地を通した（R32）
  - `check-offsite.sh` は本番・`--self-test` とも rc=0。`crates` が変わっていないので、2 回目の複製で壊した結果（rc=1）をそのまま使う
  - 送る経路の 3 つの拒む分岐を外しても落ちる試験が無い件は、2 回目の R31 のまま（コードが同じ）
- 手 3:
  - `check_scenarios.py` は rc=0
  - 印の先の試験は 2 回目から変わっていない（R27・R28・R31 の観測の階層の違いは開いたまま）
- 手 4:
  - 決定の値を書き換えたときに落ちる試験は、2 回目から増えていない（R31。`crates` の差分 0）
  - 今回は値を書き換えて走らせ直していない
- 手 5:
  - 2.1・7.1・8.1・9.1 を実測し、rc=101 だった
  - 11.1 は同じ失敗から rc≠0（R26）
  - 2.2・3.1〜6.2・10.1・10.2・13.1 の走らせたものは rc=0
  - 本数: server の `st31_` 97 本（65+32）、setup の `st31_` 20 本
- 手 6: 新しい経路は探していない。写しや記録の印を失う経路は、2 回目の R27（discarded）・R28・R29・R30 が開いたまま
- 手 7: 該当なし（`python3 scripts/plan_fix.py pending openspec/changes/st31-offsite-encrypted-copy` は `[]`、rc=0）

## code-verify の結論
- 結論: 申告と実測が不一致（9 件。2 回目の R24〜R31 の 8 件は直しの commit が無く開いたまま、新しく R32）。検証コマンドが rc≠0 なのは、2 回目と同じ 2.1・7.1・8.1・9.1・11.1 の 5 件。重いのは R24（本番の送りが毎回、restic に `--time` を拒まれる）・R27（時計が先へ進んだ回の守りが本番に届かない。irreversible・discarded）・R25（Linux の CI と Windows の通しが、試験の rest-server へ送れない）
- 確かめた範囲: 2 回目からの差分（`check-private.sh` だけ）、Task 2.1 の本文のコマンド、rest-server つきの server の `st31_` 97 本（素の環境と、許す網を足した環境）、setup の `st31_` 20 本、restic 0.18.1 への `--time` の直の実行、`check-offsite.sh`・`install-check.sh --self-test` / `--check-coverage`・`check_scenarios.py`、`check-private.sh`（本番・`--self-test`・試しの入力 6 つ・1 つ前の版で壊した走り）、13.1 の `ci.yml` の grep、PR と CI の run の有無、`plan_fix.py pending`
- 見ていない範囲: Windows 向けの clippy（13.1）と `st30_`、R27〜R31 の走らせ直し（`crates` の差分 0 を根拠に引き継いだ）、`cargo test --workspace`（11.1）の走らせ直し、1.x・10.3・10.4、7.1〜9.1・11.1 の本文のコマンドそのもの（`up` / `down` を外し、同じ絞りで走らせた）、Windows の実機と CI の `install-windows`（PR も run も無い）、本人の機器と Tailscale（12.1）、再起動をまたぐ送りの途中・応答が読めない・件数が合わない経路

## security review（9b644ff..3284ccf）

見た経路:
- 前回（9b644ff..d8d2ec4）からの差分だけを見た。新しく本番に届いたのは拠点外へ送る経路。`backup/mod.rs:227` の予定の仕事 → `run_to` が成功 → `Sender::new`（`offsite/staging` を消して作り直す）→ `receive` → `send_latest` → `send_set`（4）
- `send_set` の流れ: `materialize` が組を `offsite/staging/<組>` へ平文で解く（`sender.rs:206`）→ `repository_is_private`（`:215`）→ restic の `repository_id`・`init`・`backup`（どれも `:215` より後）（4）
- 私設網の確かめ（`target.rs:84` の `repository_is_private`）: `rest:` の後のホストとポートを切り出す → 名前解決 → 全部の番地が許した網に入るときだけ送る。網の既定は `nets.rs` の 2 つ。`ASHIATO_OFFSITE_ALLOWED_NETS` で替えられる（`target.rs:160`）。この値はサービスでは `server.json`（ST55 の ACL）から入る（`service.rs:341`）（3）
- 送れなかったときの記録: ログは `reason = kind.as_str()` だけ（`sender.rs:146`）、`status.json` は種類と時刻だけ。restic の stderr・URL・パスワードはどちらにも載らない。restic のパスワードは引数でなく環境変数で渡す（前回のまま）（3）
- `GET /backup-status` の `offsite`: 新しく足した値は `status: "encrypt_key_missing"` と、`local_encryption` を実際の鍵の有無にしたことだけ。口と認可は前回のまま（未ログインは 401・収集の token は 403。前回 4）。`lib.rs` の router は前回から変わっていない（2）
- `spawn.rs`: 起こせるのは、ファイル名が許した道具の名前か、その名前に `_`・`-` を続けたものだけ。道具のパスは `server.json` か配布の場所から来る（2）
- インストーラ `backup-decrypt`: 組の直下の `encryption.json` だけを飛ばし、`manifest.json` も解く。辿り方は `read_dir` のままなので、組の中の名前が出力の外へ出ない（3）
- 鍵の型（`EncryptionKey`・`OffsiteKey`）と、パスワードを持つ `SenderConfig`・`Sender` は `Debug` を derive している。本番のコードにそれを `{:?}` や `?x` で書き出す所は無い（grep で 0 件）（2）
安全の決め手: 拠点外の宛先に restic が触れるのは `send_set` の中の `repository_is_private` を通った後だけで、許した網の外の宛先には一度も接続しない —— 確かさ 4。一時の試験（`offsite::sender::tests` に置き、走らせた後に元へ戻した）で確かめた。偽の restic（呼ばれたら印のファイルを書く sh）を使い、`rest:http://192.0.2.10:8000/` へ送らせた。結果は `RESULT Err("not_private_network")`・`RESTIC_CALLED false`・`STAGING_LEFT []` で、`status.json` には `"kind":"not_private_network"` だけが載った。同じ試験で URL の読み方のずれを 8 つ試した（loopback・`localhost`・userinfo に許した番地を置いたもの・`#@` や `?@` の後に許した番地を置いたもの・公開の IPv6・`rest:` の無い URL）。どれも `Ok(true)` にならなかった（`Ok(false)` か名前解決の失敗）。`rest:http://<既定の網の番地>:8000/` だけが `Ok(true)` だった
見ていない範囲: 名前解決の後に restic が自分でもう一度解く間の差し替え（DNS の rebinding。URL は管理者が決める）と、restic が従う HTTP のプロキシ・リダイレクト。Windows の実機での `offsite\staging` の ACL（状態の置き場から受け継ぐ前提）。`elevation_script` に渡す引数の引用は前回に続いて見ていない

## R33. 送りの途中でサービスが止まると、拠点内で暗号化した組を解いた平文の全体（DB・原本・書庫）が `offsite\staging\<組>` に残る。次に予定の回が成功するまで消えない
- 成果物: crates/server/src/offsite/sender.rs / crates/server/src/backup/mod.rs
- 根拠（確かさ 3）:
  - `send_set` は restic で送る前に、組の全体を `materialize` で `offsite/staging/<組>` へ平文で解く（`sender.rs:206`。拠点内の暗号化を入れていれば `decrypt_file`）
  - この平文を消す所は 3 つだけ:
    - 送り終えたとき（`sender.rs` の `send_set` の末尾 `fs::remove_dir_all(staging)`）
    - `send_set` が `Err` を返したとき（`send_latest` の `:181`）
    - 次の `Sender::new`（`:87〜90`）
  - `Sender::new` を呼ぶ本番のコードは `backup/mod.rs:230` の 1 か所だけで、`run_to` が `Ok` のときしか通らない
  - `offsite/staging` を消す処理は、起動時（`service.rs`）にも `run_to` の始めにも無い。`grep -rn 'offsite/staging' crates/server/src` で試験の外の当たりは `sender.rs` だけ。`run_to` の始め（`run.rs:879`）が消すのは `backups/staging` だけ
  - 送り（`receive`）は同期の呼び出しで、停止の知らせを見ない（`offsite/` に `stop_signal` の当たりは 0 件）。PC の終了・サービスの停止・電源断で送りが途中で切れると、上の 3 つのどれも通らない
  - 送りは 1 日の上限（既定 1024 KiB/s）で何時間もかかる（design D7・P5 の 1 年目で約 40 GB）。そのため、夜に PC を落として途中で切れるのはふだん起きる
  - 平文が残るのは次に予定の回が成功するまで。回が失敗し続ける（DB が起きない・置き場に書けない）間は、期限なく残る
  - 残る平文には、組を取った後に本人が本文ごと消した記録も入っている。design の約束（`design.md:190`「送り終えるかやめたら消す」）と D5（状態の置き場に置く平文は DB の写しだけ）の外で残る。R13（`backups\staging` の DB の写し）と同じ形の残り方で、こちらは原本と書庫も含む
- kind: technical
- loss: exported
- 提案: サービスの起動時（または `run_to` の始めの `backups/staging` を消す所と同じ場所）でも `offsite/staging` を消す。送りの途中で停止の知らせを見て、区切りの間で抜けるときに消す。「`offsite/staging` が残った状態から起動し直すと、送りより前に消える」を試験で固定する
- 処置: fixed D19 仮（D19 の本文「起動のときと送りを始めるときに、落ちた後に残った一時の写しを消す」が実装に無かった。起動のとき作る Sender::new（backup/mod.rs:85）で前の回の offsite/staging を消し、送りを始めるとき送る組以外を消す。平文を消すだけで、拠点内の組は残り送りは解き直して続くので失うものは無い。provisional.jsonl の D19 は Q13 に従う）
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## /code-review（9b644ff..13f30c1）

見た: Claude Code の組み込みの `/code-review`（16 件）。写しは scripts/code_review_record.py

## R34. The off-site upload blocks a tokio worker for as long as it runs. `Sender::receive` does synchronous work (restic backup, check, prune, decryption, file copies) inside the async `Schedule` task, and it runs while `self.lock` is still held. Fix: move the send into `tokio::task::spawn_blocking`, and release the backup lock before it starts.
- 成果物: crates/server/src/backup/mod.rs:232
- 根拠: A full set of several GB is sent during the day at the 1024 KiB/s upload limit. The upload takes hours. For that whole time one runtime worker is blocked inside `Command::output()`, and the nightly rewrite or the next backup cannot get `self.lock`. On a small runtime, HTTP handlers stall too.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R35. The 12-month retention never deletes anything in production. The forget list only keeps snapshots that `tagged(snapshot, set, "full")` matches, and that check requires `set=<current set name>`. Set names are unique timestamps (`20261212T000000Z-full`), so older sets' snapshots never match. The tests pass only because the fixture tags every snapshot with the same set name. Fix: choose retention candidates by the `full` tag (and seq/time) across all sets, not by the current set name.
- 成果物: crates/server/src/offsite/retention.rs:306
- 根拠: Weekly full sets A (2025-01) and B (2026-02) are sent. When B is retained, `set` is B's name, so A's snapshot is filtered out and never forgotten. The repository grows without limit, and so does the estimated cost.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 8.1
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）

## R36. The installed Windows server looks for restic in the wrong place. `bundled` is `<exe dir>/pgsql/bin`, so `dir.parent().join("restic")` gives `<exe dir>/pgsql/restic/restic.exe`. `package.sh` puts it at `<zip root>/restic/restic.exe`, and the installer never sets `ASHIATO_RESTIC`. Fix: build the path from the executable's directory (`exe.parent()/restic/restic.exe`), not from the pgsql bin directory.
- 成果物: crates/server/src/backup/run.rs:276
- 根拠: The release zip is installed as a service. Every send spawns a path that does not exist, gets NotFound, and is mapped to `Unreachable`. The off-site copy never works in a real install. install-check misses this because it runs `$WORK/unpacked/restic/restic.exe` directly.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 13.1
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 4 @f5b2866fe7624f56bf51f7a30cb7ac3e181cab2f）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R37. The scheduler throws away the sender's state on every round. A new `Sender` is built for each successful run, so the one-hour `retry_after` backoff and `pending_clock`/`pending_previous` never carry over. The notice also always sends `ClockDecision::Normal` with `previous_started_at: None`, so the clock-ahead/behind retention branches never run outside tests. A failed send is also not retried until the next full set. Fix: keep one `Sender` in `Schedule`, and pass the real clock decision and previous start time from the backup status.
- 成果物: crates/server/src/backup/mod.rs:229
- 根拠: The clock jumps back a month. The scheduler still reports Normal with no previous time, so `verify_and_retain` treats the round as normal and forgets snapshots the clock-behind logic was meant to keep.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R38. The `encrypt_key_missing` status that `run_to` writes is overwritten straight away. When the key cannot be read, `offsite_key` is also `None`, because both come from the same `read_stored`. After a successful run, `Sender::new` then writes `status = "not_configured"`. Fix: have `Sender::new` keep `encrypt_key_missing`, or have the sender set it itself when `local_encryption_requested` is true and the key is missing.
- 成果物: crates/server/src/offsite/sender.rs:87
- 根拠: Encryption is on and the key store cannot be read. `run_to` falls back to the default place and records encrypt_key_missing. The run succeeds, then `Sender::new` persists not_configured. The API reports "not configured" instead of the missing key.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 6.1
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R39. A network outage is reported as a missing repository. `restic.repository_id().ok()` throws away the error, and a matching receipt with `observed == None` becomes `RepositoryAction::Missing`, which then bails with `repo_missing`. Fix: map only a real repo-missing error (exit 10) to `Missing`, and pass Unreachable/AuthFailed errors through.
- 成果物: crates/server/src/offsite/sender.rs:239
- 根拠: The rest-server is temporarily down after the receipt was written. `cat config` fails with a connection error, and status shows `last_failure.kind = repo_missing` instead of `unreachable`. That points the user at re-creating the repository.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R40. Errors are classified by plain substrings over stdout and stderr together, so ordinary output can be mistaken for an error. `"401"`, `"507"`, `"connect"` and `"network"` can appear in `--json` progress lines (byte counts, ids, paths). The `connection` check also runs before the wrong-password check. Fix: classify only from stderr and the exit code, and match restic's real messages (for example `Fatal: wrong password`, HTTP `401 Unauthorized`).
- 成果物: crates/server/src/offsite/restic.rs:49
- 根拠: A backup fails partway. Its stdout JSON status lines contain `"bytes_done":14012...`. `text.contains("401")` is true, so the failure is reported as auth_failed and the user is told to fix the password.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）

## R41. A failed integrity check is never reported as `verify_failed`. In `run_with_paths`, the `failure` argument only matters for `PruneFailed`. For `check_read_data_subset`, a non-zero exit goes through `from_output`/`from_exit_code`, so exit 1 becomes `SendFailed` and exit 3 becomes `SourceUnreadable`. Fix: when `failure == VerifyFailed`, return VerifyFailed unless the error is a clear transport or auth error.
- 成果物: crates/server/src/offsite/restic.rs:288
- 根拠: `restic check --read-data-subset` finds corrupt pack data and exits 1. Status records send_failed, and the `VerifyFailed` kind in the API is never produced.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 8.1
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）

## R42. `repository_is_private` rejects addresses the installer accepts. It requires an explicit `:port` and takes the host from `rsplit_once(':')`. So an IPv6 literal (`[fd7a:...]:8000`) keeps its brackets and cannot be resolved, and a URL with no port (which `validate_destination` accepts) fails. Every send then fails with send_failed. Fix: parse the URL with a proper parser (`url::Url`, with a default port per scheme and brackets removed), and make the installer validator use the same rules.
- 成果物: crates/server/src/offsite/target.rs:93
- 根拠: The user enters `rest:http://nas.tailnet/user/`, which `validate_destination` accepts. Every send returns the error 「保管先のポートが無い」, and the default IPv6 allowance (fd7a:115c:a1e0::/48) can never match a literal address.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R43. The private-network check resolves the host name once, but restic resolves it again when it connects (TOCTOU / DNS rebinding). Nothing ties restic's connection to the addresses that were checked. Fix: give restic the checked IP, or re-check right before each restic call and accept the remaining risk on the record.
- 処置: fixed 7.1
- 成果物: crates/server/src/offsite/target.rs:96
- 根拠: An attacker-controlled DNS name first answers with 100.64.x.x and passes `all_addresses_are_private`. It then answers with a public IP when restic connects, so encrypted backups go to an outside host against the design's network restriction.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R44. `sending` can stay set forever. `receive` sets `record.sending` to the notice's set before calling `send_latest`. If `send_latest` returns Ok without sending (no non-metadata full set, or the source is gone and there is no newer full in `send_latest_available`), the success path writes only `status`. Fix: clear `sending` in the success branch of `receive`.
- 成果物: crates/server/src/offsite/sender.rs:128
- 根拠: The notified set directory is removed by local retention before the send. `send_set` goes to `send_latest_available` and finds nothing, and the API shows `sending: {name, completed_parts: 0}` indefinitely.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R45. The Linux rust job reads the env file from `$TMPDIR/st31-offsite.env`, but the job never sets TMPDIR. `st31-offsite-env.sh` writes to `${TMPDIR:-/tmp}/st31-offsite.env`, which is `/tmp/...`. Fix: read `${TMPDIR:-/tmp}/st31-offsite.env`, or export a fixed path in both places.
- 成果物: .github/workflows/ci.yml:164
- 根拠: On ubuntu-24.04 TMPDIR is unset. The loop redirects from `/st31-offsite.env`, which does not exist, so the step fails and the rust job goes red before any test runs, or the ASHIATO_TEST_* variables are never exported.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 10.4
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R46. `offsite-key new --replace` swaps the stored key, and the local encrypted sets made with the old key then stop working. `scan_sets_with_key` with the new derived key cannot decrypt their `set.json`, so they land in `unreadable`. The metadata-only fallback only applies when the key is `None`. Fix: refuse to replace while encrypted local sets exist, or keep the old key for reading (or re-encrypt the sets) and tell the user.
- 成果物: crates/installer/src/main.rs:3747
- 根拠: Encryption is on and there are several encrypted sets. The user runs `offsite-key new --replace rest:http://new:8000/u/`. After the restart, every existing set scans as unreadable. The incremental chain breaks, the status lists unreadable sets, and sending them off-site fails.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 4.1
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 14 @19b21b4aed1f8a5dc6660aacdf7760e180529319）
- 判定: ADDRESSED（re-review 15 @db908834501377f37280b50dd1e6e9d7a0f8bd68）
- 判定: ADDRESSED（re-review 16 @64a43a50caeafe5069d17bc7d9ef2517df12e190）

## R47. `check_restic_vulnerabilities` fails whenever restic publishes any newer release, not only when there is a known vulnerability. It also runs on every `check-vulns.sh` call, including CI's `--base`. Fix: look restic up in OSV/GHSA (or only fail on releases marked as security fixes), or use the exception table with a deadline instead of matching the version exactly.
- 処置: fixed 1.3
- 成果物: tools/check-vulns.sh:49
- 根拠: restic 0.18.2 is released with only feature changes. From then on every PR's `tools/check-vulns.sh --base` exits 1 with 「脆弱性の検査が必要」, so unrelated changes are blocked until someone bumps restic.lock.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）

## R48. The rest-server port `HTTP+400` collides with ports already in use. For the main checkout and `-verify` (both on HTTP 18787) it is 19187. That makes the two share the same port and container name, and 19187 is also the reserved HTTP+1 port of the `-st93` Story (19186). Fix: give main and verify their own fixed rest ports outside 19000–19799, and add both to the check-ports self-test.
- 成果物: tools/ports.sh:69
- 根拠: A verify batch runs `st31-offsite-env.sh up` while main's rest-server is running. It computes the same container name `ashiato-st31-rest-server-19187` and `docker rm -f`s main's server.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 1.2
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）

## R49. The plain key handoff file can stay on disk. If the server's import fails (the write/read-back does not match, the text is not UTF-8, or the key store errors), `import_handoff` returns without removing `offsite-key.handoff`. The installer then just times out after 180 s. Fix: have the installer delete the handoff when `wait_for_key_handoff` times out, and have the server delete invalid handoffs.
- 成果物: crates/installer/src/main.rs:3810
- 根拠: Writing to the credential store fails during import. `offsite-key.handoff`, which holds the 32-character key in plaintext, stays in the settings directory indefinitely after the installer reports 「サーバが鍵の引き継ぎを完了しませんでした」.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 4.1
- 判定: ADDRESSED（re-review 1 @77b81c540af1d64d07fee35f47684a35a2350a70）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 14 @19b21b4aed1f8a5dc6660aacdf7760e180529319）
- 判定: ADDRESSED（re-review 15 @db908834501377f37280b50dd1e6e9d7a0f8bd68）
- 判定: ADDRESSED（re-review 16 @64a43a50caeafe5069d17bc7d9ef2517df12e190）

## settle_review（re-review 1 @77b81c5）: 処置の直しが新しく壊したもの

## R50. 通知の set_dir を常に self.config.sets_dir（既定の置き場）から組む。選んだ置き場に取った組が拠点外へ送られず、既定の置き場の古い完全を送ったまま状態が ok になりうる。R29 の直しがこの配線を通らない。
- 成果物: crates/server/src/backup/mod.rs
- 根拠: crates/server/src/backup/mod.rs:251（re-review 1 の New Breakage。Important）
- kind: technical
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R51. UTC のまま整形した時刻を restic が現地時刻として読む。JST の PC ではスナップショットの時刻が 9 時間ずれ、保持の日付境目の判定もずれる。R24 の書式の直しが R21 のずれを残した。
- 成果物: crates/server/src/offsite/restic.rs
- 根拠: crates/server/src/offsite/restic.rs:235（re-review 1 の New Breakage。Important）
- kind: technical
- 処置: fixed 8.1

---
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）

# code-verify（4 回目）— st31-offsite-encrypted-copy

検証した木: `6413eb033`（`feat/st31-offsite-encrypted-copy`）。re-review 1（`77b81c540`）からの製品の差分は Task 14 の 3 commit（`14cdaee6a`・`68a5f8196`・`1c194f0ee`）だけ。`git diff --stat 77b81c540..HEAD -- crates tools .github` の当たりは `backup/mod.rs`・`backup/run.rs`・`offsite/{restic,retention,sender,target}.rs`・`st30_tests.rs`（`pub(super)` を `pub(crate)` にしただけ。試験の中身は変わっていない）・`st31_offsite_tests.rs` の 8 ファイル。`tools` と `.github` の差分は 0。

作業ツリーで一時に変えたのは、壊した 6 通り（手 2・手 3）と一時の試験 1 本（手 6）。どれも元のファイルを写しから書き戻した。`review/code.md` を書く前の `(git status --porcelain; git diff) | sha256sum` は、壊す前も後も `e3b0c442…`（空）だった。書いた後も `git diff -- crates` は空。

rest-server は、各コマンドの本文どおり `tools/st31-offsite-env.sh up` / `down` で起こして消した（走り始めの時点では、この worktree の container は無かった）。
**この席の手違い:** 11.1 の 1 回目の走りの最中に、手 6 の一時の試験のために `up` / `down` を走らせ、同じ container を消した。その走りは止めて捨て、2 回目を最初から走らせた。下の表の 11.1 は 2 回目の値。

## 申告

- 申告: **24/25**（`[x]` は 1.1〜11.1・13.1・14.1 の 24 件。`[ ]` は 12.1 の 1 件で、物理の確認待ち）。`evidence.jsonl` の 14.1 の最後の 3 件は `1c194f0ee` で PASS
- 今回走らせた検証コマンド
  - 14.1 の本文の 3 つ（`up` → `cargo test -p ashiato-server st31_` → `down` と `st31_wiring_clock_ -- --list` の本数、`st30_`、`check_scenarios.py`）
  - 2.1・3.1・4.1〜4.4・6.2 の本文のコマンド（本数の下限も）
  - 9.1 の `check-openapi.sh` / `check-log-private.sh`
  - 2.2 の `check-offsite.sh`（本番と `--self-test`）
  - 10.1・10.2・13.1 の `install-check.sh --self-test` / `--check-coverage` と 13.1 の `ci.yml` の grep
  - Windows 向けの clippy（3.1・13.1・11.1 の 3 つの形。どれも rc=101）
  - 5.1〜9.1 の `-- --list` の本数（試験そのものは 14.1 の `st31_` の走りで代えた。各 Task の本文の `up` / `down` つきの形では走らせていない）
  - 11.1 の `cargo test --workspace`（`up` / `down` つき）
  - CI の `rust` の job と同じ `cargo clippy --workspace --all-targets -- -D warnings`（`ci.yml:158`）
  - `plan_fix.py pending`

## 実測

| 項目 | 検証コマンドの rc（実測） | 主張と実体 | 指摘 |
|---|---|---|---|
| 1.1〜1.3・10.3・10.4 | 走らせていない（`tools` と `.github` の差分 0） | — | — |
| 2.1 | 0（`st31_spawn_` 3 本、下限 2） | 一致 | — |
| 2.2 | `check-offsite.sh` 0、`--self-test` 0 | 一致 | — |
| 3.1 | `st31_key_` 0（6 本、下限 4）。**Windows 向けの clippy は 101** | **不一致** | R52 |
| 4.1〜4.4・6.2 | setup の `st31_` 0（20 本）。`key_` 5・`dest_` 10・`lifecycle_` 2・`repo_new_` 1・`decrypt_` 2 で、どれも下限ちょうど | 一致 | — |
| 5.1・5.2・6.1・7.1・8.1・9.1 | 14.1 の本文の走りで `st31_` 103 本が通った（rest-server つき）。本数は `restic_` 3/2・`target_` 9/9・`local_enc_` 16/15・`send_` 30/24・`retention_` 20/19・`status_` 10/9（実数/下限）。`st30_` 255 本も 0。`check-openapi` 0、`check-log-private` 0 | rc は一致。ただし試験は re-review 1 から変わっていない（R8・R9・R10・R12・R31 は開いたまま） | 引き継ぎ |
| 10.1・10.2 | `--self-test` 0、`--check-coverage` 0（114 Scenario） | Windows の通しは未実測（PR と CI の run が無い） | — |
| 11.1 | `check_scenarios.py` 0。**`cargo test --workspace` は 101**（server の lib で 2884 passed / 1 failed。落ちたのは `ch34_body_over_limit_is_413_and_stores_nothing`。単独では 3 回とも ok）。**Windows 向けの clippy（`--workspace`）は 101** | **不一致** | R52・R54 |
| 13.1 | `--self-test` 0、`--check-coverage` 0、`ci.yml` の grep 0。**Windows 向けの clippy は 101** | **不一致** | R52 |
| 14.1 | 本文の 1 つ目 0（`st31_` 103 passed、`st31_wiring_clock_` 5 本、下限 4）、2 つ目 0（`st30_` 255 passed）、3 つ目 0 | rc は一致。配線を 3 通りに壊すと、どれも落ちる試験があった（手 2）。印の先の試験が THEN を見ていない Scenario が 2 つある | R55 |

**検証コマンドの rc が申告と違うのは 3 件（3.1・13.1・11.1）。** 3 件とも、Windows 向けの clippy が 13.1 の証跡（`0af89d92d`）の後に入った変更（`4ee5fcb36` の lint、Task 14 の試験）で落ちる。11.1 はほかに、並走で落ちることがある `ch34_` の 1 本（main に直しがある）で rc=101 になった（R54）。
14.1 の配線（2 回目・3 回目の R27 の本体）は、壊して確かめると効いていた。新しい指摘は 4 件（R52〜R55）。

---

## R52. Windows 向けの clippy（3.1・13.1・11.1 の検証）と、CI の `rust` の job と同じ clippy が、今の木では手元で rc=101 になる。Task 14 の試験が、Windows ではコンパイルできない
- 成果物: crates/server/src/st31_offsite_tests.rs:29〜47 / crates/server/src/backup/mod.rs:267 / crates/server/src/offsite/key.rs:104 / .github/workflows/ci.yml:158・302
- 根拠:
  - **Windows 向け。** `cargo clippy -p ashiato-server -p ashiato-setup --all-targets --target x86_64-pc-windows-gnu -- -D warnings`（13.1）は rc=101 だった（`.superpowers/sdd/logs/20261215-230756-clippywin.log`）。3.1 の形（`-p ashiato-server` だけ）も、11.1 の形（`--workspace`）も rc=101 だった（`…-clippywin31.log`・`20261216-000007-clippywinws.log`）。エラーは 2 種類
    - `error[E0432]: unresolved import crate::st30_tests::run`（`st31_offsite_tests.rs:44`）と、同じく `crate::st30_tests::sched`（`:46`）。`st30_tests.rs` の `run`（`:598`）と `sched`（`:2795`）は `#[cfg(unix)]` の下にある。一方、Task 14 の `mod wired` と `st31_wiring_clock_` の 5 本には cfg が無い
    - `non-binding let on a future`（`backup/mod.rs:267` の `let _ = tokio::task::spawn_blocking(…)`。lib の本体。この行は `4ee5fcb36` で入った）
  - **証跡との関係。** 13.1 の証跡（`evidence.jsonl`。head `0af89d92d`）では同じコマンドが PASS だった。この 2 つの原因は、どちらもその後の commit で入った
  - **Linux の CI。** `ci.yml:158`（job `rust`）と同じ `cargo clippy --workspace --all-targets -- -D warnings` は、手元（rustc / clippy 1.99.0 stable）で rc=101、エラーは 7 件だった（`20261215-230938-clippyci.log`）。CI は `dtolnay/rust-toolchain` の stable（`ci.yml:155`）なので、lint の分が CI でも同じに出るかは見込み。E0432（Windows の側）は版に依らない
    - `backup/mod.rs:267`（上と同じ）
    - `offsite/key.rs:104` `used underscore-prefixed binding`（`#[cfg(not(windows))]` の中で `_state_dir` を使っている。`19d36df9d` から）
    - `st31_offsite_tests.rs:23・57・129・130・180` の `unwrap()`（`-D clippy::unwrap-used`。Task 14 の `14cdaee6a` で入った）
  - **起きること。** PR の head では、`ci.yml:302` の Windows の clippy（job `collector-windows`）が赤になる。CI の `rust` の job も、手元と同じ lint の版なら赤になる。Q17 は「PR の head の CI の緑」を完了の証跡にしているので、merge gate を通らない
- kind: technical
- 処置: fixed 14.1
- 提案:
  - `mod wired` と `st31_wiring_clock_` の 5 本を `#[cfg(unix)]` で包む（参照先の `st30_tests` の部品と同じ扱い）。`unwrap()` は同じファイルの `must` に替える
  - `mod.rs:267` は `drop(tokio::task::spawn_blocking(…))` にする。`key.rs:104` の引数は、名前から `_` を外して、Windows の側で使わない旨を `let _ = state_dir;` で示す
  - 3.1・13.1・11.1 の clippy と `ci.yml:158` の形を走らせ直して、証跡を取り直す
- 判定: NOT ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）: st31_offsite_tests.rs:13 の SetKind の import と :22 の fn at が cfg(unix) の wired からしか使われず、Windows では未使用になって -D warnings で落ちる。Windows の clippy を走らせ直した証跡も無い
- 処置: fixed 14.1
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R53. 時計が先へ進んだ回の完全の送りが失敗すると、次の完全の回で守りが 2 件目として足され、境目をまたいだ写しが Scenario の値より長く残る（「延びるのは 1 回だけ」が崩れる）
- 成果物: crates/server/src/offsite/sender.rs:151〜161・173〜186・196〜198 / crates/server/src/offsite/retention.rs:322〜357
- 根拠:
  - **読んだ経路。** 送りが失敗すると、`receive` は `pending_clock` と `pending_previous` を戻さずに `Err` で返る（`sender.rs:173〜186`。戻すのは成功のときだけで、`:196〜198`）。次の回の知らせが `Normal` のときは `:156〜161` の条件に入らないので、`Ahead` と、先へ進んだ回の 1 つ前の時刻 P が残る。次の完全 K の送りが成功すると、`verify_and_retain_with_status_file` は `clock = Ahead`・`previous_at = P` で走る。中では `add_unseen_jumps`（ST30 の `status.json` から足す件 (P, J)）に加えて、`add_jump(P, K)` で 2 件目を足す（`retention.rs:346〜349`）
  - **一時の試験で確かめた**（`retention.rs` の試験の mod に足して走らせ、戻した）。入力は spec「時計が 1 年先へ進んだ回でも、12 か月分の写しはまとめて外れない」の値で、P = 2026-12-05、J = 2027-12-05、K = 2027-12-12
    - 保管庫には 2025-11-30・2025-12-07・2025-12-14・2026-11-29・2027-12-12 の完全を置き、控えには ST30 から足す件 (P, J, 364) を入れた
    - **送りが失敗して持ち越した形**（`Ahead`・P）で K を送った。残ったのは `[2025-12-07, 2025-12-14, 2026-11-29, 2027-12-12]` で、控えは `[(2026-12-05, 2027-12-05, 364), (2026-12-05, 2027-12-12, 371)]` だった
    - **J を送れていた形**（`Normal`・前の回なし）で K を送った。残ったのは `[2025-12-14, 2026-11-29, 2027-12-12]` で、控えは `[(2026-12-05, 2027-12-05, 364)]` だった。こちらは spec の THEN（「2027-12-12 の回の後、2025-12-07 の写しは無く、2025-12-14 の写しは残る」）と合う
  - **起きること。** 先へ進んだ回の送りが失敗する（機器が止まっている・回線が無い）と、`P → 送れた回` の日数で守りがもう一度延びる。失敗が続いた週の分だけ延びる量が増える。消した記録の本文を含む写しが、本人が Q14 で受け入れた長さ（12 か月 +（P から J までの日数 − 1 日）、design D9）を越えて残る。消えるものは無い（残りすぎの側）
  - **試験の外。** 配線の試験（`st31_wiring_clock_`）と保持の試験は、どちらも送りが成功する経路だけを通る
- kind: technical
- 処置: fixed 8.1
- 提案:
  - 送りが失敗したときの持ち越しを、`Ahead` の件を控えに足すのは 1 回だけにする形へ直す。例: `Ahead` の判断を受けた時点で、`record_unsent_clock` と同じく (P, J) を控えに入れ、送りの成功には `clock` を持ち越さない
  - 先へ進んだ回の送りが失敗した後、次の完全で控えが 1 件のままであることを、rest-server を使う試験で固定する
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R54. 11.1 の `cargo test --workspace` は、並走で落ちることがある `ch34_` の 1 本で rc=101 になった。main にある直しを、この branch は取り込んでいない
- 成果物: crates/server/src/ch34_tests.rs:46〜53 / tasks.md 11.1
- 根拠:
  - 11.1 の本文のコマンドは rc=101 だった（`.superpowers/sdd/logs/20261215-234019-ctws.log`）。server の lib は 2884 passed / 1 failed / 4 ignored で、落ちたのは `ch34_body_over_limit_is_413_and_stores_nothing`（`ch34_tests.rs:52`、`left: 388 right: 387`）。共有の試験用 DB の `core.event` を全部数えるので、並走する別の試験の挿入を拾う（`cargo test -p ashiato-server ch34_body_over_limit` は単独では 3 回とも ok）。2 回目の席の結論の「`ch34_` の 1 本」も、同じ原因とみられる（同じ試験だったかは確かめていない）
  - main には直しがある: `47f98a41a fix: 413試験を隔離DBで安定させる`。`git merge-base --is-ancestor 47f98a41a HEAD` は偽だった
  - `cargo test` は落ちた target で止まるので、残りは別に走らせた
    - `cargo test --workspace --no-fail-fast --exclude ashiato-server`: rc=101。`ashiato-collector-windows` の `runtime::tests::history_large_fetch_keeps_observing_foreground` が 30 秒の待ちで落ちた。単独で走らせ直すと rc=0。ST31 はこの crate に触れていない（`git diff --stat origin/main...HEAD -- crates/collector-windows` は空）。ほかに `test result: ok` の行が 25 あった
    - server の `--test server_startup --bins`: 53 passed、`--doc`: rc=0
  - ST31 の試験の失敗は無い。ただし 11.1 の `[x]` は、今の木では検証コマンドが rc≠0
- kind: technical
- 処置: fixed 11.1
- 提案: origin/main を取り込み（`47f98a41a` を含める）、11.1 の `cargo test --workspace` を走らせ直して証跡を取り直す。collector-windows の 1 本は負荷のある走りでだけ落ちたので、取り込んだ後にも落ちたら、その試験の持ち主の change へ返す
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 16 @64a43a50caeafe5069d17bc7d9ef2517df12e190）

## R55. Task 14 で印を足した 2 つの Scenario は、THEN の写しの残り方を、印の先のどの試験も観測していない。戻りの減らしを消しても、印の 1 本は通る
- 成果物: crates/server/src/offsite/retention.rs:707〜752 / crates/server/src/st31_offsite_tests.rs:201〜303 / specs/data-durability/spec.md:343〜359
- 根拠:
  - **「時計が戻ったら、守りで足す日数も戻る」**（spec:355。THEN は「2026-12-13 の回の後、2025-12-07 の写しは無く、2025-12-14 の写しは残る」）。印は 2 本ある
    - `st31_retention_clock_return_reduces_days`（`retention.rs:739`）: 控えが空のところから `Behind` を渡し、控えが空であることを見るだけ
    - `st31_wiring_clock_behind_incremental_round_reduces_the_extra_days`（`st31_offsite_tests.rs:284`）: 控えの `extra_days` が 0 になることを見る。写しは日付 2 つ（2025-11-30・2025-12-07）しか置かず、送りも起きない
    - **壊して走らせた（M5）。** `retention.rs:199` の減らし（`jump.extra_days = …saturating_sub(reduced)`）を消した。`st31_retention_clock_return_reduces_days` は **ok のまま**で、配線の試験だけが落ちた（1 passed / 1 failed）。戻した
  - **「時計が 1 年先へ進んだ回でも、12 か月分の写しはまとめて外れない」**（spec:343）。THEN の後半は「2027-12-12 の回の後、2025-12-07 の写しは無く、2025-12-14 の写しは残る」
    - 配線の試験（`st31_offsite_tests.rs:203`）は 2027-12-05 の回の後だけを見る
    - 保持の `st31_retention_year_jump_keeps_crossing_only`（`retention.rs:707`）は、spec と違う日付（2025-11-16・2026-11-20、前の回 2025-11-10）の 1 回だけを見る
    - 後半を観測したのは、この席の一時の試験（R53 の「J を送れていた形」）だけだった
  - 減らした後に写しが何日に外れるかは、試験で固定されていない
- kind: technical
- 処置: fixed 14.1
- 提案:
  - 2 つの Scenario の GIVEN の日付（2025-11-30 からの毎週日曜）で保管庫を作り、WHEN の 2 回の送りを通して、THEN の日付の写しの有無を見る試験を置き、印をそこへ移す
  - `st31_retention_clock_return_reduces_days` は、先に控えへ件を入れてから `Behind` を渡す形にする

---
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## 手ごとの記録（4 回目）

- 手 1: 新しい試験の固定値を python の `datetime.date` で計算し直した。すべて一致した
  - 試験 1 本目: P=2026-12-05、J=2027-12-05 で、2025-11-30 は外れ、2025-12-07 と 2026-11-29 は境目をまたいで残る
  - `extra_days`: 2026-11-29→12-03 で 3、2026-12-01→12-04 で 2
  - 戻りの減らし: 2026-12-04 から 2026-12-02 で 2（よって 2−2 = 0）
- 手 2: Task 14 の配線を 4 通りに壊し（M1〜M4）、`st31_wiring_clock_ -- --test-threads=1` を走らせた（rest-server つき）。どれも rc=101 で、どれも戻した
  - M1 `mod.rs:261` の時計の判断を、いつも `Normal` にした: 3 本が落ちた（`failed_round`・`incremental_round`・`behind_incremental`）
  - M2 `run.rs:331` の `backup_status_file = config.status_file()` を外した: 1 本が落ちた（`jumps_in_the_backup_status_are_added_at_startup`）
  - M3 `mod.rs:256` で、知らせを「組が取れた回だけ」に戻した（Task 14 の前の形）: 1 本が落ちた（`failed_round`）
  - M4 M1 と M2 を同時に壊した: 5 本すべてが落ちた
  - 印を持つ 1 本目（`…full_round_keeps_the_crossing_snapshots`）は、M1 だけでは通る。ST30 の `status.json` から足す経路が同じ件を補うため。M4 で落ちた。製品の欠けではない。知らせの経路は、印の無い 3 本が固定している
  - M6 `restic.rs:299`（`68a5f8196` の分類）で `SourceUnreadable` を外した: `st31_retention_unreadable_is_distinct` が落ちた（`retention.rs:525` の `unwrap`）。戻した
  - `target.rs` の差分（許す範囲を引数で渡せる `all_addresses_are_private_in` を足しただけで、既定の経路は同じ）は壊していない
  - `check-offsite.sh` は本番・`--self-test` とも rc=0（`crates` の子プロセスの起こし方に差分は無い）
- 手 3: `check_scenarios.py` は rc=0（`scenarios: OK`）
  - Task 14 の印は 2 つ（1 年先・時計が戻ったら）
  - 「時計が戻ったら、守りで足す日数も戻る」と「時計が 1 年先へ進んだ回でも…」の THEN の後半は、印の先の試験が観測していない（R55）
- 手 4: Q18 の決定は「境目をまたぐ写しだけを守り、重ねて延ばさない」と、`clock_jumps` を ST30 の `status.json` から読むこと
  - 延ばす日数の −1 と、戻りの減らしは、配線の試験の `assert_eq!(…extra_days, 3 / 2 / 0)` が固定している（手 2 の M1 で落ちる）
  - 読む場所は M2 で落ちる
  - 「重ねて延ばさない」は、送りが失敗した経路で崩れる（R53）。その経路を通る試験は無い
  - re-review 1 で NOT ADDRESSED の R10・R12（restic と保持の値、鍵を導く固定値）は、試験の差分が無いので開いたまま。`grep -rn "28f0d853\|e8822aff" crates/` は今回も 0 件
- 手 5: 上の表のとおり。rc≠0 は 3.1・13.1・11.1（R52・R54）
  - `cargo test --test <名前>` 型の検証は、この change の tasks に無い
  - 本数の下限: `st31_spawn_` 3/2・`st31_key_`（server）6/4・setup 5/10/2/1/2（どれも下限ちょうど）・`st31_wiring_clock_` 5/4
- 手 6: 隙間
  - **送りが失敗した後の持ち越し**で、守りが重なる（R53。一時の試験で実測）
  - **取れなかった回の知らせ**: `set_dir` に置き場そのもの（`mod.rs:264`）を渡す。`receive` は、その親（`<状態>/backups`）を `self.config.sets_dir` に入れる（`sender.rs:139〜141`）。読む所を `grep -n "config.sets_dir" crates/server/src/offsite/*.rs` で見た。すべて `receive` が送る経路（`:208・225・393・417`）にあり、その前に、組の取れた回の知らせが正しい親へ戻す。なので、今は失うものが無い（記録だけ）
  - **R50**（`mod.rs:262〜265` が、いつも `self.config.sets_dir` から `set_dir` を組む）と **R51**（`restic.rs:235` が UTC のまま `--time` に整形する）は、行が変わっていないので開いたまま
    - Task 14 の 1 本目は `assert!(dates[2] >= date("2027-12-04"))` で、この機械（`date +%Z` は JST）での 1 日のずれを許している。R51 のずれは、新しい試験でも見つからない
  - 再起動をまたぐ送りの途中・応答が読めない・件数が合わない経路は、今回も見ていない
- 手 7: 該当なし（`python3 scripts/plan_fix.py pending openspec/changes/st31-offsite-encrypted-copy` は `[]`、rc=0）

## code-verify の結論
- 結論: 申告と実測が不一致（4 件。R52〜R55）。検証コマンドが rc≠0 なのは 3.1・13.1・11.1 の 3 件。R52 は、Task 14 の試験が Windows でコンパイルできないことと、lib の clippy の 2 件。Windows の clippy は赤になり、CI の `rust` の job も手元と同じ lint の版なら赤になる。R53 は、時計が先へ進んだ回の送りが失敗すると守りが重なって延びる。R54 は、並走で落ちることがある `ch34_` の 1 本（main に直しがあり、未取り込み）。R55 は、Task 14 で印を足した 2 つの Scenario の THEN を、どの試験も見ていないこと。14.1 の配線そのものは、壊して確かめると効いていた。re-review 1 で開いたままの R8・R9・R10・R12・R21/R51・R29/R50・R31 は、今回も直しの差分が無い
- 確かめた範囲: 14.1 の本文の 3 つ、5.1〜9.1 の本数、`ch34_` の単独の 3 回、2.1・2.2・3.1・4.1〜4.4・6.2・9.1 の 2 つ目と 3 つ目・10.1・10.2・13.1・11.1 の本文のコマンド（11.1 と 14.1 は rest-server の `up` / `down` つき）、Windows 向けの clippy 3 つの形と CI の Linux の clippy、`cargo test --workspace` と、落ちた target の後の残り（`--no-fail-fast`・統合・bin・doc）、壊した 6 通りの走り（配線 4・戻りの減らし・失敗の分類）、送りの失敗を模した一時の試験 1 本、固定値の python での計算し直し、`plan_fix.py pending`
- 見ていない範囲: Windows の実機と CI（`install-windows` と、`rust` の job の clippy の版。PR も run も無い）、5.1〜9.1 の本文の `up` / `down` つきの形そのもの（14.1 の `st31_` の走りで代えた）、1.1〜1.3・10.3・10.4 の走らせ直し（`tools` と `.github` の差分 0）、R53 の送りの失敗から持ち越しまでを Sender ごと通す走り（持ち越しはコードを読んだ結果で、保持の段だけを実測した）、本人の機器と Tailscale（12.1）、再起動をまたぐ送りの途中・応答が読めない・件数が合わない経路

## security review（9b644ff..1ac8450）

見た経路:
- `GET /backup-status`（lib.rs:4918。差分は欄 `offsite` を足しただけ）→ `access_log::middleware`（access_log.rs:275-313。除外の一覧に無い）→ `read_offsite`（backup/status.rs:150-181）→ JSON は状態の語・組の名前・時刻・件数・バイト数・鍵の指紋 8 桁だけで、URL と合言葉の欄は無い（4。認証なし 401・収集の token 403・画面のログイン 200 を本物の router で実測）
- `offsite-key new|enter`（installer main.rs）→ 鍵は端末にだけ出す → `offsite-key.handoff.tmp` を空で作り、`icacls /inheritance:r` でサーバのサービスと Administrators だけにしてから鍵を書き、rename → サーバの `load_or_import`（offsite/key.rs:17-75）が資格情報ストアへ入れ、成功しても失敗しても引き継ぎを消す。インストーラも 180 秒の待ちが切れたら消す（3）
- 引き継ぎを植えて鍵を差し替える道: 状態の置き場の ACL はサーバのサービスが M、本人は RX だけ（installer commands.rs:481-492）。本人やほかの利用者は `settings\` に書けない（2）
- `server.json` の `ASHIATO_OFFSITE_URL` / `ASHIATO_OFFSITE_PASSWORD`（backup/run.rs:294-295）→ `Restic::command`（offsite/restic.rs:354-366）→ 鍵と rest の合言葉は環境変数でだけ渡し、argv は `-r <URL> --cache-dir … --json <操作>` だけ（4。偽の restic で子の argv を実測）
- 保管先の URL → `repository_is_private`（offsite/target.rs:92-140）が、restic を起こす前に毎回 host を名前解決して既定の範囲と照らす → 範囲内の番地は通る（4）。ただし子の restic の接続先は環境の proxy で替わる → R56
- restic の失敗 → `from_stderr` で種類にだけ分ける（restic.rs:47-72）→ `offsite/status.json` とログには固定の語だけを書く（offsite/status.rs・retention.rs:279-395・sender.rs:176/189）。stderr・URL・パスは状態にもログにも出ない（3）
- `backup-decrypt <組> <出力>`（installer offsite.rs `decrypt_tree`）→ `read_dir` で得た名前を `output.join` する（`..` は入らない）→ `create_new` で書く。出力先が既にあれば断る（3）
- 依存: restic は `restic.lock` の版と SHA-256 で固定し、合わなければ捨てる（tools/release/restic.sh:10-36）。足した crate は `age 0.11`・`hkdf 0.12`・`windows-sys 0.61`（Credentials の feature だけ）と、workspace 内の `ashiato-offsite-key`（2）
- 開発と CI の rest-server: `tools/st31-offsite-env.sh:43` の `docker run -p "$ASHIATO_REST_PORT:8000"` → 0.0.0.0 と [::] で待ち受ける → R57（4）。CI の Windows の rest-server は runner の中だけで、合言葉は run ごとに変わる（ci.yml:794-796）（2）

安全の決め手: この差分が外から読める口に足したのは `GET /backup-status` の欄だけで、その口は内部の口と同じ `access_log::middleware` の認可を必ず通る（資格情報が無ければ 401、収集の token なら 403）—— 確かさ 4。`crates/server/src/` に一時の試験を置いて本物の `crate::router` に 3 通りの要求を送り、`PROBE none=401 Unauthorized token=403 Forbidden web=200 OK body_has_offsite=true` を得た（`cargo test -p ashiato-server zz_probe -- --nocapture`、2 passed。試験は走らせた後に消し、作業ツリーは差分なしに戻した）
見ていない範囲: 拠点内の暗号化の形式（backup/encryption.rs の age の使い方と指紋の長さ）と、staging に平文が残る件（R13・R17・R33 で既出）。Windows 実機の資格情報ストア（`CRED_PERSIST_LOCAL_MACHINE`）を誰が読めるか。restic 本体が proxy の環境変数に従うことの実測（restic の取得を auto mode が拒んだ）。昇格したインストーラに引数を渡す経路

## R56. 私設網の確かめは URL の host だけを見る。restic の子は `HTTP_PROXY` / `HTTPS_PROXY` を引き継ぐので、proxy があると送りが私設網の外の proxy を通る
- 成果物: crates/server/src/offsite/restic.rs
- 根拠: `Restic::command`（restic.rs:354-366）は `repository_is_private(&self.repository)` で URL の host だけを照らし、`env_clear` も proxy の変数の除去もせずに子を起こす。一時の試験で `HTTP_PROXY=http://<公開の番地>:3128` を立て、既定の範囲の番地を host にした `rest:http://…:8000/x` で `Restic::snapshots()` を呼んだ。私設網の確かめは通り（`snapshots=Ok(0)`）、偽の restic が受け取った環境に `HTTP_PROXY=http://<公開の番地>:3128` と `RESTIC_REST_USERNAME=ashiato` があった（サーバ側は確かさ 4）。restic（Go の `net/http`）がこの変数に従って proxy へ繋ぎ、rest の Basic 認証と暗号化済みのパックを proxy に渡すところは、restic を取れず走らせていない（その段は確かさ 1）。サービスのアカウントは、機械全体の環境変数（`HTTP_PROXY` など）を受け継ぐ
- kind: technical
- 処置: fixed D2
- 提案: `command()` で `HTTP_PROXY` / `HTTPS_PROXY` / `ALL_PROXY`（小文字も）を `env_remove` するか、`NO_PROXY=*` を渡す。proxy を設定した偽の環境で子の環境を見る試験を、D2 の Scenario に足す
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）

## R57. 開発用の rest-server を全インタフェースで公開し、合言葉は repo に書いた固定の既定値（`st31-test-password`）
- 成果物: tools/st31-offsite-env.sh
- 根拠: `tools/st31-offsite-env.sh:43` は `docker run -p "$ASHIATO_REST_PORT:8000"`、10 行目は `password="${ASHIATO_ST31_REST_PASSWORD:-st31-test-password}"`。同じ `-p` の形で `restic/rest-server:0.14.0` を起こすと、`docker port` は `0.0.0.0:18999` と `[::]:18999` を返し、`ss -ltn` も `0.0.0.0:18999 LISTEN` を示した（確かさ 4。起こしたコンテナは消した）。同じ LAN の誰でも、既定の合言葉で試験の保管庫を読み書き・削除でき、ディスクも埋められる。中身は試験の組なので、記録は漏れない。プロジェクトの DB は `127.0.0.1:` に絞っている（docker-compose.yml:9、tools/backup-roundtrip.sh:100）のに、この台本だけが外れている
- kind: technical
- 処置: fixed 1.2
- 提案: `-p "127.0.0.1:$ASHIATO_REST_PORT:8000"` にする（`write_env` の URL も 127.0.0.1 なので、試験は変わらない）。既定の合言葉は `up` のたびに乱数で作り、env ファイルにだけ書く
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）

## /code-review（9b644ff..92e00cd）

見た: Claude Code の組み込みの `/code-review`（12 件）。写しは scripts/code_review_record.py

## R58. `offsite-repo new` always prints "控えた保管庫は無い" and does nothing, and `offsite-dest`/`off` never show the old repository's location. `repo_state` reads `repo.id`/`repo.url` or `repo_id`/`repo_url`, but the server's `write_receipt` writes `RepositoryReceipt` as top-level `url`/`id` (plus `retention`), so the result is always `None`. Fix: read the top-level `url` and `id` keys, and test against a file the server actually writes.
- 成果物: crates/installer/src/offsite.rs:221
- 根拠: Server writes offsite/state.json = {"url":"rest:http://n:8000/a","id":"abc","retention":{...}}. The user runs `offsite-repo new` after `repo_missing`. repo_state returns None, so no request is written and sending stays stopped for good. `offsite-dest <other url>` also skips the D24 warning.（確かさ 2）
- kind: technical
- 処置: fixed 4.3
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 6 @d3732926eef4b6638abeb6cdee807919bcf043b1）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 15 @db908834501377f37280b50dd1e6e9d7a0f8bd68）

## R59. With no receipt, or a receipt for another URL, sending always runs `restic init`, even when `repository_id()` just found an existing repository that this key can open. Init on an existing repo fails ('config file already exists'), so every retry fails. D3/D24 say the first send after the receipt is cleared should use an existing repo the key can open. Fix: in the Create branch, if `observed` is Some, record that id instead of calling init.
- 成果物: crates/server/src/offsite/sender.rs:279
- 根拠: Disk was briefly unmounted, then the user runs `offsite-repo new` (or the state dir is lost and recreated). The original repo comes back. On the next send, observed=Some(id) and receipt=None, so Create runs init, which fails as send_failed every hour. The documented recovery 'run offsite-repo new again to send to the original repo' never works.（確かさ 2）
- kind: technical
- 処置: fixed 7.1
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R60. When the round writes to the user-chosen place, the off-site notice still points at the default place. `set_dir` is built from `self.config.sets_dir` (the default place). Sender.receive then takes the default dir as `sets_dir` and sends the latest full found there, which may be old or missing, instead of the set just taken. Fix: pass the directory run_to actually wrote to (the target PlaceAt dir) in the notice.
- 成果物: crates/server/src/backup/mod.rs:262
- 根拠: ASHIATO_BACKUP_CHOSEN_DIR=E:\ and the Sunday full is written to E:\ashiato-backups\sets\<name>. The notice set_dir is <state>\backups\sets\<name>, which does not exist, and its parent (the default sets dir) exists. The sender scans the default place and sends a stale full or nothing, and the new full never goes off-site.（確かさ 2）
- kind: technical
- 処置: fixed 7.1
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R61. On Windows, every send fails with `no_space`. `fs::canonicalize` returns a `\\?\C:\...` verbatim path, which never `starts_with` sysinfo's `C:\` mount point, so `free` falls back to 0. backup/run.rs::measure_drive and storage_watch.rs canonicalize only under `#[cfg(unix)]` for exactly this reason. Fix: canonicalize only on unix, the same way measure_drive does.
- 成果物: crates/server/src/offsite/sender.rs:494
- 根拠: On the production Windows service, enough_staging_space finds no matching disk, so free=0 < bytes and it bails with ResticFailure::NoSpace. Off-site status shows `no_space` forever and nothing is ever uploaded.（確かさ 2）
- kind: technical
- 処置: fixed 7.1
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R62. Any `offsite-key` action other than `new` or `enter` (a typo, `offsite-key --replace X`, or no action) silently replaces the server's key with a freshly generated one that is never shown or confirmed. The existing-key guard (`new_key_allowed`) and the 3-try confirmation only run when action == "new". `enter` also overwrites an existing key with no encrypted-sets check. Fix: reject unknown actions up front, and apply the existing-key and encrypted-sets guards to `enter` too.
- 成果物: crates/installer/src/main.rs:3794
- 根拠: The user types `offsite-key nwe`. A random key is generated, written to the handoff, and imported by the server, overwriting the key on paper. Later off-site snapshots and newly encrypted local sets can only be opened with a key nobody has.（確かさ 2）
- kind: technical
- 処置: fixed 4.1
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 14 @19b21b4aed1f8a5dc6660aacdf7760e180529319）
- 判定: ADDRESSED（re-review 15 @db908834501377f37280b50dd1e6e9d7a0f8bd68）
- 判定: ADDRESSED（re-review 16 @64a43a50caeafe5069d17bc7d9ef2517df12e190）

## R63. Snapshot times are off by the machine's UTC offset. `--time` is given UTC wall-clock text, but restic parses it in the local time zone (the test at st31_offsite_tests.rs:217 even notes a shift of up to 1 day and loosens the assertion). On a JST machine every snapshot is recorded 9h early, so retention's `japan_date` can move a snapshot to the previous day and shift the 12-month boundary and clock-jump checks. Fix: format `at` in local time (`at.with_timezone(&chrono::Local)`) or run restic with TZ=UTC.
- 成果物: crates/server/src/offsite/restic.rs:233
- 根拠: A full taken at 2026-12-06 08:30 JST (23:30Z on 12-05) is passed as '2026-12-05 23:30:00'. restic stores 23:30 JST, so its japan_date is 12-05 instead of 12-06. Boundary and same-day retention decisions are made against the wrong day.（確かさ 2）
- kind: technical
- 処置: fixed 8.1
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）

## R64. When check finds the uploaded data unreadable, retention forgets and prunes the just-sent set and returns `Ok(SourceUnreadable)`. send_set ignores that outcome and still records status "ok", `last_sent` for this set, and a 'sent' log line. Fix: on SourceUnreadable, record a `source_unreadable` failure and do not set last_sent.
- 成果物: crates/server/src/offsite/sender.rs:352
- 根拠: `restic check --read-data-subset` exits with code 3. retention removes the set's snapshots, but the status API reports last_sent = that set with status ok. The user believes an off-site copy exists when none does.（確かさ 2）
- kind: technical
- 処置: fixed 8.1
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R65. Part snapshots of a set that was abandoned mid-upload stay in the repository forever. When a newer full appears (or the source folder disappears), send_set switches to the newer set, but `part_snapshot_ids` only forgets parts tagged with the set that just completed, and retention only considers `full` snapshots. Fix: after a full send completes, forget `part` snapshots of every older set too (e.g. those with a lower seq).
- 成果物: crates/server/src/offsite/sender.rs:307
- 根拠: A slow 20 GiB upload sends 5 parts of set A, then next Sunday's full B arrives and is sent instead. A's 5 part snapshots and their packs are never forgotten or pruned. Repository size and monthly cost grow without bound.（確かさ 2）
- kind: technical
- 処置: fixed 7.1
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R66. `offsite-key new --replace` is allowed even when encrypted local sets exist, and those sets then can no longer be decrypted. The guard calls `encrypted_sets_exist` on `<state>\backups`, but sets live one level deeper in `<state>\backups\sets` (`sets-dev` on dev, or the chosen place). `encrypted_sets_exist` only checks direct children for `encryption.json`, so it never finds one. Fix: check `layout.backup_sets_dir` and the chosen place (`ASHIATO_BACKUP_CHOSEN_DIR\ashiato-backups\sets`).
- 成果物: crates/installer/src/main.rs:3756
- 根拠: `backup-encrypt on` is set and encrypted sets exist in C:\ProgramData\ashiato\backups\sets\<name>\encryption.json. The user runs `offsite-key new --replace rest:http://n:8000/b/`. The guard scans backups\{sets,staging,...}, finds no encryption.json at that level, and returns false. The key is replaced, and every existing local encrypted set becomes unreadable by both server and `backup-decrypt`.（確かさ 2）
- kind: technical
- 処置: fixed 4.1
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 14 @19b21b4aed1f8a5dc6660aacdf7760e180529319）
- 判定: ADDRESSED（re-review 15 @db908834501377f37280b50dd1e6e9d7a0f8bd68）
- 判定: ADDRESSED（re-review 16 @64a43a50caeafe5069d17bc7d9ef2517df12e190）

## R67. With relative paths, `backup-decrypt <set> <out>` reads from and writes to the wrong place. It always relaunches elevated through `Start-Process -Verb RunAs`, which starts the new process in C:\Windows\System32, not the caller's directory. The paths are passed through unchanged, so relative ones resolve against System32. Fix: make input and output absolute (`std::path::absolute`) before building the elevation script, or reject relative paths.
- 成果物: crates/installer/src/main.rs:4056
- 根拠: From C:\Users\me, the user runs `ashiato-setup.exe backup-decrypt .\set .\out`. The elevated process looks for C:\Windows\System32\set\encryption.json and fails with '暗号化の印を読めません'. If the input is given absolute and only the output is relative, the plaintext backup is written under System32.（確かさ 2）
- kind: technical
- 処置: fixed 4.2
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 14 @19b21b4aed1f8a5dc6660aacdf7760e180529319）
- 判定: ADDRESSED（re-review 15 @db908834501377f37280b50dd1e6e9d7a0f8bd68）
- 判定: ADDRESSED（re-review 16 @64a43a50caeafe5069d17bc7d9ef2517df12e190）

## R68. Two worktrees running ST31 tests at the same time break each other. `env_file` (`$TMPDIR/st31-offsite.env`) and `work_root` (`$TMPDIR/st31-offsite`) are fixed paths shared by all worktrees; only the container name and port are per worktree. `up` in one worktree overwrites the other's env (URL/port), and `down` runs `rm -rf` on the shared work_root (the rest-server data and restic binary) that the other worktree is still using. Fix: include `$ASHIATO_REST_PORT` (or the worktree name) in both paths.
- 成果物: tools/st31-offsite-env.sh:6
- 根拠: Worktrees st31 and st05 both run `tools/st31-offsite-env.sh up`. The env file now points at st05's port. st31 sources it and its tests talk to st05's container. When st05 runs `down`, /tmp/st31-offsite/data is deleted under st31's running rest-server, and st31's tests fail.（確かさ 2）
- kind: technical
- 処置: fixed 1.2
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）

## R69. The test rest-server is reachable from the whole network, not just this machine. `docker run -p "$ASHIATO_REST_PORT:8000"` publishes on 0.0.0.0, while the env and comment say the server is "deliberately loopback". It also uses the fixed default password `st31-test-password`. Fix: publish with `-p 127.0.0.1:$ASHIATO_REST_PORT:8000`.
- 成果物: tools/st31-offsite-env.sh:44
- 根拠: A developer runs `up` on a laptop on shared Wi-Fi. Anyone on the LAN can reach http://<laptop>:18887/ashiato with the default password and read or delete the test repositories.（確かさ 2）
- kind: technical
- 処置: fixed 1.2
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 2 @2f932ec66964a234d1280c8aa6f69ed278eaaacf）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）

## settle_review（re-review 2 @2f932ec）: 処置の直しが新しく壊したもの

## R70. 取れなかった回の通知は set_dir に self.config.sets_dir をそのまま入れ、組名を足さない。sender.rs:139 の receive は set_dir.parent() を新しい sets_dir に採るので、親の backups ディレクトリに差し替わる。次に成功した通知が来るまで、送り・走査・状態がその違う場所を見る。組名を足した形に揃えるか、verified が false のときは sets_dir を差し替えない。
- 成果物: crates/server/src/backup/mod.rs
- 根拠: crates/server/src/backup/mod.rs:263（re-review 2 の New Breakage。Important）
- kind: technical
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R71. R52 の再発。cfg(unix) の外に残った use SetKind（:13）と fn at（:22）は、Windows では未使用になり clippy -D warnings で落ちる。
- 成果物: crates/server/src/st31_offsite_tests.rs
- 根拠: crates/server/src/st31_offsite_tests.rs:13（re-review 2 の New Breakage。Minor）
- kind: technical
- 処置: fixed 14.1
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R72. 鍵を替える前の暗号化済み組の検査は layout.backup_sets_dir だけを見る。ASHIATO_BACKUP_CHOSEN_DIR の置き場にある暗号化済みの組は見ない。
- 成果物: crates/installer/src/main.rs
- 根拠: crates/installer/src/main.rs:3750（re-review 2 の New Breakage。Minor）
- kind: technical
- 処置: fixed 4.1
- 判定: ADDRESSED（re-review 3 @3827daa00c1eca002a17ea96255d6199a340cc4b）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 14 @19b21b4aed1f8a5dc6660aacdf7760e180529319）
- 判定: ADDRESSED（re-review 15 @db908834501377f37280b50dd1e6e9d7a0f8bd68）
- 判定: ADDRESSED（re-review 16 @64a43a50caeafe5069d17bc7d9ef2517df12e190）

## settle_review（re-review 3 @3827daa）: 処置の直しが新しく壊したもの

## R73. 回の始めの staging 掃除は local_read_key.is_some() のときだけ走る。鍵を完全に失った後は、それ以前の暗号化回が残した staging を掃かない。
- 成果物: crates/server/src/backup/run.rs
- 根拠: crates/server/src/backup/run.rs:895（re-review 3 の New Breakage。Minor）
- kind: technical
- 処置: fixed 6.1
- 判定: ADDRESSED（re-review 4 @f5b2866fe7624f56bf51f7a30cb7ac3e181cab2f）
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## final review（9b644ff..eb80d40）

見た: SDD の final reviewer（`requesting-code-review/code-reviewer.md` をそのまま。review package `.superpowers/sdd/tasks/review-9b644ffd9..eb80d400d.diff`、全 Task の findings の Minor と ⚠️、R1〜R73 の処置と判定）。実行したのは `tools/st31-offsite-env.sh --self-test` と `scripts/check_scenarios.py` だけで、ほかは読み。申し送り `docs/handoff/ST31.md` の節のうち、上流（deep は 12-05 まで）の後に足された 2 節を R82・R83 に書いた。

## R74. R68 の直しで環境ファイルの名前が `st31-offsite-${ASHIATO_REST_PORT}.env` に変わったが、CI の rust の job・台本の self-test・tasks の検証コマンドは古い `st31-offsite.env` を読む。CI は rest-server を起こす段で必ず落ちる
- 成果物: tools/st31-offsite-env.sh / .github/workflows/ci.yml / openspec/changes/st31-offsite-encrypted-copy/tasks.md
- 根拠: `tools/st31-offsite-env.sh:6` は `env_file="${TMPDIR:-/tmp}/st31-offsite-${ASHIATO_REST_PORT}.env"`。`.github/workflows/ci.yml:164` は `< "${TMPDIR:-/tmp}/st31-offsite.env"`、self_test は `tools/st31-offsite-env.sh:66` で `. "$test_root/st31-offsite.env"`、tasks.md 1.2・5.1・5.2・7.1・8.1・9.1 の検証も `$TMPDIR/st31-offsite.env`。`tools/st31-offsite-env.sh --self-test` は `line 66: …/st31-offsite.env: No such file or directory` の rc=1（final reviewer の実行）。self_test は親が作った乱数の `$password` と、子の `up` が作る別の乱数がぶつかり、合言葉も合わない。2f932ec より後の直し（R69〜R73）は、rest-server を使う試験で確かめられていない
- kind: technical
- 処置: fixed 1.2
- 提案: 環境ファイルの場所を出す口（`tools/st31-offsite-env.sh env-path` など）を作り、ci.yml・self_test・tasks.md の検証をそれに合わせる。self_test の合言葉は環境ファイルから読む。直した後、rest-server を使う verify（5.x・7.1・8.1・9.x）を走らせ直す
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R75. 実際に配る Windows の zip に restic が入らない。restic を足すのは `tools/release/package.sh` だけで、番号付きの release と nightly は `build.sh server-windows` を直に呼ぶ
- 成果物: tools/release/build.sh / tools/release/check-artifacts.sh
- 根拠: `.github/workflows/number.yml:101` と `.github/workflows/nightly.yml:64` は `tools/release/build.sh server-windows …` を呼ぶ。`build.sh` と `check-artifacts.sh` には `restic` が一度も出ない（grep で 0 件）。restic を入れるのは `package.sh` の `add_windows_restic` だけ。CI の `install-windows` は package.sh の zip で試すので緑のまま通る。配った PC では `<install>\restic\restic.exe` が無く、spawn の NotFound が `unreachable` に写されて送りは毎回落ちる。spec distribution の「サーバの Windows の配布物は … restic を持つ」に反する（Task 10.1 の計画が `package.sh windows` を名指ししていたことも原因）
- kind: technical
- 処置: fixed 10.1
- 提案: restic を足す処理を `build.sh server-windows` の stage（`archive_directory` の前）へ移す。`check-artifacts.sh` の `check_windows_contents` で `restic/restic.exe` と指紋を確かめる
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）

## R76. R62 の直しで `offsite-key enter` が使えなくなった。鍵がある・暗号化した組がある状態では必ず断り、install-check の Q17 の手順と、鍵を失ったときの復旧の道が塞がる
- 成果物: crates/installer/src/main.rs
- 根拠: `crates/installer/src/main.rs:3757` の `if replace.is_some() || action == "enter"` が、`enter` のときにも暗号化した組の検査（:3764-3769）を当てる。2f932ec で `new_key_allowed(fingerprint.exists(), …)` も `action == "new"` の外へ出た（final reviewer の読み）。`tools/release/install-check.sh:1542-1549` は `offsite-key new` の直後（`key.json` がある状態）に `offsite-key enter` を走らせて指紋を grep するので、`install-windows`（Q17 の証跡）は赤になる見込み。spec distribution は `enter` を「入れ直し・repair の後に鍵を入れる口」と定める。いちばん要るのは拠点内の暗号化中に鍵を失った（`encrypt_key_missing`）ときで、そのとき暗号化した組は必ず残っている
- kind: technical
- 処置: fixed 4.1
- 提案: `enter` には「既に鍵がある」の断りを当てないか、同じ指紋なら通す。暗号化した組の守りは「打ち込んだ鍵の指紋が `encryption.json` の fingerprint と違うときだけ断る」にする
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 14 @19b21b4aed1f8a5dc6660aacdf7760e180529319）
- 判定: ADDRESSED（re-review 15 @db908834501377f37280b50dd1e6e9d7a0f8bd68）
- 判定: ADDRESSED（re-review 16 @64a43a50caeafe5069d17bc7d9ef2517df12e190）

## R77. 失敗した送りの 1 時間後の試し直しが、本番の経路では起きない。送りを起こすのは確かめの済んだ完全を取った回だけなので、失敗すると次の週の完全まで送らない
- 成果物: crates/server/src/offsite/sender.rs / crates/server/src/backup/run.rs
- 根拠: `Sender::receive` を呼ぶのは `Schedule::review` が `Decision::Take` を返した後だけで、そのうえ `should_send(kind, verified)` で確かめの済んだ完全に絞っている（final reviewer の読み）。spec data-durability の「失敗した回は 1 時間空けて試し直す」（61 分では送りにいく）と「見えなかった保管庫が戻れば、元の保管庫へ送る」に反する。印の先の試験（`sender.rs:1221` 付近）は「59 分では行かない」の半分しか見ていない。R28・R37 の直しは途中まで
- kind: technical
- 処置: fixed 7.1
- 提案: 見直しのたびに `retry_after` を過ぎていて、送れていない完全があれば `send_latest` を起こす（または sender に専用の時計の仕事を持たせる）。61 分で送りにいくことを本番の配線で観測する試験を足す
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R78. 読めないファイル（restic の終了コード 3）の扱いが本物の経路に無い。コード 3 は `restic backup` が返すのに、その組のスナップショットを外す処理は `check` の失敗にだけ繋がっている
- 成果物: crates/server/src/offsite/retention.rs / crates/server/src/offsite/sender.rs
- 根拠: `retention.rs:268-285` の外す処理は `check` の失敗からだけ呼ばれる。試験（`retention.rs:624` 付近）は `check` で `exit 3` する偽の restic で通している。本物では `backup_with_options` が SourceUnreadable の Err を返し、`send_set` は `?` で抜けるので、不完全なスナップショット（`full` か `part`）が保管庫に残り、区切りなら次の resume で `existing` に数えられて送り直されない。spec「読めないファイルがあった送りは外され … 保管庫にその組の全体のスナップショットは無く」に反する（Task 8 の ⚠️ の答え）
- kind: technical
- 処置: fixed 8.1
- 提案: `backup` の SourceUnreadable で、その回に作られたスナップショット（その組の `part` / `full`）を forget し、状態に `source_unreadable` を記録する。偽の restic の `backup` が exit 3 を返す試験にする
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R79. 時計の戻りを見つける予備の経路（`inferred_return`・`serial_return`）と `future_snapshot` の判定が、今の組の `set=` に絞っているので本番では何も見つけない
- 成果物: crates/server/src/offsite/retention.rs
- 根拠: 3 つとも `tagged(snapshot, set, …)` で `set=<今の組>` に絞る（`retention.rs:384-395` ほか）。組の名前は回ごとに違うので、先の日付のスナップショットも通し番号の逆転もほかの組にしか現れない。試験（`retention.rs:768-830`）は全スナップショットに同じ `set` を付けているので通る。spec の「組の通し番号の並びから」を読む実装も無い（`add_unseen_jumps_at_startup` は jump を足すだけ）。知らせを取りこぼしたときの減らしと、`future_snapshot` の状態とログは出ない（R35 の直しの範囲外）
- kind: technical
- 処置: fixed 8.1
- 提案: 判定をすべての `full` スナップショットに対して行う。組ごとに名前が違う形（本番と同じ）の試験を足す
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）

## R80. 停止の知らせで restic の子が止まらず、`Sender::new` の失敗は黙って拠点外を無効にする
- 成果物: crates/server/src/offsite/restic.rs / crates/server/src/backup/mod.rs
- 根拠: restic は `Command::output()` で起こし、停止の知らせを見ず時間の上限も無い（ST30 は pg の道具に `stop` と `tool_limit` を当てる）。Windows のサービスは `shutdown_timeout(10s)` で終わり、restic は親を失ったまま送り続ける。次の起動で `Sender::new` が `offsite/staging` を `remove_dir_all` し、親を失った restic がファイルを開いていると失敗しうる。`backup/mod.rs:86` の `Sender::new(...).ok()` はその失敗をログにも状態にも残さず sender を None にし、その起動の間は一切送らない。`Mutex` が毒されたとき（`if let Ok`）も同じく黙る
- kind: technical
- 処置: fixed 5.1
- 提案: restic の子を停止の知らせで kill する（Windows は job object）。`Sender::new` の失敗は warn と状態の `failing` に残す
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）

## R81. 名前解決できないときの失敗の種類が `send_failed` になる。spec は `unreachable`
- 成果物: crates/server/src/offsite/sender.rs
- 根拠: `repository_is_private` の io::Error（名前解決の失敗・URL の形の誤り）は `failure_kind` で `SendFailed` に写る（final reviewer の読み）。spec data-durability の 506 行目付近は「名前解決できない・繋がらない → `unreachable`」
- kind: technical
- 処置: fixed 9.1
- 提案: 名前解決の失敗を `Unreachable` に写す。URL の形の誤りは別に分けてよい
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R82. 鍵を替える `--replace` は、暗号化した組があると断る。拠点内の暗号化を入れている間は組が必ずあるので、鍵は永久に替えられない。spec は組を残したまま替える流れを書いている
- 成果物: crates/installer/src/main.rs / openspec/changes/st31-offsite-encrypted-copy/specs/distribution/spec.md
- 根拠: `crates/installer/src/main.rs:3757-3769`（R46・R66・R72 の直し方）。spec distribution の 11 行目付近は「拠点内の暗号化した組は … 前の紙の鍵で解ける。前の紙は 30 日残す」と、組が残ったまま鍵を替える流れを書いている。断りの文の「別の保管先を使ってください」もこの状態を解かない。spec を実装に合わせるか、前の鍵を読むためだけに持つかは、計画からのずれとして決める必要がある
- kind: conflict
- 処置: fixed D25 仮
- 提案: 前の鍵を読み取り専用で（30 日）持ち、`scan_sets_with_key` が両方の鍵を試す形にするか、spec を「暗号化した組がある間は替えられない（先に `backup-encrypt off` と保持での入れ替わりを待つ）」に直す
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 14 @19b21b4aed1f8a5dc6660aacdf7760e180529319）
- 判定: ADDRESSED（re-review 15 @db908834501377f37280b50dd1e6e9d7a0f8bd68）
- 判定: ADDRESSED（re-review 16 @64a43a50caeafe5069d17bc7d9ef2517df12e190）

## R83. ch30-store-video-originals defaults.md C11 — 拠点外の写しに動画の原本が載る（の量が、拠点外の量の見込みと C: の一時の空きの見込みに入っていない）
- 成果物: openspec/changes/st31-offsite-encrypted-copy/premises.md / openspec/changes/st31-offsite-encrypted-copy/design.md
- 根拠: 申し送り `docs/handoff/ST31.md` の節「ch30-store-video-originals defaults.md C11 — 拠点外の写しに動画の原本が載る」（12-06 に足され、12-11 の main の取り込みで入った。上流の深掘りは 12-05 まで）。premises.md の P5（1 年目 約 40 GB）は動画（年 10〜30 GB の見込み、過去の動画 0.79 GB）を数えていない。design D19 は拠点外へ送るとき C: に組の全部を解く空きが要る形（Q13 の代償）で、その大きさの見込みが P5 に依る。保管の料金は 0 円なので費用の上限には当たらないが、機器の空きと C: の一時の空き・初回の送りの日数の見込みが変わる。申し送りの「CH30 の段（`backup_stopped`）を見て一時の写しを退くか」は、D19 の「拠点外が退く」（ST30 の空きの見込みに数える）で答えているかを確かめて記す
- kind: premise
- 処置: escalated
- 提案: P5 の見込みに動画を足し、D19 の代償と反転条件の数字を直す。`backup_stopped` との関係を D19 に 1 行書く

## R84. st45-satellite-read-gate Q5 — 衛星に渡した記録の台帳の量を、拠点外の保管の試算に入れる（年 約 48 GB の実測が見込みに入っていない）
- 成果物: openspec/changes/st31-offsite-encrypted-copy/premises.md / openspec/changes/st31-offsite-encrypted-copy/design.md
- 根拠: 申し送り `docs/handoff/ST31.md` の節「st45-satellite-read-gate Q5 — 衛星に渡した記録の台帳の量を、拠点外の保管の試算に入れる」（12-07 に実測を足し、12-11 の取り込みで入った）。台帳は DB の中にあり年 約 48 GB（`docs/verify/20261207-0900-answers-1.txt`）で、P5 の 1 年目 約 40 GB を 1 つで越える。拠点外の保管の料金は 0 円（C8 の ★ 2026-11-30）なので「月 100 円の中で載せるか」の問いは当たらないが、DB の写しは design D5 で C: に 1 つ分の一時の空きを要し、D19 でも解く。台帳を載せることの量の見込みと C: の空きの代償を、本人が ST45 の深掘り Q5 で ST31 に預けた決定として記す必要がある
- kind: premise
- 処置: escalated
- 提案: 載せる（料金 0 円・機器の空きで見る）と決めた理由を design に記し、P5 と D5・D19 の C: の一時の空きの見込みに台帳を足す。C: が足りない見込みになるなら、D5 の反転条件として本人に問う

## R85. 小さい指摘（final reviewer の Minor）
- 成果物: crates/server/src/offsite/restic.rs / crates/server/src/offsite/sender.rs / crates/server/src/offsite/retention.rs / crates/installer/src/main.rs / tools/check-vulns.sh / tools/release/package.sh
- 根拠:
  - `restic.rs` の `backup_with_options` は、`command()` が付けた `-r`・`--cache-dir`・`--json` をもう一度付ける
  - `send_set` は組を全部解いて（`materialize`）から私設網を確かめる。確かめを先にすれば無駄に解かない
  - `enough_staging_space` は区切りを `.part-N` へ写す分（最大 `part_bytes`）を数えない（hard link でも足りる）
  - `clock_behind` の `prior = previous_at.or(last_sent_at)` は「1 つ前に取りにいった回」と比べ、spec の「前に送れた組の時刻」と違う（Task 8 の ⚠️。今の日付で数えるので実害は小さい）
  - `offsite_key_command` で `restart_server(...)?` が失敗すると `wait_for_key_handoff` に届かず、平文の引き継ぎファイルが残る（ACL はサービスと管理者だけ）
  - `check-vulns.sh` の restic の検査は例外の表に載せる道が無く、restic に脆弱性が出ると上げるまで必ず落ちる
  - `package.sh:417` が notices の版 `0.18.1` を直に書く（Task 10 F7 のまま。restic.lock から読む）
  - `stats --mode raw-data` の `total_size` は blob の合計で pack と index を含まない（Task 9 の ⚠️。spec の「保管庫のファイルの大きさの和」の近似）
- kind: technical
- 処置: fixed 7.1
- 提案: 上の各行。`restart_server` の失敗でも引き継ぎを消すことと、check-vulns の例外の道は直す。ほかは直すか理由を付けて rejected

---
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）
- 判定: ADDRESSED（re-review 14 @19b21b4aed1f8a5dc6660aacdf7760e180529319）
- 判定: ADDRESSED（re-review 15 @db908834501377f37280b50dd1e6e9d7a0f8bd68）
- 判定: ADDRESSED（re-review 16 @64a43a50caeafe5069d17bc7d9ef2517df12e190）

# code-verify（5 回目）— Task 15 と final review の後の木

検証した木は `348926843`（`feat/st31-offsite-encrypted-copy`。origin/main より 120 先・321 後ろ）。4 回目（`6413eb033`）からの製品の差分は 21 ファイル・+2,735/−293 行。中身は R56〜R85 の直し（`2f932ec66`・`e41258bbf`・`3827daa00`・`f5b2866fe`・`de554f050`）と Task 15 の 3 commit（`c499d8e0d`・`fd2b1657a`・`412f28a1d`）。

作業ツリーを一時に変えたのは 3 種類で、どれも写しから書き戻した。
- 手 2 の壊し 12 通り: Task 15 の 4 通り、R76〜R79 の 4 通り、R10 の値 3 つ、R75 の呼び出し 1 つ。触ったファイルは `crates/server/src/offsite/{sender,restic,retention}.rs`・`crates/server/src/backup/mod.rs`・`crates/installer/src/offsite.rs`・`tools/release/build.sh`
- 手 6 の一時の試験 2 本（`sender.rs` の試験の mod に足して走らせ、消した）
- 確かめ: 壊す前と、この節を書く前の `(git status --porcelain; git diff) | sha256sum` は `e3b0c442…`（空）。最後の走りの後も `git diff -- crates tools` は空だった
- 壊した sed が当たったことは、写しに同じ sed をかけて行が変わることで確かめた（R88 の B4・R75 の `build.sh:119`）

rest-server は検証コマンドの本文どおり `tools/st31-offsite-env.sh up` / `down` で起こして消した。今回は走りを 1 本ずつ順に回し、ほかの走りの最中には `up` / `down` を走らせていない。

## 申告

- 申告: **26/27**。`[x]` は 1.1〜11.1・13.1・14.1・15.1・15.2 の 26 件、`[ ]` は 12.1（物理）の 1 件。`evidence.jsonl` では 26 件すべての最後の記録が PASS
  - ただし 11.1 の PASS は `4bff1fba0`（12-12）、13.1 は `0af89d92d`、14.1 は `1c194f0ee` で、どれも final review の直しより前の commit で取られている
- 今回走らせた検証コマンド: 各 Task の本文のとおり。下の表に、本文の形と違う形で走らせたものを書いた

## 実測

| 項目 | 検証コマンドの rc（実測） | 主張と実体 | 指摘 |
|---|---|---|---|
| 1.1 | `restic.sh --self-test` 0、lock の grep 0 | 一致 | — |
| 1.2 | `st31-offsite-env.sh --self-test` 0 | 一致 | — |
| 1.3 | `check-vulns.sh --self-test` 0、`check-licenses.sh` 0（55 件・不許可 0） | 一致 | — |
| 2.1 | 0（`st31_spawn_` 3 本、下限 2） | 一致 | — |
| 2.2 | `check-offsite.sh` 0、`--self-test` 0 | 一致 | — |
| 3.1 | `st31_key_`（server）0、6 本（下限 4）。clippy は 11.1 の workspace の形で 0 | 一致 | — |
| 4.1〜4.4 | setup の `st31_key_` 8・`st31_dest_` 10・`st31_lifecycle_` 2・`st31_repo_new_` 1、どれも 0 | 一致（R76 の直しは手 2 で落ちる） | — |
| 5.1・5.2・7.1・8.1・9.1 | 本文の `up` / `down` つきの形では走らせていない。15.1 の `cargo test -p ashiato-server st31_`（140 本 ok）で代えた。本数は restic 7/2・target 10/9・send 37/24・retention 30/19・status 10/9。9.1 の `check-openapi` 0・`check-log-private` 0 | 7.1・8.1 の Scenario 2 つで不一致 | R86・R87 |
| 6.1 | 0（`st31_local_enc_` 30 本、下限 15）。2 つ目の `st30_` は 15.1 の走りで 0（255 本、下限 20） | 一致 | — |
| 6.2 | 0（`st31_decrypt_` 2 本、下限 2） | 一致 | — |
| 10.1・10.2 | `install-check.sh --self-test` 0、`--check-coverage` 0（115 Scenario） | Windows の通しは未実測（PR も run も無い） | — |
| 10.3 | 文書の grep 0、`check_chain.py` 0 | 一致 | — |
| 10.4 | `ci.yml` の grep 0 | 一致 | — |
| 11.1 | `check_scenarios.py` 0、`cargo test --workspace` 0（`up` / `down` つき、19:00〜19:19）、Windows 向けの clippy の workspace の形 0 | 一致 | — |
| 13.1 | `--self-test` 0、`--check-coverage` 0、`ci.yml` の grep 0。clippy は 11.1 の workspace の形で 0 | 一致 | — |
| 14.1 | `st31_` 0（140 本）、`st31_wiring_clock_` 5（下限 4）、`st30_` 0（255 本）、`check_scenarios.py` 0 | 一致 | — |
| 15.1 | 4 つとも 0（`st31_` 140 本 ok、`st31_send_direct_` 1/1、`st31_send_` 37/37、`st30_` 0、`check_scenarios.py` 0、clippy は 11.1 の workspace の形で 0） | **不一致**。送っている組が消える経路と、区切りの写しを組のフォルダに作る壊し方 | R86・R88 |
| 15.2 | 0 | 一致 | — |
| (CI) | `cargo clippy --workspace --all-targets -- -D warnings`（Linux、`ci.yml` の rust の job と同じ）0 | — | — |

**検証コマンドの rc は 26/26 が申告と一致した**（4 回目の R52・R54 は今回は再現しない）。Scenario の主張まで見ると、不一致は 3 件ある（R86〜R88）。捏造や空の試験は無い。

## R86. 拠点内の暗号化を切っている組を直に送る経路（Task 15）では、送っている組が拠点内の保持で消えると spec のとおりに動かない。中身の欠けた全体の写しが `ok` になるか、`source_unreadable` の失敗として残り、確定した区切りも消える
- 成果物: crates/server/src/offsite/sender.rs:282・363〜423・531〜538 / crates/server/src/offsite/retention.rs:162〜170 / crates/server/src/backup/run.rs:1259〜1267 / crates/server/src/offsite/sender.rs:1254〜1274
- 根拠:
  - **前の形との違い。** 前は、組を `offsite\staging` に写してから restic に渡していた。送っている間に ST30 が元の組を消しても、restic は写しを読み続けた。Task 15 の後は、restic が組の置き場を直に読む。ST30 の `delete_sets`（`run.rs:1259〜1267`）は、目録を先に外し、残りをその場で `remove_dir_all` する
  - **restic 0.18.1 の CLI での実測**（`$TMPDIR` のローカルの保管庫へ。`--files-from-raw` は送る経路と同じ形）
    - 一覧の中に無いファイルは「does not exist, skipping」と出して飛ばし、**rc=0** で写しを作る（100 KB × 3 個のうち 1 個を一覧にだけ書いた）
    - フォルダを渡す形（全体の写し）。1 MB × 200 個のフォルダを、restic を起こしてから何秒か後に `rm -rf` で消した
      - 0.5・0.6・0.7 秒後に消すと、3 回とも **rc=0** で写しを作った。中身は 0 ファイルで、写しの数は 8→9、9→10、10→11 と増えた
      - 1.0・1.5 秒後に消すと **rc=3**
    - ファイルの一覧を渡す形（区切り）。1 MB × 200 個を 0.8・1.2・1.6 秒後に消すと、3 回とも **rc=3** だった
  - **一時の試験 1（送る経路の観測。消した）。** 偽の `restic` の包みを使った。全体の写しの `backup` の直前に、組の `manifest.json`・`db`・`media` を消してから本物の restic へ渡す。ST30 の消す順で、全体の写しが途中から読んだ形にあたる
    - `attempt` の結果は `Ok(())`
    - `offsite/status.json` は `"status":"ok"`、`last_sent` はその組、`snapshots` は 1、`repository_bytes` は 3122
    - 全体の写しから取り出すと、ファイルは `media.txt` の 1 つだけだった（送る前は 5 つ）
    - 区切りの写しは、全体の写しの後に外されていた
  - **一時の試験 2（消した）。** 2 つ目の区切りの `backup` で、包みは次のことをする
    - 本物の restic を走らせる
    - 新しい完全の組（seq 2）を置き場へ移し、送っている組を消して、3 で終わる（CLI で実測した、読んでいる途中で消えたときの終了コード）
    - 結果は `Err(SourceUnreadable)`、状態は `"status":"failing"`・`last_failure.kind = "source_unreadable"`・`snapshots: 0`、`retry_after` は 1 時間後
    - 確定していた 1 つ目の区切りは、`remove_unreadable_set` が forget と prune で消していた
    - 続けて `retry_if_due(今 + 61 分)` を呼ぶと、新しい完全（seq 2）の `full` が届き、`"status":"ok"` になった。ただし `last_failure` には `source_unreadable` が残った
    - つまり、1 時間は `failing` で、最新の完全へ移るのは試し直しのとき。読めないファイルがあったという失敗の記録は、その後も残る
    - spec（data-durability 11 行目・Scenario「送っている組が拠点内の保持で消えたら、最も新しい完全を送る」の「新しい完全の組の写しが保管庫に届き、失敗として残らない」）と、D26 の「今と同じく送りをやめて最も新しい完全へ移る」に反する
  - **印の先の試験はこの主張を見ていない。** この Scenario の印は、`grep -rn` で `crates` `tools` `web` を見て、`st31_send_does_not_hold_local_backup_lock`（`sender.rs:1254`）の 1 本だけだった。中身は、届かない URL へ送って `Err` になり、組のフォルダが**残っている**ことを見るもので、組を消していない
- kind: technical
- 提案:
  - 直に送る経路では、`backup` の後（区切りも全体も）に組のフォルダがまだあり、目録が読めることを確かめる。欠けていれば、写しを外して最新の完全へ移る（`source_unreadable` にしない）
  - 全体の写しのファイルの数と大きさを、送る前の `files_in` の一覧と照らす形でもよい
  - 印は、送っている途中で組を消す試験（上の包みの形）へ移す
- 処置: fixed 15.1
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R87. 「拠点内の回の空きが足りなければ、拠点外の一時の写しを消して拠点内の組を取る」の「消して先に取る」が、ST30 の側に実装されていない。印の先の試験も、空き・ST30 の回・`no_space` のどれも見ていない
- 成果物: crates/server/src/backup/run.rs / crates/server/src/offsite/sender.rs:1390〜1402 / openspec/changes/st31-offsite-encrypted-copy/specs/data-durability/spec.md:16・106〜110
- 根拠:
  - **ST30 の側を grep した。** `grep -rn 'crate::offsite::\|offsite::' crates/server/src/backup/{run,mod,plan,status}.rs` の当たりは次のものだけで、`offsite/staging` にも `offsite/cache` にも触れていない
    - `run.rs:158・271・299〜341`（`SenderConfig` を組む所）
    - `run.rs:942〜945`（`encrypt_key_missing` の状態を書く所）
    - `mod.rs` の `Sender` の配線と時計の判断
    - `status.rs:23`（状態の型）
  - **`Sender` のメソッドを経由する呼び出しも見た。** `grep -n 'lock_sender\|sender\.' crates/server/src/backup/mod.rs` の当たりは、`retry_if_due`（`:225`）と `receive_at`（`:336`）だけ。`sender.rs` の公開の関数にも、ST30 の空きのために一時の写しを外すものは無い
  - **ST30 の空きの判定。** `run.rs:1869〜1881` は、状態の置き場のドライブの実際の空き（`state_drive.free`）と DB の大きさを比べる。拠点外の一時の写しの分は、すでに空きから減っている（その意味では数えている）。欠けているのは、足りないときにその一時の写しを消して先に取ることで、足りなければそのまま `no_space` を返す
  - **拠点外の一時の写しを消す所。** `grep -rn 'offsite/staging' crates/server/src --include=*.rs`（試験を除く）の当たりは `sender.rs` だけだった。消すのはどれも送る仕事の側で、ST30 の回の空きが足りないことを理由に消す所は無い
    - 起動のとき（`:90`）
    - 送りの失敗（`:258`）
    - 送りの始め（`:275`）
    - 区切りの後（`:400`）
    - 送り終えた後（`:462`）
    - 次の組に移るとき（`:501〜508`）
  - **起きること。** 拠点内の暗号化を入れていると、何日も続く送りの間、組の全部を解いた一時の写しが C: に残る。その間に 2:00 の回の DB の写し（同じ C: の `backups\staging`）の空きが足りなければ、ST30 の回は一時の写しを消さずに `no_space` で取らない（ST30 の空きの見込みの判定そのものは走らせていない）
  - **印の先の試験。** `st31_send_staging_path_is_scoped`（`sender.rs:1390〜1402`）が見るのは次のことだけで、Scenario の GIVEN（空きの見え方を差し込む）・WHEN（2:00 の回）・THEN（一時の写しが消える・`no_space` にならない）のどれも観測していない
    - `offsite/staging` がある
    - その置き場が一時の根の下にある
    - 送った後に組の名前のフォルダが残らない
  - これは Task 15 で入ったものではない。defaults.md C15（「その大きさを ST30 の余白に数える」）からある主張で、前の 4 回の code-verify も見落としていた
- kind: technical
- 提案:
  - 足りない回で、空きに `offsite/staging` の大きさを足せば足りるなら、一時の写しを消して（送りは区切りの次から再開する）から取る（見込みに足すと二重に数える）
  - 印は ST30 の回を取る入口から通す試験（空きの見え方を差し込み、暗号化した組を解いた一時の写しを置いて 2:00 の回を起こす）へ移す
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R88. Task 15 の試験は、組のフォルダの中に作った区切りの写し（`.part-N`）を見ない。区切りを組のフォルダに写して送るように壊しても、`st31_send_` の 37 本は全部通る
- 成果物: crates/server/src/offsite/sender.rs:681〜699・1823〜1941
- 根拠:
  - **壊して走らせた**（B4。作業ツリーで一時に変え、戻した）
    - 壊し方: `sender.rs:369` の直に送る区切りを、「組のフォルダの中の `.part-{index}` へ区切りのファイルを写し、そのフォルダを送る（消さない）」に変えた
    - `cargo test -p ashiato-server st31_send_ -- --test-threads=1`（rest-server つき）は rc=0、37 passed
  - **理由。** 印の先の試験 `st31_send_direct_does_not_copy_the_set_into_the_state_directory` は、組のフォルダの中身を `inventory`（`files_in`）で比べる。その `walk`（`:691`）は `.part-` で始まるフォルダを飛ばす。取り出した全体の写しの比べ（`:1941`）も同じ関数なので、全体の写しに `.part-N` の写しが入っても見えない
  - Scenario の THEN の「区切りのための写しが組のフォルダにも無い」を観測していない
  - ほかの壊し方は落ちた
    - B1: いつも写す
    - B2: 直に送る組でも組の大きさを空きに数える
    - B3: 暗号化した組も直に送る
- kind: technical
- 提案: 試験の `inventory` は `files_in` を使わず、すべてのファイルを数える歩き方にする（`.part-` も含める）
- 処置: fixed 15.1
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## 手ごとの記録（5 回目）

- 手 1: 鍵の固定値 3 つを、python（`hashlib`・`hmac`、bech32 は手書き、X25519 は `cryptography`）で独立に計算した。どれも一致した。4 回目まで開いていた R12（固定値が無い）は、今は試験がある
  - `OffsiteKey("0123456789ABCDEFGHJKMNPQRSTVWXYZ").fingerprint()` = `28f0d853`
  - HKDF-SHA256（salt なし・info `ashiato-local-sets-v1`）の後の SHA-256 の先頭 = `e8822aff`
  - age の受け手 = `age1x3nckud4en0qsxx33k02wap7upj960dqz0f54kqsn889ez3xfezq7fhefa`
- 手 2: 壊した 12 通り
  - Task 15
    - B1（`direct = false`）: `st31_send_direct_` が落ちた
    - B2（直に送る組でも組の大きさを数える）: `st31_send_direct_` が落ちた
    - B3（`direct = true`）: `st31_send_encrypted_local_set_round_trips_and_deduplicates` が落ちた
    - B4: 落ちなかった（R88）。1 回目の B4 は `files[*i]` のコンパイルの誤りで無効だったので、直して走らせ直した
  - final review の直し（どれも `st31_` か setup の `st31_` で 1 本が落ちた）
    - R77（`mod.rs:232` の `retry_offsite()` を外した）: `st31_wiring_failed_send_is_retried_after_an_hour_without_a_new_full`
    - R78（`sent_or_removed` の外す処理を止めた）: `st31_send_unreadable_backup_removes_the_set_and_is_not_counted`
    - R79（`serial_return` が何も見つけないようにした）: `st31_retention_renumbered_old_snapshots_are_not_a_return`
    - R76（`enter_allowed` の同じ指紋を断るようにした）: `st31_key_enter_accepts_the_same_key_while_encrypted_sets_remain`
  - R75（配る zip の restic）
    - `build.sh:119` の `bundle_restic "$stage"` を消して `tools/release/build.sh --self-test-restic` を走らせると、rc=0 だった。自己試験は `bundle_restic` を直に呼ぶので、呼び出す所を見ていない
    - 呼び出す所を守るのは CI。`package.sh windows` が `build.sh` を通して作った本物の zip を、`ci.yml:906` の `check-artifacts.sh`（`check_windows_contents` が `restic/restic.exe` を見る）にかける。手元では走らないので、指摘にはしない
  - 4 回目まで開いていた R10（値を変えても通る）の値 3 つ（どれも `st31_`、rest-server つき）
    - V1: `RETRY_WAIT` を 1 時間から 30 分に変えた: 2 本が落ちた（`st31_send_retry_interval_is_not_a_part_limit`・`st31_wiring_failed_send_is_retried_after_an_hour_without_a_new_full`）
    - V2: `twelve_months_before` を 24 か月に変えた: 9 本が落ちた
    - V3: `READ_DATA_SUBSET_DENOMINATOR` を 12 から 10 に変えた: 7 本が落ちた
    - 今は値が試験で固定されている
  - `check-offsite.sh` は本番・`--self-test` とも 0
- 手 3: `check_scenarios.py` は rc=0（`scenarios: OK`）。印の先を読んで、主張を見ていないものを 3 つ挙げた
  - Task 15 の印（R88）
  - 「送っている組が拠点内の保持で消えたら…」（R86。印の先は組を消していない）
  - 「拠点内の回の空きが足りなければ…」（R87）
- 手 4: Q19 の決定を壊すと落ちる
  - 「暗号化していない組は C: へ写さない」: B1
  - 「空きに数えるのは手元の目録の分だけ」: B2
  - 「暗号化した組は今のまま C: に解く」: B3
  - Q19 の量の見込み（1 年目 約 100〜120 GB・台帳 年 約 48 GB）は、15.2 の grep が固定している
  - `deep.md` の Q19 の答えにある決定は、上の 3 つと「台帳を拠点外に載せる」。台帳は DB の物理の写しの中にあるので、コードの分岐は無い
  - 数値の決定を新しく足したものは、Task 15 には無い
- 手 5: 上の表のとおり、26 件すべて今の木で rc=0
  - `cargo test --test <名前>` 型の検証は、この change の tasks に無い
  - 本数はどれも下限以上。下限ちょうどは `st31_dest_` 10・`st31_lifecycle_` 2・`st31_repo_new_` 1・`st31_decrypt_` 2・`st31_send_` 37・`st31_send_direct_` 1
- 手 6: 隙間
  - **送っている組が消える経路**: R86。restic の CLI の実測と、送る経路の一時の試験 2 本で確かめた
  - **ST30 の空きの見込み**: R87
  - **区切りの一覧のファイル**（`restic.rs:79〜111` の `PathListFile`）: `offsite/cache` の下に置き、`Drop` で消す
    - プロセスが殺されると、組の中のファイルの絶対の場所を並べた一覧が残る（中身は無い）
    - 送りの空きの見込みの `cache_bytes` には入る。失うものは無いので、記録だけ
  - 再起動をまたぐ直の送り: 一時の写しを作らないので、起動のときに消すものは無い。区切りは確定した分の次から
- 手 7: 該当なし（`python3 scripts/plan_fix.py pending openspec/changes/st31-offsite-encrypted-copy` は `[]`、rc=0）

## code-verify の結論
- 結論: 申告と実測が不一致（3 件。R86〜R88）。検証コマンドは 26/26 が今の木で rc=0。R86 は、Task 15 の直に送る経路で、送っている組が拠点内の保持で消えると、中身の欠けた全体の写しが `ok` になるか、1 時間は `source_unreadable` の失敗になって確定した区切りも消えること（試し直しで最新は届くが、失敗の記録は残る。CLI と一時の試験で実測）。R87 は、ST30 の回の空きが足りないときに拠点外の一時の写しを消して先に取る処理が無いことと、印の先の試験がそれを見ていないこと。R88 は、Task 15 の試験が組のフォルダの中の `.part-N` の写しを見ないこと。R76〜R79 の直しと R10 の値 3 つは、壊すとどれも試験が落ちた。rc の一致には、本文の形と違う形で走らせたものが含まれる。5.1・5.2・7.1・8.1・9.1 は 15.1 の `st31_` の走りで、3.1・13.1・15.1 の clippy は workspace の形で代えた
- 確かめた範囲: 26 件の検証コマンドの走らせ直し（11.1 の `cargo test --workspace` と 15.1・14.1 の `st31_` は rest-server の `up` / `down` つき）、Windows 向けと Linux の workspace の clippy、本数の下限、鍵の固定値の python での計算し直し、壊した 12 通り（Task 15 の 4・R76〜R79 の 4・R10 の値 3・R75 の呼び出し 1）、restic 0.18.1 の CLI での、送りの途中で消える 3 つの形の実測、送る経路の一時の試験 2 本（と、その 1 本の 61 分後の試し直し）、ST30 の空きの見込みの grep、`plan_fix.py pending`、`gh pr list` / `gh run list`（どちらも空）
- 見ていない範囲: Windows の実機と CI（`install-windows`・PR・run が無い。Windows での `--files-from-raw` と `as_encoded_bytes` の一覧の読み方、`build.sh server-windows` の zip に restic が入るか）、5.1・5.2・7.1・8.1・9.1 の本文の `up` / `down` つきの形そのもの（15.1 の `st31_` の走りで代えた）、R80・R81・R82（D25 仮）・R85 の直しの壊し、4 回目で開いていた R8・R9・R21/R51・R29/R50・R53・R55 の直しの壊し（R10・R12 だけ確かめた）、R87 の ST30 の回を空きの差し込みで実際に起こす走り（grep と試験を読んだ結果）、外付け（選んだ置き場）を送りの途中で抜く走り（R86 と同じ形になるかは見ていない）、本人の機器と Tailscale（12.1）

## security review（9b644ff..f6d4bdb）

見た経路:
- 前回の security review（9b644ff..1ac8450）の後に足された分（24 commit。Task 15 の直に送る経路・R75 の restic の同梱・R76 の `offsite-key enter`・R81 の `ensure_private`・R57 の開発用 rest-server）を中心に、全体の入口を見直した
- `GET /backup-status`（lib.rs:4918。router は前回から変わらない）→ `access_log::middleware`（access_log.rs:279-292 の除外の一覧に無い）→ 資格情報なしは 401。契約の全部の口を資格情報なしで叩く既存の試験 `st44_routes_without_credentials` を今の木で走らせて rc=0（4）
- 送る前 `send_set`（sender.rs:279）と restic を起こすたび `Restic::command`（restic.rs:458）→ `target::ensure_private` → userinfo（`@`）・`?`・`#` の入った URL は断る（target.rs:96-101）→ 名前解決した全部の番地が許した網に入るときだけ起こす（3）
- `Restic::command` → 鍵と rest の合言葉は環境変数だけ、proxy の 6 つの変数は外す → 子の argv は `-r <URL> --cache-dir <状態の置き場> --json <操作>` だけ（4。下の決め手）
- restic の失敗 → `from_stderr` で種類にだけ分け（restic.rs:47-72）、誤りの本文は `restic operation failed: <種類>`。ログ（sender.rs:216・231、retention.rs:171/451/463/502、mod.rs:89）と `offsite/status.json` は固定の語だけ（4。偽の restic の stderr「wrong password」が `RepoMismatch` の 1 語になった）
- Task 15 の直に送る経路（sender.rs:282-375）→ 暗号化していない組は組の置き場のまま restic に名指しし、区切りの写しを作らない。場所の一覧は `offsite/cache` に NUL 区切りで置き、`Drop` で消す（restic.rs:79-117）。暗号化した組は前のとおり `offsite/staging` へ解き、失敗したら `send_latest` が消し（sender.rs:256-260）、起動時は `Sender::new` が消す（sender.rs:90-94。R33 の直し）（3）
- インストーラ `offsite-key enter`（main.rs:3793-3811）→ 打った鍵の指紋（SHA-256 の先頭 8 桁）をサーバの控えと組の印の指紋と比べるだけ。紙の鍵は 160 ビットなので、端末や誤りの文に出る 8 桁の指紋から鍵は戻らない。引き継ぎのファイルは前回のとおり空で作って ACL を絞ってから鍵を書き、サービスを起こし直せなければ消す（main.rs:3855-3859）（3）
- 昇格した `backup-decrypt` → 2 つの場所を絶対の場所にしてから `elevation_script` に渡す。引数は `windows_arg_quote` と `powershell_quote` を通る（commands.rs:397-406）（2）
- restic の同梱（build.sh:187-204 の `bundle_restic`）→ `restic.sh fetch` が lock の SHA-256 と照らし、合わなければ捨てる（restic.sh:30-35）。開発用の rest-server は `127.0.0.1:` にだけ公開し、合言葉は `openssl rand` で毎回作る（st31-offsite-env.sh:12・55。R57 の直し）（2）
安全の決め手: 拠点外の秘密（紙の鍵・rest-server の合言葉）は restic の子の環境変数にしか入らず、argv・誤りの文・ログ・状態の口のどこにも出ない —— 確かさ 4。引数と環境を書き出して `wrong password` を返す偽の restic（`restic-spy`。spawn の許す接頭辞）を `ASHIATO_TEST_RESTIC` に置き、`HTTPS_PROXY=http://evil.example:3128` を付けて本物の `Restic::init` を `cargo test -p ashiato-server --lib st31_restic_does_not_put_secrets_in_arguments` から呼んだ。子が見たのは `ARGV: -r rest:http://127.0.0.1:1/ashiato/args-…-0 --cache-dir …/cache --json init` と `RESTIC_PASSWORD`・`RESTIC_REST_PASSWORD`・`RESTIC_REST_USERNAME` だけで、proxy の変数は無かった。試験の失敗の文は `restic operation failed: RepoMismatch` で、stderr の本文は載らなかった（偽の restic は /tmp に置き、走らせた後に消した。作業ツリーは差分なし）。なお、この試験自身は argv を確かめていない（restic が通れば緑になる）—— 決め手は今回の一時の観測で、試験は守っていない
見ていない範囲: Windows 実機での ACL（`offsite\staging`・`offsite\cache` が状態の置き場から受け継ぐ形、資格情報ストアをほかの利用者が読めないこと）、restic 本体が名前解決をやり直す間の差し替え（R43 で既出）と HTTP のリダイレクト、本物の restic での Task 15 の `--files-from-raw` の読み方（Windows の `as_encoded_bytes`）

指摘なし

## /code-review（9b644ff..25a9207）

見た: Claude Code の組み込みの `/code-review`（6 件）。写しは scripts/code_review_record.py

## R89. With local encryption on, every backup round fails on a real database. In `encrypt_db_tree`, each file's parent directory is created with a non-recursive `private_dir_builder().create(parent)`. The second file in a directory hits AlreadyExists, and a file in a nested directory such as `base/1/...` hits NotFound because the intermediate directory was never created, so the round ends with `MediaCopyFailed`. Tests miss this because the fake `pg_basebackup` writes only `backup_manifest`. Fix: use `create_private_dirs(parent)` (recursive, which accepts an existing directory) and add a test with a nested, multi-file db tree.
- 成果物: crates/server/src/backup/run.rs:1721
- 根拠: ASHIATO_BACKUP_ENCRYPT=true with the key present → pg_basebackup writes PG_VERSION, global/…, base/1/… → encrypting the 2nd file fails with AlreadyExists, or base/1/x fails with NotFound → MediaCopyFailed on every round, so no encrypted set is ever completed（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 6.1
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R90. After the user turns local encryption off, the off-site sender stops sending the newest full. It gets `local_key: local_encryption`, which is only Some while encryption is requested, not `local_read_key`. The latest full may still be encrypted, but `send_latest` scans with no key, sees that full as `metadata_only`, and filters it out. It then sends an older plaintext full, or nothing, and still reports success. Fix: give the sender `local_read_key`, the key that can read existing encrypted sets.
- 成果物: crates/server/src/backup/run.rs:307
- 根拠: Encrypted full F1 is taken → `backup-encrypt off` → the next rounds are incrementals on F1 → the sender's scan_sets_with_key(None) marks F1 metadata_only → send_latest picks an older plain full or nothing → off-site holds a stale copy while status shows ok（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R91. Before upload, `materialize_tree` decrypts the whole encrypted set into `state/offsite/staging`. It creates the folders with `fs::create_dir_all` and the files through `decrypt_file` (OpenOptions without mode 0600), so they get default permissions. Elsewhere in this change, plaintext staging uses `private_dir_builder` (0700) and `write_private`. Here the decrypted DB and media are readable by other local users for the whole upload, which can take hours. Fix: create the staging folders with 0700 or a private ACL, and open decrypted files with mode 0600, as `copy_if_present` does.
- 成果物: crates/server/src/offsite/sender.rs:570
- 根拠: Unix (or an inherited permissive ACL) with umask 022 → staging/<set>/db/* is world-readable plaintext during a multi-hour restic upload（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R92. In `offsite-key new --replace`, the plaintext key handoff is renamed into place before `write_settings` stores the new destination. If `write_settings` fails, the command returns early without deleting the handoff or restarting the service. On its next start the server imports the new key, which also changes the restic password, while the old repository URL is still configured. Fix: write the settings before placing the handoff, or delete the handoff when `write_settings` fails.
- 成果物: crates/installer/src/main.rs:3846
- 根拠: server.json cannot be written (locked or permission problem) → Err is returned and the plaintext handoff stays in settings → the next service restart imports the replacement key → sends go to the old repository with the wrong password (repo errors), and the user believes the replace failed（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 4.1
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 14 @19b21b4aed1f8a5dc6660aacdf7760e180529319）
- 判定: ADDRESSED（re-review 15 @db908834501377f37280b50dd1e6e9d7a0f8bd68）
- 判定: ADDRESSED（re-review 16 @64a43a50caeafe5069d17bc7d9ef2517df12e190）

## R93. With encryption on, the predicted size of the next set is inflated. `NextSetParts::measure` reads sets with `sets_in(at)`, which scans without a key, so every encrypted set comes back `metadata_only`. The newly added filter `!s.metadata_only` then finds no latest full or incremental, and the estimate counts all originals as unshared. Fix: scan with `config.local_read_key` (as `sets_in_with_key` does).
- 成果物: crates/server/src/backup/run.rs:1764
- 根拠: Encrypted chain plus a large media folder → the space prediction assumes no previous full to share with → a false 'not enough space' warning or decision even though the hard-linked full needs far less（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 6.1
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R94. The free-space check for an encrypted round can pass with too little space. `ensure_room` checks the sets drive (the full estimate) and the state drive (the DB size for plaintext staging) separately. When the state folder and the sets folder are on the same drive, which is the default install, the round needs both amounts at once. The staging copy plus the encrypted copy can then fill the disk mid-round. Fix: when both paths are on the same drive, compare free space against the sum.
- 成果物: crates/server/src/backup/run.rs:1823
- 根拠: Default layout on C: with free space = estimate + DB size/2 → both separate checks pass → the plaintext staging DB plus the encrypted output run out of space while being written（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 6.1
- 判定: ADDRESSED（re-review 5 @5df2140a52ca505bedf0922728a5e94b9206a3f5）
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## settle_review（re-review 5 @5df2140）: 処置の直しが新しく壊したもの

## R95. decrypt_tree は `source == input.join("encryption.json")` で飛ばすが、再帰では input に下の階層を渡すので、どの深さでも encryption.json という名前のファイルを飛ばす。利用者の媒体や書庫に同名のファイルがあると、backup-decrypt の出力から黙って欠ける。最上位の組の根だけを飛ばすべき（R19 の直し方）。
- 成果物: crates/installer/src/offsite.rs
- 根拠: crates/installer/src/offsite.rs:133（re-review 5 の New Breakage。Minor）
- kind: technical
- 処置: fixed 6.2
- 判定: ADDRESSED（re-review 6 @d3732926eef4b6638abeb6cdee807919bcf043b1）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 15 @db908834501377f37280b50dd1e6e9d7a0f8bd68）

## final review（9b644ff..63b4aab）

見た: SDD の final reviewer（`requesting-code-review/code-reviewer.md` をそのまま。review package `.superpowers/sdd/tasks/review-9b644ffd9..63b4aab05.diff`、全 Task の findings の Minor と ⚠️、ledger、R1〜R95 の処置と判定）。2 回目の final なので、1 回目（eb80d40）より後の crates・tools・.github の差分に重みを置いた。cargo test と Windows の経路は走らせていない。走らせたのは、本物の restic の Windows 版の zip（指紋は lock と一致）を一時のフォルダで `unzip -l` した 1 回だけ。申し送り `docs/handoff/ST31.md` は 1 回目の final（R83・R84）の後に増えた節が無い。

## R96. 本物の restic の zip には `restic.exe` が無いので、Windows のサーバの組み立て（`build.sh server-windows`）が毎回 die する。R75 の直しは偽の zip でしか試されていない
- 成果物: tools/release/build.sh / tools/release/restic.sh / tools/release/check-artifacts.sh
- 根拠: `restic_0.18.1_windows_amd64.zip`（sha256 は `tools/release/restic.lock` と一致）の中身は `restic_0.18.1_windows_amd64.exe` の 1 ファイルだけ（final reviewer の `unzip -l` の実測）。`tools/release/build.sh:190-197` の `bundle_restic` は、展開した後に `[[ -f "$stage/restic/restic.exe" ]] || die 'restic.exe を展開できない'` で止まる。番号付きの release・nightly・CI の install-windows の組み立ては、どれも `build.sh server-windows` を通るので全部落ちる。`self_test_restic`・`restic.sh --self-test`・check-artifacts の自己試験は、どれも中身が `restic.exe` の偽の zip を使うので緑のまま
- kind: technical
- 提案: 展開した `restic_${version}_windows_amd64.exe` を `restic/restic.exe` に改名する。自己試験の偽の zip も本物と同じ名前の形にする
- 処置: fixed 10.1
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 8 @a2a5b9c738cdc4e754ce7ccb57fc0c5c0d236fc4）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）

## R97. インストールした Windows には restic が置かれないので、本番の送りは必ず失敗する（R36 の直しが不完全）
- 成果物: crates/installer/src/commands.rs / crates/installer/src/main.rs / crates/installer/src/lib.rs
- 根拠: `crates/installer/src/commands.rs:1014-1021` の `program_files()` は `ashiato-server.exe`・`ashiato-setup.exe`・`db-roles.sql`・`pgsql` の 4 つだけ。初回のインストール・入れ直し・更新は、どれも `copy_program_files`（`main.rs:1183-1228`）でこの 4 つだけを `C:\Program Files\ashiato` へ写す。サーバは `<exe のフォルダ>\restic\restic.exe` を探す（`crates/server/src/backup/run.rs:285-296`）が、そこには何も無い。installer は `ASHIATO_RESTIC` も設定しない（grep で 0 件）。`lib.rs:1035` の試験は 4 つの並びを固定している。R96 を直した後でも、install-windows の `take_a_full_set` は送りが終わらずに落ちる見込み
- kind: technical
- 提案: `program_files()` に `restic` を足し、`lib.rs:1035` の期待値を直す。更新と戻し（`restore_program_files`）で `restic\` も新旧の版と一緒に入れ替わることを確かめる。check-artifacts に、zip の根の中身と `program_files()` を突き合わせる検査を足すとよい
- 処置: fixed 10.1
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 14 @19b21b4aed1f8a5dc6660aacdf7760e180529319）
- 判定: ADDRESSED（re-review 15 @db908834501377f37280b50dd1e6e9d7a0f8bd68）
- 判定: ADDRESSED（re-review 16 @64a43a50caeafe5069d17bc7d9ef2517df12e190）

## R98. 先の日付のスナップショットを 1 回送ると、実時間がその日付に追いつくまで、保持が毎回 `clock_behind` で止まる（R79・R85 の直しによる後退）
- 成果物: crates/server/src/offsite/retention.rs
- 根拠: `crates/server/src/offsite/retention.rs:434-455`・`:511`・`inferred_return`（:93-137）。(1) R85 で `noticed` に `receipt.retention.last_sent_at` を入れた。しかし `returned_at.is_some()` の枝は早く return するので、`last_sent_at` を更新するのは :511 の通常の経路だけになる。時計が 1 年先へ進んだ回の後、`last_sent_at` は先の日付のまま残り、その後の回は全部 `taken_at < last_sent_at` で `clock_behind` になって消さない。(2) R79 で `inferred_return` を全部の full から探すようにしたので、jump が控えに残り先の日付の写しがある間は、毎回 `inferred` が Some になる。spec data-durability の Scenario「先の日付の写しから戻ったことを見つけて足す日数を戻す」（spec.md:381-385 付近）の「2026-12-20 の回の後、2025-12-07 の写しは無く」と、「先の日付のスナップショットは残り、ほかの古いスナップショットは消える」（:387-391 付近）の THEN が成り立たない。試験の fixture（`fixture_with`）は `last_sent_at` を設定せず、retain を 1 回しか呼ばないので、続けて回す流れを見ていない
- kind: technical
- 提案: `clock_behind` の枝でも `last_sent_at` と `last_sent_snapshot` を今の組に更新する。`inferred` で戻ったとするのは、その戻りでまだ減らしていないとき（`reduce_unreduced_jumps` が実際に当てたとき）に限る。2 つの Scenario を、先の日付の組を送る → 戻った組 → 次の組、と続けて回す試験で固定する
- 処置: fixed 8.1
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）

## R99. サービスの停止・更新・PC の停止で止まった送りは、次の起動で再開しないので、次の週の完全まで送らない。状態の `sending` も古いまま残る
- 成果物: crates/server/src/offsite/sender.rs / crates/server/src/backup/mod.rs
- 根拠: `crates/server/src/offsite/sender.rs:92-131` の `Sender::new` は `retry_after` を None で始め（メモリにしか無い）、`record.sending` を消さない。送りを起こすのは、確かめの済んだ完全の知らせと `retry_due`（`crates/server/src/backup/mod.rs:211-227`）だけ。R80 で停止のときに restic を kill するようになったので、更新や再起動のたびに送りは途中で止まる。design.md:176 付近は「更新で送りが止まっても、次の起動で区切りの続きから送る（D7）」と書き、spec data-durability:134 付近の Requirement は止まる原因に「サーバの停止・PC の停止」を挙げる。昼は 1 MiB/s に絞るので送りは何時間もかかる。毎晩電源を切る PC では、組の全体がいつまでも確定しない。`/backup-status` も、次の試みまで最大 1 週間「送っている」と出し続ける（R44 は送らずに Ok で終わる経路だけを直した）
- kind: technical
- 提案: 起動のときに `status.json` の `sending`（または last_sent より新しい、まだ送っていない完全）を見て、すぐに試し直す（`retry_after = now` 相当）。少なくとも `Sender::new` で古い `sending` を消す。再起動の後に続きから送ることを試験で固定する
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R100. 小さい指摘（final reviewer の Minor）
- 成果物: crates/server/src/offsite/restic.rs / crates/server/src/offsite/sender.rs / crates/installer/src/offsite.rs / openspec/changes/st31-offsite-encrypted-copy/design.md
- 根拠:
  - `restic.rs:116-118` の `output_until_stopped` はプロセス全体の `STOP` を読む。`st55_tests.rs:542` の `st55_stop_removes_partial_dot_files` は同じ lib の試験の binary の中で `request_stop()` を呼び、旗は戻らない。その後に走る restic の試験は全部 `Interrupted` になる（今は名前の順の割り当てで起きにくいが、潜んでいる。ST30 は同じ理由で `NEVER_STOPS` を使う）。`Restic` に `&StopSignal` を持たせる
  - `restic.rs:76-78` の `output_until_stopped` の doc コメントが、間に挟まった `PathListFile` に付いている（Task 15 F4。未処置）
  - `restic.rs` の `PathListFile::create` は、媒体の絶対の場所を並べた一覧のファイルを、権限を絞らずに `cache_dir` に作る（Task 15 F5。未処置）。`decrypt_file` と同じく unix では 0600 にする
  - `sender.rs:718-752` の `enough_staging_space` は、既にディスクにある `offsite/cache` の大きさを「これから要る空き」に足す。直送り（bytes=0）でもキャッシュと同じだけの空きを求め、多めに断る
  - Windows の直送りで restic（Go）がファイルを FILE_SHARE_DELETE なしで開くと、ST30 の `delete_sets` が hard link を共有した古い組を消すときに sharing violation で失敗しうる（`backup_retention_failed` の warn と、目録の無い残りになる）。手元では確かめられないので、12.1 か install-windows で見る
  - `crates/installer/src/offsite.rs` の `enter_allowed` は、サーバの鍵の控えが無く、組に新旧 2 つの鍵の指紋があるとき、前の鍵を入れても通す。通った後は restic の合言葉が今の保管庫と合わず、送りは auth で失敗する。受け入れるなら design に 1 行書く
- kind: technical
- 提案: 上の各行。`STOP` の共有と `PathListFile` の権限は直す。ほかは直すか、理由を付けて rejected
- 処置: fixed 5.1
- 判定: ADDRESSED（re-review 7 @c4b110c8a5d319ecfcd136f50ab1373a76a84245）
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 10 @1553f440c0194f79066467700f5ad0f8aedc8384）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）
- 判定: ADDRESSED（re-review 14 @19b21b4aed1f8a5dc6660aacdf7760e180529319）
- 判定: ADDRESSED（re-review 15 @db908834501377f37280b50dd1e6e9d7a0f8bd68）

## settle_review（re-review 7 @c4b110c）: 処置の直しが新しく壊したもの

## R101. restic.sh の自己試験の偽の zip に版の 0.18.1 を直に書いている。build.sh は lock から読むので、lock の版を上げると 2 か所の版がずれる。自己試験は偽の zip を展開しないので、落ちずに黙ってずれる。
- 成果物: tools/release/restic.sh
- 根拠: tools/release/restic.sh:52-54（re-review 7 の New Breakage。Minor）
- kind: technical
- 処置: fixed 1.1
- 判定: ADDRESSED（re-review 8 @a2a5b9c738cdc4e754ce7ccb57fc0c5c0d236fc4）

## final review（9b644ff..0353e7a）

見た: SDD の final reviewer（`requesting-code-review/code-reviewer.md` をそのまま。review package `.superpowers/sdd/tasks/review-9b644ffd9..0353e7ab5.diff`、全 Task の findings の Minor と ⚠️、ledger、settle の report、R1〜R101 の処置と判定）。3 回目の final なので、2 回目（63b4aab）より後の直し（R96〜R101）の差分は全部読み、それより外は前の席の R に頼った。走らせたもの: rest-server を立てた `cargo test -p ashiato-server --lib st31_`（154 passed）、`cargo test -p ashiato-setup`（202 + 25 passed）、`tools/release/restic.sh --self-test`、`tools/release/build.sh --self-test-restic`（どれも rc=0）。本物の Windows（install-windows）は走らせていない。申し送り `docs/handoff/ST31.md` は 1 回目の final（R83・R84）の後に増えた節が無い。ledger に deferred-minor と parked は無い。

## R102. 正常な停止（サービスの停止・更新・Windows の終了）で止まった送りは `failing`（`send_failed`）として記録され、次の起動ですぐ試し直さない（R99 の直しが強制終了の形しか覆っていない）
- 成果物: crates/server/src/offsite/sender.rs / crates/server/src/offsite/restic.rs
- 根拠: 停止の旗が立つと `crates/server/src/offsite/restic.rs` の `output_until_stopped` が子を kill して `ErrorKind::Interrupted` を返すが、呼び手の `map_err`（`restic.rs:406-411` ほか `:277`・`:285`・`:297`・`:369`・`:376`）は NotFound 以外を全部 `ResticFailure::SendFailed` に写す。`crates/server/src/offsite/sender.rs:236-251` の `attempt` の失敗の枝は、これを `status="failing"`・`sending=None`・`last_failure={at: now, kind: send_failed}` として書き、`warn!("拠点外へ送れない")` を出す。次の起動の `resume_after`（`sender.rs:85-97`）は `sending` が None なので「失敗 + 1 時間」を返す。結果、更新や再起動のたびに 1 時間送らず、その間 `/backup-status` は失敗と出し、ログに偽の失敗が残る。design.md:106 の「サーバの停止・更新・PC の停止で止まった送りは、次の起動で状態に残る `sending` を見てすぐ試し直し」はプロセスを強制終了したときにしか成り立たない。試験 `st31_send_resumes_after_restart`（`sender.rs:1445`）は `sending` を手で残した形しか見ない（final reviewer の読みを、このセッションで `sender.rs` と `restic.rs` を読んで確かめた）
- kind: technical
- 提案: `attempt` の失敗の枝で停止の旗（`self.config.stop.is_requested()` 相当）を見て、立っていれば `failing` も `last_failure` も書かずに `sending` を残して返す。または `ResticFailure::Interrupted` を足して失敗として記録しない。試験は `StopSignal` を立てて送りを打ち切り、次の `Sender::new` で `retry_due(now)` が真になり、状態が `failing` でないことを固定する
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R103. 小さい指摘（final reviewer の Minor）
- 成果物: crates/server/src/offsite/retention.rs / crates/server/src/offsite/sender.rs
- 根拠:
  - `crates/server/src/offsite/retention.rs:1280-1282` の R98 で書き換えた試験の末尾の `after.iter().all(|jump| jump.extra_days == reduced && jump.reduced.len() == 1)` は、`clock_ahead` が空になっても通る。「2 回減らさない」ことは直前の `assert!(!reduce_unreduced_jumps(...))` でしか固定されていない
  - `crates/server/src/offsite/sender.rs:88` の `resume_after` が返す `MIN_UTC` は、設定が `ok` でないときも試し直しの時刻として残る。`retry_due` が `configuration_status()=="ok"` を見るので送りは起きず、外にも出ないので害は無いが、値に意味が無い
- kind: technical
- 提案: 1 つ目は `!after.is_empty()` も assert する（件が残る fixture にする）。2 つ目は直すか、理由を付けて rejected
- 処置: fixed 8.1
- 判定: ADDRESSED（re-review 9 @148ae41f921728bdea0f250f769f970805629514）
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）


## code-verify（6 回目 @4f3f9c345）

前回（5 回目）の後に入ったもの（Task 16（Q20）と R86〜R103 の直し）を中心に、全体の検証コマンドもいまの木で走らせ直した。rest-server は本文どおり `tools/st31-offsite-env.sh up` / `down` で起こして消し、走りは 1 本ずつ順に回した。

## 申告（6 回目）

- 申告: **28/29**。`[x]` は 1.1〜11.1・13.1・14.1・15.1・15.2・16.1・16.2 の 28 件、`[ ]` は 12.1（物理）の 1 件。`evidence.jsonl` では 28 件すべての最後の記録が PASS
  - いまの HEAD の近くで取ったのは 16.1（`47868eb12`）と 16.2（`c871b863f`）だけ。11.1 は `4bff1fba0`（12-12）、そのほかも R89〜R103 の直しより前の commit
- 走らせた検証コマンド: 各 Task の本文のとおり。本文と違う形で走らせたものは下の表に書いた

## 実測（6 回目）

| 項目 | 検証コマンドの rc（実測） | 主張と実体 | 指摘 |
|---|---|---|---|
| 1.1 | `restic.sh --self-test` 0 | 一致 | — |
| 1.2 | `st31-offsite-env.sh --self-test` 0 | 一致 | — |
| 1.3 | `check-vulns.sh --self-test` 0、`check-licenses.sh` 0 | 一致 | — |
| 2.1・3.1・5.1・5.2・6.1・7.1・8.1・9.1・14.1・15.1 | 本文の形では個別に走らせていない。server の `st31_` は 16.2 の `cargo test -p ashiato-server st31_`（rest-server つき）で代えた: 2 回走らせて 2 回とも 158 passed。6.1・14.1・15.1 の `st30_`（256 本）は `st31_` に入らないので、11.1 の workspace の走り（server の lib 3013 passed。落ちた 1 本は `st31_key_reenter_…`）で代えた。本数は下の手 5 のとおり、どれも下限以上。9.1 の `check-openapi.sh` 0・`check-log-private.sh` 0 | 一致 | — |
| 6.2 | `cargo test -p ashiato-setup st31_` 0 に含まれる（`st31_decrypt_` 2 本・下限 2） | 一致 | — |
| 2.2 | `check-offsite.sh` 0、`--self-test` 0 | 一致 | — |
| 4.1〜4.4・16.1 | `cargo test -p ashiato-setup st31_` 0（30 本）、`st31_key_enter_` 7 本（下限 7）。`cargo test -p ashiato-setup` 全体も 0（206 + 25） | 16.1 (b)（`main.rs` の配線）を守る試験が無い | R104 |
| 10.1・10.2・13.1 | `install-check.sh --self-test` 0、`--check-coverage` 0（122 Scenario）、13.1 の `ci.yml` の grep 0 | Windows の通しは未実測（下の注） | — |
| 10.3・10.4・15.2 | grep 0、`check_chain.py` 0 | 一致 | — |
| 11.1 | `check_scenarios.py` 0。**`cargo test --workspace`（rest-server つき）は rc=101**（3013 passed・1 failed）。`cargo clippy --workspace --all-targets --target x86_64-pc-windows-gnu -- -D warnings` 0 | **不一致** | R105 |
| 16.2 | 本文の 1 本目 0（158 passed、`st31_key_reenter_` 1 本・下限 1）、`check_scenarios.py` 0、server の Windows 向けの clippy 0 | `st31_` の 2 回は通ったが、この試験は 9 回のうち 2 回落ちた | R105・R108 |

**検証コマンドの rc は 27/28 が申告と一致した。不一致は 11.1 の 1 件で、Task 16.2 で足した試験が workspace 全体の走りで落ちた（R105。原因は未確定）。** Scenario の主張まで見ると、Task 16.1 の配線に試験が無い（R104）。捏造も空の試験も無い。

注（Windows の通し）: PR #529 は draft。HEAD `4f3f9c345` は origin より 8 commit 先にあり、HEAD の run は無い。最後の run は `50083128447`（`29f66c132`）と `50066554480`（`1553f440c`）で、どちらも `install-windows` が落ちている。落ちたのは「ST31 の Windows rest-server を起こす」段で、1 秒で rc=1（`install-check.sh` まで届いていない）。この段は未 push の `42949fa61` で直してある（zip の中の `rest-server_0.14.0_windows_amd64/` を `unzip -j` で捨てる・htpasswd を `{SHA}` の行で作る）。zip の中身と指紋（`98e31e33…`。lock と一致）は手元で確かめたが、直した段は CI でまだ走っていない。`vulns` は、CI の run では `proc-macro-error2 2.0.1`（RUSTSEC-2026-0173。ST31 が足した `age` → `i18n-embed-fl` から入る。`cargo tree -i proc-macro-error2`）の行の後に落ちていた（`127.0.0.1:9` の行は自己検査の出力）。いまの木で `tools/check-vulns.sh` を走らせると rc=1 で、挙がったのは npm の `minimatch 10.2.6`・`vite 7.3.7` だけ。`proc-macro-error2` は挙がらなかった。ST31 は `web/` に触れていない（`git diff origin/main --stat -- web/` は空）ので、ST31 の指摘にはしない

## R104. Task 16.1 (b) の `main.rs` の配線を守る試験が無い。選んだ置き場が見えないことの見分けを消しても、合わない紙を断る判定を握りつぶして引き継ぎを置いても、installer の試験は全部通る
- 成果物: crates/installer/src/main.rs:3793〜3818 / crates/installer/src/offsite.rs:686〜760 / tools/release/install-check.sh:1571
- 根拠:
  - **壊して走らせた**（作業ツリーで一時に変え、戻した。前後の `git status --porcelain` と `git diff` は同じ）
    - B2: `main.rs:3811` の `chosen_unseen = true;` を消し、選んだ置き場が見えなくても「見えない」と渡さないようにした。`cargo test -p ashiato-setup` は rc=0（206 + 25 passed）
    - B3: `main.rs:3814` の `enter_allowed(…)?` を `.unwrap_or_default()` にし、断る判定を無視して引き継ぎを置くようにした。`cargo test -p ashiato-setup` は rc=0（206 + 25 passed）
    - 比べ: 純粋な関数を壊すと落ちる。B1（控えと違う紙を断る）は 3 本、B7（合わない紙を断る分岐を消す）は 1 本、B8（`&& !chosen_unseen` を外す）は 1 本が落ちた
  - **階層の違い。** Scenario「選んだ置き場が見えないときは、既定の置き場に合わない組があっても指紋を示して受ける」の GIVEN は「置き場のフォルダが無く」。「組の指紋を読めて、どの組とも合わない紙は、控えがあっても無くても断る」の THEN は「rc≠0・`settings\offsite-key.handoff` は無く・`offsite\key.json` は前と同じ」。印の先（`offsite.rs:736`・`:723`）は、`chosen_unseen` を引数で直に渡した `enter_allowed` の Ok / Err しか見ていない。フォルダが無いことを見分けるのも、断ったときに引き継ぎを置かないのも `main.rs` で、そこを通る試験は無い
  - Windows の通しも拾わない。`install-check.sh` の `offsite-key enter` は 1571 行の 1 か所だけで、作った鍵と同じ紙を打つ。控えと違う紙・合わない紙・選んだ置き場が見えない、のどれも通さない
  - 手 4 の面: Q20 の「外付けが外れていても鍵を入れ直せる」（退けた案は「つなぐまで入れさせない」）は、B2 で退けた案の振る舞いに戻しても落ちる試験が無い
- kind: technical
- 提案: `main.rs` の「控えの指紋を読む → 既定と選んだ置き場から組の指紋を集める → 見えないかを見分ける → `enter_allowed`」を、`Layout` と設定を受ける関数に出し、TempDir で「選んだ置き場のフォルダが無い」「合わない紙では引き継ぎを置かない」を試す。または `install-check.sh` に、控えと違う紙と合わない紙の 2 手順を足す
- 処置: fixed 16.1
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 14 @19b21b4aed1f8a5dc6660aacdf7760e180529319）
- 判定: ADDRESSED（re-review 15 @db908834501377f37280b50dd1e6e9d7a0f8bd68）
- 判定: ADDRESSED（re-review 16 @64a43a50caeafe5069d17bc7d9ef2517df12e190）
- 判定: ADDRESSED（re-review 17 @89490edd490da564728288b231d39d571335aaeb）

## R105. 11.1 の `cargo test --workspace` が rc=101。Task 16.2 で足した `st31_key_reenter_wrong_paper_stops_sending_and_the_right_paper_restores_it` が落ちる。9 回走らせて 2 回落ち、落ち方は 2 通りだった
- 成果物: crates/server/src/st31_offsite_tests.rs:179〜190・429〜475
- 根拠:
  - **1 回目の落ち（workspace の走り）。** 11.1 の本文どおり（`up` → `scripts/quiet-run ct -- cargo test --workspace` → `down`）に走らせた。rc=101、`test result: FAILED. 3013 passed; 1 failed; 4 ignored`（server の lib、1884 秒）。失敗は `st31_offsite_tests.rs:183` の `入れ直した後の送り が来ない`（3 段目の実時間 120 秒の待ちを越えた）。全文は `.superpowers/sdd/logs/20261218-100144-ws.log`
  - **2 回目の落ち（CPU を 1 つに絞った走り）。** 試験に一時的に 3 段目の時間と状態の出力を足し、`taskset -c 0 cargo test -p ashiato-server --lib st31_key_reenter_` を 3 回走らせた（試験のファイルは後で戻した）
    - 1 回目と 3 回目は通った。3 段目は 13.0 秒・18.5 秒で、その時のスナップショットは 2 つ
    - 2 回目は、3 段目の送りの直後のスナップショットが **5 つ**（ほかの 2 回は 2 つ）で、`test result: FAILED`（`finished in 1361.22s`）。失敗の文は出力の絞り込みで見ていない。その直後の行 `assert_eq!(w.snapshot_count(), snapshots + 1)` が落ちたと読んでいる
    - 終わるまでの 1361 秒のほとんどは、裏に残った restic の `forget <id> <id>` の子を待つ時間だった（R108）
  - 通った走り: 同じ木でこの試験だけを 3 回（43.5・36.8・35.8 秒）、`cargo test -p ashiato-server st31_` を 2 回（どちらも 158 passed）
  - 試験を足したのは `47868eb12` で、origin に上がっている最後の commit（`29f66c132`）より後にある。CI の rust の job（workspace 全体）では、まだ 1 度も走っていない
  - **原因は確定していない。** 時間切れ、送りと区切りの片付けの順序、restic が止まること（R108）のどれかは分けていない
- kind: technical
- 提案: 試験の失敗の文に状態（`status.json` の `status`・`last_sent`・`sending`、スナップショットの id とタグ）を出し、3 段目で何が起きているかを分ける。3 段目に、前の段の試し直しの送りと新しい完全の送りが重なっていないかを見る。11.1 の証跡はいまの木で取り直す
- 処置: fixed 16.2
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R106. spec の「選んだ置き場が見えないときは…確かめられなかったことを示す」と、実装の示し方が字面で違う。見える組と合う紙では何も示さない
- 成果物: openspec/changes/st31-offsite-encrypted-copy/specs/distribution/spec.md:11 / crates/installer/src/offsite.rs:216〜220・755〜760
- 根拠: spec distribution:11 は「WHEN 設定に選んだ置き場があり、その置き場が見えない…ので組の指紋を読めない THE SYSTEM SHALL …打ち込んだ紙の指紋と『組の鍵と合うかを確かめられなかった』ことを示す」で、見える組と合うときの除外を書いていない。実装は `chosen_unseen && !matches_a_set` のときだけ示し、`st31_key_enter_does_not_warn_when_a_visible_set_matches_though_the_chosen_folder_is_unseen`（`offsite.rs:755`）がこの除外を固定している。試験は `cargo test -p ashiato-setup st31_key_enter_` で通ることを確かめた（7 passed）。見える組と合う紙は少なくとも 1 つの組を開けるので、失うものは無い。design D25 の 2. も「既定の置き場に合わない組があっても」と書き、合うときの除外は書いていない
- kind: technical
- 提案: spec の 11 行目と D25 の 2. に「見えている組のどれかと合うときは示さない」を足すか、実装を spec の字面に合わせる。どちらでもよい（Minor）
- 処置: fixed D25
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 15 @db908834501377f37280b50dd1e6e9d7a0f8bd68）

## R107. Q20 で取り違えた紙に気づく道は状態の `repo_mismatch` だが、`docs/install.md` と `docs/backup-restore.md` に、`repo_mismatch` が出たときに何をするか（正しい紙を `offsite-key enter` で入れ直す）が無い
- 成果物: docs/install.md:138 / docs/backup-restore.md
- 根拠: `grep -n 'repo_mismatch' docs/install.md docs/backup-restore.md` は 0 件。`grep -n '取り違え\|offsite-key enter'` は `install.md:138` の 1 件で、入れ直しの手順だけを書き、`repo_mismatch` と結んでいない。design D25 は「違う紙が入っている間、送りは…`repo_mismatch` で `failing` になり、状態の API とログに出る（Q10 の気づく道）。正しい紙を `enter` し直せば…戻る」。`enter` のときの文（D28）は端末に 1 度出るだけで、後で状態の API を見た本人が `repo_mismatch` から戻し方へ辿る文書は無い。`repo_missing` は `docs/install.md:142` に確かめ方がある（grep で確かめた）
- kind: daily
- 提案: `docs/install.md` の `repo_missing` の確かめ方の隣に、`repo_mismatch` の確かめ方（紙の指紋と `offsite\key.json` の指紋を比べ、違えば正しい紙で `offsite-key enter`。保管庫は作り直さない）を 1 段足す
- 処置: fixed D29 仮 — 別の席が台帳の D29（仮）を否とした（provisional-review.md D29）ので、`repo_mismatch` の段を 2 つの原因（控えた id と保管庫の id が違う＝もう一度 `offsite-repo new`・鍵が合わない＝紙を 1 枚ずつ `enter`）に分けて直した（bc1b670）。台帳からは resolve したが、kind は daily（B）なので design の D29 は（仮）と反転条件を持つ
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 14 @19b21b4aed1f8a5dc6660aacdf7760e180529319）
- 判定: ADDRESSED（re-review 16 @64a43a50caeafe5069d17bc7d9ef2517df12e190）

## R108. サーバが起こす restic には時間の上限が無い。止まった restic の `forget` が、保管庫の排他ロックを持ったまま 23 分動かずに残るのを観測した。本番で同じことが起きると、送りの仕事は失敗も記録せずに止まり続ける
- 成果物: crates/server/src/offsite/restic.rs:122〜178・467〜472 / crates/server/src/offsite/sender.rs:472〜474
- 根拠:
  - **観測。** R105 の 2 回目の落ちの走りで、試験のプロセスの子に `restic -r rest:http://127.0.0.1:19462/ashiato/reenter-2876290-0 --cache-dir …/state/offsite/cache --json forget b2deabc4… baec79a3…` が 10:58 から残った
    - 11:10 と 11:17 に見ると、状態は `S (sleeping)`、スレッドの待ちは `futex_wait_queue` ×5 と `do_epoll_wait`
    - restic の fd にソケットは無く、rest-server（19462 番）への接続も無かった
    - 保管庫の `locks/` にはロックが 1 つあり、更新の時刻は 11:08（restic が 5 分ごとに更新する）。外す 2 つのスナップショットのファイル（`b2deabc4…`・`baec79a3…`）は、保管庫に残っていた
    - 11:20:41 にこの restic だけを止めると、試験のプロセスはすぐ終わった
  - **上限が無いこと。** `restic.rs:132〜178` の `output_until` は、子が終わるか、停止の知らせ（`stopped()`）が来るまで 50 ms ごとに待つだけで、時間の上限が無い。restic の引数に `--retry-lock` も無い（`grep -n 'retry-lock' crates/server/src/offsite/*.rs` は 0 件）
  - **本番で起きたときの形（コードを読んだ推論。本番では観測していない）。** 送りの仕事が `forget_ids`（`sender.rs:474`）や保持の restic で止まると、その先の `persist_status` まで進まない
    - `failing` も `last_failure` も書かれないので、Q10 の気づく道（状態の API の `failing`）に出ない
    - 1 時間後の試し直しも、次の完全の送りも起きない（同じ仕事が止まったまま）
    - 保管庫の排他ロックも持ち続ける
    - 次のサービスの停止までこの形が続き、その間、拠点外の写しは黙って古くなる
  - restic がなぜ止まったかは分けていない（strace が無い）。起きたのは試験の環境で、CPU を 1 つに絞った走りの 1 回だけ
- kind: technical
- 提案: restic の子に操作ごとの時間の上限を置き（送りは区切りの大きさと速さから、`forget`・`snapshots`・`check` は分の単位）、越えたら打ち切って失敗の種類（例: `send_failed`）として記録し、1 時間後の試し直しに乗せる。試験は、返事をしない偽の restic で上限を越えたときに `failing` になることを固定する
- 処置: fixed 5.1
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## 手ごとの記録（6 回目）

- 手 1: 新しい固定値は Task 16 の試験に 1 つ（`"28f0d853"` を控えの指紋として使う）。python の `hashlib` で計算し直して一致した
  - `0123456789ABCDEFGHJKMNPQRSTVWXYZ` の指紋 = `28f0d853`。鍵 B（`ZYXWVTSRQPNMKJHGFEDCBA9876543210`）= `a26b34f2`（試験は `other.fingerprint()` で動的に求める）
  - HKDF-SHA256（salt なし・info `ashiato-local-sets-v1`）の後の SHA-256 の先頭 = `e8822aff`（`hmac` で手で組んだ）。前回と同じ値
- 手 2: 壊した 10 通り（どれも作業ツリーで一時に変え、戻した。最後に、前後の `git status --porcelain` と `git diff` が同じことを `cmp` で確かめた）
  - Task 16.1（installer）
    - B1（`offsite.rs:221` で控えと違う紙を断る）: `st31_key_enter_` の 3 本が落ちた
    - B7（`offsite.rs:210` の合わない紙を断る分岐を消す）: `…_rejects_a_paper_matching_no_set_with_or_without_a_copy` が落ちた
    - B8（`offsite.rs:210` の `&& !chosen_unseen` を外す。D25 の 2.）: `…_accepts_with_fingerprint_when_the_chosen_folder_is_unseen` が落ちた
    - B2（`main.rs:3811` で見えないことを見分けない）: **落ちなかった**（R104）
    - B3（`main.rs:3814` で断る判定を無視する）: **落ちなかった**（R104）
  - Task 16.2（server。rest-server つき）
    - B4（`sender.rs:363` の、保管庫の id を読めなかった回の枝で、控えの id を書き換える）: `st31_key_reenter_…` が `保管庫の控えが変わった` で落ちた
  - 前回の後の直し（server は rest-server つきの `st31_` 全体、installer は `cargo test -p ashiato-setup`）
    - B5（R102。`sender.rs:243` の停止の枝を無効にする）: `st31_send_stopped_by_service_stop_is_not_failing_and_resumes` が `停止を失敗として記録した` で落ちた（157 passed・1 failed）
    - B6（R90。`run.rs` の送り手の `local_key` を、暗号化を入れている間だけの鍵に戻す）: `st31_local_enc_flow_sender_reads_encrypted_sets_after_turning_off` が `送り手が暗号化した完全を読めない` で落ちた（157 passed・1 failed）
    - B9（R95。`decrypt_tree` の下の階層にも `top` を渡す）: `st31_decrypt_correct_paper_key_is_accepted` が落ちた
    - B10（R88。前回落ちなかった B4 を当て直した。区切りを組のフォルダの中の `.part-N` に写して送る）: `st31_send_direct_does_not_copy_the_set_into_the_state_directory` が、`.part-0/db/backup_manifest` の行の違いで落ちた。R88 の直しは効いている
- 手 3: `check_scenarios.py` は rc=0（`scenarios: OK`）。Task 16 の印 7 本を読んだ。サーバの 3 本（`st31_key_handoff_replaces_…`・`st31_key_reenter_…`）は Scenario の THEN を観測している（指紋・引き継ぎ・`server.json`・スナップショットの数・`repo_mismatch`・控えた id と URL・`ok`）。installer の 4 本は純粋な関数の階層で、`main.rs` の配線と rc・引き継ぎの有無を見ていない（R104）。字面のずれが 1 つ（R106）
- 手 4: Q20 の決定
  - 「控えと違う紙も受ける」: B1 で落ちる
  - 「組の指紋を読めるときは合う紙だけ」: B7 で落ちる
  - 「読めないときは指紋を示して受ける」: 純粋な関数は B8 で落ちる。`main.rs` の見分けは B2 で落ちない（R104）
  - 「保管庫は替えない」: B4 で落ちる
  - 「正しい紙で元の保管庫へ戻る」: `st31_key_reenter_` の後半が固定している
  - D28（仮）の文の中身（両方の指紋・`repo_mismatch`・`offsite-key enter`・`--replace` を含まない）は `offsite.rs:690〜695` が固定している
  - Q20 に新しい数値の決定は無い
- 手 5: 上の表のとおり
  - 件数の下限（tasks.md の `-ge N` を全部抜き出し、`-- --list` と突き合わせた）はどれも満たす。下限ちょうどは `st31_key_reenter_` 1・`st31_key_enter_` 7・`st31_decrypt_` 2・`st31_dest_` 10・`st31_lifecycle_` 2・`st31_repo_new_` 1
  - `cargo test --test <名前>` 型の検証は、この change の tasks に無い
- 手 6: 隙間（Q20 の周り）
  - 選んだ置き場が「つながっているが `ashiato-backups\sets` がまだ無い」とき、`main.rs` は見えないと扱って合わない紙を受ける。`backup-dir` が選ぶときに組の置き場を作るので（`main.rs` の `prepare_backup_place`）、起きるのは本人が手で消したときだけ。受けた紙は正しい紙で入れ直せば戻り、失うものは無いので、指摘にしない
  - 取り違えた紙の間に取った拠点内の組は、その紙の鍵で暗号化される。Q20 で本人が受け入れた（deep.md Q20）
  - 状態で `repo_mismatch` に気づいた後の文書: R107
  - 応答が返らない restic（時間の上限が無い）: R108
- 手 7: 該当なし（`python3 scripts/plan_fix.py pending openspec/changes/st31-offsite-encrypted-copy` は `[]`、rc=0）

## code-verify の結論
- 結論: 申告と実測が不一致（3 件。R104・R105・R108。ほかに Minor の R106・R107）。検証コマンドは 27/28 がいまの木で rc=0 だった。残る 1 件は 11.1 の `cargo test --workspace` で rc=101。Task 16.2 で足した `st31_key_reenter_…` は、9 回のうち 2 回落ちた（workspace 1・単独 3・CPU を絞って 3・`st31_` 全体 2）（3 段目の待ちを越えた・スナップショットの数が合わない）。原因は確定していない（R105）。R104 は、Task 16.1 (b) の `main.rs` の配線（選んだ置き場が見えないことの見分け・合わない紙では引き継ぎを置かない）を壊しても、installer の試験が全部通ること。R108 は、サーバの restic に時間の上限が無いこと。止まった restic の `forget` が、ロックを持ったまま 23 分残るのを観測した。R86〜R103 の直しのうち、R88・R90・R95・R102 は壊すと試験が落ちた
- 確かめた範囲: 28 件の検証コマンドの走らせ直し（11.1 の `cargo test --workspace` と、16.2 の `st31_` 全体を 2 回。どれも rest-server の `up` / `down` つき。2.1〜15.1 の server の試験は `st31_` と workspace の走りで代えた）。`st31_key_reenter_` を単独で 6 回（うち 3 回は CPU を 1 つに絞り、状態の出力を一時的に足した）、止まった restic の状態・fd・ロックの観測、`tools/check-vulns.sh` と `cargo tree -i proc-macro-error2`、workspace の Windows 向けの clippy、件数の下限の全部、鍵の固定値の python での計算し直し、壊した 10 通り（Task 16 の 6・R88/R90/R95/R102 の 4）、`check_scenarios.py`、文書の grep、`plan_fix.py pending`、`gh pr list` / `gh run list` と最後の 2 つの run の失敗のログ、rest-server の Windows の zip の指紋と中身
- 見ていない範囲: Windows の実機と CI の `install-windows`（HEAD の run が無い。最後の 2 つの run は rest-server を起こす段で落ち、その直しの `42949fa61` は未 push で、CI ではまだ走っていない）、R105・R108 の原因の切り分け（workspace 全体を走らせ直しておらず、restic が止まった理由は strace が無く見ていない）、R86・R87・R89・R91〜R94・R96〜R101・R103 の直しの壊し、本人の機器と Tailscale（12.1）

## security review（3332fb4..a85aeae）

見た経路:
- 前回の security review（9b644ff..f6d4bdb）の後に Story が足した分（`--first-parent` で 30 commit。main の取り込み 16c6b0bfe が連れてきた CH31・CH39 の差分は除く）を中心に見た。router と API の入口は Story の側で変わっていない（lib.rs の差分は取り込みの分だけ）（2）
- 暗号化した組を送る `send_set` → `materialize`（sender.rs:686-711。R91 の直し）→ `offsite/staging/<組>` へ平文を解く → `.part-N` へ `copy_relative`（sender.rs:834-838）→ `--files-from-raw` の一覧（restic.rs:85-109。R100 の直しで 0600）→ restic。解いた平文と区切りの写しは、全部が持ち主だけ読める（4。下の決め手）
- 暗号化を切った後の送り（run.rs:307 `local_key: local_read_key`。R90）→ 残っている暗号化した組も同じ `materialize` を通って解かれ、restic が暗号化して送る。平文が出るのは上の置き場だけ（3）
- 空きのために一時の写しを消す `discard_staging`（sender.rs:642-）→ 消す先は `state/offsite/staging` の下に固定。外から来る名前は入らない（2）
- 送りの停止（R102。sender.rs の `reason = "stopped"`）・送った元が消えた（`reason = "source_gone"`）→ ログは固定の語だけで、組の名前・場所・鍵は載らない（2）
- インストーラ `offsite-key enter`（Q20。main.rs:3793-3819 → offsite.rs:201-229 `enter_allowed`）→ 控えと違う紙も受け、端末に 2 つの指紋（SHA-256 の先頭 8 桁。offsite-key/src/lib.rs:53-56）を出す。160 ビットの鍵は 8 桁から戻らない。入口は昇格した管理者だけ（main.rs:4025-4043 で `offsite-key` は `--elevated` を付けて起こし直す）なので、Q20 が緩めたのは管理者にもともと許す範囲の中。違う紙を入れても、サーバは `cat config` の失敗を `RepoMismatch` と読み、`init` せずに止まる（sender.rs:351-381）（3。`cargo test -p ashiato-setup st31_key_enter` は 7 本 rc=0）
- `backup-decrypt` の `decrypt_tree`（offsite.rs:124-150。R95）→ 根の `encryption.json` だけを飛ばす。出力の場所は本人が名指しした場所で、変わったのは飛ばす条件だけ（2）
- winsvc の資格情報ストアの FFI を `credential.rs` へ移した（b101ca77e）→ 中身は lib.rs から移しただけ。`check-unsafe-scope.sh` は許す場所を `credential.rs` の 1 ファイルだけに足し、lib.rs の allow を止める自己試験を足した（2）
- CI の install-windows の rest-server（ci.yml:797-819。42949fa61）→ `--listen` を付けないので全部の口で待ち受け、合言葉は `st31-<GITHUB_RUN_ID>-rest` の `{SHA}`。前回から待ち受けと合言葉の作り方は同じで、変わったのは htpasswd の形と zip の展開だけ。置くのは試験の偽の組だけ（2）
安全の決め手: 拠点外へ送るために解いた平文（`offsite/staging/<組>` とその下の `.part-N` の写し）は、umask 022 の下でも、ファイルは 0600、組のフォルダは 0700 で、ほかの利用者から届かない —— 確かさ 4。`backup` に渡された場所と `--files-from-raw` の一覧の中を全部 `stat` してから本物の restic へ渡す偽の restic（`/tmp` の `restic-spy`。spawn の許す接頭辞）を `ASHIATO_TEST_RESTIC` に置き、`umask 022` で `cargo test -p ashiato-server --lib st31_send_encrypted_local_set_round_trips_and_deduplicates`（開発用の rest-server あり）を走らせた。rc=0、backup の呼び出しは 8 回。見えたのは、平文のファイル 12 個（`db/backup_manifest`・`manifest.json`・`media/photo.bin` と、それぞれの `.part-N` の写し）が全部 600、組のフォルダと `db`・`media` が 700、一覧のファイル 8 個が 600 だった。`.part-N` のフォルダ自身は 755（sender.rs:411 の `fs::create_dir_all`）だが、親の組のフォルダが 700 なので届かない。走らせた後に偽の restic と rest-server を片付け、作業ツリーは差分なし。Windows の ACL（状態の置き場から受け継ぐ形）はこの決め手に入らない
見ていない範囲: Windows 実機の ACL（`offsite\staging`・`.part-N`・資格情報ストア）。脆弱性の例外の表に足した 3 行（RUSTSEC-2026-0374・-0173・-0620）の「届かない」は、手元に advisory の本文が無く確かめていない。CI の rest-server が runner の外から届くか

指摘なし

## /code-review（3332fb4..8ff4f4c）

見た: Claude Code の組み込みの `/code-review`（7 件）。写しは scripts/code_review_record.py

## R109. After a server restart, a resumed or retried off-site send can scan the wrong backup location. The sender's `sets_dir` starts as the default place and only changes when a verified round sends a notice (`receive_at`). `retry_if_due`/`resume_after` call `send_latest` before any notice has arrived, so for a user whose sets go to a chosen drive they read the default place. That send finds an older full or no full at all, writes status `ok`, clears `sending` and drops the retry. Fix: on startup, take the sender's sets dir from the place recorded in the status file (or the readable chosen place), or scan both places in `send_latest`.
- 成果物: crates/server/src/backup/run.rs:319
- 根拠: Backups go to a chosen external drive (ASHIATO_BACKUP_CHOSEN_DIR). An off-site send is interrupted by a service restart, so `sending` is left in the status. On the next boot `resume_after` returns MIN_UTC, `retry_offsite` runs `send_latest` on `<state>/backups/sets`, which is empty or stale, and status becomes `ok`/`sent`. The newest full on the chosen drive is not sent until the next weekly full.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 14.1
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R110. The send is reported as successful when nothing was sent. `send_latest` returns Ok(()) when no full set is usable: none exist, or every set is `metadata_only` because it was encrypted with a key that is not the current one. `attempt` then logs `reason="sent"`, sets status `ok` and clears `retry_after`. Fix: return a distinct outcome (or an error such as `source_unreadable`/`send_failed`) when no full set was found, and do not log `sent` in that case.
- 成果物: crates/server/src/offsite/sender.rs:270
- 根拠: The user runs `offsite-key new --replace`. Every local set now has the old fingerprint, so `scan_sets_with_key` marks them all metadata_only and the filter removes them. Each new-full notice or retry 'succeeds' with no restic call. The API shows status `ok` while the off-site copy gets older, until a new full is taken.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R111. The private-network check can be bypassed by DNS rebinding. `ensure_private` resolves the host name with `to_socket_addrs`, then restic resolves the same name again on its own. A DNS answer that changes between the two lookups (short TTL, or a hostile resolver on the tailnet/LAN) sends the encrypted repository traffic and the REST password to a public address. Fix: pass restic a URL with the IP that was checked (with a Host override or TLS SNI handled), or check the address restic actually connects to (for example through a pinned proxy or resolver).
- 成果物: crates/server/src/offsite/restic.rs:478
- 根拠: The repository URL is `rest:http://keep-node:8000/ashiato/`. The first lookup returns 100.64.x.x, so the check passes. restic's own lookup a moment later returns 203.0.113.5, and the upload with RESTIC_REST_PASSWORD goes outside the allowed network.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 5.2
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）

## R112. New synchronous filesystem calls run on the async worker. `previous_full_fingerprint` uses `fs::read(dir.join("encryption.json"))`, the parent check at line 1529 uses `parent_dir.join("encryption.json").is_file()`, and `run_to` reads and writes the offsite status (line 1037). These paths can be on the user's chosen external drive. The module already moves such reads to `blocking` so an unresponsive drive does not stall the runtime (code.md R47). Fix: move these reads into the existing `blocking(...)` closures.
- 成果物: crates/server/src/backup/run.rs:1702
- 根拠: A chosen USB drive hangs, which is the case R47 covers. `write_set` blocks a tokio worker inside `fs::read`/`is_file` on that drive. HTTP handlers and other tasks that share the runtime stall until the I/O times out.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 6.1
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R113. Space checks for encrypted incremental rounds count the full database size as the staging estimate (`state_estimate = db`). When the sets are on the state drive, that amount is added to the set estimate. An incremental `pg_basebackup` writes only the changed blocks to staging, so this demands about one database size of free space every day, and incremental rounds fail with NoSpace where the same unencrypted round succeeds. Fix: for `SetKind::Incremental`, estimate the staging size from the previous incremental (as `estimate_bytes` does), not from the whole database.
- 成果物: crates/server/src/backup/run.rs:1973
- 根拠: The DB is 40 GB, the default place is on the state drive with 45 GB free, and encryption is on. The daily incremental needs about 1 GB, but `fits` compares 45 GB with `estimate + 40 GB` plus margin. The round fails with `no_space` every day while an unencrypted round would succeed.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 6.1
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）

## R114. The ST31 part of the Windows install check cannot pass. `offsite-key new` makes a random key with `OffsiteKey::generate()` and has no test hook for it, then compares the confirmation from `ASHIATO_SETUP_TEST_KEY` against that key. The fixed test key `0123456789ABCDEFGHJKMNPQRSTVWXYZ` therefore never matches, and the command fails after 3 attempts. The replacement key `ZYXWVUTSRQPONMLKJHGFEDCBA9876543` contains U, O, L and I, which the Crockford alphabet in `OffsiteKey::parse` rejects. Fix: add a test-build hook that fixes the generated key (or read the printed key and type it back), and use only characters from the Crockford alphabet in the replacement key.
- 成果物: tools/release/install-check.sh:1563
- 根拠: `check_test_zip` runs `run_offsite_command key-new ... offsite-key new`. The installer prints a random key, `confirm_key` fails three times, it returns '鍵の打ち直しが 3 回一致しませんでした', and the script dies at 拠点外の命令が失敗: key-new. None of the ST31 Windows scenarios is ever exercised.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 13.1
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 15 @db908834501377f37280b50dd1e6e9d7a0f8bd68）
- 判定: ADDRESSED（re-review 16 @64a43a50caeafe5069d17bc7d9ef2517df12e190）
- 判定: ADDRESSED（re-review 17 @89490edd490da564728288b231d39d571335aaeb）

## R115. Once status `encrypt_key_missing` is recorded, it is never cleared while the key stays missing, even after the user turns local encryption off. `Sender::new` keeps it whenever the previous status was `encrypt_key_missing` and `local_key` is None, without checking whether encryption is still requested. `run_to` only writes the status, never clears it. Fix: keep `encrypt_key_missing` only when `ASHIATO_BACKUP_ENCRYPT` is still on (pass `local_encryption_requested` into SenderConfig); otherwise fall back to `configuration_status()`.
- 成果物: crates/server/src/offsite/sender.rs:127
- 根拠: The key becomes unreadable with encryption on, so the status becomes `encrypt_key_missing`. The user runs `backup-encrypt off`, which restarts the server. `Sender::new` sees the previous `encrypt_key_missing` and no local key, writes it again, and the status API reports `encrypt_key_missing` on every boot even though no encryption is configured.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 7.1
- 判定: ADDRESSED（re-review 11 @7d0bb96029f4a6ebcae15a34890f916dae952818）
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## final review（3332fb4..7342630）

見た: SDD の final reviewer（`requesting-code-review/code-reviewer.md` をそのまま。review package `.superpowers/sdd/tasks/review-3332fb441..734263045.diff`、Task 16 の findings の Minor と ⚠️、settle の report と re-review 11、R1〜R115 の処置と判定）。4 回目の final なので、3 回目（0353e7a）より後の差分（Task 16・origin/main の取り込み 16c6b0bfe の解き方・R104〜R115 の直し）に重みを置いた。走らせたもの: `cargo test -p ashiato-setup st31_`（33 passed）、rest-server を立てた `cargo test -p ashiato-server st31_`（165 passed / 0 failed）、`st31_key_reenter_` の `-- --list` で 1 本、`scripts/check_scenarios.py`（OK）、`tools/release/windows-unzip.sh --check-workflows`（rc=0）。Windows 向けの clippy・`cargo test --workspace`・本物の Windows（install-windows）は走らせていない。最後の CI run（29f66c132）は install-windows と vulns が赤で、HEAD はまだ push されていない（R114 の直し・Q20 の enter の配線・rest-server の zip の段は CI で一度も走っていない）。evidence の最後の行は 47868eb12 で、7d0bb96 より後の 11.1・16.1・16.2 の証跡は無い。Task 16 の ⚠️ 1 は HEAD の `st31_` 全体で、⚠️ 2 は `offsite::enter_decision` の試験 2 本と main.rs の読みで確かめた。F1（`chosen.is_dir()` が組のフォルダを見る）は code-verify の 6 手目の判断（失うものが無い）に同意し、指摘にしない。申し送り `docs/handoff/ST31.md` は 3 回目の final の後に 1 節（ch39 D13）が増えたので R118 に書いた。ledger に deferred-minor と parked は無い。

## R116. 全体を送った後の段（区切りの forget・`check`・保持・状態）で落ちると、試し直しは同じ組の区切りと `full` を全部送り直し、`full` のスナップショットが重なる。`check` が落ち続けると、毎時、組全体を解いて送り直す
- 成果物: crates/server/src/offsite/sender.rs
- 根拠: `crates/server/src/offsite/sender.rs:397-408` の `existing` は送り済みの区切り（`part` の印）だけを集め、同じ `set=<名前>` の `full` があるかは見ない。`:467` で全体を送った後、`:483` の `forget_ids(&old_parts)` で区切りを外してから `:486` の `verify_and_retain_with_status_file`（`check`・保持）と `:501-502` の `snapshots`・`stats_bytes` を呼ぶ。このどれかが Err を返すと、区切りは既に無く、1 時間後の試し直しは区切りを全部送り直し（暗号化した組は組全体をもう一度解く）、`full` をもう 1 つ作る。保管庫の傷で `check` が落ち続けると（VerifyFailed は新しいスナップショットを外さず Err）、毎時、組全体の復号・読み直しと `full` 1 つが増え、保持は 12 か月の内の `full` を全部残すので重なりは 12 か月残り、状態の `snapshots` の数も膨らむ。re-review 11 が範囲外とした「R105 の製品側の重複送り」（試し直しが新しい完全へ移った後、回の知らせが同じ組をもう一度送る）も同じ原因。final reviewer はコードの読みからの推論で、再現はしていない（`send_set` の該当箇所は、このセッションで読んで確かめた）
- kind: technical
- 提案: `send_set` で `restic.snapshots()` を読んだところで、`set=<名前>` かつ `full` のスナップショットがあれば区切りと全体の送りを飛ばし、確かめと保持と状態の更新だけを行う。試験は「全体の送りの後に `check` で落ちる偽の restic → 試し直し → `full` が 1 つのまま」を固定する
- 処置: fixed 7.1 — `send_set` は保管庫の `snapshots` を読んだところで、この組の `full` があれば空きの見込み・組を解く写し・区切りと全体の送りを飛ばし、区切りの外し・確かめ・保持・状態だけをやり直す。試験 `st31_send_retry_after_a_failed_check_does_not_send_the_full_again`（`check` が落ち続ける包みで送り→1 時間後の試し直し: 全体の送り 1 回・区切りの送り直し無し・`check` 2 回・`full` 1 つ）。ガードを外すと落ちることを確かめた
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R117. 小さい指摘（final reviewer の Minor）
- 成果物: crates/server/src/offsite/sender.rs / crates/server/src/offsite/restic.rs / openspec/changes/st31-offsite-encrypted-copy/design.md / docs/install.md
- 根拠:
  - R110 と同じ形の経路が残る: `crates/server/src/offsite/sender.rs:549-569` の `send_latest_available` は、`seq > before_seq` の使える完全が無ければ `Ok(())` を返す。`Gone::Set`（`:475`）や `!source.is_dir()`（`:412`）からここへ来て新しい完全が無いと、`attempt` は `reason="sent"`・`ok` を記録し、試し直しの時刻を消す。当たるのは置き場は読めるのに組のフォルダだけが消えた場合（外付けが外れたときは `read_dir` が Err で当たらない）
  - R108 の打ち切り: `crates/server/src/offsite/restic.rs` の `run_with_paths` の map_err は `failure` 引数を見ないので、`prune` や `check` の時間切れも `send_failed` と記録される。また上限の 30 分と 24 時間、http は確かめた番地に替え https は名前のまま渡すこと（R111）、複数の番地では先頭に固定すること、http で名前の仮想ホスト（リバースプロキシ）を使う構成が壊れることは、コードのコメントにだけあり design.md に `D<n>` が無い（機械が決めた数字と方針なので、反転条件と一緒に残す）
  - `docs/install.md` の `repo_mismatch` の段（R107 の直し）の「指紋を比べる」では正しい紙を見分けられない。`repo_mismatch` が出ているならいまの控えの指紋が誤った紙のものなのは比べるまでもなく、保管庫を作った紙の指紋は `key.json` が上書きされた後どこにも残らない。紙が複数あると 1 枚ずつ `enter` して次の送り（最長 1 時間後）の結果を待つことになる
- kind: technical
- 提案: 1 つ目は R110 と同じく失敗（`SendFailed` など）を返す。2 つ目は打ち切りの失敗の種類を `failure` に合わせ、上限と pinning の方針を design.md に D として書く。3 つ目は文書に「1 枚ずつ入れて次の送りの結果を見る」手順を足すか、保管庫を作った鍵の指紋を `state.json` に控える（D29（仮）の反転条件の範囲）。直さないものは理由を付けて rejected
- 処置: fixed D30 仮 — 1 つ目: `send_latest_available` は移る先の新しい完全が無ければ `send_failed` を返す（試験 `st31_send_set_gone_without_a_newer_full_is_not_recorded_as_sent`。直す前の形に戻すと落ちる）。2 つ目: `run_with_paths` の打ち切りを `unfinished_failure` で `check`→`verify_failed`・`prune`→`prune_failed` に分け（試験 `st31_restic_timed_out_check_and_prune_keep_their_failure_kind`）、上限と番地の固定の方針を design.md D30（仮）に反転条件つきで書いた。3 つ目: `docs/install.md` の `repo_mismatch` の段を「指紋の比べでは見分けられない。紙を 1 枚ずつ `enter` して次の送りの結果を見る」手順に替え、D29（仮）の確かめ方も合わせた
- 判定: ADDRESSED（re-review 12 @0e3e29639088d9beb49180f40750adf0dcbef7e2）
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）
- 判定: ADDRESSED（re-review 14 @19b21b4aed1f8a5dc6660aacdf7760e180529319）
- 判定: ADDRESSED（re-review 16 @64a43a50caeafe5069d17bc7d9ef2517df12e190）

## R118. ch39-notify-server-anomalies D13 — 拠点外の写しの失敗は、サーバの異常の一覧に領域を足して知らせる
- 成果物: openspec/changes/st31-offsite-encrypted-copy/design.md
- 根拠: 申し送り `docs/handoff/ST31.md` の節「ch39-notify-server-anomalies D13 — 拠点外の写しの失敗は、サーバの異常の一覧に領域を足して知らせる」（12-11 に足され 12-12 に直された。3 回目の final の後の取り込みで入った）。ST31 は `crates/server/src/server_alert*` に領域 `offsite` を足していない。一方 `openspec/changes/st31-offsite-encrypted-copy/design.md:21` は「画面の帯と通知（Q10）」を範囲の外に置いており、申し送りは「知らせるなら」の条件つき。ST31 の範囲で足すのか、Q10 のとおり後の Story へ回すのかを決め、回すなら design.md に申し送りの見出しを引いて記す
- kind: premise
- loss: uncaptured —— 拠点外へ送れない状態が続いても、状態の API とログを見ない限り本人は気づかない（拠点外の写しが古くなる）。（settle: 名前の無い loss だったので、deep.md Q19 と同じ読み（その間の記録は火事のときに拠点外から戻せない）で `uncaptured` を前に置いた。reviewer の文はそのまま）
- 提案: Q10 で範囲の外と決めているので、design.md の範囲の外の行に ch39 D13 を引き、後の Story（通知）へ申し送ると書く。範囲に入れるなら申し送りの「足すときに直す所」に従う
- 処置: escalated —— 深掘り第 8 回 Q21 で本人が答えた（推奨と同じ: ST31 では足さず、後の change で足す。受け皿は #531）。答えのとおり、`design.md` の Non-Goals に「拠点外へ送れない状態をサーバの異常の一覧に領域 `offsite` として足すのは後の change（足す形は `docs/handoff/ST31.md` の ch39-notify-server-anomalies D13 の節）・ST31 は状態の API とログまで」の行を足した（commit e450c53ef。`design.md:22`）。`crates/server/src/server_alert*` は変えない。loss（uncaptured）は Q21 で本人が受け入れた代償なので、動詞は escalated のまま

## final review（3332fb4..22bdea9）

見た: SDD の final reviewer（`requesting-code-review/code-reviewer.md` をそのまま。review package `.superpowers/sdd/tasks/review-3332fb441..22bdea95b.diff`、Task 16 の findings の Minor と ⚠️、settle の report、R1〜R118 の処置と判定）。5 回目の final で、settle の直しが 200 行を超えたために呼ばれた。重みを置いたのは 4 回目（7342630）より後の差分（d99f69587 の R116・R117 の直しと、Q21 の写し）。走らせたもの: rest-server を立てた `cargo test -p ashiato-server st31_`（168 passed / 0 failed）と `st31_send_`（52 passed）。加えて、一時の worktree で I1 の再現の試験を走らせた（HEAD は落ち、734263045 は通る）。走らせていないもの: `cargo test --workspace`、Windows 向けの clippy、`cargo fmt --check`、本物の Windows（install-windows）。HEAD はまだ push されておらず、最後の CI run（29f66c132）は install-windows と vulns が赤のまま。そのため R114 の直し、Q20 の `enter` の配線、d99f69587 は CI で一度も走っていない。Task 16 の ⚠️ 2（Windows の `main.rs` の `enter` の経路）もこのため確かめられていない。申し送り `docs/handoff/ST31.md` は 4 回目の後に節が増えていない（ch39 D13 の節に Q21 の決定の行が 1 つ足されただけで、R118 で処置済み）。ledger に deferred-minor と parked は無い。

## R119. R116 の直しで、不完全な `full` を「送れた」と数えるようになった。試し直しは送り直さずに状態を `ok` にする（R78 の保証が戻った）
- 成果物: crates/server/src/offsite/sender.rs
- 根拠: `crates/server/src/offsite/sender.rs:381-387` の `already_full` は、保管庫に `set=<名前>` かつ `full` のスナップショットがあるかだけを見ており、それが完全かどうかは見ない。全体の送りが終了コード 3（読めないファイルあり）を返したとき、`:603` の `sent_or_removed` は `remove_unreadable_set` で外そうとする。この `forget_ids` が落ちると（網の切れのほか、停止を求められた `output_until_stopped` の `Interrupted` でも落ちる）、不完全な `full` が保管庫に残る。HEAD の試し直しは `already_full` が真なので送り直さず、`check`・保持・状態だけを回して `Ok`・`status=ok`・`last_sent=<その組>` と記録する。734263045 では全体を送り直すので、もう一度コード 3 になれば `source_unreadable` で組を外していた。final reviewer は一時の worktree で試験を 1 本足して再現した。偽の restic は `--tag full` の `backup` を常に `exit 3` にし、最初の `forget` を 1 回だけ落とす。HEAD の結果は、1 回目が `Err(PruneFailed)`、2 回目が `Ok`・`status: ok`。`full` の id は 1 回目と 2 回目で同じで、2 回目に `backup --tag full` は呼ばれなかった。734263045 では 2 回目が `Err(SourceUnreadable)`・`failing`・`full` 0 本で、試験は通った。同じ形の経路が `:626` の `gone_while_sending(..., "full")` にもある（推論）。全体の送りの途中で一時の写しが消され、その外しが落ちた場合に当たる
- kind: technical
- 提案: 全体の送りが `sent_or_removed` と `gone_while_sending` を通り終えた後に、状態の `sending` に「全体を送り終えた」の印（例 `full_sent: true` と組名）を残す。`already_full` は、保管庫の `full` とこの印が両方あるときだけ真にする。印が無ければ従来どおり送り直すか、先にその組の `full` を外す。試験は上の再現を固定する（試し直しが `Err(SourceUnreadable)` で、`full` が 0 本）。区切り（`existing`）も「保管庫にある ⇒ 完全」を前提にしているので、外しが落ちたときの扱いを同じ印でそろえるかも決める
- 処置: fixed 7.1 — `send_set` は全体の送りが `gone_while_sending` と `sent_or_removed` を通り終えた後に、状態の置き場へ「全体を送り終えた」印 `offsite/full-sent`（組名と `seq`）を書く。保管庫の `full` を飛ばしの根拠にするのは、この組（名前と `seq`）の `full` とこの印が両方あるときだけにし、印が無いのに `full` があれば先にその `full` を外して（forget）から送り直す。試験 `st31_send_retry_after_a_failed_removal_does_not_count_an_unreadable_full`（全体の `backup` が常に終了コード 3・最初の `forget` だけ落ちる包み → 試し直しが `Err`・`source_unreadable`・`last_sent` 無し・全体の送り 2 回・`full` 0 本）。印を見ない形（`|| true`）に替えると落ちることを確かめた。区切りは印をそろえない: 外しが落ちて不完全な区切りが残っても、後の全体の送りが同じ読めないファイルで終了コード 3 になって組ごと外れ、全体が通れば区切りはその後に外されるので、不完全な区切りが「送れた」と数えられる経路が無い
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）

## R120. 小さい指摘（final reviewer の Minor）
- 成果物: crates/server/src/offsite/sender.rs / crates/server/src/offsite/restic.rs
- 根拠:
  - `crates/server/src/offsite/sender.rs:381-387` の `already_full` は組名だけで照らし、`seq=` を見ない（区切りの `finished_part_snapshot_ids` は組名と `seq` で探す）。組名は `SetName::new(taken_at, kind)` で秒の精度なので、時計が戻って同じ秒に同じ名前の組ができると、新しい組を送らずに済ませる。起きる見込みはごく低い（読みからの推論）
  - `crates/server/src/offsite/restic.rs:46` の `unfinished_failure` が失敗の種類を残すのは `TimedOut` だけ。停止による打ち切り（`Interrupted`）は、`check` でも `send_failed` と記録される。停止の後は試し直すので実害はほぼ無く、D30（仮）の 1 の書き方とも矛盾しない（読みからの推論）
- kind: technical
- 提案: 1 つ目は R119 を直すときに `seq=<n>` の一致も求める。2 つ目は、直さないなら理由を付けて rejected
- 処置: fixed 7.1 — 1 つ目: R119 の直しで、送りを飛ばす根拠の `full` も、送り直す前に外す `full` も、組名と `seq=<n>` の両方が合うものだけにした（印 `offsite/full-sent` も組名と `seq` で照らす。同じ名前で `seq` の違う前の組の `full` は飛ばしの根拠にも外しの対象にもならない）。2 つ目は直さない: 停止による打ち切り（`Interrupted`）は確かめや保持の失敗ではないので、`verify_failed`・`prune_failed` と記録すると保管庫の傷や容量の問題と読ませてしまう。`send_failed`（試し直す一時の失敗）のほうが近く、停止の後は次の起動で 1 時間後の試し直しに乗るので失敗の種類は残り続けない。D30（仮）の 1（時間切れの `check`・`prune` だけ種類を残す）とも合う
- 判定: ADDRESSED（re-review 13 @3c6d94380cfa5e90b717987b628a1eb45c3b8dce）
