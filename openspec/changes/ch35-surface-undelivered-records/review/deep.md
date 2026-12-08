# CH35 deep-review（第 1 回の問い: Q1〜Q5・premises.md）

2026-12-05。先に手順 1〜8 を依頼（`docs/changes/CH35.md`）、調査（`/home/yosis/research/ops/incident-2026-11-23.md`）、正典、要件、既存のコード、CH33（`docs/ch33-upstream` の `10b4115ae`）から組み直した。そのあとで問いの一覧と突き合わせた。
依頼の「本人の決定（2026-12-05）」は本人の答えと同じ扱いにし、聞き直す対象にしていない。【確認】と書かれた事実は調べ直していない。

| 手順 | 見つけたもの | R |
|---|---|---|
| 1 要件どうしの衝突 | FR-35「通知は携帯と PC の両方の収集アプリが出す」と、見張りという 3 つ目の通知元 / 正典の `/outages` が返す欄（「〜だけ」）・通知の文面（「表示名と日時だけ」）と、Q3 の理由の欄 / 「生存信号が届いていれば途切れにしない」と依頼 (b) / 要件 1632 行「PC の収集アプリとサーバが同じ PC かは定めない」と Q2 の前提 / CH33 の測り方（最も古い未送信・24 時間）と Q2（最後に送れてから・6 時間） | R1・R4・R6・R12 |
| 2 扉の幅 | 本人の決定「止まったら本人に届く形で知らせる」の幅（画面を開いたときの帯は届く形か）/「重ねずに揃える」の幅（数字か、測り方か、どちらもか） | R4・R6 |
| 3 新たに立つ一方通行 | 生存信号の新しい欄の形（書き換えを拒む表に入り、PC の積んだ時刻の控えは送ると消える）/ 外の中継（Q1 の案 3。exported）/ 両方止まったときに気づかない間（Q1。uncaptured） | R8・R3 |
| 4 日常 | PC が家の外にあるとき、6 時間ごとに送れない通知が出る / 起こした直後の通知 / PC の通知が 7 種から 8 種に増え、契約待ちの通知と重なる / 見張りと PC の収集アプリが同じ PC で 2 回鳴る | R1・R5・R10・R11 |
| 5 既存コードと要件 | 新しい生存信号の欄を古いサーバは `unknown_field` で断る / 携帯の原本の過去分は、従量制の網では意図して送らずに残す / PC の「最も古い未送信」は、控えに無い行を出来事の時刻で代える / web は `/outages` を 1 か所も読まない（premises のとおり） | R8・R9・R10 |
| 6 過去の取りこぼし | 「時計が狂う・戻る」/「最終成功時刻で動く判定の前回が未来」/「書き直せない記録の形を新しく決める」/「通知を新設する決定では、通知ごとの ID・消える条件を表にする」/「OS のコマンドを情報源にする決定は実機で確かめる」/「処置が Requirement の列挙を変えるなら本人に返す」 | R3・R7・R8・R10・R12 |
| 7 族の網羅 | Q2・Q3 の兄弟: 時計が進む・戻る / サーバが止まっている / PC を起こした直後 / 見張りそのものが黙って止まる / 古いサーバと新しい収集アプリ / 意図して送らずに残している未送信。PC の電源が切れている場合は Q1 の harm に、古い収集アプリは Q3 の context にある | R5・R7・R9・R10・R11 |
| 8 前提の確かさ | Q1 の推奨が確かさ 1 の前提に乗っていて、外れたときに失う側へ倒れうる / Q1・Q2 が premises.md に無い前提（サーバと本人の PC が同じ Windows の PC）に乗っていて、要件とも合わない | R1・R2・R3 |

