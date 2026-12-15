# core.source の列を変える版は、書き出し用の読み出し（core.source_export）も作り直す
- 日付: 2026-12-04
- 状態: 採用
- 出所: ST38 review/code.md R18（design D24）

## 背景
ST38 が書き出しのために `core.source_export`（論理ソースの行に種類の名前を引き直した読み出し）を足した（`migrations/202612031300_source_export_view.sql`）。
読み出しは core.source の列を名指しする。`s.*` にすると作った時点の列に固まり、当て直しで列の位置がずれて落ちる（ST38 review/code.md R9）。
そのため、後の版が core.source の列を足しても読み出しに出ず（書き出しから列が抜ける）、列を消す・型を変える版は読み出しの依存で ALTER が落ちる。
ST38 の中でも、前の版の戻しが依存で落ち、共有の台本と既存の試験に手書きの `DROP VIEW` を入れて回り込んだ。規則は SQL の注釈にしか無かった。

## 決定
- migrations/ORDER で `202612031300_source_export_view` より後にあって、core.source の列を足す・消す・型を変える・名前を変える版は、同じ版で `core.source_export` も作り直す
  - 足すなら `CREATE OR REPLACE VIEW` で末尾に足す。**足した列がもう読み出しにあるときは何もしない**（`DO` の中で `information_schema.columns` を見る）
  - 消す・型を変える・名前を変えるなら、先に読み出しを外し（`DROP VIEW core.source_export`）、ALTER の後に作り直す。戻し側も同じ順にする
  - 理由: 前からある版は全部を 2 回当てる（`tools/check-immutable.sh` の「もう一度当てる」）。2 回目は後の版の列を持った読み出しに前の版の定義が当たり、列の少ない `CREATE OR REPLACE VIEW` は PostgreSQL が落とす。`202612031300_source_export_view` 自身も、読み出しが無いときだけ作る（ST38 review/code.md R27）
- `tools/check-migrations.sh` の `check_source_export` が、core.source の列を変える ALTER を持ちながら `source_export` を名指ししない後の版を、前進側（`.sql`）と戻し側（`.down.sql`）の両方で落とす（CI の `--self-test` に落ちる形と通る形がある。ST38 review/code.md R28）
- 足し忘れの列は、書き出しの試験（`crates/server/src/export.rs` の `missing_view_columns` を使うもの）も落とす

## 退けた案
- 読み出しをやめ、書き出しの Rust 側で種類の表を引く: 書き出しの読み出しを 1 つの SELECT にそろえている既存の形（ST33）から外れる（細かく比べた記録は無い）
- 規則を注釈だけにする: ST38 自身が注釈を読まずに回り込んだ（機械が判定できることは機械に決めさせる）

## 反転の条件
書き出しが `core.source_export` を使わなくなったら、読み出しを外す版を足し、この規則と検査を外して、この ADR を置き換え済みにする。

## 影響
- core.source を変える Story は、版を書くときに読み出しの作り直しを同じ版に入れる
- 検査は名前の文字列（`source_export`）があるかだけを見る。中身が正しいかは書き出しの試験が見る
