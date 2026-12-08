# CH37 spec レビュー（先読み `spec --draft`。Q1・Q2 は答え待ちで推奨で書いた版）

## 機械の検査

```
$ openspec validate ch37-collector-restart-after-crash --strict
Change 'ch37-collector-restart-after-crash' is valid                         rc=0
$ python3 scripts/check_chain.py .
chain: OK (0 件 / 未回収 0 件 / warn 1 件)   ※ warn は FR-109（この change と無関係）  rc=0
$ python3 scripts/check_scenarios.py . ch37-collector-restart-after-crash
scenarios: FAIL (担保なし 31 件 / 名無しの確認待ち 0 件)                      rc=1
  ※ 31 件はすべてこの change の Scenario（desktop-collection 25・distribution 6）で、実装前なので印が無い。
    tasks.md の Global Constraints が 25 + 2（MODIFIED）+ 9 本を Task で名指ししている（突き合わせた）。指摘にしない
$ python3 scripts/review_triage.py . ch37-collector-restart-after-crash
triage: OK（指摘 14 件 / 仮決め 1 件 / 要件へ戻すもの 0 件）                 rc=0
$ python3 scripts/spec_overlap.py candidates . ch37-collector-restart-after-crash
[]                                                                          rc=0
$ python3 scripts/wording.py <change>/specs/*/spec.md <change>/design.md
20 件（大半は正典から写した「台本」「update の口」。新しく書いた箇所は R19）              rc=1
```

ツールチェーン: `rustc 1.99.0`（`File::try_lock` の 1.89 以上を満たす。指摘なし）。

---

## R1. 落ちた直後に更新すると、新しい版も、戻しで起こす前の版も D9 の 2 つ目の条件で断る。distribution の Scenario「落ちた直後に更新しても、止まるのを待って失敗しない」が design のままでは成り立たない
- 成果物: openspec/changes/ch37-collector-restart-after-crash/design.md（D6・D9）、specs/distribution/spec.md、specs/desktop-collection/spec.md
- 根拠:
  - `crates/collector-windows/src/update_apply.rs:173-176`: 更新の窓は `collector_was_running` を見た**後、その値に依らず** `remove_file(layout.alive_path())` で生存印を消す
  - 落ちた収集アプリは `clean-stop.txt` を書かず、`last-seen.txt` は 60 秒ごと（`marker.rs:17`）なので、落ちた直後は 150 秒より新しい
  - そのため新しい版（`--collect`）は、鍵が取れても「生存印が無い・印が 150 秒より新しい・正しく止めた印も無い」に当たって断る（desktop spec:11、design.md:108）。60 秒後に戻しで起こす前の版も同じ条件で断る見込み（印は最長でも 60+60 秒前）
  - design.md:111 の「止まった前の版は正しく止めた印を書くので当たらない」は、動いていた版を止めた場合しか見ていない
  - spec distribution:25-29 の Scenario（GIVEN 強制終了の直後）は、この道で「新しい版のプロセスが 1 つ動いている」にならない。窓には「戻しました」が出るのに、収集アプリはどれも動いていない（記録が作られない側の穴。Q2 が推奨なら最長 10 分＋150 秒で戻り、推奨でなければ次の手での起動まで戻らない）
  - 手での起動がこの条件に当たると、何も動いていないのに「収集アプリはもう動いています」の通知が出る（desktop spec:79 の文）。11-20 の事故と同じ形
  - 戻しの道（distribution spec:19-23）にも同じ穴がある。新しい版は `rt.start` の中で正しく止めた印を消す（`runtime.rs:452` の `take_clean_stop`。`main.rs` では `write_alive`（:273）より前）。
    生存印が消えたままの回は、戻しで起こす前の版にとって「生存印なし・印が新しい・正しく止めた印なし」になり、断る。
    更新の窓が生存印を消す（:175）のと、前の版が見回りの頭で書き直す（`main.rs:281`）のとは、どちらが先かで変わる
- kind: technical
- 処置: fixed D6 （D6・D9（更新の窓が生存印を消すのは止めるよう頼むときだけ・`--update` の起動は 2 つ目の条件を見ない）・distribution の更新の Requirement・desktop の Scenario「ロックを持つ版が落ちた後の生存印では断らない」・D3 の通知の文を分けた）
- 提案: (a) D6 と Task 7.1 に「生存印を消すのは `collector_was_running` のときだけ」を足す。ただし (a) だけでは戻しの道が塞がらないので、D9 の 2 つ目の条件を、生存印の書き手が ST58 より前の版だと分かるときだけに絞る方が確か（更新の窓から起こした `--collect` は 2 つ目の条件を見ない、でもよい）。
  (b) desktop の Requirement に「生存印が無く、印が新しく、正しく止めた印も無い置き場で、更新の窓から起こされた版が収集を始める」の Scenario を足す。
  (c) D9 で断るときの通知の文を「もう動いています」と分ける