不要: 該当なし。Q2〜Q5 はどれも依頼が数値や形を例示しただけで決めておらず、幅がある。
既定の無い仮の問い: 該当なし。Q2〜Q5 のどれにも `recommended` がある。
文字で決めさせている画面の問い: 該当なし。Q1 の「帯」は有無を問うだけで、形は問うていない。
開発の文になっていない: `scripts/wording.py` は 0 件。読んでも、比喩への言い換えやハーネスの内部の呼び名は見つからなかった。
問いと IMP の言い直し: 該当なし（この一覧に IMP は無い）。

---

## R1. 前提が誤り: Q2 の「PC はサーバと同じ機械に送る」は要件と合わない。推奨の 6 時間と cost がこの前提に乗っている
- 成果物: openspec/changes/ch35-surface-undelivered-records/deep-questions.json（Q2 の points[1]・options[0].cost）
- 根拠: docs/requirements.md:1632「C-02 が S-01 と同じ PC かどうかは定めない（同じでも別でもよい）」。docs/requirements.md:1184 FR-131（サーバを Linux にも入れる）。crates/collector-windows/src/outbox.rs:7-9 は「同じ PC で動いていても要る」と書いていて、別の PC で動くことを排除していない。premises.md にこの前提の行が無い
- kind: premise
- 提案: points[1] を消し、「本人の PC がサーバと別の機械なら、家の網の外にいる間（持ち出したノート PC など）は N 時間ごとに送れない通知が出る」を 6 時間の cost に足す。推奨を 6 時間のままにするなら、別の機械の場合も成り立つ理由を書く（R6 の測り方の揃え方と一緒に決める）
- 処置: fixed deep-questions.json —— Q2 から同じ機械の前提を消し、持ち出した PC の代償を 6 時間の cost に足した

## R2. 前提が誤りうる: Q1 の推奨「サーバの PC に見張りを置く」は、サーバが本人のログオンする Windows の PC で動くことを前提にしているが、premises.md に無く、要件とも合わない
- 成果物: openspec/changes/ch35-surface-undelivered-records/deep-questions.json（Q1 の decide・points[2]）・openspec/changes/ch35-surface-undelivered-records/premises.md
- 根拠: docs/requirements.md:1184（FR-131。サーバは Linux にも入る）・docs/requirements.md:1632（PC の収集アプリとサーバは別の機械でもよい）。premises.md の行は「タスクスケジューラに登録できる」だけで、「サーバの PC に本人がログオンしている」を前提の行にしていない。Q1 は `loss: uncaptured` を持つ問いで、推奨がこの前提に乗っている
- kind: premise
- 提案: premises.md に「見張りを置く PC＝サーバの PC＝本人がふだんログオンする Windows の PC」の行を足し、確かさを付ける。Q1 の decide を「サーバの PC」ではなく「PC の収集アプリを入れた Windows の PC」にするか、サーバが Linux か別の機械のときに見張りが無いことを options[0] の harm.when に足す
- 処置: fixed premises.md —— 見張りを置く PC の行を足した。Q1 の decide・points・context も PC の収集アプリ側に置く形に直した

## R3. 前提が誤りうる: Q1 の推奨は確かさ 1 の前提に乗っている。外れると「見張りがあるつもりで誰も知らせない」になり、失う側（uncaptured）に倒れる。premises.md の「外れても取り消せない損は生まない」は言い過ぎ
- 成果物: openspec/changes/ch35-surface-undelivered-records/premises.md（タスクスケジューラの行と末尾の段落）・deep-questions.json（Q1 の options[0].harm.unknown）
- 根拠: premises.md の該当の行は「知識のみ・確かさ 1」。`grep -rn schtasks crates` は 0 件で、使った例は試験の道具の tools/release/install-check.sh:609（`/RU` と `/RP` で利用者と合言葉を渡す形）だけ。.github/workflows/ci.yml:322 によると windows-latest は対話セッションで動くので、CI で確かめられるのは「試験を走らせる利用者が自分で登録し、同じ利用者の画面に出る」場合だけになる。インストーラ（`ashiato-setup.exe`）を管理者に昇格させて入れたとき、登録先が誰の作業になるか（標準の利用者を別の管理者で昇格させた場合など）は CI では確かめられない。upstream_misses の観点「OS のサービス・コマンドを情報源にする決定では、既定の起動種別・権限・止まっているときの出力を実機で確かめ、前提欄に書く」に当たる
- kind: premise
- loss: uncaptured
- 提案: premises.md の段落を「外れて黙って動かないと、両方止まったときに今と同じく誰も知らせない」に直す。確かめ方に (1) 登録した作業が、ログオンしている本人の画面に通知を出す、(2) インストーラを別の管理者で昇格させたときの登録先、(3) 再起動の後も動く、を挙げる。(2) を CI で確かめられないなら Windows Sandbox などで確かめる、と書く。Q1 の harm.unknown にも同じことを 1 行足す
- 処置: escalated — Q1。premises.md の末尾の段落を「黙って動かないと失う側に倒れる」に直し、確かめ方 3 つを書いた。Q1 の推奨の harm.unknown に同じことを書き、本人に見せる（Q1 は A で、答えを省略できない）

