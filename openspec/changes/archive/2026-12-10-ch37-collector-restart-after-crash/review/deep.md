# CH37 deep-review（深掘りの問いの独立検査）

対象: `openspec/changes/ch37-collector-restart-after-crash/deep-questions.json`（Q1・Q2。どちらも `kind: daily`、`loss` なし）と、
呼び出し元が示した C（問わない既定）C1〜C7:
C1 置き場ごとの名前付き mutex／C2 移行の間は同じ実行ファイル名のプロセスも見る／C3 起動直後は mutex を数秒待つ／
C4 断るとき、手での起動ならトーストを 1 回出し、定期起動なら黙る／C5 `last-seen.txt` と止まっていた期間の記録は変えない／
C6 正典の置く段の「150 秒より長く空ける」を改める／C7 更新の入れ替え（ST58）で断られる道も閉じる。

## 独立にやり直した手順の記録（問いの一覧を見る前）

- **手順 1（要件どうしの衝突）**: CH37 は `satisfies: []`。関わる正典と要件をコードから引いた。
  - distribution:3804-3810・3831-3835（置く段は 150 秒より長く空けて起こし直す）は、依頼の (a) と真っ向から食い違う → C6 が扱っている
  - desktop-collection:121（FR-82。requirements.md:291「意図的な停止（FR-34）に混ぜない」）は、PC では `clean_stop` で分けている（marker.rs:76-79、runtime.rs:620-640、ST07 design.md:146-147）。窓を無くす案（Q1）と食い違う → R2
  - desktop-collection:1176-1196（窓（コンソール）を持って起動したら設定を貼らせる。`ashiato-collector-windows.exe setup`）は、`windows_subsystem = "windows"` の案と食い違う → R4
  - NFR-12（requirements.md:76-78、autostart.rs:4-6「他のすべてのソースは手作業を要さない」）は Q2 の「作らない」側と食い違う → R1
  - distribution:767・804（正式版と開発版は同じ置き場でも両方動く）→ C1 が「置き場ごと」で扱っている。食い違いはない
- **手順 2（扉の幅）**: 該当なし（確かめた範囲: CH37.md の front matter に `satisfies` も `doors` も無い）。決定済みのものとして ST07 design D7（仮）を見つけた → R3
- **手順 3（新たな一方通行）**: 2 つの収集アプリが同じ未送信を書くと、`remove` が手元の一覧でファイル全体を書き直すため、片方が積んだ行が消える（outbox.rs:212-233。main.rs:143-144 のコメントもそう書いている）→ `discarded`。C1〜C3 は、これを防ぐ検査の置き換えにあたる → R6・R7。
  止まっている間の記録は作られない（incident §3「PC の窓 約 11.4 日ぶん 失われた」）→ `uncaptured`。Q1・Q2・R8 の両側に出てくる
- **手順 4（日常）**: 窓（Q1）、定期起動（Q2）、断ったときのトースト（C4）、ログオンのたびに出るかもしれない知らせ（R11）
- **手順 5（既存コード）**: 印の時刻で断る（main.rs:145-157）。止めるときに印を書き直す（runtime.rs:626）。更新の入れ替えは、止めた直後に新しい版を起こす（main.rs:300-311 → update_apply.rs:188-195）。生死を時刻で決めているところがもう 1 か所ある（update_apply.rs:318-329）→ R12・R14
- **手順 6（過去の取りこぼし）**: 当てはまるもの:「送らずに止める決定は、本人がどう知るかを兄弟にする」→ R9。「示すことを条件にした決定は、示せないときの向きを持つか」→ R11。「収集を止める側を P で選ぶ前に、前の Story の決定を grep する」→ R3（ST07 D7）。「更新・再起動の後に収集が再開しない」→ R6・R12
- **手順 7（族）**: 収集アプリが動いていない形を並べた: 窓を閉じた（Q1）／落ちた（Q2）／死んだプロセスの印で断られた（C1）／更新の入れ替えで断られた（C7）／**生きているが見回りが止まった（抜け → R8）**／**起動したが自分で終わった（抜け → R9）**。生死を時刻で決める箇所: main.rs の印（C1）／**update_apply.rs の生存印（抜け → R14）**／soak-install.sh の 150 秒（C6・R13）
- **手順 8（前提の確かさ）**: premises.md:3 は「loss のある決定はこの change に無い」と書いているが、R1・R2・R6・R7・R8 のとおり成り立たない。確かさ 1〜2 の P4・P5・P7・P8 は、`loss` を持つべき決定の土台になっている → R12

