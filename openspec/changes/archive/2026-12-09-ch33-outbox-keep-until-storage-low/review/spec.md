# CH33 の仕様の独立レビュー（spec --draft・第 1 回の推奨で書いた版）

対象: `openspec/changes/ch33-outbox-keep-until-storage-low/`（proposal・specs 2 本・design・tasks・deep.md・deep-questions.json・premises.md・review/deep.md）と
`docs/changes/CH33.md`。正典 `openspec/specs/device-collection/spec.md`・`openspec/specs/collection-coverage/spec.md` と突き合わせた。
本人の答えはまだ無いので、deep.md の「（答え待ち・推奨: …）」を答えとして読んだ。依頼の「決定済み」「確認済みの事実」は聞き直さない前提で見た。

## 機械の検査（先に写す）

| コマンド | 結果 |
|---|---|
| `openspec validate ch33-outbox-keep-until-storage-low --strict` | rc=0（valid） |
| `python3 scripts/check_chain.py .` | rc=0（chain: OK。warn 1 件は FR-109 で、この change に関係しない）。要件はまだ触っていないので通っている（→ R2） |
| `python3 scripts/check_scenarios.py . ch33-outbox-keep-until-storage-low` | rc=1。担保なし 26 件は全部この change の新しい Scenario で、tasks の Global Constraints が挙げる「新しく印を置く 26 本」と一致する（上流では想定どおり）。「spec に無い Scenario を指す印」は warn に留まり、rc には効かない（→ R10） |
| `python3 scripts/review_triage.py . ch33-outbox-keep-until-storage-low` | rc=1。`review/deep.md` の処置の書式で 20 件 FAIL（→ R7） |
| `python3 scripts/spec_overlap.py candidates . ch33-outbox-keep-until-storage-low` | `[]`（0 件） |

突き合わせに使った手作業: 正典と delta の Requirement ごとに Scenario の名前と本文を比べた（`difflib`）。
MODIFIED 6 本（device-collection 5・collection-coverage 1）は Scenario を 1 本も落としておらず、本文の差分も proposal の申告どおり。
REMOVED 3 本で正典から消える Scenario はちょうど 14 本で、tasks の「印を消す 14 本」と一致する。

---

## R1. ST50 の「送る前に契約の版を確かめ…」の Requirement が、「90 日・2 GB の上限を掛ける」本文と「90 日を超えると捨てられる」Scenario を正典に残す（新しい ADDED と食い違い、Task 10.1 の全単体も落ちる）（重大度: 高）
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/specs/device-collection/spec.md
- 根拠: 正典 `openspec/specs/device-collection/spec.md:2377`「契約の版で手元に残した記録にも、保持の上限（積んでから 90 日・2 GB）と破棄の報告を今どおり掛ける」・`:2430-2433` Scenario「契約の版で残した記録も 90 日を超えると捨てられ、破棄として報告される」。どちらも delta に無く（MODIFIED / REMOVED どちらにも入っていない）、archive 後も正典に残る。
  delta `:22-25` の ADDED Scenario「端末に積んでから 90 日を超えた記録も捨てられない」と真っ向から食い違う。
  この Scenario の印は `collector-android/app/src/test/kotlin/dev/ashiato/collector/St50SenderTest.kt:348-368` にあり、`AgeClock.DAY_MS * 90 + 60_000` 進めて `Retention.enforce()` が 1 件捨て、理由 `age` の下書きができることを確かめている。tasks はこの試験に触れず（Global Constraints の「消す 14 本」にも Task 2〜7 にも無い）、
  実装後は Task 10.1 の `:app:testDebugUnitTest` が落ちる。proposal `:50` の「90 日・2 GB を言い直している Requirement 5 本を MODIFIED」の数え上げからも漏れている。要件の側でも FR-125 の ★ 2026-10-25（`docs/requirements.md:1145`「C-01 が手元に残した記録には FR-8 / FR-9 の上限（90 日・2 GB）を掛ける」）が同じことを言っている
- kind: technical
- 提案: この Requirement を MODIFIED に入れ、本文を「端末の空きが足りないときの破棄と破棄の報告を今どおり掛ける」に、Scenario を「契約の版で残した記録も期限では捨てられず、空きが足りないときは捨てられ破棄として報告される」の形に書き直す（名前を変えるなら消す印に数える）。
  Task 3 か Task 6 に `St50SenderTest.kt` の当該試験の書き直しを足し、検証に `--tests "*St50SenderTest*"` を入れる。FR-125 の ★ も R2 の置き換えの対象に足す
- 処置: fixed 2.1