## R4. 本人の決定との食い違い: Q1 の案 2（帯だけ）と案 4（作らない）は、依頼の「止まったら本人に届く形で知らせる」を満たさない。推奨の案は FR-35 の本文を変えるのに、それを書いていない
- 成果物: openspec/changes/ch35-surface-undelivered-records/deep-questions.json（Q1 の options[1]・options[3]・context）
- 根拠: docs/changes/CH35.md:20「止まったら本人に届く形で知らせる」。画面の帯は、本人が開かないと見えない（Q1 の options[1].harm 自身も「画面を開くまで気づけない」と書いている）。docs/requirements.md:458 FR-35「通知は携帯と PC の両方の収集アプリが、サーバの判定を問い合わせて OS の通知として出す」。見張りは収集アプリではないので、この文を変えることになる
- kind: conflict
- 提案: 案 2・案 4 を残すなら、それぞれに「12-05 の本人の決定（届く形で知らせる）を緩めることになる」と書くか、案から外す。context に「推奨の案は FR-35 の『両方の収集アプリが』に見張りを足す（要件の本文を変える）」を 1 行足す
- 処置: escalated — Q1。案 2・案 4 の irreversible に本人の決定（届く形で知らせる）を緩めることを明記し、context に推奨が FR-35 の本文を変えることを足した

## R5. 抜け: 見張りと PC の収集アプリが同じ PC の上で、同じ途切れを 2 回鳴らしうる。どの端末識別子で問い合わせるかが決まっていない
- 成果物: openspec/changes/ch35-surface-undelivered-records/deep-questions.json（Q1 に無い）
- 根拠: openspec/specs/collection-coverage/spec.md:1636「音は端末ごとに 1 回」（ST14 Q4）。:1555 以下の台帳は「端末に初めて返した」を端末識別子ごとに 1 行残す（migrations/202610141130_outage_alert.sql の `outage_ledger_delivered_once` は `(episode_id, device_id)` ごとに 1 行）。見張りが PC の収集アプリと別の識別子で問い合わせると、両方が生きている間は同じ PC で 2 回鳴り、2 通残る。同じ識別子を使うと、鳴らした覚え（PC の収集アプリは `outage-notice.json` に持つ）を 2 つのプロセスで分け合うことになる
- kind: technical
- 提案: Q1 の推奨の context に「PC の収集アプリが動いている間は見張りは黙る（または同じ識別子と覚えを使う）」を足すか、B の問いを 1 つ足す（失う側は無いので推奨つきで仮でよい）
- 処置: fixed deep-questions.json —— Q1 の context に「PC の収集アプリが動いている間は見張りは黙る」を推奨の細部として書いた。spec で D（仮）にする