---
## R1. Q2 は失う側がある（「作らず CH35 に任せる」側では、止まっている間の記録が作られない）。`daily` でなく `loss: uncaptured` の問いにする
- 成果物: openspec/changes/ch37-collector-restart-after-crash/deep-questions.json
- 根拠: Q2 の `why`「止まっていた間の記録は後から作れないので、戻るまでの時間がそのまま欠けになる」（問い自身が失うものを名付けている）/ /home/yosis/research/ops/incident-2026-11-23.md §3「PC の窓（前景・離席）失われた（作られていない）約 11.4 日ぶん」/ docs/requirements.md:76-78（NFR-12「他のすべてのソースは手作業を要さない」）・crates/collector-windows/src/autostart.rs:4-6 / `upstream_misses.py report` の ST58 Q8（収集を「起こさない」側を失う側と数えた前例）
- kind: irreversible
- loss: uncaptured
- 提案: Q2 の選択肢「作らず CH35 の通知に任せる」に `loss: uncaptured`（通知を見て本人が起こすまでの記録）を書き、A として問う。手で起こし直すことが NFR-12 の「手作業を要さない」とぶつかることを、言い換えて `points` に 1 行足す。

- 処置: escalated —— 問いを直して本人に返した（spec の段が deep.md の「問いの検査の指摘の返し先」に書く）。Q2 を A（loss: uncaptured）にし、「作らず CH35 に任せる」に irreversible と harm を書いた。推奨は定期起動のまま

## R2. Q1 も両側に失う側がある。とくに推奨の「窓なし」では、わざと止めた期間を異常終了と分けて残せなくなる（FR-82 と食い違う）
- 成果物: openspec/changes/ch37-collector-restart-after-crash/deep-questions.json
- 根拠: openspec/specs/desktop-collection/spec.md:121（「利用者が意図して収集を停止した期間（FR-34）と区別できる形で残す」）・docs/requirements.md:291 / PC で分けているのは自分で止まったときの印 `clean-stop.txt`: crates/collector-windows/src/marker.rs:76-79、runtime.rs:620-640、openspec/changes/archive/2026-09-14-st07-active-window/design.md:146-147 / 今この印を書く口は、窓の Ctrl+C だけ（main.rs:269 の `ctrlc`、main.rs:315-319 の `rt.stop()`）。P5 のとおり、窓を閉じると強制終了なので印は書かれない / Q1 の `context`「わざと止める口はこの change で作らない…タスク マネージャーで終わらせる」（強制終了なので `clean_stop` は書かれない）/ Q1 の「最小化した窓を残す」の `cost`「閉じると止まる（11-20 と同じ形）」
- kind: conflict
- loss: uncaptured
- 提案: Q1 を A にする。「窓なし」の `loss` に「わざと止めた期間が、落ちた期間と同じ形で残る」を、「窓を残す」の `loss` に「閉じてから戻るまでの記録」を書く。別の手として、止める副命令を C に足す方法がある。更新の handoff と同じ道（main.rs:300-311、update_apply.rs:82-101 が `rt.stop()` で `clean_stop` を書く）を使えば安く作れる。足すなら「窓なし」の `loss` は外せる。`context` の「この change で作らない」は、AI が一人で決めずに問いか C のどちらかに置く。

- 処置: escalated —— 問いを直して本人に返した（spec の段が deep.md の「問いの検査の指摘の返し先」に書く）。Q1 を A（loss: uncaptured）にした。止める命令 stop（handoff と同じ道で正しく止めた印を残す）を C として足し、Q1 の context と note の (7) に書いた。これで「窓なし」側の loss は外れ、「窓を残す」側に irreversible と harm を書いた

## R3. Q1 の `context` に ST07 design D7（仮）が無い。D7 の既定はトレイ常駐で、反転条件「1 日以上気づけなかったらトレイを足す」に今回は当たる
- 成果物: openspec/changes/ch37-collector-restart-after-crash/deep-questions.json
- 根拠: openspec/changes/archive/2026-09-14-st07-active-window/design.md:128-148（「D7.（仮）ログオン時に自動起動し、トレイに常駐する」「トレイの常駐表示は ST07 では入れない」「**反転条件**: 止まっていることに 1 日以上気づけなかったと本人が言ったら、トレイを足す」）/ incident §1.2・§0（11 日気づけなかった）
- kind: premise
- 提案: Q1 の `context` に、D7 の既定と反転条件、それに今回が条件に当たることを書く。「通知領域にアイコンを出す」の `cost` は「作るものが大きくなる」だけでは足りない。前の決定の既定に戻る案であることを並べる。「窓なし」を選ぶ場合は、止まっていることに気づく手段が稼働状況の画面とログだけになることも `cost` に書く。