## R2. 依頼の本人の決定「FR-8・FR-9・NFR-7 の先頭に置き換えの 1 行を足す」が、問い・タスク・完了の判定のどれにも着地していない（proposal の地の文の「未解決」だけ）（重大度: 高）
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/proposal.md
- 根拠: `docs/changes/CH33.md:25`（決定済み: 「要件の該当項目の先頭に「→ CH<NN>（日付）で openspec/specs/… に置き換え」の 1 行を足し、以後は spec を正とする（★ は足さない）」）/
  proposal `:21-23`（入れていない・入れ方は本人が決める）/ `deep-questions.json` に該当する問いが無い / tasks.md に `docs/requirements.md` を書き換えるタスクが無い / `CH33.md:49-58` の完了の判定にも無い。
  検査の側: `scripts/consistency_triage.py:135-140` は、最新の監査の基準より後に変わった要件の項目について「最も新しい ★ の行がその監査のファイル名を書いている」ことを求める。★ を付けない 1 行はこれに当たって必ず落ちる（呼び出し元の実測どおり）。
  さらに `scripts/review_triage.py` の観点 4 は、deep.md の「要件へ戻すもの」に挙げた項目に ★ と日付を求めるので、そちらに載せても同じく ★ が要る。いま `check_chain.py` が rc=0 なのは、要件にまだ何も足していないからでしかない
- kind: conflict
- 提案: 本人に返す扱いは妥当（★ を付けて監査を回すのは本人の「★ は足さない」と食い違い、「→ CH」の行を通す道を検査に足すのは harness2 の変更で、どちらもこの席では決められない）。ただし地の文のままだと答えの 1 枚に出ず、決めないまま archive まで進みうる —— その場合、要件の FR-8・FR-9・NFR-7（と R1 の FR-125）は 90 日・2 GB と言い続け、正典と食い違ったまま残る。
  (1) 深掘りの問い（失うものは無いので推奨つきの B。選択肢は「整合の確認を回して ★ を付ける」/「harness2 に『→ CH<NN>』の行を通す道を足し、それが入るまでこの change の archive を待つ」）か GO 資料の「未解決」に名指しで出す、
  (2) tasks に要件の 1 行を足すタスク（検証例: `bash -c 'test "$(grep -c "→ CH33" docs/requirements.md)" -ge 3 && python3 scripts/check_chain.py .'` rc=0。決まるまで「人間の確認待ち」の印）を置く、
  (3) `CH33.md` の完了の判定に 1 行足す
- 処置: fixed D14 仮

## R3. Q4 の推奨の文言「未送信が不足の主な原因のときだけ」と、spec が書いた規則「未送信のバイト ≥ 不足分」が違うことを言っている（本人はこの文言を見て、取り消せない決定に答える）（重大度: 高）
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/specs/device-collection/spec.md
- 根拠: `deep-questions.json` の Q4（kind: irreversible / loss: discarded）推奨の label「未送信が不足の主な原因のときだけ、下限に戻すのに要る分だけ古い順に捨てる」・図「A: … → ここでは捨てない」（写真が大半で未送信は小さい絵）・harm.unknown「『主な原因』とみなす割合…は決めていない」/
  delta `:6-8`（空き < 下限 かつ 未送信のバイト ≥ 不足分 なら、不足分だけ捨てる）/ `:39-43` Scenario「空きの不足が未送信のせいでないときは 1 件も捨てない」の条件は「未送信 1 GB < 不足 1.5 GB」だけ。
  spec の規則では、写真が 100 GB・未送信が 1 GB で、写真のせいで空きが下限を 0.5 GB 切ったときも未送信を 0.5 GB 捨てる。これは「主な原因のときだけ」と読んだ人の予想と違う。proposal `:13` の言い換え（捨てても下限に戻らないときは捨てない）の方が spec に合っている
- kind: irreversible
- loss: discarded
- 提案: どちらの規則にするかは本人が Q4 で決める（取り消せない決定なので、この席でも呼び出し元でも閉じない）。そのために、本人に見せる前に Q4 の推奨の label と図を spec の規則の言葉に揃える（例「捨てれば空きが下限に戻るときだけ、戻すのに要る分だけ古い順に捨てる（未送信を全部捨てても戻らないときは捨てない）」）。「主な原因」の意味のまま行くなら、spec に割合の条件と、それを確かめる Scenario（写真が大半で、未送信を捨てれば戻る場合）を足す。
- 処置: escalated