## R6. 抜け: Q2 の測り方（最後に送れてから）が、Q3（最も古い未送信の古さ）とも CH33（最も古い未送信が 24 時間）とも違う。本人の「揃える」をどう読むかが問われていない
- 成果物: openspec/changes/ch35-surface-undelivered-records/deep-questions.json（Q2 の decide・options）
- 根拠: docs/changes/CH35.md:20「重ねずに揃える」。CH33 の依頼（`git show docs/ch33-upstream:docs/changes/CH33.md`）の仮の決定は「最も古い未送信が 24 時間を超えたら常駐通知に出し、日ごとに繰り返す」。Q3 の points[0] は「最も古い未送信の古さ」。調査 §2.3 では 12-04T14:38Z に 200 件の束が 1 回だけ通っている。「最後に送れてから」で測ると、この 1 回で時計が戻り、先頭の束は詰まったままなのに通知が 6 時間遅れる。「最も古い未送信」で測れば戻らない
- kind: technical
- 提案: Q2 の decide を「何で測り、何時間で知らせるか」にし、測り方は Q3・CH33 と同じ「最も古い未送信を積んでからの時間」を推奨にする（失う側は無いので B のまま）。数字は R1 を直したうえで、CH33 の 24 時間と違えるならその理由を書く
- 処置: fixed deep-questions.json —— Q2 の測り方を「最も古い未送信を積んでから」に揃え、question・decide・points を直した。数字は依頼の例の 6 時間を推奨のまま、24 時間の案に Q1 の見張りとの関係を書いた

## R7. 抜け（族: 時計）: PC の未送信の古さは壁時計で測る。時計が進む・戻ると、すぐ鳴るか、いつまでも鳴らない。携帯は単調な時計で測っていて、測り方が揃っていない
- 成果物: openspec/changes/ch35-surface-undelivered-records/deep-questions.json（Q2・Q3 に無い）
- 根拠: crates/collector-windows/src/outbox.rs:20-26（積んだ時刻の控えは `DateTime<Utc>` の壁時計）。crates/collector-windows/src/contract_notice.rs:52-53 は戻ったときだけ 0 に切り詰め、進んだときは扱わない。携帯は collector-android/app/src/main/kotlin/dev/ashiato/collector/AgeClock.kt:14-15 の単調な経過（`elapsedRealtime`）で `enqAgeMs` を測る（Retention.kt:163）。upstream_misses の観点「最終成功時刻・間隔で動く判定には『前回が未来にある』場合を必ず問う」「時刻で並べる答えには、その時刻を刻む時計が戻る・進みすぎるを族に入れる」に当たる
- kind: technical
- 提案: Q2 か Q3 の context に、時計が進んだ・戻ったときの向きを 1 行で決める（例: 未来の積んだ時刻は今の時刻で数える、進みすぎた分で鳴らす前に送りを 1 回試す）。失う側は無いので推奨つきの B でよい
- 処置: fixed deep-questions.json —— Q2 の context に「積んだ時刻が未来なら今の時刻で数える」を書いた。携帯は CH33 と同じ数え方（Q5）

