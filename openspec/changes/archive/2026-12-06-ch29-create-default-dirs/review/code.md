<!-- 処置の判定: re-review -->
# CH29 code-verify（ch29-create-default-dirs）

読んだ木: `feat/ch29-…` の HEAD `3bfe870bb`（作業ツリーは clean。`git status --porcelain` が空）。base は `bdb471b19`。
差分: `crates/server/src/service.rs`（+34/-3）・`media_tests.rs`（+75）・`st55_tests.rs`（+71）と change の文書だけ。

## 申告と実測

申告: 2/2（1.1・1.2 が `[x]`。9.1 は人間の確認待ちで `[ ]`）。

| 項目 | 検証コマンド（tasks.md） | 申告 | 実測（この席で走らせた） | 一致 |
|---|---|---|---|---|
| 1.1 | `… scripts/quiet-run ct -- cargo test -p ashiato-server ch29_installed_media_default` | PASS（直す前 FAIL） | rc=0・`1 passed`（`ch29_installed_media_default_is_created_and_original_is_placed`）。証跡の FAIL（09:47:18）は tree `42068fd` の `service.rs` が base と同じ blob `861f1bd`（`git rev-parse <tree>:crates/server/src/service.rs`）で、失敗は `left: 503 right: 201`（コンパイルの失敗ではない）。PASS（09:53:23）は tree `cbb276e` の blob `ad54f8b` = HEAD | 一致 |
| 1.2 | `ch29_` の `--list` ≥5 と `cargo test … ch29_` | rc=0 | `--list` 5 本・`5 passed; 0 failed` rc=0 | 一致 |
| 1.2 | `st09_up_` の `--list` ≥30 と `cargo test` | rc=0 | 34 本・rc=0 | 一致 |
| 1.2 | `st55_` の `--list` ≥40 と `cargo test` | rc=0 | 50 本・rc=0 | 一致 |
| 1.2 | `git diff --quiet <merge-base> -- media.rs export.rs archive lib.rs main.rs crates/installer` | rc=0 | rc=0 | 一致 |
| 1.2 | `cargo clippy -p ashiato-server --all-targets -- -D warnings` | rc=0 | rc=0 | 一致 |
| 1.2 | `./tools/check-openapi.sh` | rc=0 | rc=0（「API の契約 OK」） | 一致 |

## 手ごとの結果

- 手 1: 該当なし（確かめた範囲: 直書きの期待値は `starts_with("2026/10/")` だけ。`TAKEN = 2026-10-17T05:30:12Z` を python の `datetime` で UTC-12〜+14 に読み替えても `2026/10`。実装の出力を写した値ではない）
- 手 2: ガードを壊した複製で落ちるかを `service.rs` の 8 通りの書き換えで見た（毎回 `cargo test -p ashiato-server ch29_`。終わるたびに元へ戻し、`git status --porcelain` と `git diff` が壊す前と同じことを確かめた）

  | 壊し方（service.rs） | rc | 落ちた試験 |
  |---|---|---|
  | M1 補ったときに作る呼び出し（:352-354）を消す | 101 | `ch29_installed_media_default_is_created_and_original_is_placed`・`ch29_installed_start_does_not_create_export_or_copy_places`・`ch29_installed_media_create_failure_does_not_stop_start` |
  | M2 `settings_path.is_absolute() &&`（:365）を消す | 101 | `ch29_relative_settings_path_creates_nothing` |
  | M3 3 つの置き場とも作る（`if key == "ASHIATO_MEDIA_DIR"` → `if true`） | 101 | `ch29_installed_start_does_not_create_export_or_copy_places` |
  | M4 作れなかったときのログの 1 行を書かない | 101 | `ch29_installed_media_create_failure_does_not_stop_start` |
  | M5 設定された原本の置き場も作る | 101 | `ch29_installed_configured_media_dir_is_not_created` |
  | M6 作る mode を `0o700` → `0o755` | **0** | なし（R1） |
  | M7 `&& settings_path.parent().and_then(Path::parent).is_some()`（:365）を消す | **0** | なし（R2） |
  | M8 ログの行から `reason={:?}` を消す（`kind=media_dir_create` だけ） | **0** | なし（R1） |

  1.2 の差分の検査も壊した: 6 つの pathspec は `git ls-files` でそれぞれ 1・1・13・1・1・15 件（空でない）。`media.rs` の末尾に 1 行足した状態で `git diff --quiet <merge-base> -- …` → rc=1（`git checkout` で戻した）