## R4. 「サーバが受け取らない記録が N 件あります」の条件が「積んでから 24 時間を超えた未送信」だけで、断られていない溜まりを送っている途中を除いていない（重大度: 中）
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/specs/device-collection/spec.md
- 根拠: delta `:90-91`「WHILE 最後に届いた時から 24 時間以内で、端末に積んでから 24 時間を超えた未送信の記録がある THE SYSTEM SHALL 『サーバが受け取らない記録が N 件あります』」。断られたかどうかを条件に持たない。
  24 時間を超えて届かなかった後に送れるようになると、最初の 1 回で最後に届いた時が新しくなり、溜まりを古い順に送り切るまでの間（正典 `:206-209` は 90 日ぶんでも 1 時間以内に送る前提）は「24 時間を超えた未送信」が何千件も残る。その間に 8〜21 時の契機が来れば、本文の条件どおりでは断られていない記録について「受け取らない記録」が音つきで出うる（実際に出るかは、送り切りの途中に契機が来るかと、2 つの知らせが「地方時の 1 日に 1 回」を共有するかに依り、後者は本文 `:92` も D7（仮）も決めていない）。
  Scenario `:164-168` は「断られ続ける記録 3 件」だけを置いており、この場合を区別しない
- kind: daily
- 提案: 条件を、S-01 が 1 件ごとの結果で断った記録（いまの「飛ばす」扱いの記録）に限る。Scenario「24 時間を超えて溜まった記録を送り切る途中では『サーバが受け取らない記録』を出さない」を足す。数え方を D5（仮）に足す。2 つの知らせが 1 日 1 回を共有するか別に数えるかも本文に書く
- 処置: fixed D5 仮

## R5. 「サーバに届いていません」の 24 時間の起点が、本文（最後に届いた時と最も古い未送信の遅い方）と Scenario（最後に届いた時から）で違う（重大度: 中）
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/specs/device-collection/spec.md
- 根拠: delta `:88`「最後に届いた時と未送信の最も古い記録を積んだ時の遅い方（…）から 24 時間を超えている」/ Scenario `:122-126`「最後に届いた時から 23 時間 59 分後と 24 時間 1 分後」・`:144-147`・`:154-157` はどれも最後に届いた時だけを起点に書き、未送信をいつ積んだかを決めていない。
  ふつうは最も古い未送信は最後に届いた後に積まれるので、本文の「遅い方」は積んだ時になり、24 時間 1 分後の契機では 24 時間を超えていないことがある（積んだのが届いた 2 分後なら 23 時間 59 分）。Scenario と本文のどちらに合わせた実装でも、もう一方で落ちうる。
  「遅い方」の規則は design D5（仮）（`design.md:54-60`）にも、深掘り Q6 の推奨（「最後にサーバへ届いた時から 24 時間」）にも無い
- kind: technical
- 提案: どちらかに揃える。「遅い方」を残すなら、D5（仮）にその理由を書き、各 Scenario の GIVEN に「最も古い未送信は最後に届いた時より前に積まれている」のように積んだ時を書く。さらに「最後に届いてから 3 日後に積んだ記録は、積んでから 24 時間までは鳴らさない」の Scenario を足す
- 処置: fixed D5

## R6. 「壊してはいけないもの」6（端末の時計の飛びで日数が狂わない）を守る Scenario が正典から消える（重大度: 中）
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/specs/device-collection/spec.md
- 根拠: `docs/changes/CH33.md:46`「常駐の通知の『未送信 N 日』の表示と、端末の時計の飛びで日数が狂わないこと（`AgeClock`）」/
  REMOVED で消える Scenario のうち `時計が先へ飛んでも 90 日の側では捨てない`・`再起動をまたぐ長い空白は 90 日に数えない`・`再起動をまたぐ 30 日以内の空白は 90 日に数える`・`再起動をまたいで時計が戻っても経過は減らない` が時計の扱いを固定していた（印は `ElapsedClockTest.kt:26,36,49,62`）。
  tasks `:17` は印だけを消して試験は「残してよい」としている。新しい本文 `:98` は 30 日の空白と時計の戻りを SHALL で言うが、Scenario は前進の 1 本（`:159-162`、しかも 24 時間の判定の側だけ）しかない。常駐の通知の日数が時計の飛びで狂わないことを確かめる Scenario は無い
- kind: technical
- 提案: 新しい「サーバに届いていない…」の Requirement に、常駐の通知の日数についての Scenario を 3 本足す（時計が先へ飛んでも日数が増えない / 再起動をまたぐ 30 日を超える空白は数えない / 再起動をまたいで時計が戻っても日数が減らない）。`ElapsedClockTest` の 4 本の印は消さずに、その名前へ付け替える（tasks の 26 本と 14 本の数え直しも合わせる）
- 処置: fixed 4.1

