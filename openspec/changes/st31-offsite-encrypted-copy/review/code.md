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

## R7. 受け口を使う拠点外の試験 22 本が、rest-server の受け口が無いと黙って通る（tasks.md の「無ければ落ちる（飛ばさない）」に反する）
- 処置: fixed 7.1
- 成果物: crates/server/src/offsite/sender.rs:583〜616 / crates/server/src/st31_offsite_tests.rs:25〜30 / openspec/changes/st31-offsite-encrypted-copy/tasks.md:10
- 根拠:
  - **受け口の環境を外して走らせた。** `ASHIATO_TEST_RESTIC` / `_REST_URL` / `_REST_PASSWORD` / `_REST_DATA` を外し、`cargo test -p ashiato-server -- st31_send_ st31_restic_ st31_status_ st31_target_ st31_retention_` を走らせた。rc=101 だったが、落ちたのは `expect` で止まる `st31_retention_` の 19 本だけ。`st31_send_` / `st31_restic_` / `st31_status_` の 42 本はすべて ok だった
  - **黙って抜けた本数。** そのうち `integration_sender` を呼ぶ 20 本（send 11・status 9）と、`test_restic_target` を呼ぶ 2 本は、`let Some(...) = ... else { return; }` で何も確かめずに抜けている。数えた結果は、ソースから試験ごとに呼び出しを拾ったもの
- kind: technical
- 提案: retention と同じく `expect` で落とす。CI の `rust` の job は受け口を起こす（Task 10.4）ので、落としても CI は赤くならない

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

## /code-review（9b644ff..8832785）

見た: Claude Code の組み込みの `/code-review`（10 件）。写しは scripts/code_review_record.py

## R14. With local encryption on, every backup run is a full set. Incrementals never happen. `chain_end` reads `<set>/db/backup_manifest` raw and compares its SHA-256 to `db_manifest_sha256`, but `encrypt_db_tree` has replaced that file with age ciphertext and the stored hash is of the plaintext. The hashes never match, so `extendable` is always false. Fix: when the set has `encryption.json`, decrypt the manifest (`decrypt_bytes`) before hashing it and reading the end LSN.
- 処置: fixed 6.1
- 成果物: crates/server/src/backup/run.rs:1806
- 根拠: ASHIATO_BACKUP_ENCRYPT=true plus a stored key. A full set is taken on Sunday. On Monday an incremental is requested: chain_end hashes the ciphertext, gets a mismatch and returns None, so parent=None and a full set is taken. Every day writes a full DB copy, which uses up disk and breaks D11.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）

## R15. The decrypted parent manifest handed to pg_basebackup is at the wrong path. `decrypt_db_tree(parent/db, db_stage/parent)` writes files directly under `db_stage/parent/` (for example `db_stage/parent/backup_manifest`). The code then passes `db_manifest_path(db_stage/parent)`, which is `db_stage/parent/db/backup_manifest` and does not exist. It also decrypts the whole parent DB tree when only the manifest is needed. Fix: decrypt only `backup_manifest` to `db_stage/parent/backup_manifest` and pass that path.
- 処置: fixed 6.1
- 成果物: crates/server/src/backup/run.rs:1321
- 根拠: Once the chain_end bug is fixed and an encrypted parent is chosen, pg_basebackup --incremental is given a manifest path that does not exist. It fails and the run always falls back to a full copy. Meanwhile a plaintext copy of the whole parent DB sits in staging, and ensure_room does not count its size.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）

## R16. This change deletes the adopted media and archive originals when there is no room for the fallback full copy. Before, this branch called `fs::remove_dir(part)`, which removes only an empty directory: the code comment says "引き継いだ原本があれば残り" (adopted originals are kept). It now calls `remove_tree(db_stage)`, and with encryption off `db_stage == part`, so the whole `.part` is removed, including the adopted media and archive copies that `*written` still points to. Fix: with encryption off, keep `fs::remove_dir(part)`; with encryption on, remove only the staging tree.
- 処置: fixed 6.1
- 成果物: crates/server/src/backup/run.rs:1356
- 根拠: Encryption off. A `.part` holding media originals is adopted. The incremental fails, the full falls back, and ensure_room returns NoSpace. remove_tree(part) deletes the adopted originals, so the next run has to copy all media again, and the status still points at a `.part` that is gone.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）

## R17. A plaintext DB copy is left in `backups/staging/<name>` whenever an encrypted run fails part-way. Cleanup happens only on the success path after `encrypt_db_tree`. Every early return leaves it behind: DbCopyFailed, VerifyFailed, the `copied != Done` check, an encryption failure, or a stop request. Nothing else ever cleans `staging`. The decrypted `parent` tree also stays there. Fix: remove `db_stage` on every exit when encrypted (for example with a drop guard), and clear `staging` at startup.
- 処置: fixed 6.1
- 成果物: crates/server/src/backup/run.rs:1305
- 根拠: pg_verifybackup fails, or the service stops during encryption. The plaintext DB files in state_dir/staging/<name>/db stay on C: indefinitely. That defeats local encryption and adds about one DB size of disk use for each failed run.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）