- 手 3: `python3 scripts/check_scenarios.py . ch29-create-default-dirs` → `scenarios: OK` rc=0（warn は `tools/release` など change の外のものだけ）。
  2 つの印（`インストールした形では、設定が無ければ状態の置き場の media に置く`・`設定した置き場が無ければ作らずに書けない失敗にする`）は正典 device-collection/spec.md の `#### Scenario:` と一字一句同じ。
  前者の THEN（年/月のフォルダに置かれる・プロファイルの下に何も無い）は 201・`placed(media)` が 1 本で `2026/10/` で始まる・プロファイルの tempdir が空、で観測している。後者の THEN（作られない・送り直せる失敗）は 503・本文の `storage_unavailable`・その場所が無い、で観測している。
  試験はサービスの口（main.rs の Windows だけの `service --settings`）を通さず、`prepare_service` → `from_env` → `prepare` を順に呼んで組んでいる。main.rs:22 が `prepare_service` を `run` の `from_env`（lib.rs:5061）より前に呼ぶ順はコードで確かめた（この change は両方に触れない。1.2 の差分の検査が rc=0）。指摘にはしない
- 手 4: deep.md は軽い路の申告だけで本人の答えを持たない。代わりに design D1 の決定のうち値を持つもの（原本だけを作る・絶対の場所のときだけ・親の無い場所では作らない・ログの種別 `kind=media_dir_create` と io の理由の種別・Unix で 0700）を手 2 の M2〜M8 で書き換えた。0700・io の理由の種別（R1）と親の無い場所の検査（R2）は、値を変えても全部通る
- 手 5: `[x]` の 1.1・1.2 の検証コマンドは全部実在し、この席で rc=0（上の表）。`cargo test --test` の形は使っていない。`ch29_` の 5 本はすべて `--list` に出る
- 手 6: 隙間を 4 つ当たった。指摘になるものは無い
  - 起動の後に `media` が消された: 作るのは起動の準備（`prepare_service`）だけで、`MediaConfig` は今も `is_default = false` なので、起こし直すまで `dir_missing` の 503。design D1 が明記し、正典も「WHEN S-01 が起動する」だけを言う
  - 503 の間に携帯の原本が失われないか: `OriginalUploader.kt:352`「503 storage_unavailable（D-02 に書けない）・そのほか: 行を残して試し直す」。捨てる経路は 409 の 7 日（:356）だけで、この change と無関係
  - インストーラが既定の場所を `server.json` に明示で書いて「設定された置き場」扱いにならないか: `crates/installer/src/backup_dir.rs:387-390` の `SOURCE_KEYS` は読むだけ。サービスの登録は絶対の場所 `C:\ProgramData\ashiato\settings\server.json` を渡す（`crates/installer/src/lib.rs:1009`）ので、`is_absolute` の条件で作らない側に倒れない
  - 設定の `ASHIATO_MEDIA_DIR` が空文字: `missing` は空も含む（service.rs:350）ので既定を補って作る。design D1 の「設定に無いか空のとき」どおり
  - 原本だけに絞った前提（書き出し・書庫の写しは書く直前に作る）: `export_dir_and_file_are_owner_only_on_unix`（まだ無い `not-yet` へ書き出す）→ rc=0・1 passed。`archive_copy_uses_content_hash_as_the_single_copy_name`（まだ無い `root` へ写す。`copy_known_file_reporting` は worker.rs:1211 で `create_dir_all`）→ rc=0・1 passed。前提は今の木で成り立つ
- 手 7: 該当なし（`python3 scripts/plan_fix.py pending openspec/changes/ch29-create-default-dirs` → `[]`）