## R2. 生存印は見回りの頭でしか書かず、見回り 1 回が送信で 10〜40 秒止まる。D9 の 1 つ目の条件（5 秒以内の生存印だけを見る）では、送信中の鍵を持たない前の版の横で新しい版が収集を始め、2 つが同時に書く
- 成果物: design.md（D2・D9）、specs/desktop-collection/spec.md の 1 つ目の Requirement
- 根拠:
  - 生存印を書くのは見回りの輪の頭だけ（`main.rs:273,281`）。その間に `rt.tick` が `maybe_send` → `send_at` を同期で呼ぶ（`runtime.rs:574,985-996`）。送信は接続 10 秒・要求 30 秒の時間切れを持つ（`sender.rs:349,352`）
  - 送り先に届かない間は、5 分ごと（`SEND_INTERVAL_SEC`）に生存印が 10 秒以上止まる
  - D9 の 1 つ目（design.md:107）は「生存印の時刻が 5 秒以内」のときだけ 3 秒見る。生存印が 6〜40 秒前なら見ずに 2 つ目の条件へ進み、生存印があるので 2 つ目にも当たらず、収集を始める。前の版は鍵を持たないので、2 つが同じ未送信を書く（`outbox.rs`。CH37.md:31 の壊してはいけないもの）
  - 当たる場面は、前の版の窓が戻した後に新しい版が登録した定期起動のタスク（D10）が 10 分ごとに起こすとき（design D6 の Risks）や、本人が新しい版を別のフォルダに展開して手で起こすときなど
  - 同じ止まりは D2 にも効く。鍵を持つこの change の版が送信中だと、3 秒のうちに生存印が進まず、30 秒待っても鍵は外れない。そのため動いているのに「応答していません。PC を再起動してから起動してください」と出す（desktop spec:80）
  - spec の Scenario「鍵を持たない前の版が動いていれば、収集を始めない」（desktop spec:52-56）は 1 秒ごとに書き進める相手しか置いておらず、この形を確かめない
- kind: technical
- 処置: fixed D9 （D9（1 つ目の条件を 120 秒にした）・desktop の Scenario「送信で見回りが止まっている収集アプリがいても…」）
- 提案: 生存印の `version`（今も持つ。`update_apply.rs` の `Alive`）で分ける。鍵を持つ版の生存印なら「鍵が空いている＝終わった」とすぐ始め、鍵を持たない版の生存印なら今の更新の窓と同じ 120 秒で「動いている」とみなす。
  D2 は待つ間も生存印の進みを見続け、進んだら `already_running` で断る。Scenario「生存印が 20 秒止まってから書き進める、鍵を持たない前の版がいる置き場では収集を始めない」を足す

## R3. 振る舞いを決める秒数（3 秒・5 秒・30 秒・起こした側の 15 秒・stop の 30 秒）が design にだけあり、spec は「数秒」「決まった時間」としか言わない
- 成果物: specs/desktop-collection/spec.md、design.md（D2・D7・D8・D9）
- 根拠:
  - desktop spec:7「起動直後の数秒」、:8「決まった時間まで待ち」、:43「決まった待ち時間」、:115「決まった時間のうちに止まらなければ」。D9 の「5 秒以内」（design.md:107）は spec に無い
  - D8 の起こした側の「最長 15 秒」（design.md:95）は desktop の Requirement に無い（distribution の置く段 :38 にだけある）
  - これらは起動の判定と応答の速さという、観測できる振る舞い。`openspec archive` は design を正典に写さないので、正典から落ちる。値を 0 秒や 10 分に変えても、どの Scenario も落ちない
- kind: technical
- 処置: fixed specs/desktop-collection/spec.md （desktop の 1 つ目の Requirement（3 秒・60 秒）・stop の Requirement（30 秒）・窓を持たない収集の Requirement（63 秒・5 秒））
- 提案: 1 つ目の Requirement の本文と Scenario（「応答していない…」「鍵の持ち主が待つ間に終われば…」）に 3 秒・30 秒・5 秒を書く。
  stop の Requirement に 30 秒、窓を持たない収集の Requirement に 15 秒を書く。試験の組み立てで縮める差し込みは、今の D14 のまま design に残す

## R4. 起こした側の待ち（D8: 15 秒）が、収集のプロセスの判定（D2: 3 + 30 秒）より短い。起こした側が先に終わったときの結果が決まっていない
- 成果物: design.md（D2・D3・D8）、specs/desktop-collection/spec.md の 2 つ目と 4 つ目の Requirement
- 根拠:
  - design.md:95「最長 15 秒待ち、結果を窓に 1 行出す」に対し、design.md:38 は「最長 30 秒待つ」で、その前に 3 秒見る
  - desktop spec:141「鍵を取って生存印を書くか、断って終わるまで待たせ」は、15 秒で打ち切る場合を書いていない
  - 「応答していない」の判定は 33 秒後に、窓を持たない収集のプロセスで決まる。その時には起こした窓はもう無いので、desktop spec:83「通知を出せない…起動した窓があればそこに 1 行」が成り立たない
  - Task 2.1 の Linux の試験（tasks.md:53）は、知らせを組む関数だけを見る。起こした側と収集のプロセスのどちらが知らせを出すか、どう結果を受け渡すかは試験されない
  - 置く段の 15 秒（distribution spec:38、design D5）も、この待ちの長さを当てにしている
- kind: technical
- 処置: fixed D8 （D8（起こした側は最長 70 秒待ち、5 秒で「確かめています」・結果は `launch-result-<番号>.json`）・Scenario「起動した側は、窓を持たないプロセスの断った理由を窓に出す」）
- 提案: 起こした側の待ちを、D2 の最長の判定（3 + 30 秒）より長くする。または起こした側が 15 秒で打ち切ったときの窓の 1 行（例:「確かめ中です。結果は通知で出します」）を spec に足す。
  断った理由・起動できなかった種別を、収集のプロセスから起こした側へどう返すか（終了コードなど）を design に書き、その受け渡しを Task 8 の実行時試験で確かめる