## R8. 抜け（一方通行）: 生存信号に載せる「未送信の古さ」の形は、書き換えを拒む表に入り、PC の手元の入力（積んだ時刻の控え）は送ると消える。測り方を誤ると後から計算し直せない
- 成果物: openspec/changes/ch35-surface-undelivered-records/deep-questions.json（Q3・Q5 に無い）
- 根拠: migrations/202609111112_immutable_heartbeat.sql:15（`core.heartbeat` は更新も削除も拒む）。crates/collector-windows/src/outbox.rs:91・:101-103（置き場を開き直すと、送り終えた行の控えを `retain` で外して書き直す）。crates/collector-windows/src/runtime.rs:1121-1130（今の「最も古い未送信」は、控えに無い行を出来事の時刻で代える）。ブラウザ履歴の出来事の時刻は 90 日まで遡る（調査 §3「12-01 の取得で 90 日ぶんを読み直した」）。出来事の時刻で代えた値が 1 件でも入ると、その生存信号の行は「90 日送れていない」のまま残る。Q3 の why「判定は計算し直せる」は判定の式には当てはまるが、判定の入力になる欄には当てはまらない。途切れの台帳（`core.outage_ledger`。理由の列が無い）に「送れていない」で開いた回を後から見分けるにも、この欄が頼り
- kind: irreversible
- loss: uncaptured
- 提案: 失わない側は安い（積んだ時刻で測る、代えた値かどうかを別に持つ、古さでなく最も古い積んだ時刻と件数を送る、など）ので、A にせず仮の決定（P）にして台帳に載せる。Q3 か Q5 の points に「欄の形と測り方（積んだ時刻。控えに無い行は『分からない』）」を書く。upstream_misses の観点「書き直せない記録の形を新しく決めるときは、形の凍結と読めない形の出し方を問う」に当たる
- 処置: escalated — Q3。context に「生存信号は書き換えを拒む表に残り、後から計算し直せない」と、失わない側の形（積んだ時刻そのもの・控えが無い行は載せない・件数）を推奨の細部として書き、本人に見せる。spec で D（仮）にして provisional.py に載せる

## R9. 抜け（族: 版のずれ）: 生存信号に新しい欄を足すと、古いサーバは 1 件ごとに `unknown_field` で断る。Q5 の範囲に送信契約の版の扱いが無い
- 成果物: openspec/changes/ch35-surface-undelivered-records/deep-questions.json（Q5 の points[0]）
- 根拠: crates/server/src/lib.rs:3842（`HEARTBEAT_FIELDS` は型が知る欄だけ）・:3879（収集アプリの資格情報では `ItemGate` が厳しい側）・crates/server/src/contract_version.rs:218-221（最上位の鍵に知らない欄があれば断る）。PC の未送信の置き場は「欄を足すと `unknown_field` で断られる」ことを前提に作られている（crates/collector-windows/src/outbox.rs:33-35）。Q3 の context は「古い収集アプリ × 新しいサーバ」だけを扱い、「新しい収集アプリ × 古いサーバ」が無い。断られた生存信号は手元に残るので失いはしないが、ウィンドウなどが 18 時間後に途切れと出る
- kind: technical
- 提案: Q5 の「変える」に「送信契約の版を上げる（または原文 `raw` の中だけに載せる）」を足す。どちらにするかは失う側が無いので仮でよい
- 処置: fixed deep-questions.json —— Q5 の points と context に送信契約の版を足した

## R10. 抜け（族: 意図して送らずに残している未送信）: 従量制の網での原本の過去分、PC の契約待ち・送り先の確認待ちも「最も古い未送信」を古くする。誤った「送れていない」が出て、既にある PC の通知と重なる
- 成果物: openspec/changes/ch35-surface-undelivered-records/deep-questions.json（Q2・Q3・Q4 に無い）
- 根拠: collector-android/app/src/main/kotlin/dev/ashiato/collector/OriginalUploader.kt:229（従量制の網では過去分の原本を送らない）。crates/collector-windows/src/runtime.rs:1011-1018・:1058-1064（送り先の確認待ち・契約待ちのときは `send_held` で送らない）。契約待ちには既に「サーバを更新してください（未送信 n 日分…）」の通知がある（crates/collector-windows/src/contract_notice.rs:57-63）。PC の通知の札は既に 10 種ある（crates/collector-windows/src/toast.rs:22-36）。携帯の通知の経路には CH33 の常駐通知も加わる。upstream_misses の観点「通知を新設する決定では、既存・新規の通知ごとにチャンネル・ID・本文・表示が消える条件を表にする」に当たる
- kind: daily
- 提案: Q2 か Q4 に兄弟の場合として足す。「意図して送らずに残している行は古さに数えない／契約待ち・送り先の確認待ちの間は送れない通知を出さない（既にある通知に任せる）」を推奨にした B でよい。design で PC と携帯の通知の表（札・チャネル・出す条件・消える条件）を作ることを Q5 に書く
- 処置: escalated — Q2。context に「確認待ち・契約待ちの間は既にある通知に任せて出さない」を推奨の細部として書いた。Q5 の context に、design で PC と携帯の通知の一覧（出す条件・消える条件）を作ることを書いた。携帯の従量制で残す原本は CH33 と同じ数え方に揃えて spec で扱う

