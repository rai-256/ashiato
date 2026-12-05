# CH29 settle の fix report（1 回目）

走らせたもの（どれも repo の根から。全文は `.superpowers/sdd/logs/`）:
- `scripts/quiet-run ct -- cargo test -p ashiato-server ch29_` → rc=0・`7 passed; 0 failed`（20261205-192605-ct.log。media_tests 2 本・st55_tests 5 本）
- `scripts/quiet-run st55 -- cargo test -p ashiato-server st55_` → rc=0・48 + 4 passed、`--list` 52 本（20261205-193439-st55.log）
- `scripts/quiet-run up -- cargo test -p ashiato-server st09_up_` → rc=0・`34 passed`（20261205-193716-up.log）
- `scripts/quiet-run clippy -- cargo clippy -p ashiato-server --all-targets -- -D warnings` → rc=0（20261205-193720-clippy.log）
- 壊して落ちるかの確認（`cargo test -p ashiato-server st55_tests::ch29_`。毎回 service.rs を元へ戻した）:
  - `builder.mode(0o700)` → `0o755`: `ch29_installed_start_does_not_create_export_or_copy_places` が FAILED
  - ログの ` reason={reason}` を消す: `ch29_installed_media_create_failure_does_not_stop_start` が FAILED
  - `creates_filled_media_dir` の 3 つ目の `.and_then(Path::parent)` を消す（根の直下に作る）: `ch29_creates_media_only_under_a_non_root_state_directory` が FAILED
  - `settings_path.is_absolute()` を `true` に: 上の試験と `ch29_relative_settings_path_creates_nothing` が FAILED

## R1（fixed 1.2）
- `st55_tests.rs` の `ch29_installed_start_does_not_create_export_or_copy_places` に `#[cfg(unix)]` で `state/media` の `mode & 0o777 == 0o700` を足した
- `ch29_installed_media_create_failure_does_not_stop_start` に `reason=AlreadyExists` か `reason=NotADirectory` がログにあることを足した

## R2（fixed 1.2）
- `service.rs`: 作るかどうかの判定を `pub(crate) fn creates_filled_media_dir(settings_path) -> bool` に出した（振る舞いは R3 の分だけ変わる）
- `st55_tests.rs`: `ch29_creates_media_only_under_a_non_root_state_directory`（`/server.json` → false・相対 → false・`/a/settings/server.json` → true）と、
  `ch29_settings_path_without_state_parent_creates_nothing`（`/ch29-<uuid>.json` で `apply_settings_for_service` を呼び、作業フォルダの下に `media` ができない。もとから無いときだけ見る）を足した

## R3（fixed D1）
- 再現: 直す前の判定は `parent().and_then(parent).is_some()` で、`/settings/server.json` の 2 つ上 `/` は Some → `/media` を作りにいく（上の「3 つ目の parent を消す」壊し方が同じ形で、試験が落ちる）
- `creates_filled_media_dir` が状態の置き場（2 つ上）にもさらに親があること（根でないこと）を要る形にした。値は今どおり補う（無ければ 503 `dir_missing`）
- design.md D1 に「状態の置き場が根のときも作らない」を書き足した

## R4（fixed D1）
- 再現（読み）: `let _ = log_server_line(...)` で、ログが書けないと何も残らなかった
- ログの書き込みが `Err` のとき、`log_startup_refusal` と同じく `tracing::error!(kind = "media_dir_create", reason = <io の種別>, …)` を出すようにした。場所の値は出さない
- 試験は足していない（tracing の出力を捕まえる仕組みが ashiato-server の試験に無い。分岐は clippy とビルドで確かめた）。design.md D1 に書き足した

## R5（fixed 1.2）
- `st55_tests.rs` に `EnvRestore`（鍵の値を覚え、`Drop` で戻す RAII の guard）と `CH29_ENV_KEYS`（3 つの置き場・`ASHIATO_SETTINGS_PATH`・`LOCALAPPDATA`）を足した
- `media_tests.rs` の `ch29_installed_config` と、`st55_tests.rs` の `ch29_*` 試験 5 本の頭（`env_lock()` の直後）に置いた。`ch29_installed_config` の手での後片付け（成功のときだけ走る）を消した

## R6（fixed 1.2）
- 再現（読み）: `prepare_service` が `ASHIATO_MEDIA_DIR` を補った後の `from_env` は `LOCALAPPDATA` を読まないので、`read_dir(profile).count()==0` は落ちようがない
- その行を消し、利用者の置き場に倒れないことは既にある `config.dir() == state/media` が見ることをコメントに書いた

## R7（fixed D1）
- design D1（R5）のとおり、相対の場所で補った値で起動を断るのは意図どおり。補う規則は変えない
- `apply_settings_for_service` の補う所にその意図のコメントを足し、`ch29_relative_settings_path_creates_nothing` に「補った後の `MediaConfig::from_env` が `Err`（相対の場所）」を足して固定した。design.md D1 にも書き足した

## R8（fixed 1.2）
- `st55_place_media_default_is_not_based_on_service_profile` の頭に `EnvRestore::save(&CH29_ENV_KEYS)` を置き、`LOCALAPPDATA` と 3 つの置き場・設定の場所を元へ戻すようにした

## R9（rejected）
- `git log --format=%s main -n 2000 | grep -cE '^[a-z]+\([^)]*\):'` → 1529、`test:` は main に 24 件。scope 付きの題はプロジェクトの運用で、`docs(ch29):` などはグラフが付ける。履歴は書き換えない

## R10（fixed 1.2）— settle 2 回目
- 再現（読み）: 試験は作業フォルダの相対の `media` を見て消していた。`env_lock` を取らない並行の試験がそこに `media` を作ると、有無の判定と後片付けの間で結果が揺れうる（もとから有ると何も見ない）
- `ch29_settings_path_without_state_parent_creates_nothing` を作業フォルダに触れない形に書き換えた: `creates_filled_media_dir(/ch29-<uuid>.json)` が false・`apply_settings_for_service` が補う `ASHIATO_MEDIA_DIR` が `./media`・補った後の `MediaConfig::from_env` が `Err`（相対の場所で起動を断る）。作る口が判定 false で何もしないことは、一意な相対の名前で作業フォルダの下を見る `ch29_relative_settings_path_creates_nothing` が引き続き見る
- `scripts/quiet-run unit -- cargo test -p ashiato-server ch29_` → 7 passed; 0 failed（ログ `.superpowers/sdd/logs/20261205-194004-unit.log`）