## R7. `review/deep.md` の処置が `review_triage.py` の書式に合わず 20 件 FAIL する
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/review/deep.md
- 根拠: `python3 scripts/review_triage.py . ch33-outbox-keep-until-storage-low` rc=1。
  R1・R2・R9・R10 は loss: discarded なのに `fixed`（escalated か、provisional.jsonl に載せた仮だけ）/ R5（daily）・R8（conflict）は印の無い fixed / R3 は `deferred spec:`（`ST<NN>` でない）/ R6 は指す先が D<n> でない / R1・R2・R4・R5・R8・R9・R11 は `fixed:` の後の値が D<n>・<x.y>・change 直下のファイル名のどれでもない
- kind: technical
- 提案: 例: R1・R9 → `escalated`（deep.md の Q4・Q8 に R1・R9 を書く）、R2・R10 → `escalated`（Q6 と premises / Task 1 に名指し）、R3 → `fixed D11 仮`（kind を conflict のまま）、R5 → `fixed D9 仮`、R6 → `fixed D7 仮`、R8 → R2 と合わせて `escalated`、R4・R11 → `fixed deep-questions.json`。直したら `review_triage.py` が rc=0 になることを確かめる
- 処置: fixed review/deep.md

## R8. 観測できる振る舞いが design と印の無い試験だけにあり、正典に入らない（重大度: 中）
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/design.md
- 根拠:
  - D1（仮）`design.md:25`「空き容量を読めなかったときは、その契機では 1 件も捨てない」—— 捨てる / 捨てないの振る舞い。tasks `:43` は「印なし」の試験だけ
  - D4（仮）`:50`・D13 `:114`「更新の前に端末に残っていた送る前の `age` の報告をそのまま送る」—— 「壊してはいけないもの」3 の携帯の側。tasks `:54` は印なしで、Task 3 の検証の下限 `-ge 20`（`:55`）はいまの `DropReport*` の 24 本（DropReportTest 17・DropReportContractTest 2・DropReportSendTest 5）より低く、この試験を足さなくても通る
  - D9（仮）`:86-87`「夜に捨てた件数は朝に出る」「通知の許可が無い・種類を切られているときは印を付けない（許可が戻ったら出る）」—— 前者は spec 本文 `:188` にあるが Scenario が無い（tasks `:77` は印なし）。後者は空きと捨てた知らせについては本文にも無い
  - D6（仮）`:65`「前の `retention` の通知の種類を起動時に消す」—— 端末の通知の設定の一覧に見える（tasks `:84` は印なし）
  - `archive` は main specs しか写さないので、どれも正典から落ちる
- kind: technical
- 提案: それぞれを spec の SHALL と Scenario にする（例「空き容量を読めない契機では 1 件も捨てない」「更新の前に積んだ理由 `age` の送る前の報告は、更新の後もそのまま送られる」「21 時から次の 8 時のあいだに捨てた件数は次の 8 時以降の最初の契機で出る」「通知の許可が無い間は空きの知らせを出したことにしない」）。tasks の印なしの試験に印を付け、Task 3 の下限を今の本数に足す本数で決め直す
- 処置: fixed 3.1

## R9. Task 2 の検証が、後の Task（3・4・6・7）の書き換えを先にやらないと通らない
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/tasks.md
- 根拠: Task 2（`tasks.md:38`）は `RetentionPolicy` から `maxAgeMs`・`maxBytes`・`alertAgeMs` を消し、検証 `:46` で `! grep -rnE "maxAgeMs|alertAgeMs|90 \* AgeClock" collector-android/app/src/main` を求める。
  ところが `LocationService.kt:1629`（「あと N 日」の計算。Task 6 で消す）と `Retention.kt:170`（`RetentionNotifier` の 83 日。Task 4）が main に残る。
  試験の側でも `DropReportTest.kt:126`・`UnreadableLineTest.kt:80`（Task 3）と `OriginalLedgerTest.kt:47,71,106,121,189`（Task 7。`:47` は Task 7 が名指ししない Scenario `原本の送り待ちは 90 日を過ぎても捨てない`（印 `:44`）の試験）がこれらの欄を使う。
  単体の試験は試験の置き場全体を組み立てるので、Task 2 の `--tests "*RetentionTest*"` も組み立てで落ちる
- kind: technical
- 提案: Task 2 に「消す欄を使う main と test の箇所をすべて同じ Task で直す（知らせの文と 83 日の判定は消すだけにして、新しい知らせは Task 4・6 で足す）」と書く。または欄を消すのと grep の検証を Task 6 の後ろへ移す。Task 7 の対象に `OriginalLedgerTest.kt` の欄を使う試験を全部名指しする（`原本の送り待ちは 90 日を過ぎても捨てない` を足す）
- 処置: fixed 2.1