- 処置: fixed deep-questions.json — Q1 の context に ST07 D7（仮）の既定（通知領域に常駐）と反転条件に当たることを書き、3 つ目の案の gain に「ST07 で決めた既定に戻る」を足した

## R4. Q1 の「窓を出さない案でも設定の窓は出す」に前提が無い。`windows_subsystem = "windows"` にすると、同じ実行ファイルの setup と update の窓が開かない見込み
- 成果物: openspec/changes/ch37-collector-restart-after-crash/deep-questions.json（Q1 の `points[2]`・`why`）/ premises.md
- 根拠: setup と update の窓は、同じ実行ファイルを `CREATE_NEW_CONSOLE` で起こしている（crates/collector-windows/src/toast.rs:183-197）。サブシステムは実行ファイル全体に 1 つなので、窓なしの実行ファイルではこの窓が作られない見込み（Windows の「Creation of a Console」。走らせて確かめてはいない）/ 正典 desktop-collection/spec.md:1179・1194（「窓（コンソール）を持って起動する、か `ashiato-collector-windows.exe setup` を走らせる」）。cmd から窓なしの実行ファイルを走らせると、cmd は待たず、標準入出力も繋がらない / 窓を作る `AllocConsole` は unsafe（Cargo.toml:28 は `unsafe_code = "deny"`。例外は secret.rs:3 だけ）で、`windows` の機能を足す必要もある（crates/collector-windows/Cargo.toml:59）/ 実行ファイルを 2 つに分ける場合は、zip の中身（distribution/spec.md:757-759）と update_apply.rs:17-18 の名前が動く / premises.md に、この前提の行が無い
- kind: premise
- 提案: premises に「窓なしの版で、`setup` と `update` の窓が開くか」を足す（確かめ方: CI の Windows で起こす）。「窓なし」の `cost` に、窓の出し方（窓を作る呼び出しにするか、実行ファイルを分けるか）と、正典 desktop-collection「窓（コンソール）を持って起動する」の書き換えを足す。`why` の「閉じても止まらない形は、窓を持たないプロセスで動かすことと同じ」は言い過ぎで、コンソールのまま自動起動と定期起動だけ隠して起こす案が抜けている。この案なら setup・update に触れない。選択肢に足すか、採らない理由を書く。

- 処置: fixed deep-questions.json — 窓なしの案を「実行ファイルはコンソールのまま、収集を窓を持たないプロセスに移す」形に改め（why・points）、premises に P11 を足した。windows_subsystem は採らない

## R5. Q1 と Q2 は独立でない。窓を残す（Q1）と定期起動（Q2）を組むと、10 分ごとに窓が一瞬出る見込みで、Q2 の「何も出さずにすぐ終わる」が成り立たない
- 成果物: openspec/changes/ch37-collector-restart-after-crash/deep-questions.json（Q2 の `points[1]`）
- 根拠: 収集アプリはコンソールの実行ファイルで、自動起動の台本も `start "" /min` でしか窓を隠していない（autostart.rs:39、P6）。タスク スケジューラがコンソールの実行ファイルを起こすと、すぐ終わる起動でも窓が作られる見込み（確かめていない）
- kind: daily
- 提案: Q2 の `points[1]` を「Q1 で窓なしを選んだとき」の条件付きにするか、Q1 で窓を残す場合は隠して起こす必要がある、と 1 行書く。

- 処置: escalated —— 問いを直して本人に返した（spec の段が deep.md の「問いの検査の指摘の返し先」に書く）。定期起動が一瞬窓を出すかは未確認として Q2 の context に書き、premises に P12 を足した（下流が CI の Windows で確かめ、起こし方を design の（仮）で決める）