## R1. design D1 の「Unix で 0700」と「ログに io の理由の種別を残す」を、どの試験も固定していない
- 成果物: crates/server/src/service.rs / crates/server/src/st55_tests.rs / crates/server/src/media_tests.rs
- 根拠: `service.rs` の `builder.mode(0o700)` を `0o755` に書き換えて `scripts/quiet-run ct -- cargo test -p ashiato-server ch29_` → rc=0・`5 passed; 0 failed`。
  ログの書式 `"kind=media_dir_create reason={:?}", error.kind()` から `reason=` を消しても同じく rc=0・`5 passed`（`ch29_installed_media_create_failure_does_not_stop_start` は `logs.contains("kind=media_dir_create")` だけを見る。st55_tests.rs）。どちらも元に戻し、`crates/` の `git diff` は 0 行。
  `grep -n "0o700\|mode()" crates/server/src/st55_tests.rs crates/server/src/media_tests.rs` は `media_tests.rs:770-783`（`MediaConfig::prepare` が作る開発の形の既定の置き場）だけで、`create_filled_media_dir` の作るフォルダを見るものは無い。
  design.md D1「Unix では `media.rs` の既定の置き場と同じく 0700 にする」。サービスの口は Windows だけで、Windows の権限は状態の置き場からの継承（コードは何もしない）なので、本番への実害は無い（0700 について）。
  io の理由の種別は、作れなかったときに原因を追う唯一の手がかり（design D1・spec レビュー R6。作れなかった後は `media_dir_prepare` のログも出ない）で、本番の Windows でも効く
- kind: technical
- 提案: `ch29_installed_start_does_not_create_export_or_copy_places` に `#[cfg(unix)]` で `metadata(state/media).permissions().mode() & 0o777 == 0o700` を、`ch29_installed_media_create_failure_does_not_stop_start` に `logs.contains("reason=")`（同じ名前のファイルなら Linux では `AlreadyExists` か `NotADirectory`）を足す。重大度は低
- 処置: fixed 1.2
- 判定: ADDRESSED（re-review 1 @1c9da02deb1fbfba1ac55305f232040fe2cd91b4）
- 判定: ADDRESSED（re-review 2 @764246ec3c5cedd6a764177657b04422aeb90883）

## R2. 絶対の場所でも親の無い設定の場所（`/server.json`・`C:\server.json`）で作業フォルダの下に作らないことを、どの試験も固定していない
- 成果物: crates/server/src/service.rs / crates/server/src/st55_tests.rs
- 根拠: `create_filled_media_dir` の `&& settings_path.parent().and_then(Path::parent).is_some()`（service.rs:365）を消して `scripts/quiet-run ct -- cargo test -p ashiato-server ch29_` → rc=0・`5 passed; 0 failed`（元に戻した）。
  この検査が無いと、`installed_default_directories` は 2 つ上が無い場所で `.` に倒れ（service.rs:323）、補う置き場が相対の `./media` になって、`is_absolute` の検査（設定のファイルの場所の方を見る）を通り抜け、サービスの作業フォルダの下に作る —— design D1「相対の場所・親の無い場所では作らない」と spec レビュー R5 が防ぐはずの経路。
  `ch29_relative_settings_path_creates_nothing` は相対の場所だけを試し（M2 では落ちる）、この半分を見ない。インストーラは `C:\ProgramData\ashiato\settings\server.json` を渡す（installer/src/lib.rs:1009）ので、実害は手で `--settings` を渡したときに限る
- kind: technical
- 提案: 作業フォルダを変えずに試せる形として、`apply_settings_for_service(Path::new("/ch29-<uuid>.json"), …)`（Unix で親が `/` だけ）を呼び、作業フォルダの下に `media` ができていないこと（もとから無いときだけ見る）を確かめる試験を足す。重大度は低
- 処置: fixed 1.2
- 判定: ADDRESSED（re-review 1 @1c9da02deb1fbfba1ac55305f232040fe2cd91b4）
- 判定: ADDRESSED（re-review 2 @764246ec3c5cedd6a764177657b04422aeb90883）