## R10. Task 10.1 の「消える印 14 本が残っていないことを `check_scenarios.py` で見る」が、検査の働きと合わない
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/tasks.md
- 根拠: `tasks.md:113-114`。`check_scenarios.py` は spec に無い Scenario を指す印を `[warn] spec に無い Scenario を指す印` として出すだけで、rc に効かない（今回の実行で warn が 70 件超あっても FAIL は担保なしの 26 件だけ）。14 本の印が残っていても検証は通る
- kind: technical
- 提案: 検証に `bash -c '! grep -rnE "Scenario: (端末に積んでから 90 日を超えた記録は捨てられる|90 日に届かない記録は捨てられない|…14 本…)$" collector-android/app/src'` rc=0 を足す（R6 で付け替える 4 本は除く）
- 処置: fixed 10.1

## R11. ST50 の Requirement を REMOVED + 改名した ADDED にした根拠「OpenSpec は MODIFIED で Scenario を落とせない」が誤り
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/specs/device-collection/spec.md
- 根拠: delta `:822`（Reason）・proposal `:49`。ハーネス自身が MODIFIED を「Requirement の全文を書き直す（落とした Scenario は消える）」と扱っている（`scripts/check_scenarios.py:100-101`、`scripts/spec_merge.py:7`「`openspec archive` は正典の同じ名前の塊を丸ごと置き換える」）。
  改名すると、PC 側の対の Requirement（`openspec/specs/desktop-collection/spec.md:1059`「PC は契約の版で記録を手元に残している間、…」）と名前がずれ、今後この Requirement を MODIFIED する change は `spec_merge.py` の 3-way を通らず、古い名前のままでは当たらなくなる。改名は依頼の範囲にも無い
- kind: technical
- 提案: 元の名前のまま MODIFIED にし、7 日前の知らせの文と Scenario 2 本を外し、`更新を待っている間は「サーバに届いていません」を出さない` を足す（消える印と新しい印の数は変わらない）。R1 の Requirement と同じ節に並べる
- 処置: rejected: `openspec archive` は MODIFIED で正典の Scenario の名前が消えると断り（`scripts/spec_merge.py:7`「守りは「正典にある Scenario の名前が消えたら落ちる」だけ」）、同じ名前を ADDED と REMOVED に並べると `openspec validate ch33-outbox-keep-until-storage-low --strict` が「Requirement present in both ADDED and REMOVED」で落ちる（2026-12-06 に試した）。7 日前の知らせの Scenario 2 本を落とすには改名が要る

## R12. 決めた数値・規則のうち、Scenario に出ないものがある（重大度: 低）
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/specs/device-collection/spec.md
- 根拠:
  - 21 時の境: 本文 `:92` は「8 時から 21 時」だが、Scenario は 22 時起点（`:144-147`）だけ。D7（仮）`design.md:71` の「21:00 未満」を確かめる Scenario が無い
  - 全容量に比例: 本文 `:9`「空きの下限を、端末の全容量に比例する値にする」。どの Scenario も「空きの下限が 2 GB」と下限を与えるだけで、全容量から下限が決まることは確かめない
  - 原本の打ち切り: 本文 `:223` と Scenario `:235-239` は「打ち切りまでの日数」とだけ書き、7 日は正典にも delta にも無い（`OriginalUploader.kt:13`・ST09 の D9（仮）だけ）
  - 原本の欠けの理由: 新しい Scenario `:239` が理由「記録が届かなかった」（`record_missing`）を出すが、MODIFIED の本文 `:697` の理由の列挙に無い
- kind: technical
- 提案: 「20 時 59 分に条件を満たすと出て、21 時 1 分に満たすと次の 8 時に回る」の Scenario、「全容量 128 GB と 64 GB の端末で下限が 2 対 1 になる」の Scenario（比率の値は D2（仮）のまま）を足す。原本は「7 日」を本文に書くか、Scenario に日数を入れる。`:697` の列挙に「記録が届かないまま打ち切った」を足す
- 処置: fixed 4.1

## R13. 正典のほかの Requirement と文書に「90 日・2 GB」「保持の上限」が残る（重大度: 低）
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/proposal.md
- 根拠: 正典 `openspec/specs/device-collection/spec.md:2764`（送り先の保留の Requirement の SHALL「保持の上限（FR-8）は今どおり当たる」）・`:600`（「WHILE 端末の未送信が保持の上限に近い量である」）・`:151`（Scenario「保持の上限を超えていない状態で」）・`:1407`（「未送信の 2 GB を位置と取り合わない」）。
  delta の MODIFIED の本文にも `:317`「保持の上限の対象にせず」・`:488`「保持の上限と破棄の報告」が残り、REMOVED の後は「保持の上限」が何を指すか正典で定まらない。
  `docs/network.md:43`「90 日・2 GB を越えた分は捨てる」は深掘りの R8 が挙げたが、Task 8（`docs/collector-contract.md` だけ）にも proposal `:61-63` の「直さない説明」にも無い。
  `premises.md:16` と proposal `:63` は「129,600 件・1.9 GB」を 90 日ぶんと書くが、`design.md:101` と正典 `:607` は 129,600 件を約 94 MB としている（1.9 GB は別の Scenario の量）
