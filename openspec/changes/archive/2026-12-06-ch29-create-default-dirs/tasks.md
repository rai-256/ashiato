# CH29 実装タスク — サーバが原本などの既定の置き場を無ければ作る

読む順: `proposal.md` → このファイル → `design.md` → `openspec/specs/device-collection/spec.md` の Requirement「D-02 の置き場は設定で変えられ、撮影の年/月のフォルダに撮影日時と元の名前で並ぶ」→ `docs/changes/CH29.md` → `CLAUDE.md`。

軽い路（`lane.json` の `reason: bug`）。実装の後に、実際の diff が予定のパスの中にあることと、名指しの Scenario の項目（1.1）が直す前に落ち、直した後に通った証跡を機械が見る。

## Global Constraints

- **触ってよいのは `lane.json` の予定のパスだけ**。design D1 の直し方で触るのは `crates/server/src/service.rs`（本番のコード）・`crates/server/src/media_tests.rs` と `crates/server/src/st55_tests.rs`（試験）・`docs/changes/CH29.md`・`openspec/changes/ch29-create-default-dirs/**`。
  `media.rs`・`export.rs`・`archive/`・`main.rs`・`lib.rs` は予定のパスに入っているが触らない。`crates/installer`・`web/`・`docs/openapi.json`・`migrations/` には触れない（触れると通常の路へ昇格する）
- **1.1 の FAIL を記録するまで本番のコード（`service.rs` ほか `crates/server/src/` の `*_tests.rs` 以外）に触れない**。本番のコードに触れた木の FAIL は「直す前に落ちた」の証跡に数えられない。
  試験は今ある関数だけで組む（`service::prepare_service`・`media::MediaConfig::from_env`・`MediaConfig::prepare`・`App::for_test(…).with_media(…)`・`media_tests.rs` の `photo` / `put` / `placed`）。新しい関数を呼ぶ試験は直す前の木でコンパイルが落ち、証跡にならない。
  新しい試験のファイルも作らない（`lib.rs` に `mod` を足すことになる）
- **正典の Scenario を変えない・`openspec/specs/` に触れない**。この change は spec の delta を持たない（`.openspec.yaml` の `skip_specs: true`）
- **壊してはいけないもの**（`docs/changes/CH29.md`）: 本人が設定で指定した原本の置き場は作らずに 503（`storage_unavailable`）・書き出しと書庫の写しは今どおり書く直前に置き場を作り、起動時には作らない（設定された置き場でも書く直前に作る）・開発の形の既定の置き場の決め方と起動時の作り方・作ったフォルダの権限を書き換えない・設定の読めないサービスの口の扱い（`prepare_service` の返り値）・API の契約
- **環境変数を触る試験は `crate::st55_tests::env_lock()` を取り**、終わりに `ASHIATO_EXPORT_DIR`・`ASHIATO_MEDIA_DIR`・`ASHIATO_ARCHIVE_COPY_DIR`・`ASHIATO_SETTINGS_PATH` を消し、変えた `LOCALAPPDATA` を元に戻す。
  async の試験では、環境の準備・`from_env`・`prepare`・後片付けを `.await` の前の塊で終えて鍵を放す（鍵を持ったまま待たない。`clippy::await_holding_lock`）
- **試験の名前の接頭辞は `ch29_`**。`// Scenario: <名前>` の印は正典の `#### Scenario:` と一字一句合わせる
- **長いコマンドは `scripts/quiet-run`**（cargo test）。本物の DB が要る（`.env` を読む。`docs/testing.md`）

## Task 1: インストールした形で、既定の原本の置き場が無くても原本が置かれる

- [x] 1.1 Scenario: インストールした形では、設定が無ければ状態の置き場の media に置く を試験で確かめる。直す前に verify-run で落ちることを記録する。
  **先に試験だけを書く**（本番のコードはまだ触らない）: `crates/server/src/media_tests.rs` に `ch29_installed_media_default_is_created_and_original_is_placed`（`// Scenario: インストールした形では、設定が無ければ状態の置き場の media に置く`。
  tempdir の状態の置き場に `settings/server.json`（`{}`。置き場の鍵なし）を置き、`media` は作らない。`LOCALAPPDATA` を別の tempdir（サービスのアカウントのプロファイルの代わり）にし、3 つの置き場の環境変数を消す →
  `service::prepare_service` → `MediaConfig::from_env(|k| std::env::var(k).ok())` → `prepare()` → その設定で App を組み、記録を入れて原本を PUT →
  201・原本が状態の置き場の `media` の下の撮影の年/月のフォルダに 1 つ・プロファイルの tempdir の下に何も無い）。
  書いたら、本番のコードが base のままの木で `scripts/verify-run 1.1` を走らせ、**FAIL** を記録する。
  直す前の FAIL のログに、この試験の失敗（503 と 201 の不一致）が出ていること（コンパイルの失敗で落ちたのではないこと）を自分で確かめる（本数の下限は 1.2 が見る）。
  その後に design D1 のとおり `crates/server/src/service.rs` を直し（`apply_settings_for_service` が `ASHIATO_MEDIA_DIR` を補ったときだけ、設定のファイルの場所が絶対の場所なら、無ければ作る。作れなくても起動を止めず、理由の種別をサーバのログに 1 行残す）、もう一度 `scripts/verify-run 1.1` で **PASS** を記録する。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server ch29_installed_media_default'` rc=0
