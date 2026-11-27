# ST30 — 毎日と毎週のバックアップが回る（上流: 深掘り第 1 回の推奨で書いた仕様）

change: `openspec/changes/st30-daily-weekly-backup/`（FR-66・FR-67・FR-70（拠点内の 30 日分）・NFR-5）

## 深掘りで本人が決めること（第 1 回。推奨で先に書いた）

答えの前に**推奨の答えで**仕様を書いた。答えが推奨と違えば `spec --answers` が写し直す（design の D12〜D20 に、答えごとに変わる所を書いてある）。

失うものがある問い（A。本人は答えを省けない）:
- Q1 30 日を過ぎた組は日付で数え、完全とそれに続く増分の鎖ごと消す（推奨。最長およそ 37 日残る）
- Q6 戻した後に、消した本文が戻ることは受け入れ、ST32・ST31 へ申し送る（推奨）
- Q7 時計が前回より前・前回から 2 日を超えて先なら、その回は消さない（推奨）

仮でよい問い（B）: Q2 DB は PostgreSQL 17 の増分の物理バックアップ / Q3 原本の毎週の完全は、変わらない原本を前の完全とハードリンクで共有 / Q4 2:00・日曜は完全だけ・逃したら起動の 10 分後 / Q5 状態の口 `GET /backup-status` とログだけ / Q8 C: の ProgramData に置く / Q9 設定と合言葉は写さない。

聞かない既定（`defaults.md` C1〜C11 → design D1〜D11）: DB を先に写す・止めずに取る・写すものの範囲・余白が無ければ取らない・最新の 1 組は消さない・目録を最後に書く・移行の前の退避に触らない・夜の書き直しと重ねない・取り直しの規則・戻す命令は作らない・増分の目録と鎖の元が無いとき。

## 仮決め（design.md の（仮）。GO 資料で見て合意する）

- D21（仮） 名前と置き場の形（`backups\sets\<UTC>-<full|incr>\`・`manifest.json`・`status.json`）
- D22（仮） 余白はドライブの 10 % と 20 GB の大きい方
- D23（仮） 「時計がずっと先」は前回から 2 日を超えて
- D24（仮） 予定は 60 秒ごとに壁時計と比べる（眠りの後の振る舞いに依らない）
- D25（仮） 写しの役割 `ashiato_backup` と変更の要約の設定はインストーラが作る（更新と走らせ直しは `repair` と同じ一時の接続の規則で）
- D26（仮） 空きは `sysinfo` の `disk` で測る（新しい依存 1 つ）
- D27（仮） 組の記録は DB の表でなく組の目録に持つ（移行を足さない）
- D28（仮） `GET /backup-status` の鍵の名前
- D29（仮） 本物の組み直しは使い捨ての `postgres:17` のコンテナで（`tools/backup-roundtrip.sh`）、Windows の本物は `install-windows` の新しい台本で
- D30（仮） 同梱の PostgreSQL に `pg_basebackup`・`pg_combinebackup`・`pg_verifybackup` を足す
- D31（仮） 原本の増えた・消えたは相対の場所と大きさと SHA-256 で決める
- D32（仮） 開発版は `sets-dev`・2:30
- D33（仮） 失敗の後は 1 時間空けて 1 日 3 回まで

## 前提の実測（spec の段）

`postgres:17.6` の使い捨ての DB で、完全 → 増分 → 増分の上の増分 → `pg_combinebackup` → 起動まで走らせ、行の数が合った。間の増分を抜くと組み直しが断る（premises P2・P8 を確かさ 4 に）。`initdb` の既定の接続の規則に `replication` の行があることも確かめた（P13）。写しから戻した DB が前の組の終わりの位置を書き越えると、次の増分が受け付けられて組み直しも通ってしまうと分かった（P14）ので、戻す手順が置く「戻した」の印で次の回を完全にする（D11）。

## capability

- `data-durability`: ADDED 11 本
- `distribution`: ADDED 1 本・MODIFIED 4 本（同梱の PostgreSQL の一覧・走らせ直しで足すもの・「3 つの役割」への 4 つ目の注記・`repair` が作り直す秘密）。**前倒しあり**: INDEX の `distribution` に ST30 は無かった。増分の設定と役割は管理者の権限が要り、インストーラが作るので、ST30 を足して INDEX に訂正の節を書いた
- **高リスクの印**: `crates/installer/**`・`tools/release/**` が `tools/lanes.json` の `risky` に当たる。`stories.json` に予定のパスを足して作り直し、ST30.md は `risk: high` になった
- Story の完了の判定「それより古いものは消えている」は、鎖ごと消す・最新の 1 組を残す規則と合わない。Q1・Q7 の答えで record の段が直す（proposal に答えごとの直し方を書いた）

## tasks

10 Task・10 項目（人間の確認待ちは無い。Windows のインストーラ・権限・同梱の道具は CI の `install-windows`）。ST30 が印を置く Scenario は 73 本。

## レビュー

- 深掘りの独立レビュー（`review/deep.md`）: 15 件（escalated 10・fixed 4・followup ST31 1）
- spec の独立レビュー（`review/spec.md`）: 22 件（fixed 20・deferred ST31 1（FR-70 の拠点外の半分）・escalated 1（R21: 最初の完全に要る空きの数を、答え待ちの Q8 の context に足して本人に渡す））

🤖 Generated with [Claude Code](https://claude.com/claude-code)