## R6. C2「同じ実行ファイル名のプロセスが居るかも見る」は、既定にすると更新を壊す。CH37 の版へ上がる最初の更新で、収集アプリが止まったまま残る
- 成果物: C2（問わない既定）/ openspec/changes/ch37-collector-restart-after-crash/deep-questions.json（C に回した前提）
- 根拠: 更新の窓は同じ実行ファイルを `update` で起こしたもので（toast.rs:191-197 の `current_exe()`）、Enter を待つ間ずっと残る（update_apply.rs:111-116）。新しい版も同じ名前 `ashiato-collector-windows.exe` を持つ（update_apply.rs:17・275-283）。そのため C2 は、更新の窓を「前の版が居る」と数えて断る。古い版の更新の窓は 60 秒後に戻しで前の版を起こす（update_apply.rs:189-195）が、前の版は印の検査で必ず断られる（停止のときの `touch` runtime.rs:626 から 60 秒 < 150 秒。main.rs:146-155）。結果として収集アプリは動かず、窓には「戻しました」と出る（update_apply.rs:196-199）。setup の窓（toast.rs:183-189）も同じ名前を持つ。C2 には「移行の間」がいつ終わるかの条件も無い
- kind: technical
- loss: uncaptured
- 提案: 名前で見る代わりに、起動直後の数秒で生存印 `update-alive.json` が進むかを見る。動いている収集アプリは毎回の見回り（1 秒ごと。main.rs:281、runtime.rs:50）でこれを書き、更新の窓と setup の窓は書かないので数えずに済む。これで C2 を置き換える。置き換えないなら、「確かでないときは断る（止まる＝uncaptured）か、起こす（2 つが書く＝discarded）か」は両側に失う側があるので、A として問う。

- 処置: escalated —— 問いを直して本人に返した（spec の段が deep.md の「問いの検査の指摘の返し先」に書く）。同じ実行ファイル名で見る案はやめ、生存印 update-alive.json が起動直後の数秒で進むかを見る形にした（note の (2)）

