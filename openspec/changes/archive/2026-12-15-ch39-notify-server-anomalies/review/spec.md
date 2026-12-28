# CH39 spec レビュー（第 1 回の先読み。推奨の答えで書いた版）

## 機械の検査（最初に写す）

- `openspec validate ch39-notify-server-anomalies --strict` → `Change 'ch39-notify-server-anomalies' is valid`
- `python3 scripts/check_chain.py .` → `chain: OK (0 件 / 未回収 0 件 / warn 1 件)`（warn は FR-109 の SHALL 2 つ。この change と無関係）
- `python3 scripts/check_scenarios.py . ch39-notify-server-anomalies` → `scenarios: FAIL (担保なし 74 件 / 名無しの確認待ち 0 件)`。
  実装の前なので担保なしは想定どおり。ただし spec の新しい Scenario は 75 本（`grep -c "^#### Scenario:" specs/data-durability/spec.md` = 75。tasks.md:12 も「75 本」）で、**1 本が既存の印で担保ありに数えられている**（R1）
- `python3 scripts/review_triage.py . ch39-notify-server-anomalies` → `triage: OK`（review/deep.md の指摘 11 件）
- `python3 scripts/spec_overlap.py candidates . ch39-notify-server-anomalies` → `[]`
- `python3 scripts/wording.py <change>/specs/*/spec.md <change>/design.md` → 「の口」4 件（spec.md:219、design.md:9・108・224）

---

## R1. 新しい Scenario「端末識別子の無い問い合わせは届けたことを残さない」が正典の途切れの Scenario と同じ名前で、途切れの試験の印で担保ありに数えられる
- 成果物: openspec/changes/ch39-notify-server-anomalies/specs/data-durability/spec.md
- 根拠: spec.md:266 と `openspec/specs/collection-coverage/spec.md:1612` が同じ名前。既存の印は `crates/server/src/outage_api_tests.rs:528`（`st14_ledger_no_delivered_without_device`）。check_scenarios の担保なしが 74 件で、spec の 75 本より 1 本少ない。tasks.md:52 は Task 3 にこの名前で印を置くとしているが、置かなくても検査が通る
- kind: technical
- 提案: CH39 の Scenario を「端末識別子の無い問い合わせはサーバの異常を届けたことを残さない」のように正典と重ならない名前にし、tasks.md:52 の名指しも直す。ほかの 74 本は正典と重ならない（`grep -h "^#### Scenario:" openspec/specs/*/spec.md` との突き合わせで確かめた）
- 処置: fixed specs/data-durability/spec.md —— Scenario を「端末識別子の無い問い合わせはサーバの異常を届けたことを残さない」に改名し、tasks 3.1 の名指しも直した

## R2. Q6 の問いの前置きが「書き出しにも説明つきで入る」と書いているが、spec と design は「書き出しに入れない」で、本人は違う前提で A の問いに答えることになる
- 成果物: openspec/changes/ch39-notify-server-anomalies/deep-questions.json（Q6 の context）
- 根拠: deep-questions.json Q6 context「残すのは異常の種類と時刻、届けた端末の識別子だけで…書き出しにも説明つきで入る。」/ spec.md:234「台帳を全記録の書き出しに入れない」/ design.md D9（仮）。proposal.md の「問いの前置きと違う所が 1 つある」はこの食い違いを自分で書いているが、本人が読む問いの文は直っていない
- kind: conflict
- 提案: 本人に出す前に Q6 の context を spec に合わせて「書き出しには入れない（途切れの台帳と同じ。DB と毎日のバックアップには写る）」に直す。書き出しに入るかが「残す」の値打ちに効くと見るなら、Q6 の選択肢に書き出しの有無を含めて問う
- 処置: fixed D9 仮 —— 書き出しに入れない側（D9（仮）。反転条件あり）に問いを合わせた。Q6 の context を「全記録の書き出しには入れない（途切れの台帳と同じ扱い）。表は DB にあるので、毎日のバックアップには写る」に直し、問いの HTML（docs/briefs/CH39-deep.html）を ask_wizard で作り直した。proposal の「前置きと違う所」の段落も直した

