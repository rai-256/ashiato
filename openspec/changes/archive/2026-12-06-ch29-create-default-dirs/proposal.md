# CH29 — サーバが原本などの既定の置き場を無ければ作る

> 軽い路（`lane.json` の `reason: bug`）。深掘りと合意は省いてある。正典の Scenario の振る舞いは変えず、コードだけを正典に合わせる。

## Why

本番の Windows で、写真の原本が 2026-11-19 から 1 枚も置けていない。サーバのログに `kind=storage_unavailable reason=dir_missing` が出続け、
原本の既定の置き場 `C:\ProgramData\ashiato\media` が存在しない（依頼の事実。2026-12-05 に読み取りで確認済み）。
正典の Scenario「インストールした形では、設定が無ければ状態の置き場の media に置く」（`openspec/specs/device-collection/spec.md`）と、
同じ Requirement の「WHEN S-01 が起動する THE SYSTEM SHALL 既定の置き場が無ければ作る」が、インストールした形で満たされていない。

原因（コードで確かめた）:
- サービスの口の準備（`crates/server/src/service.rs` の `apply_settings_for_service`。`prepare_service` から呼ぶ）は、設定に置き場が無いとき、
  状態の置き場の下の `export` / `media` / `archive-copies` を環境変数（`ASHIATO_EXPORT_DIR` / `ASHIATO_MEDIA_DIR` / `ASHIATO_ARCHIVE_COPY_DIR`）に入れる
- 原本の設定（`crates/server/src/media.rs` の `MediaConfig::from_env`）は、`ASHIATO_MEDIA_DIR` から来た場所を「設定された置き場」（`is_default = false`）と読む。
  起動の用意（`MediaConfig::prepare`）は既定の置き場だけを作るので、補った既定の置き場を作らない。原本の受け口は `.incoming` を作れず 503 `dir_missing` を返す
- 書き出しと書庫の写しは同じ補い方だが、書く直前に置き場を作る（`export.rs` の `write_zip` → `ensure_dir`、`archive/worker.rs` の `copy_known_file_reporting` → `create_dir_all`）。
  なので壊れているのは原本だけ（依頼の「書き出しも同じ型の可能性」は、コードでは当たらない。書庫の写しの置き場が本番にあるのとも合う）

携帯の収集アプリは 503 を 1 時間おきに送り直し続ける（依頼。`OriginalUploader.kt`）ので、置き場ができれば携帯に残っている原本は届く。

## What Changes

- サービスの起動の準備で原本の既定の置き場を補ったとき、その置き場が無ければ作る（design D1）。
  本人が設定で指定した置き場は作らない（今どおり 503）。書き出しと書庫の写しは今どおり書く直前に作り、起動時には作らない（正典が言っていない）
- 作れなくても起動は止めない。理由の種別をサーバのログに 1 行残し、原本の受け口は今どおり `dir_missing` を返す
- 作ったフォルダの権限は書き換えない（Windows では状態の置き場からの継承に任せる。インストーラはサービスのアカウントに `(OI)(CI)M` を付けている）
- インストールした形の試験を足す（`crates/server/src/media_tests.rs`。直す前に落ちることを記録する）

正典（`openspec/specs/`）は変えない（`.openspec.yaml` の `skip_specs: true`。振る舞いは正典がもう言っている）。

## Capabilities

### New Capabilities

なし

### Modified Capabilities

なし（`device-collection` の Requirement「D-02 の置き場は設定で変えられ、撮影の年/月のフォルダに撮影日時と元の名前で並ぶ」を、インストールした形でも満たすようにコードを直すだけ）

## Impact

- 触れる予定のパス（`lane.json`）: `crates/server/src/service.rs`（本番のコード。直すのはここだけの見込み）・`crates/server/src/media_tests.rs` / `crates/server/src/st55_tests.rs`（試験）・`docs/changes/CH29.md`・この change。
  `lane.json` は `media.rs` / `export.rs` / `archive/config.rs` / `main.rs` / `lib.rs` も挙げているが、design D1 の直し方では触らない
- 触れないもの: API の型と契約（`docs/openapi.json`）・移行・インストーラ（`crates/installer`）・収集アプリ・画面・正典
- 走っている change との重なり: `ch21-trial-use-before-verify`・`st45-satellite-read-gate` は、`service.rs`・`media.rs`・`media_tests.rs`・`st55_tests.rs` に触れない（各 change の文書が挙げるパスで確かめた）
- 本番への入れ方は別に本人の承認を取る（依頼）。この change は入れ方を決めない