## R11. 抜け（族: 止まり方の兄弟）: サーバが止まっている・PC を起こした直後・見張りそのものが黙って止まる、の 3 つが一覧に無い
- 成果物: openspec/changes/ch35-surface-undelivered-records/deep-questions.json（Q1・Q2 に無い）
- 根拠: (1) サーバが止まっているとき、見張りの問い合わせは届かず、正典では「サーバに届かない間は通知を変えない」（openspec/specs/collection-coverage/spec.md:1625）。そのため見張りは何も出さない。サーバの PC の電源が入っていてサービスだけ止まっている場合の向きが決まっていない。(2) PC の電源を切る前に未送信があれば、起こした直後は古さが閾値を越えていて、最初の送りを試す前に通知が出うる（正典は途切れでも「PC を閉じていた時間も経過に数える」。spec.md:1291）。(3) 見張りが動かなくなったことを誰も知らせない（R3 と同じ根）。PC の電源が切れている場合は Q1 の options[0].harm、古い収集アプリは Q3 の context にあって拾えている
- kind: technical
- 提案: (1) は Q1 の context に「見張りはサーバに届かない状態が N 時間続いたら、それ自体を知らせるか」を足す（失う側は無いので推奨つき）。(2) は Q2 の推奨に「起こした後、送りを 1 回試してから数える」を足す。(3) は Q1 の harm.unknown に足す
- 処置: fixed deep-questions.json —— Q1 の context（サーバに届かない状態が続いたとき）・Q2 の context（起こした直後は送りを 1 回試してから数える）・Q1 の推奨の harm.unknown（見張りが黙って止まる）に足した

## R12. 正典との食い違いの書き漏れ: Q3 の推奨は ST14 の決定 C5（`/outages` は識別子・表示名・論理ソース名・最後の時刻だけを返す、通知の文面は表示名と日時だけ）と、「生存信号があれば途切れにしない」の Scenario を書き換えるのに、そのことを書いていない
- 成果物: openspec/changes/ch35-surface-undelivered-records/deep-questions.json（Q3 の why・context）
- 根拠: openspec/specs/collection-coverage/spec.md:1483（「〜だけを返させ」）・:1495（C5。通知はロック画面に出る）・:1626（文面は表示名と最後に生きていた日時だけ）・:1318-1321（写真の最後の記録が 10 日前でも、生存信号が 1 時間前なら途切れでない）・docs/requirements.md:448-461（FR-35 の測り方）。依頼 (b) が判定を変えること自体は本人の決定の内。ただ、理由の欄を足すことと、文面を「送れていません」に分けることは、Requirement の列挙と文面の決まりを変える。upstream_misses の観点「処置が仕様の Requirement に書かれた順や件数を変えるときは、その行を引いて突き合わせ、変えるなら kind を premise にして本人に返す」に当たる。どの端末に届いても、理由の種類は記録の中身を含まない。C5 の理由（ロック画面）には反しない
- kind: conflict
- 提案: Q3 の why に「`/outages` の返す欄の列挙と通知の文面の決まり（ST14 の C5）、FR-35 の測り方を書き換える。理由の種類は記録の中身を含まないので C5 の理由には反しない」を足す。「未送信が空なら、生存信号だけで生きているとする今の Scenario はそのまま」を points に足す。要件の本文を変えるので、推奨の案を仮で進めるなら台帳の `cost` にそのことを書く
- 処置: escalated — Q3。why に `/outages` の欄の列挙と通知の文面の決まり（ST14 の C5）と FR-35 の測り方を書き換えることを、context に「未送信が空なら今のまま」を書いた