- [x] 1.2 今の振る舞いが残ることを確かめる試験を足し、今ある試験と合わせて走らせる。1.1 の直しの後に書いてよい（この項目は直す前に落ちる必要が無い）:
  `crates/server/src/media_tests.rs` に `ch29_installed_configured_media_dir_is_not_created`（`// Scenario: 設定した置き場が無ければ作らずに書けない失敗にする`。1.1 と同じ形で `server.json` に `ASHIATO_MEDIA_DIR` = まだ無い絶対の場所 → 同じ手順 → 503・本文に `storage_unavailable`・その場所は作られていない）/
  `crates/server/src/st55_tests.rs` に `ch29_installed_start_does_not_create_export_or_copy_places`（設定の無い `server.json` で `prepare_service` → 状態の置き場の `media` はあり、`export` と `archive-copies` は無い。design D1 の「原本だけ」）/
  `ch29_installed_media_create_failure_does_not_stop_start`（状態の置き場の `media` の場所に同じ名前のファイルを置いて作れなくし（直しは「在るか」を先に見ずに毎回 recursive に作りに行く。在るものがフォルダなら成功、ファイルならエラーになる）、`prepare_service` → `Ok`・`ASHIATO_MEDIA_DIR` は補われ、状態の置き場の `logs/server` の下のログに作れなかった種別の行がある。design D1。review/spec.md R3・R6）/
  `ch29_relative_settings_path_creates_nothing`（作業フォルダは変えない。相対の場所 `ch29-rel-<uuid>/settings/server.json` で `apply_settings_for_service` → 作業フォルダの下に `ch29-rel-<uuid>` が無い。できていたら消してから落とす。R5）。
  検証: `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; test "$(cargo test -p ashiato-server ch29_ -- --list 2>/dev/null | grep -c ": test$")" -ge 5 && scripts/quiet-run ct -- cargo test -p ashiato-server ch29_'` rc=0（`-- --list` で 5 本以上）/
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; test "$(cargo test -p ashiato-server st09_up_ -- --list 2>/dev/null | grep -c ": test$")" -ge 30 && scripts/quiet-run ct -- cargo test -p ashiato-server st09_up_'` rc=0（`-- --list` で 30 本以上）/
  `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; test "$(cargo test -p ashiato-server st55_ -- --list 2>/dev/null | grep -c ": test$")" -ge 40 && scripts/quiet-run ct -- cargo test -p ashiato-server st55_'` rc=0（`-- --list` で 40 本以上）/
  `bash -c 'git diff --quiet "$(git merge-base origin/main HEAD)" -- crates/server/src/media.rs crates/server/src/export.rs crates/server/src/archive crates/server/src/lib.rs crates/server/src/main.rs crates/installer'` rc=0（作業ツリーも含めて、原本の受け口・書き出し・書庫の写しの書き込みの処理・起動・インストーラに差分が無い）/
  `scripts/quiet-run clippy -- cargo clippy -p ashiato-server --all-targets -- -D warnings` rc=0 /
  `./tools/check-openapi.sh` rc=0（API の契約が変わっていない）

## 人間の確認待ち

- [ ] 9.1 配った形の確かめ（確認バッチ）: **この change を含む組み立ての配る道具（`tools/release/`）で上げた**本人の PC のサーバで（入れ方は本人が別に承認する。上げた版の commit を確認バッチの手順書で示す）、
  サーバを起こし直した後に `C:\ProgramData\ashiato\media` があり、サーバのログに `reason=dir_missing` の原本の失敗が新しく出ず、携帯に残っていた写真の原本が `media` の下の撮影の年/月のフォルダに届き始める（携帯は 1 時間おきに送り直す）
  > 物理: realdata