## R5. 「一度も収集していない置き場では、定期起動は何もしない」の「新しいファイルを作らず」は、今の起動の順では実行ファイルで成り立たない。D11 の「ログに 1 行」とも食い違う
- 成果物: specs/desktop-collection/spec.md:194-198、design.md:129、tasks.md:42
- 根拠:
  - `main.rs:16-17` は、どの副命令より前に `Config::from_launch` と `init_logging` を呼ぶ
  - `from_launch` は置き場を `create_dir_all` し（`config.rs:165`）、`settings.json` に新しく作った端末の識別子を書く（`config.rs:188-207`）
  - `init_logging` は `collector.log` を作る（`main.rs` の `init_logging`）
  - D11 自身も「何も出さずに終わる（ログに 1 行）」と書いている（design.md:129）
  - D11 の守るもの（provisional D11 keeps「別の置き場と新しい端末の識別子で 2 つ目を作らない」）は、端末の識別子を書く前に判定しないと成り立たない
  - Task 1.1 の試験は判定の関数の前後でファイルの一覧を比べるだけで（tasks.md:42）、入口の順は見ない
- kind: technical
- 処置: fixed D11 （D11（`--scheduled` の判定を `from_launch`・`init_logging` の前に置き、置き場を決める読みの関数を分ける）・定期起動の Requirement の本文・tasks 6.1）
- 提案: `--scheduled` の判定（`last-seen.txt` の有無・`stopped-by-user.txt`・鍵）を `from_launch` と `init_logging` より前に置くことを、design D11 と Task 5/6 に書く（置き場を決める処理は、書き込みを伴わない形に分ける）。
  ログの 1 行をどこに書くかを決め、Scenario の THEN に合わせる。この Scenario を実行ファイルで確かめる試験を Task 8 に足す

## R6. 止まらなかった `stop` の頼み（`stop-request.json`）が残ると、次に起動した収集アプリが最初の見回りで止まる。誰が消すかが決まっていない
- 成果物: design.md:85-90（D7）、specs/desktop-collection/spec.md:114-115
- 根拠:
  - D7 は `stop` が `stop-request.json` を書いて 30 秒待ち、来なければ「止まりませんでした」で終わるとだけ書く。頼みを消す手順が無い
  - 同じ形の `take_handoff`（`update_apply.rs:82-94`）は、書かれた時刻や相手を見ずに、あれば受けて止まる
  - 固まった収集アプリを `stop` で止められず、本人が PC を再起動するとどうなるか（desktop spec:80 の通知が勧める手順）:
    1. 次のログオンで起きた収集アプリは「収集を始めました」を出した直後に止まる
    2. 正しく止めた印を書くので、その期間は「意図して止めた」と記録される
    3. `stopped-by-user.txt` は無いので、Q2 が推奨なら 10 分後に戻り、推奨でなければ次の手での起動まで止まったまま（記録が作られない側）
- kind: technical
- 処置: fixed D7 （D7（頼みに時刻を持たせ、収集を始める前の頼みは消す・30 秒で返らなければ消す）・stop の Requirement と Scenario「止まらなかった stop の後に起動した収集アプリは止まらない」）
- 提案: `stop` が待ち切れずに終わるときは頼みを消す。また、収集のプロセスは自分が起動する前に書かれた頼みを捨てる（頼みに時刻を持たせる）。どちらかを D7 と stop の Requirement に書き、Scenario「止まらなかった stop の後に起動した収集アプリは止まらない」を足す

## R7. 動いていないときの `stop` は何も書かないので、落ちた後に本人が「止めておきたい」と `stop` を走らせても、10 分後に定期起動から収集が始まる
- 成果物: specs/desktop-collection/spec.md:132-136・163-165、design.md:87
- 根拠:
  - design.md:87「鍵が取れる（動いていない）なら『動いていません』と出して何も書かない」
  - desktop spec:163 の定期起動は、`stopped-by-user.txt` が無ければ「`last-seen.txt` がある・鍵が取れる」で収集を始める
  - 窓を持たない収集（Q1 の推奨）では、本人は収集アプリが落ちたかどうかを見て知れない。「止めたつもりで、止まっていない」が起きる
  - 収集の止め方の意図（C7「次に手で起動するか自動起動で起動するまで定期起動しない」、deep.md:91）を、動いていない場合だけ守らない
- kind: daily
- 処置: fixed D7 仮（【Q2】動いていないときも `stopped-by-user.txt` を書き、窓の文を「動いていません。次に手で起動するまで、定期起動からは起こしません」にする。反転条件: 本人が「動いていないときの stop は何もしない方がよい」と言ったら）
- 提案: 動いていないときも `stopped-by-user.txt` を書き、窓に「動いていません。次に起動するまで自動では起こしません」と出す。Scenario「動いていないときの stop は何もしない」の THEN をそれに合わせる。
  どちらにするかは本人の使い方に依るので、確認バッチで聞くか、Q2 の答えと一緒に返す

## R8. 更新の窓が起こす `--collect` の収集のプロセスの「起動の種類」が決まっていない。通知を出すか、`stopped-by-user.txt` を消すかが読めない
- 成果物: design.md:53・78（D3・D6）、specs/distribution/spec.md:6-7、specs/desktop-collection/spec.md:165
- 根拠:
  - D3 の表は、収集のプロセスを「`--collect` と、起こした側の種類」「起こした側の種類に従う」とする（design.md:53）
  - D6 と distribution spec:6-7 は、更新の窓が `--collect` だけを付けて起こすとし、種類を渡さない
  - desktop spec:165 は、`stopped-by-user.txt` を消すのを手での起動と自動起動のスクリプトからの起動に限る。そのため `stop` → `update` の後は、印が残ったまま収集する。その後に落ちると、定期起動からは戻らない（記録が作られない側）
