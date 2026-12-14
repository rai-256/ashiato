# Task 11: 文書 — 実装レポート

## 実装したこと

- `docs/owner-migration.md` を追加した。移行前の `last-received` と件数の控え、サーバ、PC、携帯の順序、携帯の再起動時刻と `追いついた` の確認、拒否の控えが残る場合の停止、受け入れる欠け、移行後の確認、APK 鍵照合の付録を記載した。
- `tools/check-owner-migration-doc.sh` を追加した。2 つの Scenario を出力し、段の順序と携帯段の確認順を検査する。`--self-test` は正常な文書を通し、条件を欠く一時文書を拒否する。
- `docs/release.md` の §7 を新手順書への導線に置き換え、最初の本物のラベル前の PC 署名鍵作成・公開鍵配置・鍵交換・漏洩時の扱いを追記した。
- `docs/install.md`、`docs/collector-setup.md`、`docs/handoff/ST63.md`、`docs/handoff/ST60.md` に署名ファイルの扱いと後続 Story への申し送りを追記した。

## テストと検証

- `tools/check-owner-migration-doc.sh` — PASS
- `tools/check-owner-migration-doc.sh --self-test` — PASS
- 指定の参照 grep — PASS
- `scripts/verify-run 11.1` — 3/3 PASS、rc=0。`evidence.jsonl` に証跡を記録。
- `git diff --check` — PASS

## TDD Evidence

- RED: 実装前のベースラインでは `tools/check-owner-migration-doc.sh` が存在せず、指定検証の入口を満たさない状態だった。加えて実装初期の `scripts/verify-run 11.1` では self-test の判定不備と一時フォルダ残留を実際に検出した。
- GREEN: 判定範囲と self-test のサブシェル・明示削除を修正後、`scripts/verify-run 11.1` が 3/3 PASS になり、一時フォルダ残留も無くなった。

## 変更ファイル

- `docs/owner-migration.md`
- `docs/release.md`
- `docs/install.md`
- `docs/collector-setup.md`
- `docs/handoff/ST63.md`
- `docs/handoff/ST60.md`
- `tools/check-owner-migration-doc.sh`
- `openspec/changes/st64-unlabeled-guard-and-owner-migration/evidence.jsonl`

## 自己レビュー

- 文書の移行順と携帯段の停止条件は指定された D10、D11、D12、D16、Q5、Q7、Q8 に合わせた。
- 署名ファイル名、`last-received`、判定語、拒否エンドポイントを既定の用語に合わせた。
- Task 12・13 の予行実装は先取りしていない。

## 懸念

なし。

## Fix report 2

### 修正内容

- F9: `docs/collector-setup.md` の 0.1.0 からの手動置換手順に、zip と対応する `ashiato-label-<番号>-build.sig` を取得して実行ファイルと同じフォルダに置くこと、署名ファイルが無いか対応しない場合は起動せず前の版のままにすることを追記した。

### 実行した検証

- `git diff --check` — PASS
- `scripts/verify-run 11.1` — 3/3 PASS、rc=0。fix 後の証跡を `evidence.jsonl` に追記した。

### 自己レビュー

- F9 の対象である手動置換手順だけを変更し、`update` の既存手順や今回の open findings に含まれない指摘は変更していない。

## Fix report 1

### 修正内容

- F1: 携帯の `追いついた` 確認後、正式な鍵の APK を入れる前にアンインストールする段を追加し、文書検査も明示的なアンインストールの記述と APK の順序を確認するよう修正した。
- F2: サーバの移行が通った後は前の版へ戻せないこと、戻せるのは更新途中で移行が落ちた場合だけであることを明記した。
- F3: `docs/handoff/ST60.md` の ST64 節を ST57 C10 の本文の後へ移動した。
- F4: PC の `update` が zip と署名ファイルを自分で取得して確かめ、署名ファイルが無い・対応しない場合は理由を表示して前の版のまま止まることに修正した。

### 実行した検証

- `git diff --check` — PASS
- `tools/check-owner-migration-doc.sh` — PASS
- `tools/check-owner-migration-doc.sh --self-test` — PASS
- `scripts/verify-run 11.1` — 3/3 PASS、rc=0。fix 後の証跡を `evidence.jsonl` に追記した。

### 自己レビュー

- 携帯段の順序は `last-received` → アンインストール → 正式な鍵の APK となり、検査が正式なアンインストール記述を要求することを確認した。
- ST57 C10 の本文が見出し直後に戻り、ST64 の申し送りは本文の後に独立していることを確認した。
- 指摘された F1〜F4 以外の仕様変更は行っていない。
