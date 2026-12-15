# impact-review — ch38-satellite-derived-reads

seen: IMP-01 medium, IMP-02 medium, IMP-03 low, IMP-04 low

## R1 — IMP-02 の「いつ起きるか」が実際より狭く書かれている（直後の 1 件ではなく、最後の記録より後の滞在を 1 件消せば起きる）
- 対象: impact.findings[IMP-02].harm.when / .unknown / .unknowns、impact.scenarios[S1].occurs_when / not_when、impact.overview
- 種類: 重大度
- 指摘: `harm.when` は「場所の記録を書いた直後の時間の滞在を消し」、`unknowns` は「その直前に場所を変えている頻度」と、場所を変えた直後であることを条件にしている。
  しかし実物では `s01-place` は `SPAN_NEXT_SOURCES` に入り（`crates/server/src/export/excluded.rs:64-78` の直後の一覧、`s01-place` の行）、幅は「次の記録まで、最後は今まで」（premises P9、design D2 も「その後に本人が滞在を 1 件でも消すと」と書く）。
  つまり、名前の記録と座標の記録を 1 回ずつ書いただけの場所（いちばんありふれた形）は、登録より後の滞在を 1 件消すだけで、名前も座標も `{}` になり、「名前か座標が 1 件も読めない場所は場所として扱わない」で場所ごと消える。
  その場所に当たっていた滞在は全期間で `null`、`place-periods` からも消える。直前に場所を変えている必要は無い。頻度の手がかりは「滞在を消す頻度」だけで、「その直前に場所を変えている頻度」は要らない。
  本人の側からは、ただ滞在を 1 件消しただけで lookback の「居た場所」「初めての場所」が崩れ、理由に気づく手がかりが無い（戻すには場所を保存し直すと知っている必要がある）。「利用者が自分で気づけない」に当たるので、`medium` が妥当かを見直す余地がある。
  `overview` の「画面より少ない答えになる」も言い切り過ぎ。S1 のとおり、前の座標に戻った場所へ別の滞在が当たるので、少ないだけでなく違う答えになる。
- 直し方の案: `harm.when` と `occurs_when` を「最後の場所の記録より後の滞在を 1 件でも消したとき」に直し、`unknowns` から「直前に場所を変えている頻度」を外して「登録後に編集していない場所の割合」を足し、重大度を `high` に上げるか `medium` のままにする理由（保存し直しで戻る・本人が見つける手がかり）を書く。`overview` は「少ない」でなく「違う」に直す。

- 処置: fixed: IMP-02 の title・text・harm（when・who・unknown）・unknowns、筋書き S1 と W1 の起きる条件を「最後に書いた場所の記録より後の滞在を 1 件でも消したとき」に直した。overview と watch の結論も「少ない」から「違う」・「場所が消えることがある」に直した。重大度は medium のまま（kept の理由を text に書いた: 保存し直すと戻り、記録は失われず、渡り過ぎではなく除き過ぎの側。記録を読むエンドポイントも今同じ振る舞い）

## R2 — D3「量の見積もりのスクリプト」は used の行を数えないだけでなく、列を足すと動かなくなる（tasks にも直す Task が無い）
- 対象: impact.dependencies[D3]、impact.evidence[E3]、impact.lost_none、impact.findings[IMP-01].evidence
- 種類: 依存の見落とし
- 指摘: `D3.affects` は「used の行の分が入っていない」だけで、`E3` の引用（`tools/st45-ledger-volume.sh:135`）は self-test の測り用の INSERT で、「1 回の増える行は返した件数だけ」という前提を支える行ではない（前提を持つのは 59-95 行の `report`）。
  実物では `row_bytes` が `ROW($(row_values record))::core.satellite_read_record` と、値 7 個・13 個を表の型へ当てている（`tools/st45-ledger-volume.sh:46-55`、同 70 行付近のコメント「列を足し引きすると当てられずに落ちる」）。
  この change は台帳の 2 つの表に列を足す（リクエスト側 `endpoint`・`kinds`、記録側 `role`）ので、列の数が合わなくなり、見積もりも `--self-test` も落ちる。他から呼ばれていない（`rg st45-ledger-volume` が自分以外に当たらない）ので CI でも気づけず、黙って壊れる。
  `tasks.md` に、このスクリプトを直す Task も、8.1 でこれを使う指示も無い（8.1 は 271 B を手で掛ける書き方）。`lost_none` の「既存の操作でできなくなることは見つけていない」も、このスクリプトに限っては言えない。