- kind: technical
- 処置: fixed D3 の表（更新の窓は `--collect --update`・通知しない・印を消す）・定期起動の Requirement と Scenario「stop の後に更新で入れ替えると、「わざと止めた」印が消える」
- 提案: 更新の窓から起こす収集のプロセスの種類（例: 手での起動と同じ扱いにし、印を消す・断れば窓に出す）を D3・D6 と distribution の Requirement に書き、Scenario を 1 本足す

## R9. Q1・Q2 に依る部分の分け方が、proposal の申告どおりになっていない。答えが推奨と違うと、「答えに依らない」とした Requirement・Task も書き直しになる
- 成果物: proposal.md:3-5・23-38、tasks.md:20、docs/changes/CH37.md:44-52
- 根拠:
  - **Q1 に依るのに「依らない」側にあるもの**:
    - distribution ADDED の更新の Requirement が `--collect`（窓を持たない収集のプロセス。D8）で起こすと定めている（distribution spec:6-7）
    - 置く段の Requirement の「起こした側のプロセスが終わるまで（最長 15 秒）」と Scenario「起こした側のプロセスから収集のプロセスへ番号が移るのは…」（distribution spec:38・57-61）も同じ。仮の台帳は D5 を `rests_on: D8` としている
    - Task 7.1（`--collect` を足す）・Task 7.2（15 秒の読み）
  - **Q2 に依るのに「依らない」側にあるもの**:
    - 2 つ目の Requirement が起動の種類に `--scheduled` を含む（desktop spec:78）。Scenario「自動起動と定期起動から断るときは…」（:94-98）も同じ
    - Task 1.1 の「何もしない（定期起動）」と Scenario「一度も収集していない置き場では…」（tasks.md:35・42）
    - Task 4.1 の `stopped-by-user.txt`（tasks.md:68-69）
    - 置く段の Scenario「定期起動からすぐ終わるプロセスが…」（distribution spec:63-67）
  - CH37.md の完了の判定 1（「定期起動からは出ない」）と 8（タスクの登録・「10 分以上起きず」）には【Q2 が推奨のとき】の印が無い
  - 窓を持たない収集の Requirement は、起こし直す起動を「手で、または自動起動のスクリプトから」とし（desktop spec:140）、`--scheduled` を含めない。design D8（design.md:94・99）は `--scheduled` も起こした側を通すとしていて、食い違う
- kind: technical
- 処置: fixed design.md （design.md（「答えに依る部分」の表）・proposal の冒頭・tasks の【Q1】【Q2】の印・docs/changes/CH37.md の完了の判定）
- 提案: proposal の「Q1 に依るもの／Q2 に依るもの」に上の Requirement・Scenario・Task を移すか、【Q1】【Q2】の印を付ける。
  `--scheduled` を含む文は Q2 の Requirement へ寄せ、2 つ目の Requirement は「手での起動か、それ以外か」の 2 つで書く。desktop spec:140 と D8 を揃える

## R10. 置く段は配る形の収集アプリを `--config-from-env` なしで起こすので、CI の runner に本物のタスク `ashiato-collector` を登録する。CH37.md の壊してはいけないもの・tasks の Global Constraints と食い違う
- 成果物: specs/desktop-collection/spec.md:166、specs/distribution/spec.md:33-38、docs/changes/CH37.md:40、tasks.md:28
- 根拠:
  - CH37.md:40「試験と CI は本物のタスク `ashiato-collector`・`ashiato-collector-dev` を登録しない」、tasks.md:28 も同じ
  - spec が登録しないとするのは `--config-from-env` と試験の組み立てだけ（desktop spec:166）
  - 置く段は「配る形の PC の収集アプリの zip を、送り先を設定せず…起こし」（distribution spec:33）。試験の組み立てでもなく、印も付けない。収集を始めた時点で D10 が本物の名前で登録する
  - design D5（design.md:71）は「D10 の定期起動ですぐ終わるプロセス」が置く段の読みに混ざることを前提にしている。それでも台本（`tools/release/soak-install.sh`）には、タスクを消す手順も、登録を許すという断りも無い
- kind: technical
- 処置: fixed D5 （D5（置き終わりに `schtasks /Delete` でタスクを消す）・distribution の置く段の Requirement・tasks 7.2）
- 提案: どちらかに揃える。(a) 置く段は CI の使い捨ての runner なので、登録してよいと CH37.md と Global Constraints を改め、置く段の終わりに `schtasks /Delete` を足す。
  (b) 置く段でも登録させない印を設ける。(a) なら、登録の成否が置く段の「同じ誤りの行」に当たらないことも Scenario で確かめる

## R11. Task 7.1 の「`tests/st58_pc_update.rs` の既存の試験が通る」は、`collector_is_running` を鍵に替えると成り立たない
- 成果物: tasks.md:95-97
- 根拠:
  - `st58_pc_update.rs:309-320` と `:414-425` は、鍵を持たずに `write_alive` で「動いている」を作り、別の thread で `take_handoff` を待ち、200 回（約 1 秒）受けなければ `panic!("handoff was not received")` する
  - D6（design.md:77）で生死を鍵で決めると、`collector_is_running` は偽になる。止める頼み（`update_apply.rs:176-183`）は書かれず、この 2 本は落ちる
- kind: technical
- 処置: fixed 7.1 （tasks 7.1（既存の 2 本の動いている収集アプリの代わりにロックを持たせる））
- 提案: Task 7.1 に「既存の 2 本（`st58_pc_update_runs_against_loopback_with_a_real_staged_program`・`st58_pc_update_replaces_twice_and_keeps_only_the_two_latest_versions`）の、動いている収集アプリの代わりに鍵を持たせる（印は消さない）」を足す。
  鍵を持つ相手がいるときだけ止める頼みを書くことを確かめる 1 本も足す