- kind: technical
- 提案: `:2764` の SHALL は MODIFIED で「端末の空きが足りないときの破棄は今どおり当たる」に直す（R1 と同じ扱い）。MODIFIED の本文の「保持の上限」は「端末の空きが足りないときの破棄」に揃える。残りは proposal の「直さない説明」に名指しで足すか Task 8 に足す。premises と proposal の量を「129,600 件・約 94 MB」に直す
- 処置: fixed proposal.md

## R14. 「出来事の時刻でなく積んだ順で捨てる」を確かめる Scenario が無くなる（重大度: 低）
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/specs/device-collection/spec.md
- 根拠: 本文 `:7`「端末に積んだ順が古い記録から」。消える Scenario「出来事の時刻が古くても積んだばかりの記録は捨てられない」（正典 `:355-358`）が、出来事の時刻と積んだ順の違いを固定していた。新しい `:32-37` の「取り除かれたどの記録も、残ったどの記録より先に積まれている」は、出来事の時刻の順と積んだ順が同じ試験の材料なら、出来事の時刻で並べる実装でも通る。過去の写真をまとめて積んだとき（ST09）に、空き不足でそれが先に捨てられるかどうかが決まらない
- kind: technical
- 提案: Scenario「出来事の時刻が 3 年前で、積んだのが最も新しい記録は、空きが足りずに捨てるとき最後まで残る」を足す
- 処置: fixed 2.1

## R15. 1 つの Scenario に主張が 2 つあるものがある（重大度: 低）
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/specs/device-collection/spec.md
- 根拠: `:32-37`（捨てる量 AND 捨てる順）/ `:134-137`（1 日に 1 回 と 通知の欄に 1 通）/ `:27-30`（未送信に残る と 次の契機で再び送られる）/ `:215-218`（1 通・800 件・音は 1 回）
- kind: technical
- 提案: 量と順は別の Scenario にする（順は R14 と合わせる）。ほかは片方だけが通ったときに見分けられるよう、必要なら分ける
- 処置: fixed 4.1

## R16. 新しく書いた文に、一般的な技術用語の言い換えとハーネスの内部の呼び名がある（重大度: 低）
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/specs/device-collection/spec.md
- 根拠: 新しい Scenario の「保持の見回りが走る」（`:35`・`:42`・`:48`・`:54`・`:60`。定期の保持の処理のこと）、「音の鳴る通知の種類」「この知らせの通知の種類を本人が切っている」（`:126`・`:96`・`:198`。Android の通知チャネルのこと。premises は「通知チャネル」と書いている）。
  design の新しい文の「印」（`design.md:85`・`:87` の「出した印」、`:41` の「印を付け」）・「区切り」（`:8`・`:41-42`。1 MB の segment ファイル）。`scripts/wording.py` の「口」の指摘はどれも正典から移した文なので数えない
- kind: technical
- 提案: 「保持の処理（5 分ごとの送信の前）が走る」「通知チャネル（音の鳴る重要度）」「出したことを記録するファイル」「1 MB ごとの区切りのファイル（segment）」のようにふつうの語で書く
- 処置: fixed design.md

## R17. Task 8 の否定の検証が、全角の括弧の「（2 GB）」と 612 行の「7 日」に当たらない（重大度: 低）
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/tasks.md
- 根拠: `tasks.md:101` の `! grep -nE "90 日・2 GB|記録が 7 日届かなかった|\(2 GB\)"`。`docs/collector-contract.md:807` は「`bytes`（2 GB）」で全角の括弧なので `\(2 GB\)` に当たらず、「`age`（積んでから 90 日）」も見ていない。
  同じ文書の `:612`（原本の受け口の `409` の表「最初の `409` から 7 日続いたら原本の欠け `record_missing`」）は D10（仮）で条件が変わるのに、Task 8 の 3 か所に入っていない
- kind: technical
- 提案: 否定の grep を `（2 GB）` と `積んでから 90 日）` を含む形にし（あるいは `grep -nE "2 GB"` が 0 件）、`:612` を Task 8 の直す箇所に足す（「記録が端末の未送信に無いまま最初の `409` から 7 日続いたら」）