## R3. 状態の記録が壊れているときの「状態を読めない」は、次の回の `run_to` が記録を空から書き直すので続かず、そのとき最後に取れた時刻も消えて「取れていない」の数えが最大 50 時間遅れる
- 成果物: openspec/changes/ch39-notify-server-anomalies/design.md（D3・D5）・specs/data-durability/spec.md
- 根拠: `crates/server/src/backup/run.rs:702-711`（`read_status` は JSON として読めない記録を `full_required: true` の空の記録に代える）/ `run.rs:743`（`run_to` は回の始めにそれを読む）/ `run.rs:818-821`（回の終わりに `write_status` で書き直す）。起動の後の取り直し（10 分後）が走ると壊れた記録は空の記録で上書きされ、`last_success` も D3 の `first_attempt` も失われる。spec.md:95-99 の Scenario（壊れていて、起きて 2 時間を過ぎた）は、取り直しが走らなかった（更新の途中の印など）か、書き直しに失敗したときしか本物では起きない。Task 2 は純粋な関数で確かめるので、この食い違いは試験に出ない。取り直しが失敗すると、`first_attempt` と `failing_since` がその時刻から始まり、それまでの取れていない日数が数えから落ちる。台帳には「直った」の行が書かれ、識別子も変わる
- kind: technical
- 提案: (a) 記録が壊れていたら、数え始めを置き場の組の目録の最新の時刻から取る（D3 の反転条件にある形を最初から入れる）、または (b) 壊れた記録を書き直した回の後も一定の間は `backup_unreadable` を続ける。どちらにしても、「壊れた記録を次の回が書き直した後」の振る舞いを spec に Scenario として書く。Risks の「状態の記録が消えると…黙る」に「壊れた場合も同じ」と書き足す
- 処置: fixed D3 —— 最後に取れた組の時刻を、状態の記録と置き場の組の目録の最新の時刻の新しい方にした（壊れた記録を次の回が書き直しても組から戻る）。spec の数え始めの文を直し、Scenario「状態を読めない間は、取れていないより状態を読めないを返す」「壊れた状態の記録を次の回が書き直した後は、置き場の組の時刻から数える」を足した（tasks 2.1・4.1）

## R4. 携帯の「空きのレベルを先に読む」（D11）は、呼ぶ順に頼っているが、問い合わせはそれぞれ別の糸で走るので順が保証されない
- 成果物: openspec/changes/ch39-notify-server-anomalies/design.md（D6・D11）・tasks.md（Task 9）
- 根拠: `collector-android/.../StoragePoller.kt:54`・`OutagePoller.kt:49`（どちらも自分の `Executors.newSingleThreadExecutor()` に積んで返る）/ `LocationService.kt:1453-1454`・`:1462-1463` / design.md:121「`storagePoller.poll()` の**後**に `serverAlertPoller.poll()`（D11 の空きのレベルを先に読む）」「問い合わせは別の糸で待たない（`OutagePoller` と同じ）」。`ServerAlertPoller` も自分の糸を持てば、空きのレベルの読み出しより先に一覧を決めうる。とくに初めての起動では `last_read_level` がまだ無く、空きの通知と「取れていない」が同じ契機に 2 通出る
- kind: technical
- 提案: 空きの読み出しと異常の一覧の問い合わせを同じ糸で順に回す（例: `StoragePoller` の読み出しの後に同じ糸から一覧を読む）か、1 契機遅れを許すなら spec にそう書く。Task 9.2 に「同じ契機で空きのレベルが `backup_stopped` に変わったとき、その契機の判断がそのレベルを使う」試験を足す
- 処置: fixed D6 —— `ServerAlertPoller` は自分の糸を持たず `StoragePoller` と同じ糸に積むことにした。spec の条件を「同じ契機かそれより前に最後に読めた空きのレベル」に直し、tasks 9.2 に同じ契機でレベルが変わったときの試験を足した