## R12. 更新の 3 本の Scenario（版 `0.4.0` → `0.5.0`、戻し）を、Windows の実行時試験で作る手段が tasks に無い。「生存印の版は `0.5.0`」を観測できない
- 成果物: tasks.md:119-120（Task 8.1）、specs/distribution/spec.md:13-29
- 根拠:
  - Task 8.1 は「ST58 の `st58_update_*` と同じ受け手と差し込みを使う」とする。しかし `runtime_windows.rs` の `st58_update_*`（:51-146）は関数を呼ぶ試験で、受け手も 2 つの版の実行ファイルも持たない
  - 受け手を持つ `st58_pc_update.rs` は、配布物の中身が `#!/bin/sh` の台本で、Linux でしか動かない（:265-272）
  - 試験の組み立ての版は `build.rs:30` が `ASHIATO_VERSION` に 1 つ焼き込む。同じ組み立てを `0.4.0` と `0.5.0` として動かす差し込みは、D14 にも無い
  - 「版 `0.5.0` の収集アプリのプロセスが 1 つ」「生存印の版は `0.4.0`」（distribution spec:17・23）は、どちらの版が動いているかを区別できないと真偽が決まらない
- kind: technical
- 処置: fixed D14 （D14（`ASHIATO_COLLECTOR_TEST_VERSION`）・tasks 7.1・8.1）
- 提案: 試験の組み立てでだけ版を差し替える差し込み（例: `ASHIATO_COLLECTOR_TEST_VERSION`）を D14 と `check-artifacts.sh` の一覧に足し、Task 8.1 で同じ実行ファイルを 2 つの版として zip に詰める手順を書く。
  または Scenario の THEN を、版でなく実行ファイルの置き場（`versions/0.5.0/…`）で観測する形に改める

## R13. 定期起動の Scenario は、観測するものが書かれていない（「管理者の権限を求めない」・窓）。D12 の切り替え先（`conhost.exe --headless`）は Scenario と固定した引数の両方と食い違い、切り替える Task も無い
- 成果物: specs/desktop-collection/spec.md:161-174、design.md:135-140（D12）、tasks.md:85-90・117
- 根拠:
  - THEN「管理者の権限を求めない」（:174）は、何を読めば真偽が決まるかが無い。Task 8.1 は「管理者でない利用者で `schtasks /Query /XML` を読む」とする（tasks.md:117）が、管理者でない利用者を作る手順はどの Task にも無い。P8（管理者なしで登録できる）が確かさ 1 のまま残る
  - Requirement の本文は「通知も窓も出さずに終わる」（:163）だが、どの Scenario の THEN にも窓が無い。Task 8.1 は窓が作られるかを見るとする（tasks.md:117）が、見た結果で落ちる Scenario が無い
  - D12 で `/TR` を `conhost.exe --headless "<exe>" --scheduled` に替えると、THEN「今の実行ファイルを引数 `--scheduled` で起こす設定」（:174）も、試験 `ch37_schedule_arguments_are_pinned`（tasks.md:89）も合わなくなる。替える作業はどの Task にも無い（Task 8 は見るだけ）
- kind: technical
- 処置: fixed D12 （定期起動の Scenario の THEN を `Principal` の `LogonType`・`RunLevel` で書いた・D12 と tasks 6.2（窓が作られるかを Task 8 で見て、作られれば `conhost.exe --headless` に替え、固定の引数を合わせる。それでも出れば人間に返す））
- 提案: THEN を XML の要素で書く（`Principal` の `LogonType` が `InteractiveToken`、`RunLevel` が `LeastPrivilege`、`Actions` の `Command`/`Arguments`）。
  定期起動の Scenario に「コンソールの窓が作られない」を足す。D12 で替えた場合の THEN と固定の引数をどう直すかを design に書くか、窓が出たら上流へ返すと Task 8.1 に書く

## R14. Requirement の本文だけが言い、どの Scenario も確かめないことがある
- 成果物: specs/desktop-collection/spec.md
- 根拠:
  - :12「動いている収集アプリは今どおり 1 分ごとに印を書き直すので、鍵を持たない前の版が後から起動しても今どおり断られる」。CH37.md:32 の壊してはいけないもの（逆向きの二重起動）は、これだけで守られる
    - 1 分ごとに書き直すことを固定する Scenario は、この change にも正典 desktop にも無い（正典を `1 分ごと|150 秒` で grep して 0 件）
    - 書き直しの間を製品の定数（`TOUCH_INTERVAL_SEC`）に結ぶ機械の検査は、置く段の自己試験の grep（`soak-install.sh:815-823`）だけだった。Task 7.2 がそれを外すので、:11-12 の 150 秒の前提を見る検査が無くなる
  - :84 通知と窓の文に私的な内容を入れない
  - :143 `setup` と `update` の窓は今どおり開く（CH37.md:47 の完了の判定 4 にもある）
  - :162 タスクを登録できなくても収集を止めない（ログに 1 行）
  - :163 定期起動から「窓も出さず」（R13）
- kind: technical
- 処置: fixed specs/desktop-collection/spec.md （desktop の Scenario「動いている収集アプリは、止まっていた期間の印を今どおり書き直す」・「窓を持たないプロセスが収集している間も、setup の窓は開く」）
- 提案: 少なくとも :12 と :143 に Scenario を足す。:12 の例は「この change の版が動いている置き場の `last-seen.txt` は 70 秒のうちに書き直され、150 秒より新しい」。:143 の例は「窓を持たない収集が動いている間に `setup` を走らせると、設定の文字列を貼らせる窓が出る」。
  :84・:162 は Task 2・6 の試験に THEN を 1 つずつ足せば済む

