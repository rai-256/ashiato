# impact-review — ch37-collector-restart-after-crash

seen: IMP-01 medium, IMP-02 medium, IMP-03 low, IMP-04 low

## R1 — 収集を起こす台本（録画・実行時試験）が「起こしたプロセス = 収集」と置いており、Q1 推奨で壊れるのに dependencies / targets に無い
- 対象: impact.targets（T7 / T1 の周り）・impact.dependencies
- 種類: 依存の見落とし
- 指摘: `tools/recording/st50/st50-desktop.ps1:36-41,102,110`・`st56/st56-desktop.ps1:56-58,76`・`st08/st08-desktop.ps1:50-55,66` は `Start-Process $exe -PassThru` で起こしたプロセスを収集とみなし、`HasExited` で「すぐ終わった」を判定し、`Stop-Process -Id $collector.Id` で止める。Q1 推奨（tasks.md:83-86）では起こした側が収集のプロセスを別に起こして最長 15 秒で終わるので、(a) 番号が起こした側のものになり Stop-Process が収集を止められない、(b) st50 は 1 回目の収集が生きたまま 2 回目を起こして「もう動いています」で断られる（その先の `last-seen.txt` を消す手当ても、ロックには効かない）。tasks.md の grep では `recording`・`.ps1` は 68 行目の別件しか出ず、直す Task が無い。`tools/smoke.sh`・`tmp-leak-check.sh` も収集アプリを起こすので未確認のまま。
- 直し方の案: 録画の台本 3 本（と smoke）を T? として dependencies に足し、収集のプロセスの番号を結果のファイルから読んで止める形に直す Task を tasks.md に足す。
- 処置: fixed: targets に T8・dependencies に D8（holds: no・根拠 E8・E9）と IMP-05（medium）を足し、tasks に Task が無いことを open に出した。この段は仕様を変えないので、Task を足すかは合意で本人が決める

## R2 — IMP-01 / S2 の「2 分以内」は実物の順と合わない（起きる幅は約 30 秒）
- 対象: impact.findings[IMP-01].derived・impact.scenarios[S2].initial / occurs_when・impact.situations[update].cannot
- 種類: 根拠
- 指摘: `update_apply.rs:169-176` は `collector_is_running`（生存印が 120 秒以内なら true。`:318-329`、WAIT_FOR_ALIVE=60 の 2 倍）が true なら handoff を書き `wait_for_ack` を待つ（`:285-295`）。落ちた収集は ack を返さないので 60 秒後に「前の版が停止しない」で `?` により終わり、新しい版は起こされない（これは今も同じ。この change の帰結ではない）。新しい版が起こされて D9 の 2 つ目に当たるのは、生存印が 120 秒より古く last-seen が 150 秒より新しい約 30 秒の間（ダウンロードで進む分を除く）だけ。「落ちてから 150 秒以内」「2 分以内」とした initial / occurs_when は広すぎる。`derived` は E4 の 1 行だけで、E7 の閾値の読みが入っていない。
- 直し方の案: S2 の initial と IMP-01 の `derived` を「生存印が 120 秒より古く、印が 150 秒より新しい」に直し、頻度の見積りを `unknowns` に足す（重大度は medium のままか low も可）。
- 処置: fixed: IMP-01 の text・derived・unknowns、S2 の initial・occurs_when・not_when、situations[update]、W2 の表と条件を「約 120〜150 秒の間（約 30 秒の幅）」に直し、120 秒以内は前の版の窓が待って失敗する（今と同じ）と書いた

## R3 — overview と recovery の「落ちても 10 分以内に戻る」が限定を落としている
- 対象: impact.overview・impact.situations[recovery].can
- 種類: 言い切り
- 指摘: 同じ分析の `scope.preconditions` は、定期起動は「ログオンしている間だけ」「管理者の権限なしで登録できる見込み（確かめていない）」「last-seen.txt があるときだけ」（R4・S4）と限っている。さらに D2 の待ち（3 + 最長 60 秒）が 10 分に足される。overview は「落ちても 10 分以内に戻る」と無条件に言い、recovery.can の basis は `spec`。実際は、この版を一度起動してタスクが登録されるまで・ログオフ中・登録できなかったとき・既定でない置き場では戻らない。
- 直し方の案: 「（推奨の答えで、この版が動いた後、ログオン中に、タスクが登録できていれば）おおむね 10 分台で戻る」のように条件と「確かめていない」を残す。
- 処置: fixed: overview を「タスクが登録された後・ログオン中に落ちれば・登録できるかは未確認」に限り、situations[recovery].can も限定と待ちの時間を足して basis を derived にした

## R4 — IMP-02 の「手で起動するまで気づけない」は、手で起動しても戻らない点と、本人が自分で終わらせる道の検討が無い
- 対象: impact.findings[IMP-02].text / options・impact.rules[R2].legit
- 種類: 閉じ方
- 指摘: IMP-02 は「気づけない・再起動でしか直らない」という `high` の要素（11-20 の 11 日と同型）を持つが、`unknowns` が「固まる場面があるか確かめていない」で、medium にしてある。medium でよい根拠（頻度が未確認・記録を消さない側）は書かれているが、通知の「PC を再起動してから」は、窓が無くなった（Q1）ため見えない収集のプロセスをタスク マネージャで終わらせる道を本人に教えない、という Q1 の副作用が `lost` にも IMP-02 にも無い。定期起動が黙るので、固まりは本人から見えない。
- 直し方の案: IMP-02 の text に「窓が無いので固まりが見えない・終わらせる場所は通知で教えない」を足し、通知の文にプロセス名を入れる案を options に足す（または excludes の理由にする）。
- 処置: fixed: IMP-02 の harm.link に、窓が無いと固まりは手での起動の通知でしか見えず、通知はどのプロセスを終わらせるかを示さないことを足した

## R5 — Q1 の lost に、窓が無いことで失う「実行ファイルを消す・入れ替える」操作が無い
- 対象: impact.lost（3 つ目の周り）
- 種類: 新しい帰結
- 指摘: 3 つ目の lost は「実行ファイルを消すとタスクが残る」だけを書く。窓が無い収集のプロセスが動いている間は、実行ファイルを手で消す・置き換える（Windows は動いている exe を消せない）操作が、これまでの「窓を閉じる」から「stop を知る」に変わる。1 つ目の harm は「止めたいとき」にしか触れていない。tasks.md に stop 以外の止め方の案内（通知・窓の 1 行）の有無は確かめられず、`unknown` に出ていない。
- 直し方の案: 1 つ目の lost の harm.unknown に「動いたまま実行ファイルを消そうとしたとき」を足すか、起動の窓の 1 行に stop を案内する Scenario を足す。
- 処置: fixed: lost[0].after に、動いている実行ファイルを消す・置き換える前にも stop が要ることを足した