## R5. 携帯が「取れていない」を出さない条件に `refusing` が入っているが、`refusing` は原本の置き場の空きの段で、その通知はバックアップに触れない
- 成果物: openspec/changes/ch39-notify-server-anomalies/specs/data-durability/spec.md（spec.md:304・:399-403）・design.md D11
- 根拠: 正典 `openspec/specs/data-durability/spec.md:1807`（`refusing` は原本の受け取りを断っている段。`backup_stopped` より重いので、バックアップの置き場の空きが足りていても `refusing` になる）/ `StorageNotifier.kt:75`（`refusing` の文面は「…原本を受け取れていません」で、バックアップに触れない）。D11 の出所（CH35 Q4「同じ状態を同じ端末で 2 通出さない」と、`no_space` と `backup_stopped` がほぼ同じ条件を見ること）は `backup_stopped` にしか当たらない。`refusing` の間に、空きでない理由（DB の写しの失敗など）でバックアップが止まっていても、携帯には何も出ない
- kind: technical
- 提案: 除く条件を「最後に読めた空きのレベルが `backup_stopped` のとき」に絞るか、`GET /media/storage` が返すバックアップの置き場のしきい値の状態（割っているか）で決める。spec.md:304 と Scenario「携帯で空きの通知が出ていても選んだ置き場に届かないは出す」（`refusing` を使う）もそれに合わせる
- 処置: fixed D11 —— 除く条件を `backup_stopped` だけに絞り、`refusing` で除かない理由を D11 に書いた。spec の本文と Scenario「携帯で空きの通知が出ていても選んだ置き場に届かないは出す」の GIVEN を `backup_stopped` に直した

## R6. 携帯の通知の決め方は PC と別の実装なのに、携帯の試験は Requirement の Scenario の一部しか持たない
- 成果物: openspec/changes/ch39-notify-server-anomalies/tasks.md（Task 9.1）
- 根拠: tasks.md:80 は 14 本を PC に、tasks.md:110 は 10 本を携帯に割り当てている。携帯の側に印が無いのは「続くサーバの異常では音を鳴らさずに通知が残る」「種類が軽くなるとサーバの異常の通知は音を鳴らさずに差し替わる」「軽くなった後にまた重くなっても、鳴らした種類より重くなければ鳴らない」「サーバに届かない間はサーバの異常の通知が変わらない」「判定を待っている間はサーバの異常の通知が変わらない」「一度も取れていなければ文面にそう出る」「サーバの異常の通知に記録の値と置き場の場所が載らない」。spec.md:294-309 の Requirement は携帯と PC の両方に同じ決め方を求めているが、名前の印は PC の側の 1 本で埋まるので、check_scenarios は携帯の `ServerAlertNotice.decide`（Kotlin）が規則を外れても通る
- kind: technical
- 提案: Task 9.1 の名指しに上の 7 本を足し（携帯の側。PC と同じ名前の印を携帯の試験にも置く）、件数の下限を 17 本以上に上げる
- 処置: fixed 9.1 —— 携帯の試験に 7 本（と R9・R11 で足した 6 本）の印を足し、下限を 23 本にした

## R7. 見張りがサーバの異常の一覧も読むようになると、CH35 の「要求を送らない」系の見張りの試験は、新しい問い合わせを見ないまま緑になる
- 成果物: openspec/changes/ch39-notify-server-anomalies/tasks.md（Task 7.2）・specs/desktop-collection/spec.md
- 根拠: `crates/collector-windows/src/watch.rs:421-433` などの試験は `FakeQuery`（途切れの問い合わせ）の `asked()` だけで要求の数を見ている。desktop-collection の Scenario「収集アプリが動いていれば見張りは問い合わせない」（試験のサーバが受けた要求は 0 件）・「送り先の確認待ちの PC では見張りは何もしない」・「自動起動を外した PC では見張りは何もしない」・「設定の無い PC では見張りは何もしない」（どこにも要求は送られず）・「見張りは記録を送らない」は、新しい一覧の問い合わせが別の偽物に行けば確かめられない。tasks.md:90 が直すのは「収集アプリが止まっていれば見張りが途切れを知らせる」の assert 1 本だけ。また、途切れの問い合わせが届かなかった回に一覧を問い合わせるかが spec.md:8（desktop-collection）の「途切れの判定に続けて」で決まっていない
- kind: technical
- 提案: Task 7.2 に「上の 5 本の試験で、サーバの異常の一覧の問い合わせも 0 件であることを assert に足す」を書く。spec（desktop-collection:8）に、途切れの問い合わせが届かなかった回に一覧を問い合わせるかどうかを 1 文で書く
- 処置: fixed 7.2 —— CH35 の要求を送らない系の 5 本の試験に一覧の問い合わせ 0 件の assert を足すと書いた。desktop-collection の本文に「途切れの問い合わせが届かなかった回も問い合わせる」を足し、7.2 で試験する

