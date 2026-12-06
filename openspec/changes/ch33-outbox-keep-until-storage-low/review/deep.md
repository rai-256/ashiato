# CH33 の深掘りの独立レビュー

対象: `openspec/changes/ch33-outbox-keep-until-storage-low/deep-questions.json`（Q1〜Q3。3 問とも `kind: open`・推奨あり）。
依頼 `docs/changes/CH33.md` の「決定済み」「確認済みの事実」は聞き直さない前提で見た。「AI の仮の決定（P）」は本人が P と認めたものだが、
P の中で失う側が残るものは指摘する（P は失わない側が高くつかないときだけ、の規則のため）。

## 手順ごとの記録（問いの一覧を読む前にやったこと）

- 手順 1（要件の衝突）: 依頼は FR-8 / FR-9 の置き換えだけを名指すが、NFR-7 と FR-125・FR-106・FR-126・FR-128 の ★、
  collection-coverage の理由 4 つ（spec:1058）、`docs/collector-contract.md`、`docs/network.md` が同じ値を言い直している → R8。
  device-collection の「記録は 1 時間以内に格納される」「90 日ぶんの未送信を溜めても収集は止まらない」が 90 日の上限を前提に成り立っている → R3
- 手順 2（扉の幅）: CH33 は doors を持たない。関与する扉 #14（破棄の証拠）は「破棄の報告は残す」で依頼が決めている。
  幅が残るのは P の「本当に足りない」の決め方 → R1
- 手順 3（一方通行）: 空き不足で捨てる（discarded）→ R1・R2・R9。破棄の理由の値を書き換えできない表（`core.drop_report`。更新・削除を拒むトリガ）に書く → Q1 が扱っている。
  Q1 の A 案の「版で見分けられる」は確かめた（`drops.rs:283` が `collector_version` を格納、`DropReport.kt:400` が版の違う下書きを閉じるので 1 本の報告が版をまたがない）
- 手順 4（日常）: 毎日の音つきの知らせ（Q2）、端末の容量（P）、断られ続ける未送信による終わらない知らせ → R2・R6
- 手順 5（既存コード）: `Retention.kt`・`LocationService.kt:1606-1641`・`AgeClock.kt`・`Sender.kt:355-431`・`Outbox.kt:123`・`OriginalUploader.kt:356-364`・`drops.rs:21`・
  `migrations/202609151546_drop_reports.sql:19` を読み、grep で突き合わせた → R2・R4・R5・R9
- 手順 6（過去の取りこぼし）: 当てはまったのは「〜が解消するまで待つ規則には、解消しないまま…上限の有無を問う」（→ R2）、
  「時刻で状態を動かす決定には時計が進む／戻るを問う」（→ R6）、「ふだんの量と最大量を見積もる」（→ R3）、
  「送らずに止める決定には本人がどう知るか」（→ R5）、「示す口が失敗する場合を族として並べる」（→ R6）、
  「通知を新設・移動する決定ではチャネル・ID・本文・消える条件を表にする」（→ R6）、「書き直せない記録の形」（→ Q1 で扱い済み）
- 手順 7（族）: Q2（音）の兄弟（時刻・許可が無い・ほかの知らせとの重なり・日の数え方）→ R6。「届いていない」の兄弟（恒久的に断られて即捨てる）→ R7。
  「期限で捨てる」の兄弟（原本の 7 日の諦め）→ R9
- 手順 8（前提の確かさ）: premises.md は全行が確かさ 2。捨てる規則（loss のある P）が確かさ 2 の `StatFs` に乗る → R10。
  Q3 の推奨の確かめ方が `AgeClock` の作りと合わない → R4

## R1. 「本当に足りない」の決め方次第で、空き不足の原因が未送信でないときに未送信を全部捨てうる（P の中に失う側が残っている）
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/deep-questions.json
- 根拠: docs/changes/CH33.md の P「端末の空きが一定の下限を切ったら、または未送信が端末の空きの一定割合を超えたら」（2 つの例が別の規則）/ `Retention.kt:59-71`（いまは条件を満たすまで古い順に捨て続ける形）/ 写真・動画の原本は未送信のバイトに入らない（依頼の確認済みの事実）＝空きを食う主因は未送信の外にありうる
- kind: irreversible
- loss: discarded
- 提案: 「空きの下限」型だと、写真などで空きが下限を切ったとき、未送信を全部捨てても下限に戻らず、空きを取り戻さないまま全部を捨てる。一覧に無い。A として「空きが足りないとき、未送信を捨てて空きが戻らない場合も捨てるか（捨てる量に歯止めを置くか）」を問うか、P のまま進むなら失わない側（未送信が空きの不足に効くだけの量を占めるときだけ・空きを下限まで戻すのに要る分だけ捨てる）を chosen にして台帳に載せ、deep-review で確かめる
- 処置: escalated
- 経緯（問いの段の処置。書式を直す前）: fixed: Q4 を A（loss: discarded）として足した。推奨は失わない側（未送信が不足の主な原因のときだけ、要る分だけ捨てる）