## R15. Task 5.1 は、何も実装しなくても検証が通る
- 成果物: tasks.md:76-81
- 根拠: Task 5.1 の検証は、既存の `cargo test -p ashiato-collector-windows`・clippy・`tools/check-no-time-server.sh` の 3 つだけで、新しい試験も本数の下限も無い（tasks.md:81）。D8 の Scenario 2 本は Task 8（CI）にあるが、Task 5 の完了の条件にはなっていない
- kind: technical
- 処置: fixed D8 （D8（起こした側の判定を純粋な関数にする）・tasks 5.1（`ch37_launcher` の試験 4 本以上を `-- --list` で見る））
- 提案: 起こした側の判定（`--collect` の有無と起動の種類から「起こす／設定を受け取る／何もしない」を返す関数）を純粋な関数にして、Linux の試験を 2 本以上足し、`-- --list` の本数で見る。
  または Task 5.1 の終了の条件に「PR の CI の `collector-windows-runtime` が緑」を書く

## R16. この change の版へ上がる最初の更新は前の版の窓が行うので、自動起動のスクリプトに `--autostart` が付かない。ログオンの起動が「手での起動」として扱われる
- 成果物: specs/desktop-collection/spec.md:78・250-251、design.md:57・80、tasks.md:135-136
- 根拠:
  - 更新が通ると、更新の窓は自分の版のコードでスクリプトを書き直す（`update_apply.rs:190` → `autostart.rs:30-40` の `startup_script`）
  - 前の版の窓は `--autostart` を書かない。この change の版がスクリプトを書き直すのは `setup` か次の更新のときだけ
  - それまでのログオンの起動は引数なしで、desktop spec:78 の「手での起動」になる。断れば通知が出る（D3 の目的と逆）
  - design D6 の Risks（design.md:80-81）と Task 10.1 は、この点に触れていない
- kind: technical
- 処置: fixed D3 （D3（収集を始めたとき、台本に `--autostart` が無ければ書き直す）・Scenario「前の版が書いた自動起動の台本は…書き直される」・tasks 3.1・10.1）
- 提案: 収集を始めたとき、自分の系統のスクリプトに `--autostart` が無ければ書き直す（D3 に足す）。または Risks に書き、Task 10.1 の確かめに「スクリプトの起動の行に `--autostart` があるか」を足す

## R17. 定期起動のタスクの実行時間の上限・子のプロセスの扱いが、前提に無い（Q1 が推奨でないときに効く）
- 成果物: premises.md、design.md:101・118（D8 の反転条件・D10）
- 根拠:
  - D10 の命令（design.md:118）は `/SC MINUTE /MO 10 /TN /TR` だけで、タスクの設定（実行時間の上限・同時に走らせる数）を決めていない
  - D8 の反転条件（Q1 が「窓を残す」）では、定期起動が起こしたタスクのプロセスそのものが収集を続ける（design.md:101）
  - `schtasks /Create` で作るタスクには既定で実行時間の上限（3 日）が付く、というのが知識（確かめていない）。当たれば、定期起動から戻った収集アプリが 3 日で終わらされる
  - D8 の推奨の形でも、窓を持たない子のプロセスがタスクの終わりに巻き込まれないかが、premises の P8・P12 に無い
- kind: premise
- 処置: escalated —— premise は人間に返すもの（merge gate 2026-12-08）。deep.md の第 2 回 Q3（R17）として本人に問う（`deep-questions-r2.json`・`docs/briefs/CH37-deep-r2.html`）。2026-12-08 の本人の答え（推奨と同じ: 確かめて、外れたら定期起動のプロセスが自分で収集する形に替える）を spec --answers Q3 で写した: desktop-collection の Scenario「定期起動のタスクから戻した収集は、タスクが終わった後も動き続ける」と Requirement の 1 文、design D10（仮）の反転条件、premises.md P14 の確かめ方、tasks 6.3・8.1
- 提案: premises に「定期起動のタスクの実行時間の上限と、起こした子のプロセスがタスクの終わりで終わらされるか」を足し、Task 8.1 で `schtasks /Query /XML` の `ExecutionTimeLimit` を読んで確かめる。
  上限が付くなら `/XML` で `PT0S` にするか、Q1 の反転条件の側に書く

## R18. 置く段の Requirement を REMOVED + ADDED で置き換えたので、CH22 の本人の決定（2026-11-21 の深掘り第 1 回 Q1）の記録が正典から落ちる
- 成果物: specs/distribution/spec.md:41-43
- 根拠:
  - 正典の導出元（正典 distribution:3814-3817）は「深掘り第 1 回 Q1（2026-11-21 本人の決定で変更: 設定せずに置いたまま、5 分のあいだ落ちず・止まらず…外への問い合わせが 0 件）」と CH22 の premises・design D7 を持つ
  - ADDED の導出元は「CH22（もとの Requirement）・CH37」だけになる。archive の後は、もとの Requirement が REMOVED で消える
- kind: technical
- 処置: fixed specs/distribution/spec.md （specs/distribution/spec.md（ADDED の導出元に CH22 の本人の決定の 1 文を残した））
- 提案: ADDED の導出元に、CH22 の本人の決定の 1 文（設定せずに置く・5 分・問い合わせ 0 件）をそのまま残す。または RENAMED + MODIFIED にして、導出元を引き継ぐ