## R8. 画面の e2e の「画面の問い合わせはサーバの異常を届けたことを台帳に残さない」は、異常のある状態を共有のサーバに作れないので、台帳の行の数を見ても何も確かめない
- 成果物: openspec/changes/ch39-notify-server-anomalies/design.md（D12）・specs/data-durability/spec.md:494-497・tasks.md（Task 10.2）
- 根拠: design.md:187「共有のサーバはバックアップを切って起きる…異常のある状態をサーバに作れない」/ `tools/stack.sh:108`（`export ASHIATO_BACKUP=off`）/ spec.md:103-105（切っていれば何も返さない）。異常が無ければ、ブラウザが `device_id` を付けて問い合わせても `delivered` の行は増えないので、Scenario の WHEN「異常がある状態で」を満たせず、DB の行の数の比べはどう作っても通る。意味があるのは「要求の URL に `device_id` が無い」の方だけ
- kind: technical
- 提案: Scenario の THEN を「画面が送ったサーバの異常の一覧の要求に端末識別子が無い」に直し（台帳に書かないことはサーバの試験の「端末識別子の無い問い合わせは…」が持つ）、D12 と Task 10.2 から DB の行の数の比べを外す。異常のある状態で通したいなら、D12 の反転条件にある専用のサーバ（状態の記録つき）で起こす
- 処置: fixed D12 —— Scenario を「画面はサーバの異常の一覧を端末識別子を添えずに問い合わせる」（THEN は要求の URL に端末識別子が無い）に直し、D12 と tasks 10.2 から台帳の行の数の比べを外した

## R9. design に観測できる振る舞いが残っていて、archive で正典から落ちる（文面・日時の書き方・複数件の組み立て・200 以外の扱い・通知を出せなかった後の覚え）
- 成果物: openspec/changes/ch39-notify-server-anomalies/design.md（D6・D7・D10）
- 根拠: design.md:128-134（D7: `backup_chosen_unavailable`・`backup_unreadable` の題と本文、時刻が無いときの文、`M/D HH:mm` と端末の時刻帯、1 通に複数あれば題は最も重い 1 件・本文は 1 件 1 行）/ design.md:120（200 以外の答え、前の版のサーバの 404 を含め、何もしない）/ design.md:123（通知を出せなければ覚えを進めず、次の契機でまた試す）/ design.md:172（帯の 1 行は「<題>（<本文>）」）。spec に文言があるのは「バックアップが取れていません」「まだ一度も取れていません」だけで、spec.md:367-370 の Scenario「…種類の決まった文言と最後に取れた日時だけから成る」は、spec に無い文言を前提にしている
- kind: technical
- 提案: D7 の表（3 種類の題と本文、時刻の無い場合）と日時の書き方・複数件の組み立てを spec の「…OS の通知で知らせる」と「…帯にサーバの異常を出す」の本文に移し、`backup_chosen_unavailable`・`backup_unreadable` の文面の Scenario を 1 本ずつ足す。200 以外を「届かない」と同じに扱うことと、出せなかった通知を次の契機で試し直すことも、spec の本文と Scenario に置く
- 処置: fixed specs/data-durability/spec.md —— 3 種類の題と本文、時刻の無い場合、`M/D HH:mm`、複数件の組み立て、200 以外（404 を含む）の扱い、出せなかった通知を次の契機で試し直すことを spec の本文に移し、文面と 404 と試し直しの Scenario を足した（tasks 6.1・9.1）。D7 は spec の写しと明記した

## R10. 文面の条件の文が「`backup_stale` で無ければ『まだ一度も取れていません』」と読め、意図（時刻が無ければ）と逆に取れる。`backup_chosen_unavailable` で時刻が無い場合の文面が spec に無い
- 成果物: openspec/changes/ch39-notify-server-anomalies/specs/data-durability/spec.md（:303・:450）
- 根拠: spec.md:303「最後に取れた時刻（`backup_stale` で無ければ「まだ一度も取れていません」。`backup_unreadable` には時刻を出さない）」、spec.md:450 も同じ書き方。design.md:130 では「時刻が無ければ」で、`backup_chosen_unavailable` の時刻の無い文は design.md:131 にしか無い
- kind: technical
- 提案: 「`backup_stale` で最後に取れた時刻が無ければ『まだ一度も取れていません』、`backup_chosen_unavailable` で無ければ『選んだ置き場にはまだ一度も取れていません…』」と、種類ごとに場合を分けて書く（R9 と一緒に直せる）
- 処置: fixed specs/data-durability/spec.md —— 文面の条件を種類ごとに場合を分けて書いた（R9 と一緒）。帯は通知の文言を引く形にした

