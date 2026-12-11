# impact-review — st45-satellite-read-gate

seen: IMP-01 medium, IMP-02 medium, IMP-03 medium, IMP-04 low, IMP-05 low

## R1 — 「移行を戻して前の版へ戻せる」を確かめていない（rollback の can）
- 対象: impact.situations[rollback].can / impact.dependencies[D4]
- 種類: 言い切り
- 指摘: `rollback.can` は「移行を戻して前の版のサーバへ戻せる」と言うが、`.down.sql` を走らせる利用者向けの道は見つからない。リポジトリで `.down.sql` を読むのは各 `*_tests.rs` の `include_str!` だけで、installer・docs/release.md・docs/install.md に戻す命令は無い。E10（distribution spec:114）は、知らない版の DB を前に migrate が何もせず rc=3 で止まることまでしか言わない。つまり前の版に戻す実際の手順は「DB を手で触る」で、ST32 もまだ無い。ST38 IMP-01 が「戻す手順（ST32）もまだ無い」と書いたのと同じ状態。`design.md:265`（`戻す前に全記録の書き出しで台帳を外へ残す`）は計画で、手当てになっていない。
- 直し方の案: `rollback.can` を「手で .down.sql を当てれば戻せる（道具は無い）」と限定するか、`basis` を `guess` に落とす。IMP-03 の unknowns にも「前の版へ戻す道具が無い」を足す。
- 処置: fixed: situations[rollback].can を「前の版へ戻す道具は見つけていない。手で移行を戻せば 404」に限定し、cannot に前の版の移行が止まることを書いた。D4 を derived にし、IMP-03 の unknowns に「戻す道具は無く、手で戻す手順も確かめていない」を足した

## R2 — D3 の evidence E5 は別の台帳のことを指している
- 対象: impact.dependencies[D3].evidence（E5）/ impact.findings[IMP-03].evidence
- 種類: 根拠
- 指摘: E5（ST30 proposal:29）の「その後の書き出しの台帳が戻らない」は、ST33 の書き出しの台帳（ST23 C9・ST33 R23）のことで、この Story の新しい「衛星が読んだ台帳」ではない。D3 は `basis: observed` だが、実際は「同じく DB の表だから戻れば消える」という類推で、`derived` が正しい。新しい 2 表の行が退避に入ることは、ST30 の退避の範囲（全 DB か）を開いて確かめていない。
- 直し方の案: D3 を `derived` にして、ST30 の退避が core の表を全部含むことを示す根拠（ファイル:行）を足す。
- 処置: fixed: D3 を derived にし、ST30 の退避が DB を写す根拠 E13（st30 data-durability spec:349）を足した。IMP-03 の evidence を E6・E13 に替えた

## R3 — IMP-03 の harm.who「本人だけ」が、同じ IMP の link と食い違う
- 対象: impact.findings[IMP-03].harm
- 種類: どれくらい困るか
- 指摘: `who` は「本人だけ」だが、`link` は「取り消したはずの承認で、衛星がまた読めるようになること」と書く。承認が戻ると記録が衛星（外部 AI なら提供元）へ渡るので、困るのは本人だけではない。一方で台帳の行が消える方は本人だけが失う。2 つの帰結が 1 つの harm に混ざっていて、軽く見える。
- 直し方の案: 台帳の消失と承認の復活を分けて、承認の復活の `who` に衛星の作り手・送り先を入れる。
- 処置: fixed: 承認の復活を IMP-06 に分け、who を「その衛星の作り手と送り先（外部 AI なら提供元）」にした。IMP-03 は台帳の消失だけで who は本人だけ

## R4 — 取り消した承認の復活は、`medium` のままでよいか
- 対象: impact.findings[IMP-03].severity
- 種類: 重大度
- 指摘: ST38 IMP-01 は「ST27・ST45 より前は何も渡らない」ことを理由に medium にしていた（st38 go.json:2433 付近）。この Story がその前提を終わらせるので、退避から戻した時点で取り消した種類が、本人の知らないまま次のリクエストから渡る（渡せば戻らない）。利用者が自分で気づけず、渡した後では直せない。このとき台帳の行も同時に消えるので、何が渡ったかも後から分からない。`unknowns` は戻す頻度しか挙げていない。ST38 の理由が外れたのに、medium の理由が書き直されていない。
- 直し方の案: `high` にするか、medium のままなら、戻した直後に承認を見直す手当て（戻す手順への申し送り以外）が実在する理由を書く。
- 処置: fixed: IMP-06 に分け、medium のままにする理由（ST38 の前提が終わったこと・戻す道具が ST32 まで無く、手で DB を戻すときだけ起きること）を text に書いた。high にはしない