## code-verify の結論
- 結論: 申告と実測が一致（2/2 項目・検証コマンド 7 本すべて rc=0）。指摘は試験の隙間の低い重大度の 2 件（R1・R2。壊しても通る決定）
- 確かめた範囲: 1.1・1.2 の検証コマンド 7 本を走らせ、1.1 の直す前の FAIL の証跡（tree の service.rs が base の blob・503≠201）を git で照合し、service.rs を 8 通り・1.2 の差分の検査を 1 通り壊して落ちるかを見て、書き出し・書庫の写しが無い置き場へ書く既存の試験 2 本を走らせ、check_scenarios・正典の Scenario の文・インストーラの設定の場所・携帯の 503 の扱いを読んだ
- 見ていない範囲: Windows の上での実行（main.rs のサービスの口・`C:\ProgramData` での作成と ACL の継承）は Linux の試験だけで確かめていない（9.1 の確認バッチ）。本番の PC のサーバ・携帯から実際に原本が届くことは見ていない

## /code-review（bdb471b..0d9e509）

見た: Claude Code の組み込みの `/code-review`（7 件）。写しは scripts/code_review_record.py

## R3. The check that a state folder exists only asks whether the settings path has a grandparent. When the state folder is a drive or filesystem root, the server creates `media` directly under that root. This happens in `create_filled_media_dir` for a settings path like `C:\settings\server.json` or `/settings/server.json`, where the state folder is `C:\` or `/`. Fix: also skip creation when the state folder has no parent (it is a root), or decide whether such a path should be refused at all.
- 成果物: crates/server/src/service.rs:365
- 根拠: The settings file is at C:\settings\server.json and ASHIATO_MEDIA_DIR is not set. prepare_service creates C:\media at the top of the drive and points the photo folder there.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D1
- 判定: ADDRESSED（re-review 1 @1c9da02deb1fbfba1ac55305f232040fe2cd91b4）

## R4. If the media folder cannot be created and the log line also cannot be written, the reason is lost with no trace. `create_filled_media_dir` discards the result of `log_server_line` with `let _`. This happens when the state folder's `logs\server` cannot be created either, for example because the state folder is read-only. Fix: when the log write fails, fall back to stderr (as `log_startup_refusal` does) and print only the kind, so the reason still reaches someone.
- 成果物: crates/server/src/service.rs:377
- 根拠: The state folder is not writable. The media folder fails to be created and the log write fails too. The server starts and later returns 503 dir_missing for uploads, but nothing records why the folder was never created.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D1
- 判定: ADDRESSED（re-review 1 @1c9da02deb1fbfba1ac55305f232040fe2cd91b4）

## R5. If any `unwrap()` in `ch29_installed_config` panics, `LOCALAPPDATA` and the `ASHIATO_*` variables are never restored. The same applies to the `ch29_*` tests in `st55_tests.rs`. The cleanup is ordinary code that runs only on success, and `env_lock` ignores poisoning, so later tests keep running in the polluted environment. Fix: restore the environment in a guard's `Drop` (an RAII guard).
- 成果物: crates/server/src/media_tests.rs:966
- 根拠: prepare_service returns Err and the unwrap panics. LOCALAPPDATA stays pointed at a temp folder that has already been deleted, and ASHIATO_MEDIA_DIR and ASHIATO_SETTINGS_PATH stay set. Later env-dependent tests such as st55/st59 read these leftover values and fail in a way that depends on test order.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 1.2
- 判定: ADDRESSED（re-review 1 @1c9da02deb1fbfba1ac55305f232040fe2cd91b4）

## R6. The assertion that nothing was created under the profile (LOCALAPPDATA) can never fail. Once prepare_service sets ASHIATO_MEDIA_DIR, `MediaConfig::from_env` returns before it ever reads LOCALAPPDATA, so the test passes whether or not the profile is used. Fix: either drop this assertion, or test the case it is meant to cover (the profile is never used as a fallback) with ASHIATO_MEDIA_DIR left unset.
- 成果物: crates/server/src/media_tests.rs:992
- 根拠: A later change makes the service path fall back to LOCALAPPDATA. The `read_dir(profile).count()==0` assertion in this test still passes and does not catch the regression.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 1.2
- 判定: ADDRESSED（re-review 1 @1c9da02deb1fbfba1ac55305f232040fe2cd91b4）