## R11. Requirement の本文だけが言い、Scenario が言っていないことがある（種類の優先の一部・`backup_unreadable` の重さ・`backup_unreadable` の数え始め・外の中継を通さない）
- 成果物: openspec/changes/ch39-notify-server-anomalies/specs/data-durability/spec.md
- 根拠: spec.md:9（優先 `backup_unreadable` > `backup_stale`）は Scenario が無い（spec.md:83-87 は `backup_stale` > `backup_chosen_unavailable` だけ）/ spec.md:10（`backup_unreadable` の重さは `backup_stale` と同じ。`backup_stale` → `backup_unreadable` で鳴らさない、`backup_chosen_unavailable` → `backup_unreadable` で鳴らす）は Scenario が無い / spec.md:152（`backup_unreadable` の数え始めは始まったと判定した時刻）は Scenario が無い / spec.md:309「外の中継を通して知らせない」は Scenario も task も無い（docs/changes/CH39.md の「壊してはいけないもの」にも挙がっている）
- kind: technical
- 提案: 上の 4 つに Scenario を 1 本ずつ足す。外の中継は、携帯と PC の依存に中継の部品（FCM など）が入っていないことを見る検査か、通知を出す経路が OS の通知の API だけであることを見る試験の形にする
- 処置: fixed specs/data-durability/spec.md —— 「状態を読めない間は…」「状態を読めない 1 件は、その種類になったと判定した時刻を数え始めに持つ」「取れていないから状態を読めないに変わっても鳴らない」「選んだ置き場に届かないから状態を読めないに変わるともう 1 回鳴る」「サーバの異常の通知は外の中継の部品を使わない」を足した。外の中継は tasks 11.1 の `tools/check-no-push-relay.sh` が見る

## R12. 「選んだ置き場に届かない」の数え始めが、選んだ置き場に一度も取れていないとき「この版で最初に取りにいった時刻」になり、置き場を選び直した直後に 50 時間を待たずに鳴りうる
- 成果物: openspec/changes/ch39-notify-server-anomalies/specs/data-durability/spec.md（:7）・design.md D3
- 根拠: spec.md:7・design.md:75。選んだ置き場は起動時の設定（`crates/server/src/backup/run.rs:229-231` の `ASHIATO_BACKUP_CHOSEN_DIR`）で、新しい印の置き場には `place_success` が無い（`run.rs:686-691`）。`first_attempt` は置き場を選ぶより前の時刻でありうるので、日本時間 0:00〜2:00 に選び直して起き直すと（`plan.rs:298-300` の「まだ時刻でない」で取り直しが要らず、D4 で判定が始まる）、次の 2:00 の回の前に `backup_chosen_unavailable` が判定され、PC は 1 時間以内に音を鳴らす。選んだ置き場の時刻が今より先（時計が戻った）の扱いも spec.md:7 に無い（`backup_stale` には「今より先なら使わない」がある）
- kind: technical
- 提案: 選んだ置き場に一度も取れていないときの数え始めを「その置き場を選んで最初に取りにいった回」（状態の記録に印ごとに残す）にするか、選んだ置き場が変わったら数え直すと書く。選んだ置き場の時刻が今より先なら使わないことも書き、Scenario を 1 本ずつ足す
- 処置: fixed D3 —— 状態の記録に `chosen_first_attempt`（いまの置き場を選んでから最初に取りにいった回。印が変われば書き直す）を足し、選んだ置き場に一度も取れていないときはそれから数えることにした。選んだ置き場の時刻が今より先なら使わないことも書き、Scenario を 2 本足した（tasks 1.1・2.1）