## R7. C1「置き場ごとの名前付き mutex」は、外れたときに記録が消える（discarded）のに、名前の作り方と効く範囲が決まっていない
- 成果物: C1（問わない既定）/ premises.md（P4・P9）
- 根拠: 2 つが同じ未送信を書くと記録が消える（outbox.rs:212-233、main.rs:143-144）/ 置き場の文字列から名前を作ると、同じフォルダでも書き方（大文字小文字・`/` と `\`・短い名前・ジャンクション）が違えば別の名前になる。置き場は環境変数・台本の行・既定の 3 か所から決まる（desktop-collection/spec.md:1245）/ 前置きの無い名前はセッションごとの名前空間に入るので、別のセッション（リモート デスクトップや、タスクの「ログオンしていなくても実行」）から同じ置き場で起こすと並んで動く。今の印のファイルの検査はセッションをまたいで効いている / `CreateMutexW` は unsafe で、`windows` に機能 `Win32_System_Threading` を足す必要がある（Cargo.toml:28・59）/ P4（確かさ 2）は「死ねば手放す」しか見ていない
- kind: technical
- loss: discarded
- 提案: C1 の書き方を決める。置き場の中のファイルに排他の鍵を掛ける方法（std の `File::try_lock`。手元の rustc は 1.99 で、安定済み）なら、unsafe も依存も要らず、置き場そのもので決まり、セッションもまたぐ。mutex にするなら、正規化した道と `Global\` を使うことを書く。試験に「書き方の違う同じ置き場を 2 つ起こし、片方が断られる」を置く。premises に足し、CI の Windows で走らせて確かさ 4 にする。Q2 のタスクを「ログオンしているときだけ」で登録することも、ここで決めておく。

- 処置: escalated —— 問いを直して本人に返した（spec の段が deep.md の「問いの検査の指摘の返し先」に書く）。名前付き mutex をやめ、置き場の中のファイルに std の File::try_lock で排他の鍵を掛ける形にした（note の (1)）。premises に P13 を足し、「書き方の違う同じ置き場を 2 つ起こすと片方が断られる」試験を spec の段で tasks に置く

## R8. 族の抜け: 生きているが見回りが止まっている場合。mutex は持たれたままなので、新しい起動も定期起動も断られ続ける
- 成果物: openspec/changes/ch37-collector-restart-after-crash/deep-questions.json（抜け）
- 根拠: 見回りが止まったことを外から見張る仕組みは無い（`grep -n "watchdog\|hang" crates/collector-windows/src/platform.rs` で 0 件。見回りは UI Automation を同期で呼ぶ: platform.rs:120-127）/ mutex で決めると、止まったプロセスでも生きている限り断る。今の印の検査なら 150 秒で起動できる（main.rs:146-155）が、その代わり、止まった側が戻ると 2 つが書く / Q2 の推奨の `gain`「10 分以内に戻る」は、この場合に成り立たない
- kind: irreversible
- loss: uncaptured
- 提案: 「mutex が取れないのに、生存印（`update-alive.json`・`last-seen.txt`）が N 秒進まないとき」の向きを問いに足す。断り続ける側は uncaptured、止まった方を終わらせて引き継ぐ側は終わらせる手段が要り、並べば discarded になる。少なくとも C4 の断るときの文を「動いています」と「動いているが止まっています」に分け、Q2 の `gain` にこの例外を書く。

- 処置: escalated —— 問いを直して本人に返した（spec の段が deep.md の「問いの検査の指摘の返し先」に書く）。鍵が取れず生存印も止まっているときは起こさずに「動いているが止まっています」と知らせる（記録を消す側を選ばない）を note の (2) に、定期起動でも戻らないことを Q2 の context に書いた

## R9. 族の抜け: 起動したが自分で終わる場合（除外の登録が壊れているなど）は、ログに残るだけで本人に見えない。窓なしでも定期起動でも黙ったまま
- 成果物: openspec/changes/ch37-collector-restart-after-crash/deep-questions.json（抜け）
- 根拠: crates/collector-windows/src/main.rs:189-190（除外の登録が壊れていたら止まる）・47-51（ログだけ）・159（`Zone::current()?`）・205-217（`Runtime::new(..)?`）/ `upstream_misses.py report`「送らずに止める決定を問うときは、止めたことを本人がどう知るかを同じ問いか兄弟の問いにする」/ 依頼の (b)「断るときは、本人に見える形で」
- kind: daily
- 提案: C4 と同じ族として、「起動に失敗して終わるときも、手で起動したならトーストを 1 回出す。定期起動のときは CH35 の知らせに任せる」を C に足すか、問いの `points` に挙げる。

- 処置: escalated —— 問いを直して本人に返した（spec の段が deep.md の「問いの検査の指摘の返し先」に書く）。手で起動して起動に失敗したときもトーストを 1 回出すことを note の (3) に書いた

## R10. Q2 の定期起動は、本人が知っている止め方を効かなくし、更新の後に古い場所を指したまま残り、今の PC には登録されない
- 成果物: openspec/changes/ch37-collector-restart-after-crash/deep-questions.json（Q2 の `context`・選択肢の `cost`）
- 根拠: (a) 自動起動の台本は本人に「消せば自動起動は止まる」と書いている（autostart.rs:32）。台本を選んだ理由も「利用者が中身を読んで消せる」（autostart.rs:8-12）。タスクを足すと、台本を消しても 10 分で戻る / (b) 更新は台本だけを新しい場所へ書き換え（update_apply.rs:190）、古い版の置き場を消す（update_apply.rs:385-410）。タスクが古い場所を指したままだと、定期起動は黙って失敗する / (c) `--install-autostart` は本人が手で走らせる（crates/collector-windows/README.md:48）。インストーラは収集アプリに触れない（`grep -n "ashiato-collector.cmd\|schtasks" crates/installer/src/*.rs` で 0 件）。Q2 の `context`「同じ口で登録する」のままだと、走らせ直すまで登録されず、今回の本人の PC には効かない
- kind: daily
- 提案: Q2 の「10 分ごと」の `cost` に (a) を、`context` に (c)（誰がいつ登録するか）を書く。(b) は C に「更新で台本を書き換えるときにタスクも書き換える」と足す。わざと止め続けたい場面のために、止める副命令（R2）が「次に手で起こすかログオンするまで定期起動しない」を兼ねる案があるので、選択肢か C に置く。

- 処置: escalated —— 問いを直して本人に返した（spec の段が deep.md の「問いの検査の指摘の返し先」に書く）。(a) は Q2 の推奨の cost に、(b)(c) は「起動のたびに今の実行ファイルの場所で登録し直す」として Q2 の context に書いた。stop の命令が次の手での起動かログオンまで定期起動を止めることを points に書いた

## R11. C4 は、自動起動の台本からの起動と手での起動を見分けられない。Q2 の推奨と組むと、ログオンのたびに「もう動いています」が出うる
- 成果物: C4（問わない既定）
- 根拠: 台本は引数なしで起こす（autostart.rs:39 `start "" /min "<exe>"`）ので、ダブルクリックと同じに見える。ログオンの直後にタスクと台本が並んで起こすと、負けた側は「手での起動」として知らせを出す / 台本に引数を足すと、正典 desktop-collection/spec.md:1233-1236 の Scenario「自動起動の台本は実行ファイルの場所だけを持つ」と、中身を一致で見る試験（autostart.rs:182-196）に触れる / トーストの差出人を登録できないと警告だけで終わる（main.rs:247-255）。断った知らせが出なければ、本人には 11-20 と同じに見える（`upstream_misses.py report`「示すことを条件にした決定は、示せないときの向きを持つか」）
- kind: daily
- 提案: C4 に「台本からの起動も黙る側に入れる（台本に印の引数を足し、正典の Scenario を改める）」と書く。トーストを出せないときの向き（窓があれば 1 行出す、ログに別の行を残す）も C4 に書く。

- 処置: escalated —— 問いを直して本人に返した（spec の段が deep.md の「問いの検査の指摘の返し先」に書く）。自動起動のスクリプトに印の引数を足し、自動起動と定期起動からは黙ることを note の (3) に書いた（正典 desktop-collection の Scenario「自動起動の台本は実行ファイルの場所だけを持つ」は spec の段で改める）。トーストを出せないときの向きは spec の段の design（仮）で決める

## R12. premises.md の冒頭と P3 が実際と合わない。loss のある決定が確かさ 1〜2 の前提に載っている
- 成果物: openspec/changes/ch37-collector-restart-after-crash/premises.md
- 根拠: premises.md:3「失われるもの（loss）のある決定は、この change に無い」は R1・R2・R6・R7・R8 と食い違う / Q2（R1 で loss あり）は P8（確かさ 1・知識）に載る。Q1（R2 で loss あり）は P5・P7（確かさ 2）と、R4 の書かれていない前提に載る。C1（R7 で discarded）は P4（確かさ 2）に載る / P3 の結果は「断られる道がある」「戻しで起こす前の版も…断られうる」と書くが、コードの時間を数えると必ず断られる: 停止のときの `touch`（runtime.rs:626）→ ack（main.rs:308-309）→ 新しい版を起こす（update_apply.rs:188）→ 60 秒待つ（update_apply.rs:19・189）→ 戻し（update_apply.rs:195）。どれも 150 秒（main.rs:149）より前に起きる。つまり、動いている収集アプリを ST58 で更新すると毎回止まったまま残る。CH37 の版へ上がる最初の更新は、この古い版の更新の窓が行う（R6）
- kind: premise
- 提案: premises.md:3 の 1 文を直す。P4・P8 と R4・R7 の前提は、CI の Windows で走らせて確かさ 4 にするまで、Q1・Q2・C1 の推奨は（仮）とする。P3 の結果を「必ず断られる（時間の勘定）」に直し、CH37 の版へ上がる最初の更新が古い版の更新の窓を通ることを C7 に書く。

- 処置: fixed premises.md — 冒頭の文を Q1・Q2 が loss を持つことに直し、loss は前提の真偽に依らないこと・推奨の側の前提は下流が CI の Windows で確かさ 4 にしてから進めることを書いた。P3 の結果を「時間を数えると必ず断られる」に直した

## R13. C6 の範囲に、置く段の台本の自己試験が入っていない。この試験は main.rs の式を grep して 150 秒を読んでいる
- 成果物: C6（問わない既定）
- 根拠: tools/release/soak-install.sh:815-823（`grep -oE 'TOUCH_INTERVAL_SEC \* [0-9]+ \+ [0-9]+' main.rs`。読めなければ「秒数を製品のコードから読めない」で落ちる）・16-20・261-271・885-887 / 正典 distribution/spec.md:3807-3810・3831-3835
- kind: technical
- 提案: C6 に「台本の 150 秒の定数・起こし直しの間の判定・自己試験の Scenario も一緒に改める」と書く（tasks に置く）。

- 処置: fixed deep-questions.json — note の (5) に置く段の改めを書いた。soak-install.sh の 150 秒の定数・判定・自己試験の grep も一緒に改めることは spec の段で tasks に置く

## R14. 族の抜け: 生死を時刻で決めているもう 1 か所。更新の窓は、落ちて 120 秒以内の収集アプリを「動いている」とみなす
- 成果物: C7（問わない既定）
- 根拠: crates/collector-windows/src/update_apply.rs:318-329（`collector_is_running` は `update-alive.json` が 120 秒以内なら動いているとする）→ handoff を書いて 60 秒待ち、「前の版が停止しない」で失敗する（update_apply.rs:176-184・285-295）。止まったまま残るわけではなく、本人がやり直せば通る
- kind: technical
- 提案: C7 に、ここも C1 の検査（鍵か mutex）で生死を見るのか、今のままにするのかを 1 行書く。
- 処置: fixed deep-questions.json — 更新の窓の collector_is_running も同じ鍵で生死を見ることを note の (6) に書いた