## R19. 文: ファイルのロックを「鍵」と呼び、distribution では署名の鍵と同じ語になる。design に「道」（パス）がある
- 成果物: specs/distribution/spec.md:5-8・85、specs/desktop-collection/spec.md の 1 つ目の Requirement、design.md:29・123
- 根拠:
  - distribution の正典では「鍵」は APK の署名の鍵（正典 distribution:566・582-585・5118・5290）。CH37 は同じ capability で `collector.lock` の排他のロックを「置き場の鍵」と呼ぶ（distribution spec:5-8）
  - design.md:29「置き場の道を正規化」、:123「固定の道」は、ファイルのパスの言い換え（`wording.py` が拾った）
  - 「自動起動の台本」（MODIFIED。正典の語）と「自動起動のスクリプト」（ADDED）が、同じものを 2 つの名前で呼ぶ
  - 正典から写した Requirement・Scenario の名前と、正典の「`update` の口」「台本」は指摘しない
- kind: technical
- 処置: fixed proposal.md （specs・design・proposal・deep.md・docs/changes/CH37.md・premises.md（「鍵」を「ロック」に、design の「道」を「仕組み」に））
- 提案: 「鍵」を「ロック（`collector.lock` の排他ロック）」に、「道」を「パス」に改める。ADDED の「自動起動のスクリプト」は MODIFIED の語（台本）と揃えるか、両方を「スクリプト」に揃える

## R20. Scenario「書き方の違う同じ置き場で起動しても…」が本人の実際の置き場を名指しする。本人の Windows の clone で試験を走らせると、動いている収集アプリの置き場に触れる
- 成果物: specs/desktop-collection/spec.md:34-38、tasks.md:112
- 根拠:
  - GIVEN が `C:\Users\<名>\AppData\Local\ashiato\collector`（既定の置き場。`config.rs` の `LOCALAPPDATA\ashiato/collector`）と、その書き換え
  - CH37.md:40 は、本人の手元の clone で実行時試験を走らせても本人の PC に残さないことを求める
  - この Scenario のとおりに書くと、試験が本人の置き場で 2 つ目を起こす（断られるか、置き場に書く）
- kind: technical
- 処置: fixed specs/desktop-collection/spec.md （desktop の Scenario「書き方の違う同じ置き場で起動しても…」（使い捨ての置き場 `<T>`））
- 提案: GIVEN を「使い捨ての置き場 `<T>` と、`<T>` の大文字小文字と区切りを変えた書き方」に改める

## R21. proposal の「走っている change との重なり」が実際と合わない（ch32 が抜けている。ch21・ch32 は `.github/workflows/ci.yml` を触る）
- 成果物: proposal.md:64-66
- 根拠:
  - proposal は ch21 を「この change の触るファイルに触れない」とする。ch21 の tasks 11.1 は `ci.yml` の `rust` の job に 3 行足す（`origin/main:openspec/changes/ch21-trial-use-before-verify/tasks.md:265`）
  - `ch32-keep-main-ci-runs`（distribution に ADDED 1。`ci.yml` の `concurrency`）は proposal に挙がっていない（`origin/main:openspec/changes/ch32-keep-main-ci-runs/proposal.md:16-18`）
  - CH37 の Task 8.1 は `ci.yml` の `collector-windows-runtime` の本数の下限を変える（tasks.md:121）
  - 位置は 3 つとも別で、Requirement も重ならない（観点 7）。後から入る側の rebase で済む
- kind: technical
- 処置: fixed proposal.md （proposal.md（重なりに ch32 を足し、ci.yml の位置が別であることを書いた））
- 提案: proposal の重なりの段に ch32 を足し、ch21・ch32 とは `ci.yml` の別の位置を触ることを書く

---

観点 1: R1・R3 のほかは該当なし。確かめた範囲は 3 つ:
- C1〜C7 が spec に写っているか: C1 → desktop :5、C2 → :7-9、C3 → :78-84・:250-251、C4 → :12、C5 → distribution の置く段、C6 → distribution の更新、C7 → stop の Requirement・:165
- Q1・Q2 の推奨: Q1 は窓を持たない収集の Requirement、Q2 の「10 分」は :161・:174 にある
- 要件へ戻すものが 0 件であること

なお、C2 の知らせの文「動いているが止まっています」（deep.md:86）は、spec では「収集アプリが応答していません。PC を再起動してから起動してください」（desktop :80）になっている。意味は同じなので指摘にしない（R2 の誤判定と併せて文を見直すとよい）。

観点 5（change）: 完了の判定は書かれていて、deep の決定・specs と合う（Q 依存の印の抜けは R9）。壊してはいけないもののうち、逆向きの二重起動は Scenario が無く（R14）、本物のタスクを登録しないことは置く段と食い違う（R10）。
依頼（逐語）の (a)〜(d) と試験の 2 点は、desktop の 5 つの ADDED と Task 8 に写っている。依頼を越える stop・更新の直しは C6・C7 に決定がある。

観点 1 の補足（D1〜D14 の写り先）:
- D1・D2・D4・D9 は desktop の 1 つ目の Requirement、D3 は 2 つ目と MODIFIED（資格情報）、D7 は stop の Requirement
- D8 は窓を持たない収集の Requirement と MODIFIED（設定）、D10・D11・D13 は定期起動の Requirement
- D5 は distribution の置く段、D6 は distribution の更新に写っている
- 秒数の抜けは R3、D12 の抜けは R13。D14 は試験の差し込みなので Scenario は要らない