## R13. 起動の後の「取り直しが要らないと分かった」の印は、予定の仕事が判定の前に抜ける道（`nothing_to_do`）で決まるのに、Task 1.2 の試験はその場合を持たない
- 成果物: openspec/changes/ch39-notify-server-anomalies/tasks.md（Task 1.2）・design.md D4
- 根拠: `crates/server/src/backup/mod.rs:166-168`（`review` は `nothing_to_do` が真ならそこで返る）/ `mod.rs:244-311`（`nothing_to_do` は空の組で `decide_from` を引き、「まだ時刻でない」などでは `review` の判定まで行かない）。design.md:88 の `boot_settled` を「起動の後の最初の見直しの判定が『今日は取り済み』『まだ時刻でない』だったとき」に立てるには、`review` の判定ではなく `decide_from` の側で拾う必要がある。tasks.md:33 の試験は「取り直しが取れた・失敗した・更新の途中の印で始まらない」の 3 つで、「取る時刻の前に起きた」「今日の組がある日に起きた」が無い。ここを外すと、毎回の起動で 2 時間 `pending` が続いても試験は通る
- kind: technical
- 提案: Task 1.2 に「取る時刻の前（1:00）に起きると、最初の見直しで判定を待たなくなる」「今日の組がある日に起き直すと、取り直しの待ち（10 分）の後の見直しで判定を待たなくなる」の 2 つを足し、本数の下限を 5 以上にする
- 処置: fixed 1.2 —— D4 の `boot_settled` を `nothing_to_do` の分岐（`decide_from`）でも拾うと書き、tasks 1.2 に「取る時刻の前に起きた」「今日の組がある日に起き直した」を足して下限を 6 本にした

## R14. 宛先の ST44 は 2026-11-03 に archive 済みで、`docs/handoff/ST44.md` に足した申し送りを読む上流がもう無い
- 成果物: docs/handoff/ST44.md（CH39 の節）・design.md D13
- 根拠: `openspec/changes/archive/2026-11-03-st44-collector-credential-scope`。収集アプリの資格情報の範囲は既に `crates/server/src/collector_scope.rs:6-18` の `COLLECTOR_ALLOWED` で締まっていて、`/outages`・`/media/storage` もそこにある。CH39 は自分でここに 1 行足す（design.md:46）。申し送りが「ST44 の側に置く」とする「収集アプリの資格情報で 200 を見る試験」は CH39 の Scenario「収集アプリの資格情報でサーバの異常の一覧を読める」（spec.md:168）と Task 4.1 が持つ。review/deep.md R9 の「ST44 は…締める予定」という前提が今のコードと合わない
- kind: technical
- 提案: ST44 への節を外す（または、後で `COLLECTOR_ALLOWED` を変える Story や change が読む場所に宛て直す）。tasks.md:137 の `grep -q "server-alerts" docs/handoff/ST44.md` もそれに合わせる
- 処置: fixed D13 —— docs/handoff/ST44.md の ST44 への節を外し、D13・proposal に申し送らない理由を書いた。tasks 11.2 の grep も外した

## R15. 依頼の front matter の capability が specs と合わない（`collection-coverage` を挙げ、`desktop-collection` が無い）
- 成果物: docs/changes/CH39.md（front matter）
- 根拠: docs/changes/CH39.md:6 `capability: [data-durability, collection-coverage]` / `specs/` は `data-durability` と `desktop-collection`。proposal.md の Capabilities は `collection-coverage` に delta を置かない理由を書いているが、front matter は直っていない。前例の `docs/changes/CH35.md:6` は specs と同じ並び
- kind: technical
- 提案: front matter を `capability: [data-durability, desktop-collection]` に直す（「行き先」の行も同じ）
- 処置: fixed proposal.md —— proposal の Capabilities（data-durability・desktop-collection）に合わせ、docs/changes/CH39.md の front matter と「行き先」の行を `data-durability, desktop-collection` に直した（逐語の依頼は残した）

## R16. premises.md の冒頭が「第 1 回の問いはどれも B で、loss のある決定は無い」と言うが、Q6 は irreversible / uncaptured の A
- 成果物: openspec/changes/ch39-notify-server-anomalies/premises.md
- 根拠: premises.md:3 / deep-questions.json Q6（`kind: irreversible`・`loss: uncaptured`）/ proposal.md の表（Q6 は **A**）/ premises.md の P7 自身が Q6 の前提
- kind: technical
- 提案: 冒頭の文を「Q6 だけが loss（uncaptured）のある問いで、P7 がそれを支える」に直す
- 処置: fixed premises.md —— 冒頭を「loss のある問いは Q6 だけで、P7 がそれを支える」に直した