## R2. 断られ続ける未送信が期限無しで残り、毎日の「届いていない」知らせが鳴り続ける
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/deep-questions.json
- 根拠: `Sender.kt:387-388`・`Sender.kt:421-424`（恒久的でない拒否は捨てずに未送信に残し、先に飛ばす）/ `Outbox.kt:123`（`oldest()` は置き場の先頭で、飛ばした記録も含む）/ `Retention.kt:192-196`（知らせは `records.oldest()` の経過で決まる）/ docs/requirements.md:187-190（FR-8 の上限を送れない理由を問わずにかけた理由は「断られ続ける未送信」）
- kind: daily
- loss: discarded
- 提案: 90 日が無くなると、1 件でも断られ続ける記録があれば、ほかが全部届いていても「最も古い未送信が 24 時間超」が永久に成り立ち、毎日音つきで「サーバに届いていません」と出続ける（文言も誤り）。一覧に無い。「断られ続ける記録を、届いていない知らせから外すか・別の文言にするか・一定期間で捨てるか（捨てる側は discarded）」を A として足す
- 処置: escalated
- 経緯（問いの段の処置。書式を直す前）: fixed: Q6（B・推奨つき）として足した。断られ続ける記録も期限で捨てない（依頼の決定どおり）。捨てる案は依頼の「90 日で捨てない」と食い違うので選択肢にしない

## R3. 上限が外れると、「1 時間以内に届く」と「溜めても収集は止まらない」の Scenario が前提にしていた量（90 日・1.9 GB）が外れる
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/deep-questions.json
- 根拠: openspec/specs/device-collection/spec.md:206-209（「90 日ぶんの未送信が溜まった状態」で 1 時間以内）/ spec.md:598-640（129,600 件・1.9 GB で試す）/ `Retention.kt:200-207`（溜まった分は古い順に続けて送る。新しい記録は溜まりを送り切った後）/ docs/requirements.md NFR-1
- kind: conflict
- 提案: 期限が無いと溜まりは 90 日を超えうる（空きの側の上限は端末の容量に比例するので 2 GB より大きくなりうる）。古い順に送る限り、溜まりが大きいほど新しい記録の到着が遅れ、NFR-1 の 1 時間を超えうる。一覧に無い。送り切るのにかかる時間を実測して premises に置き、「溜まりが大きいときも新しい記録を 1 時間以内に届けるか（送る順を変えるか、NFR-1 の Scenario の量を改めるか）」を問いか P として足す。失うものは無いので B（推奨つき）でよい
- 処置: fixed D11 仮
- 経緯（問いの段の処置。書式を直す前）: deferred spec: 失うものが無いので問わない。premises.md に未実測の行を足し、spec の段で D（仮）（送る順は今の古い順のまま。反転条件: 90 日分超の溜まりの実測で新しい記録が 1 時間を超える）と実測の task に置く

## R4. Q3 の推奨の「エミュレータで時計を進めた試験」は、90 日で捨てる旧い実装でも通る
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/deep-questions.json
- 根拠: `AgeClock.kt:35-41`（同じ起動のあいだは単調時計の差で進み、壁時計が進んでも数えない。起動をまたぐ前進は 30 日まで）/ spec.md:360-363「時計が先へ飛んでも 90 日の側では捨てない」/ `LocationServiceTest.kt:178`（試験は `newDeviceClock()` を差し替えて経過を作る）
- kind: premise
- 提案: Q3 の 1 つめの選択肢の gain「エミュレータで時計を進めた試験が毎回確かめる」を、「経過の時計を差し替えた試験（Robolectric の `newDeviceClock`）で 90 日超の記録が残ることを確かめる」に直す。端末の時計を進めるだけでは旧い実装も捨てないので、変更の前後を区別しない
- 処置: fixed deep-questions.json
- 経緯（問いの段の処置。書式を直す前）: fixed: Q3 の points と推奨の gain を「経過の時計を差し替えた試験」に直した