## R5 — IMP-01 の選択肢「更新の前に承認を見直す」は手当てになっていない
- 対象: impact.findings[IMP-01].options / impact.situations[update].cannot / lost[0].harm
- 種類: 閉じ方
- 指摘: 1 つ目の選択肢は「更新の前に設定画面で承認を見直す。節の頭の文で戻らないことを出す」。しかし更新は更新の手順（ST58）で入り、その前に本人が画面を開く保証が無い。節の頭の文（messages.ts:197 を直す）は更新後にしか出ない。`situations[update].cannot` の「承認を見直さずに使わせない」も、実際には止める仕組みが無い（資格情報があれば更新直後から 200）。2 つの AI への資格情報の発行の有無も未確認（`unknowns`）。外部 AI へ位置・滞在・ブラウザ履歴などが渡るので、これを medium で受け入れる前に、発行の有無を本人が確かめる場（確認バッチなど）が実在するかを書くべき。
- 直し方の案: `cannot` を「見直さずに使わせない仕組みは無い」に直し、acceptance の「本人が見て、受け入れている」が更新の前にどこで行われるかを書く。
- 処置: fixed: update.cannot を「見直させる仕組みは無い」に直し、IMP-01 の選択肢と undefined を「この合意の時点で本人が設定画面で確かめる。止める仕組みは作らない」に直した。acceptance に確かめる場（この合意と設定画面の衛星の一覧）を書いた

## R6 — D8 の `observed` は、設計の自己申告を根拠にしている
- 対象: impact.dependencies[D8].basis / evidence（E8）
- 種類: 根拠
- 指摘: E8 は `design.md:256` の Risks の文で、書いた側が自分の規則の見落としを述べたもの。`coord_in_raw_sql` を実際に開いて `start_lat` などが拾われないことを確かめた観測ではない（premises P3 も確かさ 2 で「走らせていない」）。`holds: no` の方向は妥当だが、`observed` は言い過ぎで `derived` が正しい。
- 直し方の案: `derived` にするか、`coord_in_raw_sql` に `start_lat` を通して落ちることを確かめた結果を evidence にする。
- 処置: fixed: D8 を derived にし、refs（DS3・DS4・D14）を足した

## R7 — IMP-04 は書庫だけでなく、収集アプリの遅れた送信と作り直しの滞在でも起きる
- 対象: impact.findings[IMP-04] / impact.dependencies[D11]
- 種類: 新しい帰結
- 指摘: IMP-04 は原因を「書庫の読み込み」に限るが、期間は出来事の時刻で当てる（Q3）ので、携帯・PC の outbox（`crates/collector-windows/src/outbox.rs`、Android の送信待ち）が圏外のあと遅れて送った記録や、滞在の作り直しで入る記録も、過去の `event_time` で入る。これらは書庫よりずっと頻繁で、「期間を一度だけ読む衛星」が最近の数時間を抜かす主な原因になる。D11 の evidence E11 は loc も quote も無く、spec の参照だけで、この主張（書庫が過去に足す）を支えていない。low のまま受け入れてよいかは、頻度の見積りに依る。
- 直し方の案: 原因に outbox の遅れ送信を足し、E11 を `design.md:210-212`（D22）などの実物に差し替える。衛星の作り手向けに「直近の期間は読み直す」と契約に書くかを決める。
- 処置: fixed: IMP-04 と D11 の原因に、収集アプリの遅れた送信と作り直しの滞在を足した。E11 を design.md:212（D22）の実物に差し替えた。重大度は low のまま（版 1 の中で取り込みの時刻で引くエンドポイントを後から足せる）

## R8 — `carryover`・`mixed` の `cannot`「見つけていない」は、探した範囲が無い
- 対象: impact.situations[carryover].cannot / [mixed].cannot
- 種類: 言い切り
- 指摘: どちらも「この分析では見つけていない」だけで、何をどう探したかが無い。carryover は、ST24 の印が付く前の記録・印が付く前に既に読まれた記録（R7 の隙間と P6）を扱うはずだが、それに触れていない。「過去の記録も全部、承認した種類なら渡る」は、印や消した時間で除かれるものがあるので、`can` と矛盾しないよう限定が要る。
- 直し方の案: 探した観点（印の付いた時刻・消した時間・書庫の隙間）を書くか、確かめていないと書く。
- 処置: fixed: carryover と mixed の cannot に、探した観点と当てていない範囲を書いた。carryover の can に除かれるもの（印・消した記録・消した時間の座標）を添えた

## R9 — IMP-03 の「退避から戻すと台帳の行が消える」の影響が、IMP の 1 件に混ざっている
- 対象: impact.memory[2]（台帳）/ impact.findings[IMP-03]
- 種類: 新しい帰結
- 指摘: memory の形 A は台帳を「本人がいつ何を外に出したかを表す」記録としているが、台帳は DB の中だけにあり（design.md:265 自身が「ほかに残らない」と書く）、一方通行の扉（渡した記録は戻らない）の側の「渡した証拠」を DB と同じ運命にしている。この性質は `one_way_door` の欄に出ていない（`台帳を書いていなかった期間は作れない` の 1 行だけ）。台帳が消える扉（退避から戻す）が形 A の扉として挙がっていない。
- 直し方の案: `memory` に「退避から戻すと、渡した記録の台帳が消える」の扉を 1 つ足す。
- 処置: fixed: memory に one_way_door「台帳は DB の中だけにある。戻すとその後の行は消え、何が渡ったかは取り戻せない（IMP-03）」を足した
