# impact-review — ch53-chat-message-text

seen: IMP-01 medium, IMP-02 medium, IMP-03 medium, IMP-04 low, IMP-05 medium

## R1 — PC で除外した会話が携帯の通知から入り、衛星へ渡りうることが、分析に帰結として無い
- 対象: impact.findings（無い）・impact.memory・impact.scope.excludes・impact.rules[R2]
- 種類: 新しい帰結
- 指摘: `specs/desktop-collection/spec.md:173` は「携帯の収集アプリに除外の設定は無く、同じ会話は携帯の通知からは残る」と書くが、impact でこれに触れるのは S2 の `lost` の括弧書き（失う量が減る側の書き方）だけで、R2 の `target`「本人が PC で記録しないと決めた相手やアプリ」は守れるように読める。実際は、PC で除外した相手の発言が `c01-message` に残り、「会話」を承認した衛星（外部 AI を含む）へ渡り、渡った分は戻らない。`docs/changes/CH53.md`「壊してはいけないもの」の「除外した対象の文字が、通知の側から入らない」とも当たる。
- 直し方の案: この帰結を IMP（少なくとも medium）にし、memory の data_flow か scope.excludes に「PC の除外は携帯の通知に効かない」を足す。
- 処置: fixed: IMP-06（medium）を足し、scope.excludes と rules[R2] に、PC の除外が携帯の通知に効かないことを書いた

## R2 — 残した会話は本体から 1 件も消せず、書き出しのファイルにも入ることが、形 A と IMP-03 に無い
- 対象: impact.memory・impact.findings[IMP-03].text
- 種類: 新しい帰結
- 指摘: design の Non-Goals と D17 は記録を 1 件ずつ消す操作を作らないと決めており、`record-deletion` で本文を消せる範囲は滞在とその位置の記録だけ。相手の発言や認証番号の通知は一度入ると DB を手で触る以外に消せない。IMP-03 の本文は「衛星に出さない」の画面の話だけで、「消す」は options のラベルにしか出ない。memory の one_way_door は「形が変えられない」「渡った先は戻らない」で、本体に残り続けることを言わない。書き出し（`data-durability`「書き出し」。印と消した滞在の座標つきの記録のほかは全部出る）でファイルになる流れも memory に無い。また「API を直に呼ぶ」は、対象の記録の識別子を画面から知る道が無いことを落としている。
- 直し方の案: memory に「残した発言は本体から消す操作が無く、書き出しのファイルにも入る」を足し、IMP-03 の本文と harm にも「消せない」を書く。
- 処置: fixed: memory に「本体から消す操作が無く、書き出しにも入る」を足し、IMP-03 の題・本文・harm に消せないことと識別子が画面から分からないことを書いた

## R3 — rollback の「できる」は、携帯の版の戻しとサーバの移行の戻しの道が確かめられていない
- 対象: impact.situations[rollback].can
- 種類: 言い切り
- 指摘: (1) Android は versionCode の低い版を上書きで入れられない（`collector-android/app/build.gradle.kts:42` は版ごとに versionCode を上げる）。携帯を前の版へ戻すにはアンインストールが要り、端末の未送信と設定・許可が消える。(2) `ashiato-setup.exe rollback` は「更新の途中」の印がある間だけ働き、無ければ何も替えない（`openspec/specs/distribution/spec.md:3247`）。更新が通った後に `.down.sql` を当てる口はインストーラにもサーバにも見つからず、「移行を戻してから入れ替える」は DB を手で触る作業になる。`docs/collector-contract.md` の「入れ替えの順」は順番を言うだけで、手段を示さない。
- 直し方の案: rollback の can を「更新が通った後に前の版へ戻す用意された手順は無い（携帯は入れ直しで未送信を失う。サーバは DB を手で戻す）」に直し、確かめていない点は確かめていないと書く。
- 処置: fixed: situations[rollback] を、用意された手順を見つけていないこと・手作業と入れ直しが要ること・試していないことに直した

## R4 — overview と scope が、PC の LINE と X・ブラウザの限定を落としている
- 対象: impact.overview・impact.scope.covers / residual
- 種類: 言い切り
- 指摘: overview は「携帯と PC の通知に出た Discord・LINE・X の文字が、自動で記録に残る」と言い切るが、proposal の表では PC の LINE は「取れない見込み」、PC のアプリの X・ブラウザの Discord と X は「未確認」、携帯の 3 アプリの中身も未確認。design D3 は PC の LINE・X のアプリの識別子が見つからなければ一覧に入れない。scope.residual にあるのは携帯の形と表示名の 2 件だけで、前提の「対象の 3 サービスと分かる通知に限る」からは PC で丸ごと取れない組があることは分からない。
- 直し方の案: overview と scope.residual に「PC で確かめたのは Discord のアプリのチャンネル通知だけで、PC の LINE は取れない見込み、ほかは未確認」を足す。
- 処置: fixed: overview と scope.residual に、PC で確かめた範囲と、LINE は取れない見込み・ほかは未確認であることを足した

## R5 — update の「携帯だけ操作が要る」は、PC の収集アプリで確かめていない
- 対象: impact.situations[update].can
- 種類: 言い切り
- 指摘: 「許可の状態は許可」を見たのは PowerShell からだけ（`research/1.md` の [A]）。収集アプリの exe で許可がどう出るかは未確認で、design D8 は「断られたら求め直さず、状態だけを見る」ため、許可されなかったときに本人が何をすれば直るかも書かれていない。IMP-01 の unknowns は「通知が返るか」だけである。
- 直し方の案: can に「PC は操作が要らない見込み（収集アプリでは未確認）」を書き、IMP-01 の unknowns に許可の状態を足す。
- 処置: fixed: situations[update] を「見込み。収集アプリでは確かめていない」に直し、IMP-01 の unknowns に許可の状態を足した

## R6 — findings の結論の 1 行が、IMP-01 の「止めて本人に聞く」分かれ目を落としている
- 対象: sections.findings.tldr
- 種類: どれくらい困るか
- 指摘: 「どれも書いてある案のまま進められる」とあるが、IMP-01 は収集アプリから読めなければ PC の側を止めて方法か範囲を本人に聞く指摘で、IMP-04 の 1 つ目の案は「仕様を直す」であり、いまの仕様のまま進む案ではない。
- 直し方の案: 「PC から読めなければ実装の最初に止めて聞く」を結論の行に入れる。
- 処置: fixed: sections.findings.tldr に、読めなければ止めて聞くことを入れた