## R17. 「PC は空きのレベルに依らず取れていないを出す」の Scenario は、空きのレベルの条件を持たず、「新しいサーバの異常で音つきの通知が 1 通出る」と同じことしか確かめない
- 成果物: openspec/changes/ch39-notify-server-anomalies/specs/data-durability/spec.md（:405-408）
- 根拠: spec.md:405-408 の WHEN / THEN に空きのレベルが出てこない。spec.md:317-320 と区別できない
- kind: technical
- 提案: GIVEN に「サーバの空きのレベルが `backup_stopped` である」を足すか、PC は空きを読まないので Scenario を外す（携帯との違いは spec.md:314 の本文で足りる）
- 処置: fixed specs/data-durability/spec.md —— Scenario「PC は空きのレベルに依らず取れていないを出す」を外し、tasks 6.1 の名指しも外した

## R18. 断る応答の状態符号が Scenario に無く、1 本は主張を 3 つ束ねている
- 成果物: openspec/changes/ch39-notify-server-anomalies/specs/data-durability/spec.md
- 根拠: spec.md:179-182「衛星の資格情報で…要求は断られ」と spec.md:219-222「収集アプリの資格情報で `GET /backup-status` を引く…断られる」は状態符号が無い（資格情報の無い要求の Scenario は 401 と書いている）。`crates/server/src/lib.rs:1154-1156` は衛星に 403 を返す。spec.md:442-445 は「通知は出ず」「ログに残り」「送信は続いている」の 3 つを 1 本に束ねている
- kind: technical
- 提案: 断る Scenario の THEN に 403 を書く。spec.md:442-445 は「通知を諦めたことがログに残る」と「記録と生存信号の送信が続く」の 2 本に分ける（CH30 の同じ形の Scenario に合わせるなら、分けない理由を本文に書く）
- 処置: fixed specs/data-durability/spec.md —— 衛星と `GET /backup-status` の断る Scenario の THEN に 403 を書いた。通知を出せない Scenario を「諦めたことがログに残る」「収集は止まらない」の 2 本に分けた（tasks 7.1・9.2）

## R19. Task 1 は `backup::start` の戻り値と `App` を変えるのに、同じ設定を使う空きの見張り（CH30）のサーバの試験を走らせない
- 成果物: openspec/changes/ch39-notify-server-anomalies/tasks.md（Task 1・Task 11.3）
- 根拠: `crates/server/src/lib.rs:5250-5267`（`backup::start` の直後に、同じ設定から `BackupConfig` を作って `storage_watch::from_settings` に渡し、`state.with_backup(...).with_storage_watch(...)`）。docs/changes/CH39.md の「壊してはいけないもの」は `GET /media/storage` の欄を挙げ、tasks.md:19 も「`ch30_` が通る」と書くが、`cargo test -p ashiato-server ch30_`（`crates/server/src/ch30_tests.rs` に 77 本）を走らせる task が無い（9.3 は携帯の `Ch30StorageNoticeTest` だけ）
- kind: technical
- 提案: Task 1.3 か 11.3 に `cargo test -p ashiato-server ch30_` と `-- --list` で 77 本以上を足す
- 処置: fixed 1.3 —— `cargo test -p ashiato-server ch30_`（`-- --list` で 77 本以上）を足した

## R20. 新しい Scenario の名前と design に「口」が残っている
- 成果物: openspec/changes/ch39-notify-server-anomalies/specs/data-durability/spec.md・design.md
- 根拠: `scripts/wording.py` → spec.md:219（Scenario「バックアップの状態の口は画面のログインにだけ返したまま」）、design.md:9・108・224。D1 の見出し（design.md:33「新しい読み出しの口」）も同じ。正典の Requirement の名前「…画面のログインが要る口とログで読める」を引くところは除く
- kind: technical
- 提案: 新しく書いた所は「エンドポイント」（`GET /backup-status`）に直す。Scenario の名前を変えたら tasks.md:60 の名指しも直す

---