- 処置: fixed 8.1
---

## 観点ごとのまとめ

- 観点 1（deep の決定が正典に写っているか）: Q1・Q2・Q5〜Q8 の推奨は specs と design に写っている（Q1 → `:13`・MODIFIED 2 本・collection-coverage `:10`、Q2 → `:92`・`:126`、Q5 → `:92`・`:144-147`、Q6 → `:88-91`・`:164-168`、Q7 → `:181-218`、Q8 → `:220-239`）。Q3 は tasks 11.1 に写っている。
  Q4 は文言と規則が食い違う → R3。依頼の決定「要件に 1 行」→ R2。Q6 の数え方の起点 → R5。数値 → R12
- 観点 2（検証可能か）: R4・R5・R12・R14・R15
- 観点 3（置き場）: R8・R11。specs に実装の名前は無い（`:355` の `Retention.kt` は正典から移した 2026-09-18 の補足の文）。proposal の Capabilities・specs のディレクトリ・`CH33.md` の capability・INDEX の割当（`docs/stories/INDEX.md:99,102`）は一致し、前倒しは無い
- 観点 4（tasks の検証）: R9・R10・R8（Task 3 の下限）・R1（St50SenderTest）。名指しの試験ファイルと既存の印の置き場はすべて実在する（RetentionTest・RetentionNotifierTest・St50ContractNoticeTest・OriginalUploaderTest 30 本→下限 32・OriginalLedgerTest・DropReportTest・DropReportContractTest・UnreadableLineTest・LocationServiceClockTest・St56SetupNotifierTest・LocationServiceTest・RetentionInstrumentedTest）。
  `cargo test -p ashiato-server drops` は `drops.rs` 12 本・`drops_tests.rs` 15 本に当たり、`-- --list` の下限 15 は満たせる。
  **e2e は要らない**: `web/` に差分を置かず、画面は破棄の理由を「2 GB」などの言葉で出していない（`web/src` に該当の文字列が無い）。変わるのは携帯の通知だけで、人間の確認待ちは 11.1 の 1 本（物理: device）に限られている。Task 10.2 の `RetentionInstrumentedTest` は、新しい規則ではエミュレータの本物の空き容量を読む（1.9 GB を置く試験 `RetentionInstrumentedTest.kt:163-174`）。pixel_6 の既定の AVD なら全容量の 2 % を切らないと見込むが、確かめてはいない
- 観点 5（change の文書）: `CH33.md` の完了の判定は書かれており、Task 4 の 11 本・Task 2 の 3 つの場合は specs と一致する。要件の 1 行（R2）が完了の判定に無い。
  「壊してはいけないもの」: 1（破棄の報告の形）は MODIFIED と `DropReportContractTest` で、2 は生存信号・破棄の報告・原本の欠けの報告・退避先の Scenario で、3 は Task 10.1 の差分の検査と `cargo test drops` で、4 は移した Scenario と Task 10.2 で、5 は ST50・ST56 の試験で、7 は「原本は未送信の置き場の大きさを増やさない」で固定されている。
  6 は Scenario が消える → R6。3 の携帯側（前の版の `age` の下書きを送る）は印が無い → R8。依頼の範囲を越えるもの（Q7 の空きの知らせ・Q8 の原本）は深掘りに問いがある
- 観点 6: 該当なし（`spec --draft`。答えの写しの確かめではない）
- 観点 8: R16

## 観点 7: 走っている change との前提関係
- ch30-store-video-originals / 画像の原本は写しを作らず、送るときに端末から読んで D-02 へ送る: 前提（この change はこの Requirement を MODIFIED で丸ごと書き直し（本文の「90 日かつ 2 GB」の 2 文を空きの規則に変える）、相手は同じ Requirement を REMOVED にして同じ 2 文を「端末に積んでから 90 日かつ 2 GB」のまま新しい名前の ADDED へ移す。相手が先なら MODIFIED の先が無く archive が落ち、こちらが先なら相手の REMOVED が書き直された塊に当たって `spec_merge.py` が止まり、どちらの順でも独立には入らない → R18）
- ch34-collector-send-byte-limit / 到達できるとき未送信の記録をまとめて送る: 独立（この change はこの Requirement を delta に持たず、proposal:66 で Scenario の「保持の上限を超えていない状態で」を残すと書くだけ。相手が変えるのは「1 回の送信に載る件数」の定義・413 の扱い・★ の注記・Scenario の WHEN の 413 の除外で、その句（相手の delta:300）は変えない。ただし両者は別の Requirement で絡む → R19）