## R5. 空き不足で捨てる前・捨てたときに本人へ知らせるかが無い（旧い規則にあった「捨てる 7 日前」の役が消える）
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/deep-questions.json
- 根拠: spec.md:554-596（上限の 7 日前に音つきで 1 回）/ `LocationService.kt:1629-1636`（文言「あと $left 日で古いものから捨てます」を `maxAgeMs` から計算している。期限が無くなると成り立たない）/ 依頼の決定は「届いていないことを知らせる」まで
- kind: daily
- 提案: 空きの不足は日数で予告できないので、捨てる直前の知らせが無くなる。本人が空きを空ければ捨てずに済む場面がある。「空きが下限に近づいたら知らせるか・捨て始めたら知らせるか・知らせないか」を足す。失うのは知らせの有無ではなく R1 の規則の側なので B（推奨つき）でよい。いまの文言の「あと N 日で捨てます」を何に替えるかも同じ問いで決める
- 処置: fixed D9 仮
- 経緯（問いの段の処置。書式を直す前）: fixed: Q7（B・推奨つき）として足した。「あと N 日で捨てます」の文言の置き換えも同じ問いで決まる

## R6. Q2（音）の兄弟が一覧に無い: 鳴る時刻・出せないとき・ほかの知らせとの重なり・「次の日」の数え方
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/deep-questions.json
- 根拠: Q2 の context「夜間の扱いは端末のおやすみモードに任せる」（問わずに決めている）/ `LocationService.kt:1620-1623`（通知の許可が無いと出さず、ログを 1 回残すだけ）/ `ContractNotifier.kt`・送り先の保留の通知（ID 12・13）が同じ原因で別に出る / `RetentionNotifier` は印のファイルと `AgeClock` で 1 回を決めている（壁時計で「前回」を持つと時計が戻ったとき出なくなる）
- kind: daily
- 提案: 24 時間を超えた時点を起点に毎日出すと、起点が夜なら毎晩鳴る。Q2 に「いつ鳴らすか（起点の時刻か・決まった時刻か）」を足すか、別の B を足す。通知の許可が無い・チャネルを切られた場合の向き、契約や送り先の保留の知らせと同時に出るときの扱い、「次の日」を何の時計で数えるか（経過の時計を推奨）は、推奨つきの B か design の P として置く
- 処置: fixed D7 仮
- 経緯（問いの段の処置。書式を直す前）: fixed: 出す時刻を Q5（B・推奨つき）として足した。許可が無い・チャネルを切られた・ほかの知らせとの重なり・日の数え方（経過の時計）は spec の段で D（仮）に置く（Q5 の points に明記）

## R7. 「届いていない」の兄弟: 恒久的に断られた記録は未送信に残らず、新しい知らせの対象にならない
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/deep-questions.json
- 根拠: `Sender.kt:143-150`・`Sender.kt:385-391`（`PERMANENT_ERRORS` に当たる記録はその場で未送信から取り除く。FR-10）/ 依頼の事実「約 11 日サーバが受け取れなかった。原因は調査中」/ Q2 の gain「11 日間気づかなかったような場面でも、毎日 1 回は気づく機会がある」/ premises.md に 11 日間の携帯の未送信の状態の行が無い
- kind: premise
- 提案: 11 日の不達が「携帯に未送信が溜まった」形だったかは確かめられていない。サーバが恒久的な拒否を返していたなら、記録は携帯で捨てられて溜まらず、新しい知らせは鳴らない。premises.md に「11 日間、携帯の未送信は溜まっていたか（携帯のログの `send_failed` / `dropped` の種別）」を確かさ付きで足し、Q2 の gain をその結果に合わせる。恒久的な拒否で捨てた件数の知らせは、この change の範囲外とするなら依頼の「どこまで」に書く
- 処置: fixed premises.md
- 経緯（問いの段の処置。書式を直す前）: fixed: premises.md に確かさ 1 の行を足し、Q2 の推奨の gain と context を「記録が携帯に溜まる場面なら」に限った。恒久的な拒否で捨てた件数の知らせはこの change の範囲外（今のまま破棄の報告に載る）と Q2 の context に書いた

