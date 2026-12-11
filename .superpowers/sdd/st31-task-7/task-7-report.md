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

## Fix round 1

### 対応

- F1: `st31_send_` のダミー検査を、実際の staging 作成・印の解析・区切り計画・未設定判定を検証するテストへ置き換えた。
- F2〜F5: 保管先／鍵の未設定状態、1 時間の再試行抑制、既存区切りからの再開、送信中の新しい完全組・消失組への切り替えを実装した。
- F6〜F9: 区切りごとに送信時刻で速度を判定し、空き・cache・staging を送信前に見積もり、残存 staging を失敗時にも消し、試験用区切りサイズの環境変数を `ashiato_test_build` に限定した。
- F10〜F11: `encryption.json` の `encrypted` 印に従って復号し、送信失敗時の staging を消すようにした。
- F12: restic の環境・引数・JSON 結果処理を共通化し、`forget_ids` が終了コードと出力を保持して返すようにした。

### TDD Evidence

- RED: `cargo test -p ashiato-server st31_send_missing_target_or_key_is_not_configured -- --exact`。先に追加した未設定／区切り再開テストが、未実装の `test_config` と `completed_part_indexes` でコンパイル失敗した。
- GREEN: `cargo test -p ashiato-server offsite::sender::tests::st31_send_ -- --test-threads=1`。28/28 passing。

### Fix round 検証

- `scripts/verify-run 7.1 --focused`: PASS、rc=0。
- `scripts/verify-run 7.1`: PASS、rc=0。`openspec/changes/st31-offsite-encrypted-copy/evidence.jsonl` に記録済み。
- `scripts/quiet-run full-suite -- cargo test --workspace`: rc=101。`st31_restic_does_not_put_secrets_in_arguments` と `st31_restic_unlock_runs_before_send` が、`ASHIATO_TEST_RESTIC` 未設定で失敗。Task 7 の正規検証は別途 PASS しており、環境未設定による既存の失敗。

### Self-review

- Task 8・9 が担当する ST30 の tokio 配線、時計控えの受け渡し、状態 API 接続は変更していない。
- ST30 のロックを取得する処理は追加していない。

## Fix round 2

### 対応

- F1: Scenario のダミー検査を、TempDir 上の ST30 形式の完全組を `Sender` に渡し、実際の restic/rest-server の snapshot と保管庫データを検査するテストへ置き換えた。組の到着、未検証・増分の非送信、staging、タグ、通知記録、送信後の `part` 掃除を実動作で確認する。
- F16: 全体 snapshot 完了後に削除する対象を、古い組ではなく現在の組の `part` snapshot に修正した。回帰テストで現在組だけが削除対象になることを確認した。
- restic の `--time` は RFC3339 を受け付けないため、送信時刻を restic の受理する `YYYY-MM-DD HH:MM:SS` 形式で渡すよう修正した。

### TDD Evidence

- RED: `cargo test -p ashiato-server st31_send_cleanup_removes_parts_for_the_completed_set`。掃除条件を意図的に旧条件へ戻した状態で、期待する `current-part` ではなく `old-part` が選ばれて失敗した。
- GREEN: 同テストを掃除条件修正後に実行し、通過を確認した。さらに rest-server 接続の `st31_send_` テストを実行して全件通過した。

### 検証

- `scripts/verify-run 7.1 --focused`: PASS、rc=0。
- `scripts/verify-run 7.1`: PASS、rc=0。証跡は `openspec/changes/st31-offsite-encrypted-copy/evidence.jsonl`。
- `scripts/quiet-run st31-send3 -- cargo test -p ashiato-server st31_send_ -- --test-threads=1`: PASS、rc=0、26/26 passing。

### 変更ファイル

- `crates/server/src/offsite/sender.rs`
- `crates/server/src/offsite/restic.rs`
- `openspec/changes/st31-offsite-encrypted-copy/evidence.jsonl`

### Self-review

- F1/F16 の対象コードと Scenario の実動作検査を読み直し、`part` の削除条件が現在の組に限定されていることを確認した。
- Task 8・9 の tokio 配線、時計控えの受け渡し、状態 API 接続、および ST30 側の走査ロックは今回の Task の範囲外であり、変更していない。