## R13. 抜け（CH33 との順序）: Q4 の推奨「自分の送れていないを途切れの通知から外す」は、携帯では CH33 の通知が先に入っていることを前提にしている。CH35 は `requires: []` で、CH33 はまだ main に入っていない
- 成果物: openspec/changes/ch35-surface-undelivered-records/deep-questions.json（Q4 の points[0]・options[0]）・docs/changes/CH35.md（`requires: []`）
- 根拠: `git log --all --oneline | grep -i ch33` は `10b4115ae`（`docs/ch33-upstream` の登録の commit）だけで、CH33 の通知はまだ設計の前にある。CH35 が先に入ると、携帯は自分の送れていないを途切れの通知から外すのに、代わりの CH33 の通知がまだ無い。携帯で未送信の古さを数える関数も、CH33 と同じもの（collector-android/.../Outbox.kt:123 `oldest()` と `enqAgeMs`）を使わないと「揃える」にならない
- kind: defer
- 提案: Q4 の推奨に「携帯で外すのは CH33 が入った後（入る前は外さない）」の条件を付けるか、CH35 の `requires` に CH33 を足すかを Q5 で決める。Q5 の points[2] に「携帯の未送信の古さは CH33 の通知と同じ数え方を使う」を足す
- 処置: fixed deep-questions.json —— Q4 の推奨を「携帯で外すのは CH33 が入った後だけ」にした。requires は足さない（条件で解き、CH33 を待たずに進められる）

## R14. 範囲の抜け: Q5 の「変える」が Q1・Q3 の推奨から出る仕事を含まず、調査の案 3 の定期起動とも同じ仕組みを取り合う
- 成果物: openspec/changes/ch35-surface-undelivered-records/deep-questions.json（Q5 の points[0]・points[1]）
- 根拠: Q1 の推奨は、インストーラが見張りを登録すること（配布の正典 `openspec/specs/distribution` の範囲）と、web の帯を作ることになる。web は今 `/outages` を読んでいない（`grep -rn outages web/src` は 0 件。premises の行のとおり）。Q3 の推奨は、`/outages` の応答に欄を足すことと、携帯と PC の通知の文を変えることになる。R9 の送信契約の版も入っていない。調査 §5 の CH 案 3 (d) は「タスクスケジューラの定期起動」で収集アプリを戻す案で、Q1 の見張りと同じ仕組みを別の change で登録しうる
- kind: technical
- 提案: Q5 の points[0] を「Q1 で見張りを選んだら: インストーラの登録・web の帯。Q3 で理由を選んだら: 応答の欄・両方の通知の文」と答え次第に書き分ける。points[1] の「起動を断る件」に「定期起動の登録は、見張りと同じ作業にまとめるか別にするかを案 3 の change に申し送る」を足す
- 処置: fixed deep-questions.json —— Q5 の context に答え次第の仕事を書き分け、定期起動の申し送りを Q1 の context に書いた

## R15. 説明の無い言葉: Q4・Q5 の points が、問いの番号・change の番号・調査の案の番号で中身を指している
- 成果物: openspec/changes/ch35-surface-undelivered-records/deep-questions.json（Q4 の points[0]、Q5 の points[1]・points[2]）
- 根拠: Q4 points[0]「Q2 の通知」「CH33 の未送信の通知」。Q5 points[1]「束の大きさ（CH34）」「起動を断る件（調査の案 3）」。Q5 points[2]「CH33 のまま」。CH33 は「携帯の未送信の通知」と言い換えている箇所もあるが、「調査の案 3」はこの資料の中で説明されていない
- kind: technical
- 提案: 「Q2 の通知」は「PC の送れない通知」、「調査の案 3」は「PC の収集アプリが異常終了した後の起動を断る件（別の change）」と、その場で言い換える。CH33 などの番号は括弧の中に残す
- 処置: fixed deep-questions.json —— Q4・Q5 の points の番号をその場で言い換えた