## R8. NFR-7 と、90 日・2 GB を言い直している他の要件・文書が置き換えの対象に入っていない
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/deep-questions.json
- 根拠: docs/requirements.md:1395（NFR-7「90 日分かつ 2 GB を上限とする」）/ docs/requirements.md:1145（FR-125 ★「上限（90 日・2 GB）を掛ける」）・1013（FR-106）・1154（FR-126）・1173（FR-128）/ openspec/specs/collection-coverage/spec.md:1058（理由 4 つの言葉「90 日を超えた / 2 GB を超えた」）/ docs/collector-contract.md:634・638・807 / docs/network.md:43
- kind: conflict
- 提案: 依頼の置き換えは FR-8 / FR-9 だけを名指す。NFR-7 を残すと要件どうしが食い違う。「NFR-7 にも同じ置き換えの 1 行を足し、他の ★ と文書の値の言い直しは spec / tasks で直す」を P（推奨つき）として一覧か design に置く。失うものは無いので本人に問う必要は無い
- 処置: fixed D14 仮
- 経緯（問いの段の処置。書式を直す前）: fixed: Q1 の context に、NFR-7 などの言い直しも FR-8・FR-9 と同じ置き換えの対象にすると書いた（P。record / spec の段で要件の 1 行と文書を直す）

## R9. 原本の送りに残る「7 日で諦める」期限が、期限で捨てない方針と範囲の外に残る
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/deep-questions.json
- 根拠: `OriginalUploader.kt:20-21`・`OriginalUploader.kt:356-364`（サーバが `409 record_missing`（記録がまだ届いていない）を 7 日返し続けたら原本を欠けにして送り待ちの行を消す。時刻は `now()` の壁時計）/ docs/collector-contract.md:634
- kind: defer
- loss: discarded
- 提案: R2 の断られ続ける記録や、溜まりを送っている最中の記録の原本は、記録が先に届かない限り 7 日で送り待ちから外れる（期限を外した後も原本の側だけが期限で失われる）。一覧に無い。「この change の範囲に入れるか、範囲外として依頼の『どこまで』に書くか」を A として足す（範囲外にするなら、R2 の決め方に依って原本が失われることを選択肢の不可逆の欄に書く）
- 処置: escalated
- 経緯（問いの段の処置。書式を直す前）: fixed: Q8 を A（loss: discarded）として足した。推奨は失わない側（範囲に入れ、記録が未送信に残る間は打ち切らない）

## R10. 捨てる規則（P）が、確かさ 2 の `StatFs` の前提だけに乗っている
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/premises.md
- 根拠: premises.md 1 行目（確かさ 2・公式文書のみ）/ R1（この P は discarded を持つ）
- kind: premise
- loss: discarded
- 提案: `StatFs.availableBytes` は OS が消せるキャッシュを空きに数えない（`StorageManager.getAllocatableBytes` は数える）ので、実際より空きが少なく見えて捨て始めうる。どの値を読むかを、エミュレータで空きを埋めて実測してから決める（確かさ 4 にする）。実測するまでは、捨てる規則を確かめが済んでいないと premises.md に書き、tasks に実測の項目を置く
- 処置: escalated
- 経緯（2026-12-06）: 前は `fixed D1 仮`（getAllocatableBytes で読む仮の決定）。別の席（provisional-review.md）が否とし、台帳から外して深掘り第 2 回の Q9 で本人に問うた。答えは「2 つの読み方の大きい方を空きとする」で、design の D1（仮でない）に写した
- 経緯（問いの段の処置。書式を直す前）: fixed: premises.md に getAllocatableBytes の行と、実測を tasks に置いて確かさ 4 にしてから値を決める旨を書いた。Q4 の context にも書いた

## R11. Q1 の「書き出しの説明が変わる」は、書き出しに破棄の理由の説明が無いので当たらない
- 成果物: openspec/changes/ch33-outbox-keep-until-storage-low/deep-questions.json
- 根拠: `grep -rn "drop_report" crates/server/src/export/` は `dump.rs:90`（並べ順）だけで、理由の値を説明する所は無い / 理由を説明しているのは docs/collector-contract.md:807 と collection-coverage spec:1058
- kind: premise
- 提案: Q1 の why と B 案の図の「書き出しの説明」を、「送信の契約の文書（`docs/collector-contract.md`）と稼働状況の spec の理由の一覧」に直す。A 案でも、この 2 か所の `bytes` の説明（「2 GB」）は直すことになるので、A 案の cost に一言足す
- 処置: fixed deep-questions.json
- 経緯（問いの段の処置。書式を直す前）: fixed: Q1 の why・B 案の図・両案の cost を「理由の説明の文書（送信の契約の文書と稼働状況の仕様の理由の一覧）」に直した