- 直し方の案: D3 の `affects` を「列を足すと値の数が合わず落ちる」に直し、証拠を `row_values`/`row_bytes` の行にして、tasks にスクリプトを直す（または 8.1 で使う）Task を足す。`lost_none` も合わせて直す。

- 処置: fixed: D3 の assumes・affects を「列を足すと値の数が合わず、見積もりも --self-test も落ちる。CI から呼ばれない」に直し、E3 を row_bytes の行（tools/st45-ledger-volume.sh:57）にした。lost_none をやめて lost に 1 行足し、tasks に直す Task が無いことを open（未解決）に出した（この段は tasks を直さない。合意で違和感として返れば spec の段が直す）

## R3 — IMP-01 は「追記のみで消せない」「ページごとにも増える」を本文に持たず、安全に進める手当ても数えることだけ
- 対象: impact.findings[IMP-01]（text・harm.when・options[0]・verify）、tasks 8.1
- 種類: 閉じ方
- 指摘: 台帳は追記のみ（`migrations/202611201000_satellite_read_ledger.sql` の錠）で、出した後の used の行は消せない。`memory` の一方通行の扉には書いてあるが、IMP-01 の `text`・`harm` は「増える」だけで、量が許せない場合に戻せないことを書いていない。
  推奨の選択肢は「このまま進め、確認バッチで量を数えて超えれば ST31 に申し送る」だが、手当ては数えて申し送ること（tasks 8.1。予定）であり、行を抑える仕組み（呼ぶ回数・材料の上限）ではない。確認バッチで数えた時点で used の行が既に積まれていれば取り返せない。進めて安全と言える根拠が足りない。
  また IMP-01 の `title`・`text` は place-periods だけを扱うが、design D12 と spec は stay-places の「ページごとに場所の記録の全部が used」と書く（1,000 件のページごとに全場所記録ぶんが増える）。年の量の見積もりに入るのはこちらも同じ。
  `harm.when` は「週に何度も」、tasks 8.1 の閾値は「週に 1 回ずつ」で、想定が食い違う。
- 直し方の案: `text` と `harm.when` に「追記のみで、積んだ行は後から消せない」と stay-places のページごとの増え方を足し、8.1 の想定の回数を harm と揃える。出す前に行の量を抑える手当て（または出す前に数えるという実物の手順）を `safe_now` に書く。

- 処置: fixed: IMP-01 の text に stay-places のページごとの増え方と「追記のみで積んだ行は後から消せない」を足し、harm.when を 8.1 の「週に 1 回」の想定に揃えた。推奨の選択肢に「数えるのは出した後なので、それまでに積んだ行は残る」と書き、unknowns にも置いた。行を抑える手当ての案（Q2 の別の案・期間の引数）は options に残した

## R4 — R1（拒否）の legit と blocks_legit が食い違っている
- 対象: impact.rules[R1].legit / blocks_legit
- 種類: 言い切り
- 指摘: `legit` は「滞在だけ承認した衛星は、場所の名前を使わない用途でも読めない」と、止まる正当な用途を書いているのに、`blocks_legit` は `false`。`place-periods` の最初・最後に居た日と合計の時間は名前を使わなくても足りる用途だが、`place` の承認が無いと 403 になる。止まる用途を挙げたのなら `true` で、`kind=stay` を直接読めば足りるという代わりの道を書く方が正しい。
- 直し方の案: `blocks_legit` を `true` にして代わりの道（`kind=stay` の記録を読んで衛星が自分で数える）を書くか、名前を使わない用途は無いと判断した理由を書く。
- 処置: fixed: R1（承認の規則）の blocks_legit を true にし、legit に代わりの道（kind=stay を読んで自分で数える）を書き、筋書き S2 を足した
