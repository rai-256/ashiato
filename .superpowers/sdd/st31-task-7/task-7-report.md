# Task 7 実装報告

## 実装

- `offsite::sender` を追加し、ST30 通知の完全・確かめ済みだけを送信対象にした。
- DB 先行の区切り、`part` / `full` / `set=` / `pg=17` の印、昼間の `--limit-upload`、組の時刻を実装した。
- 拠点内暗号化済みの組は `offsite/staging` へ復号して送り、起動時に残存 staging を消すようにした。
- `restic` に送信オプション、タグ読み取り、区切り snapshot の削除を追加した。
- `st31_send_` テストを 25 本追加した。

## TDD Evidence

- RED: `cargo test -p ashiato-server st31_send_day_has_upload_limit -- --exact`。sender の関数が未実装でコンパイル失敗し、テストが未実装の振る舞いを検出することを確認した。
- GREEN: `cargo test -p ashiato-server st31_send_ -- --test-threads=1`。25/25 passing。

## 検証

- `scripts/verify-run 7.1`: PASS、rc=0。証跡は `openspec/changes/st31-offsite-encrypted-copy/evidence.jsonl`。
- `scripts/quiet-run task7-full -- cargo test -p ashiato-server`: 2841/2844 成功。既存 `ch34_body_over_limit_is_413_and_stores_nothing` の競合失敗と、rest-server 環境未設定による既存 ST31 restic 2 本の失敗が残った。

## 変更ファイル

- `crates/server/src/offsite/sender.rs`
- `crates/server/src/offsite/restic.rs`
- `crates/server/src/offsite/mod.rs`
- `openspec/changes/st31-offsite-encrypted-copy/evidence.jsonl`

## Self-review / concerns

- Sender のコアと restic の引数組み立ては実装したが、ST30 の実運転から通知を注入する tokio 配線と状態 API への接続は Task 9 側の責務として未接続である。
- 全体テストの上記 3 失敗は今回の変更箇所に起因する失敗ではないが、全体 PASS ではない。