## 観点ごとのまとめ

- 観点 1（deep の決定が正典に写っているか）: Q1〜Q6 の推奨は、どれも spec の Requirement と Scenario に写っている（Q2 の 50 時間・起動の後の待ち 2 時間・途中の 24 時間は数値つきの Scenario がある）。食い違いは R2（Q6 の問いの文と spec）と R16（premises の冒頭）。要件定義書は差分に無い（`git diff main --stat` に `docs/requirements.md` が無い）。凍結の後の新しい約束は正典の delta にだけ書かれている
- 観点 2（検証できるか）: R1・R6・R8・R10・R11・R17・R18
- 観点 3（置き場）: R9（design にある文面と扱い）・R15（依頼の capability）。proposal の Capabilities と `specs/` のディレクトリは一致する。specs に関数名・列名・crate 名は無い（`ASHIATO_BACKUP=off` は設定の名前、`backup_stale` などは応答の値）
- 観点 4（tasks が検証を持つか）: R6・R7・R13・R19。どの task にもコマンドと終了条件、`-- --list` の下限がある。依存の順（1 → 2 → 3 → 4 → 6/7/9/10）は合っている。名指しの下限の本数は、いまある試験の数（`ch35_watch_run_` 19 本・`ch35_`（PC）93 本・`st56_` 68 本・`st30_` 256 本・`st44_` 24 本・`ch35_api_` 8 本・`Ch30StorageNoticeTest` と `Ch35OutageReasonTest` 各 11 本・`ch35-outage-band.spec.ts` 9 本）を超えていない。人間の確認待ちは 12.1 に理由（物理: device）つきで書かれている
- 観点 5（change の依頼との一致）: 「完了の判定」は書かれていて、deep の推奨と specs に合っている。「壊してはいけないもの」は既存の試験の回帰で守る形になっているが、外の中継（R11）と CH30 のサーバ側（R19）が抜けている。依頼の「どこまで」（失敗が続いたら知らせる）を越える種類（選んだ置き場に届かない・状態を読めない）・画面の帯・台帳は、deep の Q1・Q3・Q6（答え待ち）に決定の場所がある
- 既存コードとの照合: design の Context と premises の記述は、`backup/mod.rs`（60 秒ごとの見直し・`BOOT_WAIT` 10 分）・`run.rs` の `StatusRecord` の欄・`status.rs:141-154` の `read_record`・`lib.rs:4274-4310` の `/outages`（`WarmingUp` / `Ready`、`judge_and_record` の助言ロック）・`collector_scope.rs` の `COLLECTOR_ALLOWED`・`LocationService.kt:1453`/`:1462`・`runtime.rs:829`/`:846-858` の `poll_outages`（送り先が開いている・測り直しでない）・`watch.rs:157` の `run_once`・`toast.rs` の札・`Root.tsx:21-29` の `Bands`・`tools/stack.sh:108` と合っている。合わないのは R3（壊れた記録の書き直し）・R4（別の糸）・R13（判定の前に抜ける道）・R14（ST44 は archive 済み）

## 観点 6: 該当なし（`spec --answers` ではない。第 1 回の先読み）

## 観点 7: 該当なし（spec_overlap.py candidates が 0 件）

確かめた範囲: origin/main で走っている change は `ch21-trial-use-before-verify` と `ch31-shared-nav-plain-words`。CH31 は `browsing-views` に「上の帯の下・見出しの上に並びを置く」と「画面の見える文字に内部の名前を出さない（全画面の e2e）」を足すが、Requirement は重ならない。CH39 の帯は `Root.tsx` の `Bands` に入るので、コードの上では CH31 の並びと隣り合い、CH31 の全画面の e2e にもかかる（帯の文面は「バックアップが取れていません」などで、内部の名前を出さない）。spec の前提にはならない。

## 観点 8: R20。ほかに、正典にある語（組・札・見張り・覚え）は既存の Requirement と同じ使い方で、新しい言い換えは見つからなかった

## 観点 9: 該当なし（`explain.md` が無い）
- 処置: fixed design.md —— 新しく書いた「口」を「エンドポイント」などに直し、Scenario を「バックアップの状態のエンドポイントは画面のログインにだけ返したまま」に改名した（tasks 4.1）。正典の Requirement の名前の引用は残した