観点 3 の補足（正典との一致。確かめた範囲）:
- MODIFIED「…黒い窓で設定の文字列を受け取る」: 正典（desktop:1176-1211）との差は 2 つだけ。「待つのは別の流れ」を「待つのは起動した窓のプロセスで…」に替えたことと、「窓を閉じても、収集を止めない」の 1 行。Scenario 5 本は一字一句同じ
- MODIFIED「PC の資格情報は…」: 正典（desktop:1213-1241）との差は、本文の 2 行への `--autostart` の追記と、Scenario 2 本の THEN への追記だけ
- REMOVED の名前は正典 distribution:3804 と一字一句同じ
- ST54 の「正式版と同じ置き場を渡しても、開発版と正式版は両方起動する」（正典 distribution:800-804。二重起動の印が `<置き場>` と `<置き場>/dev` に 1 つずつ）は `last-seen.txt` を変えないので今も成り立つ。CH37 の鍵の Scenario と食い違わない
- ST58 の「新しい版を起こす子のプロセスを…決まった 1 つの形だけにする」は `--collect` を足すだけで、子のプロセスの形は変わらない（D6）
- `schtasks` の形を足すことは ST58 の Scenario「時刻サーバの検査は…ほかの子のプロセスを許さない」の THEN（名前を引数に取る形と `w32tm /resync` を落とす）と食い違わない
- spec に関数名・crate 名は無い（置き場のファイル名・引数・ログの種別は観測できるものとして扱った）

観点 4 の補足（tasks の検証コマンドが実在の形で走るか）:
- `scripts/quiet-run`・`tools/release/check-artifacts.sh`・`tools/check-no-time-server.sh` は在る。`rustup target list --installed` に `x86_64-pc-windows-gnu` がある
- `cargo test … -- --list | grep -c ": test$"` は本数を数える形として正しい
- `grep -c "^fn ch37_"` は `runtime_windows.rs` の関数の書き方（行頭の `fn st58_…`）と合う
- `-lt 19` は今の `ci.yml:365` にある
- コマンドは走らせていない（実装前なので、新しい試験のファイルが無い）。成り立たない Task は R11・R12・R15

観点 6: 該当なし（`spec --draft`。`--answers` ではない）

観点 7: 該当なし（spec_overlap.py candidates が 0 件）

（補足）走っている change で distribution に delta を持つのは ch21-trial-use-before-verify（MODIFIED「更新を確かめる問い合わせは、版の一覧を取る決まった形だけを配布元へ送る」）と ch32-keep-main-ci-runs（ADDED「main への push の CI は、後の push で取り消されない」）だけで、どちらもこの change と同じ Requirement を持たない。`spec_overlap.py check` は ok（candidates 0）。ファイルの重なりは R21。

観点 8: R19（ほかは正典から写した文）

---

# 観点 6 の確かめ（`spec --answers Q3,Q4`。2026-12-08）

機械の検査（このときの出力）:

```
$ openspec validate ch37-collector-restart-after-crash --strict
Change 'ch37-collector-restart-after-crash' is valid                         rc=0
$ python3 scripts/check_chain.py .
chain: OK (0 件 / 未回収 0 件 / warn 1 件)   ※ warn は FR-109（この change と無関係）
$ python3 scripts/check_scenarios.py . ch37-collector-restart-after-crash
scenarios: FAIL (担保なし 2 件)  ※ 2 件は Q4 で足した Scenario 2 本。Task 11.1（未完）が名指しするので指摘にしない
$ python3 scripts/review_triage.py . ch37-collector-restart-after-crash
triage: FAIL (2 件)  ※ review/code.md R18 の処置が無い（この段の対象外。下流の答えを写す段なので code.md に触れない）
$ python3 scripts/spec_overlap.py candidates . ch37-collector-restart-after-crash
[]
```

結果は `review/answers.md`（Q3・Q4 とも写った。答え以外の変更は design D9（仮）の反転条件の追記 1 件）。
済んだ Task（`[x]`）の行は変わっていない（`git diff HEAD -- tasks.md` は Global Constraints の Scenario の本数と新しい `## Task 11` だけ）。
desktop-collection の ADDED の Scenario は数えて 38 本で、tasks の Global Constraints の「38 本」と合う。`tests/ch37_launch.rs` の今の試験は `-- --list` で 17 本で、Task 11.1 の下限 19 は 2 本を足した数と合う。

## R22. tasks の「本人の決定（下流は変えない）」が Q1・Q2 を「答え待ち」のまま書き、第 2 回 Q3・第 3 回 Q4 の決定を挙げていない
- 成果物: openspec/changes/ch37-collector-restart-after-crash/tasks.md
- 根拠: tasks.md:18「本人の決定（下流は変えない）: Q1・Q2 は第 1 回の答え待ち（推奨: …）。答えが推奨と違えば上流が写してから下流へ渡す」。一方 docs/changes/CH37.md:16 は「2026-12-08 本人の答え: Q1 窓を出さずに裏で動く・Q2 10 分ごとに起動を試みる … 第 2 回 Q3 … 第 3 回 Q4 … 推奨と同じ」、deep.md:73 は Q4 を本人の選択として記録している。tasks.md:3 の読む順も「`deep.md`（Q1・Q2 と聞かずに決めたもの C1〜C7）」で Q3・Q4 に触れない。この段の差分（`git diff HEAD -- tasks.md`）はこの行を変えていない（前からの古さ）
- kind: technical
- 提案: Global Constraints の「本人の決定」を「Q1・Q2（第 1 回）・Q3（第 2 回）・Q4（第 3 回。design D9（仮）の 1 つ目の例外・Task 11）は本人が決めた（どれも推奨と同じ）」に直し、読む順の括弧にも Q3・Q4 を足す。済んだ Task の行は触らない
- 処置: fixed tasks.md —— Global Constraints の「本人の決定」を Q1〜Q4 の本人の答えに直し、読む順の括弧に第 2 回 Q3・第 3 回 Q4 を足した。済んだ Task の行は変えていない