## R18. CH30 が同じ Requirement を REMOVED にして 90 日・2 GB の文を新しい名前へ移すので、CH33 の MODIFIED がどちらの順でも archive で止まる（requires に CH30 が無い）（重大度: 中）
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/specs/device-collection/spec.md
- 根拠: 自分 `specs/device-collection/spec.md:842-849`（MODIFIED。`:846` で置き場の説明を空きの規則に変え、`:849` の「動画の原本を送らない」と `:863` の Scenario「動画を撮るとメタだけが入り原本は送られない」を残す）。
  相手 `git show origin/docs/ch30-upstream:openspec/changes/ch30-store-video-originals/specs/device-collection/spec.md` の `:389`（同じ名前を REMOVED）と `:149-154`（ADDED「画像と動画の原本は写しを作らず、…」に「端末に積んでから 90 日かつ 2 GB」「90 日・2 GB の上限で捨てない」をそのまま移す）。
  `docs/changes/CH33.md:5` は `requires: []`。`scripts/spec_merge.py:21`（REMOVED で正典が変わった → rc=1）。`python3 scripts/spec_overlap.py check` はこの判定で落ちる
- kind: technical
- 提案: `docs/changes/CH33.md` の requires に CH30 を足す（CH30 は CH29 の後で先に走っている）。CH30 の archive の後に、この change の MODIFIED の先を「画像と動画の原本は写しを作らず、送るときに端末から読んで D-02 へ送る」に変え、
  動画の条項と Scenario は CH30 の版に合わせ、`base/device-collection.md` の塊を取り直す。逆の順（CH30 の requires に CH33）を選ぶなら、CH30 の ADDED に 90 日・2 GB の文を移さないよう CH30 の側で直す
- 処置: fixed deep.md （docs/changes/CH33.md の requires に CH30 を足し、deep.md の「走っている change との順」に記録した。順の付け方で要件は変わらない。MODIFIED の先の付け替えと base の取り直しは、CH30 の archive の後・この change の archive の前に、`spec_merge.py` が止めた所で直す）

## R19. CH34 の ADDED 2 本が、この change が REMOVED にする 90 日の規則と 83 日の知らせを名指して足すのに、この change の proposal・design は CH34 に触れていない（`spec_overlap.py` の網に掛からない）（重大度: 中）
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/proposal.md
- 根拠: 相手 `origin/docs/ch34-upstream` の delta `:99-148`（ADDED「携帯で 1 件だけで送れない記録は、未送信に残し、積んでからの日数では捨てない」。`:103` が Requirement「端末の未送信は、端末に積んでから 90 日かつ 2 GB を上限に保持する」を名指し、`:127` は「後ろの 90 日を超えた記録は捨てられる」）と `:150-196`（ADDED「…大きな記録の件数を知らせる」。`:186` は「83 日に達すると知らせが鳴る」）。
  この change はその 2 本の土台を REMOVED にする（`specs/device-collection/spec.md:1077`・`:1082`）が、名前が違うので候補に出ない（`spec_overlap.py` は相手の ADDED / MODIFIED の名前を自分が含むときだけ拾う）。
  相手の `docs/handoff/CH33.md`（`origin/docs/ch34-upstream`）は、この change に 4 つ（台帳を消さない・常駐の日数から台帳を外す・「サーバが受け取らない記録」の N に台帳の件数を入れる・CH34 が先に archive したら 2 本を MODIFIED で直す）を申し送っている。
  この change の `proposal.md:67-68` の「走っている change との重なり」は ch21・ch29・st45 だけを挙げ、ch30・ch34 が無い
- kind: technical
- 提案: proposal の重なりに ch30・ch34 を足し、design に「CH34 が先に archive したら、archive の前に CH34 の ADDED 2 本を MODIFIED にして 90 日・83 日・理由「2 GB を超えた」に依る文と Scenario を空きの規則に合わせる」と、申し送りの 1〜3 を下流の Task に置くかを書く。
  後から入る側が直す形を相手が既に取っているので、順を固めたいときだけ requires で並べる（固めないなら観点 7 の判定は独立のまま）
- 処置: rejected: 指摘の中身（台帳を消さない・常駐の日数から外す・N に台帳の件数・CH34 が先に archive したら 2 本を MODIFIED で直す）は、CH34 が `docs/handoff/CH33.md` に「後から merge する側が合わせる」として既に申し送っており、CH34 の merge で main に入ればこの change の下流と archive に機械が届ける。合意済みの仕様（proposal・design）に同じことを写すと、本人の答えに依らない変更になって合意を聞き直すことになるので、ここでは写さない。順は固めない（観点 7 の判定は独立のまま）