## R7. When the settings path is relative, the folder is not created, but the relative default is still written to ASHIATO_MEDIA_DIR. The `set_var` in `apply_settings_for_service` runs before and regardless of the `has_state` check. As a result, the later `MediaConfig::from_env` refuses to start with media_dir_relative. Fix: use the same rule when deciding whether to fill the value as when deciding whether to create the folder, or note in a comment that the refusal is intended. The design says the refusal is intended (R5), so this mostly needs confirming.
- 成果物: crates/server/src/service.rs:352
- 根拠: The service starts with `service --settings settings\server.json` (a relative path). ASHIATO_MEDIA_DIR=settings\..\media… is set, and run returns refuse_startup(media_dir_relative), so the server does not start.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D1
- 判定: ADDRESSED（re-review 1 @1c9da02deb1fbfba1ac55305f232040fe2cd91b4）

## R8. The existing test `st55_place_media_default_is_not_based_on_service_profile` sets LOCALAPPDATA and never restores it. With this change, `apply_settings_for_service` now actually creates `media` in a temp folder. LOCALAPPDATA still points at a temp folder that has been deleted, and that leaks into later tests. Fix: save the value first and restore it afterwards, as the new `ch29_installed_config` does.
- 成果物: crates/server/src/st55_tests.rs:283
- 根拠: After this test runs, LOCALAPPDATA in the test process points at a deleted temp folder. A later test that reads LOCALAPPDATA through from_env or similar resolves a different folder depending on test order.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 1.2
- 判定: ADDRESSED（re-review 1 @1c9da02deb1fbfba1ac55305f232040fe2cd91b4）
- 判定: ADDRESSED（re-review 2 @764246ec3c5cedd6a764177657b04422aeb90883）

## R9. The commit messages on this branch do not follow the project's convention. They use `test(ch29):`, `docs(ch29):`, `chore(CH29):` and `fix(ch29):`, which add a scope, and `test:` is not one of the allowed prefixes. Fix: rewrite them with `fix:` / `docs:` / `chore:` + a one-line Japanese summary (put test commits under `fix:` or `chore:`).
- 成果物: crates/server/src/st55_tests.rs:882
- 根拠: Breaks the CLAUDE.md rule (/home/yosis/dev/ashiato2-ch29/CLAUDE.md, the git section): 「コミットは `feat:` / `fix:` / `docs:` / `chore:` + 日本語 1 行、本文に「なぜ」」. f90941525 'test(ch29): …' uses a prefix outside the allowed set.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: rejected: 再現した。`git log --format=%s main -n 2000 | grep -cE '^[a-z]+\([^)]*\):'` → 1529（main の直近 2000 件の 4 分の 3 が `docs(stNN):` などの scope 付き）、`test:` も main に 24 件ある。プロジェクトは CLAUDE.md の「`feat:` / `fix:` / `docs:` / `chore:`」を scope を許す形として運用しており、`docs(ch29):` `chore(CH29):` はグラフ自身が付ける題でもある。加えて履歴は書き換えない（settle の規則。push 済みの題を直すと rebase が要る）。この指摘の `成果物`（st55_tests.rs:882）を変えて直す筋も無い
- 判定: ADDRESSED（re-review 1 @1c9da02deb1fbfba1ac55305f232040fe2cd91b4）
- 判定: ADDRESSED（re-review 2 @764246ec3c5cedd6a764177657b04422aeb90883）

## settle_review（re-review 1 @1c9da02）: 処置の直しが新しく壊したもの

## R10. The test checks and removes a relative `media` in the process working directory. A parallel test without `env_lock` could create `media` there between the check and the cleanup, which would make it flaky. It only asserts when `media` did not exist beforehand, and `remove_dir` only removes an empty folder.
- 成果物: crates/server/src/st55_tests.rs (ch29_settings_path_without_state_parent_creates_nothing)
- 根拠: crates/server/src/st55_tests.rs (ch29_settings_path_without_state_parent_creates_nothing)（re-review 1 の New Breakage。Minor）
- kind: technical
- 処置: fixed 1.2
- 判定: ADDRESSED（re-review 2 @764246ec3c5cedd6a764177657b04422aeb90883）