## R18. Nothing is ever sent off-site in production. `Sender` / `SenderConfig` are only built in tests. No ST30 run and no service startup creates a Sender or calls `receive`. The private-network check (`target::addresses_are_private`) and `repository_action` are also never called outside tests. The status API reports `not_configured`/`ok` from a record nobody writes. Fix: build a Sender from server.json (ASHIATO_OFFSITE_*) and the stored key, feed it notices at the end of `run_to` (Task 7.1), and run the private-network check before connecting.
- 処置: fixed 7.1
- 成果物: crates/server/src/offsite/sender.rs:120
- 根拠: The user runs `offsite-key new` and `offsite-dest`, and a full set completes. No restic process starts, the repository stays empty, and `GET /backup-status` offsite.status never becomes `ok`.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）

## R19. `backup-decrypt` output still has an encrypted `manifest.json`, so ST30 cannot read the restored set. `decrypt_tree` copies any file named `manifest.json` as-is, but the server writes the set manifest with `encrypt_bytes` (age). It also matches `manifest.json` at any depth, so a user media file with that name is copied as ciphertext. The test only passes because it writes a plaintext manifest. Fix: decrypt the top-level manifest.json too, skip only the top-level `encryption.json`, and build the test input from the server's real encryption path.
- 処置: fixed 6.2
- 成果物: crates/installer/src/offsite.rs:134
- 根拠: A set encrypted by the server is decrypted with the paper key. output/manifest.json is still age ciphertext, so ST30's scan treats the set as unreadable and the restore steps cannot use it, which breaks the Scenario 紙の鍵で解いた組は、暗号化しない組と同じ形になる.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）

## R20. The sender only checks whether a receipt exists. It ignores the receipt's URL and id. After `offsite-dest` changes the URL, the old receipt is still there, so no `init` runs on the new URL and every send fails. A repository whose id differs from the receipt is never reported as `repo_mismatch`. Fix: use `repository_action(receipt, url, restic.repository_id().ok())`: Create triggers init and records the receipt, Missing maps to repo_missing, Mismatch maps to repo_mismatch.
- 処置: fixed 7.1
- 成果物: crates/server/src/offsite/sender.rs:223
- 根拠: The receipt is for rest:http://old/... and the user sets rest:http://new/.... read_receipt returns Some, so init is skipped. `snapshots` on the new URL fails (exit 10 or 'repository does not exist'), and every send ends as failing/repo_missing indefinitely.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）

## R21. Snapshot times are off by the machine's UTC offset. `--time` is given `at` (UTC) formatted without a timezone, and restic reads that string as local time. On a JST Windows PC every snapshot is stored 9 hours earlier than the set's real time. The retention's japan_date, its 12-month boundary and its `time <= taken_at` checks then work on shifted dates. Fix: format with `at.with_timezone(&Local)`, or include the offset.
- 処置: fixed 8.1
- 成果物: crates/server/src/offsite/restic.rs:229
- 根拠: A set taken at 2026-12-13 01:00 JST (16:00Z on 12-12) is sent as "2026-12-12 16:00:00", which restic stores as 12-12 16:00 JST. japan_date gives 12-12 instead of 12-13, so the snapshots that land on the 12-month boundary day are removed a day early or kept a day late.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）

## R22. Plaintext sets from before encryption was turned on become 'unreadable' as soon as a key is configured. `scan_sets_with_key` always runs `decrypt_bytes` on manifest.json when a key is given, so a plaintext JSON manifest fails, and the plaintext fallback only exists for `key.is_none()`. Unreadable sets are never pruned by retention and never chosen by the sender. Fix: when a key is present but the set has no `encryption.json`, parse the manifest as plaintext.
- 処置: fixed 6.1
- 成果物: crates/server/src/backup/run.rs:593
- 根拠: The user runs `backup-encrypt on` while plaintext sets exist. Those sets drop out of `scan.sets`, so retention never deletes them and the place fills up. The status reports them as unreadable. The off-site sender also cannot send the latest plaintext full.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）

## R23. `encrypt_key_missing` reaches only the log, not the status record. Spec data-durability line 402 requires it in both ("状態とログに `encrypt_key_missing` を残す"). `run_to` emits a tracing::warn but writes nothing to `status`. `/backup-status` also reports `local_encryption: true` (from `local_encryption_requested`) while the sets are being written unencrypted. Fix: persist an `encrypt_key_missing` marker in StatusRecord, show it in BackupStatus, and report local_encryption as effective, not just requested.
- 処置: fixed 9.1
- 成果物: crates/server/src/backup/run.rs:859
- 根拠: Encryption is on and the credential store is lost. Each run silently writes plaintext sets to the default place. GET /backup-status shows no encrypt_key_missing and claims local_encryption=true, so the user cannot see from the status that backups are no longer encrypted.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
