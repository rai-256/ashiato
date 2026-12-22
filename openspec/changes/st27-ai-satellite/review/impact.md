# impact-review — st27-ai-satellite

seen: IMP-01 medium, IMP-02 medium, IMP-03 medium, IMP-04 low

## R1 — `phone_app_time` は 4 粒度の箱と育ち途中の日の箱を全部足すので、携帯のアプリの時間が実際の何倍にもなる
- 対象: impact.findings（分析に無い）/ impact.targets（携帯の集計の記録の形を見る target が無い）/ design D6（仮）の表
- 種類: 新しい帰結
- 指摘: `c01-app-usage-rollup` は「1 日ごとのまとめ」ではない。収集アプリは同じ論理ソースに年・月・週・日の 4 粒度を積む（正典 `device-collection`「収集を始めた時点の過去の利用の集計を取り込む」、`collector-android/app/src/main/kotlin/dev/ashiato/collector/AppUsageRollupSourceAdapter.kt:17` の `ROLLUP_IMPORT_ORDER`、粒度は payload の `granularity`。`AppUsageRollupRecord.kt:79`）。出来事の時刻は箱の終わり（`AppUsageRollupRecord.kt:56`）。日ごとの箱は 6 時間ごとに読み直し、育った箱は原文が変わるので別の 1 件として積まれる（`AppUsageRollupSourceAdapter.kt:304`）。spec `ai-access`（:230）・D6・tasks 5.1 はどれも粒度も版も絞らないので、初回の取り込み日を含む 31 日には最大 2 年ぶんの年の箱が入り、どの日も途中の版が重ねて足される。Scenario の材料は「1 日 1 件ずつ」（:275）なので試験は通る。`day` の「携帯のアプリの上位」も同じ種類を読み、どれを数えるかの規則が無い（:233）。AI は数字をそのまま答え（QS-7・QS-10）、本人は気づきにくい。記録は失わず衛星の側で直せる。
- 直し方の案: `granularity` が日の箱だけを、アプリと箱の始まりごとに最新の 1 件に畳んで数えると要求と Scenario に書き（`day` も同じ）、直さないなら medium 以上の IMP に立てる。
- 処置: fixed: 仕様はこの段で直さず、open（未解決）と features の tools.8（未解決）に出し、IMP-05（medium・observed。T8・D10・E11〜E13）を立てた。highlights に tools.8 を入れた

## R2 — 「外部 AI に渡るのはツールを呼んだ期間の分だけ」は `place_periods` で成り立たない
- 対象: impact.memory[0].why / impact.overview（「1 回のツールで読める期間には上限がある」）
- 種類: 言い切り
- 指摘: `place_periods` は期間の引数を持たず、全期間の場所ごとの最初と最後に居た日と合計の時間を返す（spec `ai-access`:161・:162 に上限なし、`crates/server/src/satellite_derived.rs` の `read_place_periods` は `Span::default()`）。外部 AI は 1 回の呼び出しで、記録を始めてからの場所の履歴の要約を提供元へ送れる。`place_time`・`day` は期間の 7 日前からの滞在も読む。
- 直し方の案: memory に「`place_periods` は期間の指定が無く、全期間の場所ごとの要約が 1 回で渡る」と書き、overview の上限は「`place_periods` を除く」と限定する。
- 処置: fixed: memory[0].why と overview を「place_periods を除く」に限定し、approvals.5（全期間の場所の要約が 1 回で渡る）を足して highlights に入れた

## R3 — 消せない台帳の読む側（本体の書き出し）が依存表に無い
- 対象: impact.targets[T3].searched / impact.dependencies / impact.findings[IMP-01].harm.link
- 種類: 依存の見落とし
- 指摘: T3 は台帳の書き方（`satellite_read.rs`）と design の見積もりしか探していない。台帳の 2 表は全部の書き出しに入る（`crates/server/src/export.rs:778-797` の `satellite_read_requests.jsonl`・`satellite_read_records.jsonl`、並びは `export/dump.rs:93-94`）。行が増えると、DB とバックアップだけでなく、本人の書き出しの zip の大きさと所要時間も増え続ける。
- 直し方の案: 書き出しを T3 の reads の依存に足し、IMP-01 の harm.link と unknowns に書き出しを加える。
- 処置: fixed: 本体の書き出しを T3 の reads の依存 D11（E14）に足し、IMP-01 の harm.link と unknowns に書き出しの zip を加えた

## R4 — IMP-01 の量の根拠（1 回 約 3,700 行・全期間）は、期間の長い呼び出しを少なく見ている
- 対象: impact.findings[IMP-01].text / impact.dependencies[D6].evidence[E6]
- 種類: 根拠
- 指摘: `stay-places` が `used` で残す材料は「全期間」ではなく、そのページの最後の滞在までの全部で、滞在が 1,000 件を越えるとページごとに同じ材料をもう一度残す（`satellite_derived.rs` の `read_stay_places` の 4・5、`upto`）。design の前提（1 日 5 件・2 年分）で `place_time` を 1 年にすると、滞在の記録の約 1,800 行に、2 ページぶんの材料（約 2,800 行と約 3,650 行）が足されて 8,000 行を越える。E6 の「約 3,700 行」は設計の見積もりで、この分を含まない。
- 直し方の案: IMP-01 の text を「そのページまでの滞在を、ページごとにもう一度足す」に直し、1 年の 1 呼び出しの行数をコードから数え直す。
- 処置: fixed: IMP-01 の text を「ページごとに材料を足し、1 年の place_time 1 回で 8,000 行を越えうる」に直し、レビューの見積もりで実物で数えていないことを unknowns に置いた

## R5 — (a) の「揃っている」は AI が実際に読めるものより広く、「渡し方」と誤って分けられる（IMP-03 は場所の 1 件だけ）
- 対象: impact.targets[T7] / impact.findings（IMP-03 の隣）
- 種類: 新しい帰結
- 指摘: (a) は種類に属する論理ソースの「消していない記録」が 1 件あれば真（spec `ai-access`:389）。(1)「出さない」の印の付いた記録は衛星に返らないのに、収集ありに数える。(2) `stay` は取り込んだタイムラインの訪問だけでも真になるが、`place_time`・`day`・`stay_places` は `s01-stay` しか使わない。(3) `app-usage` はイベント（`c01-app-usage`）だけでも真になるが、`phone_app_time` は集計しか数えない。どれも表は「収集も承認も真」になり、spec :401 の分け方では「渡し方」に入る。T7 は `place` の時刻しか調べていない。
- 直し方の案: (a) の条件を衛星の読み出しの条件（印を除く・まとめるツールが数える論理ソース）に合わせるか、表を読むときの限界として IMP に書く。
- 処置: fixed: IMP-06（medium・derived。印・タイムラインの訪問・1 回ごとの利用でも真になる）を立て、T7 の searched に見比べた範囲を足した

## R6 — `health` と `person` は本体に論理ソースが無く、QS-2・QS-6・QS-9 はこの Story の後も必ず「不足」になる
- 対象: impact.situations[normal].can / impact.findings（無い）/ impact.coverage
- 種類: どれくらい困るか
- 指摘: 移行が割り当てる論理ソースは 13 種類ぶんだけで、`health` と `person` のものは無い（`crates/server/src/st38_registry_tests.rs:44` からの `SOURCE_KINDS`、`migrations/202612031200_satellite_kinds.sql` の 2 節。健康の取り込みは ST34 で未実装）。成功条件 2 の 10 問のうち 3 問は、AI を繋いでも要るデータがそもそも無い。go.json の別の欄は健康の記録が無いことだけに触れ、影響分析には「10 問を投げ、承認された種類で答えさせ」とだけある。
- 直し方の案: situations[normal].cannot に「QS-2・QS-6・QS-9 は人物・健康の記録がまだ入らないので、要るデータが揃わない」と書く。
- 処置: fixed: situations[normal].cannot に QS-2・QS-6・QS-9 を書き、依存 D12（E15）と IMP-07（low）を足した

## R7 — 「できる」が、確かめていない Claude Desktop の振る舞いに依るのに限定が無い
- 対象: impact.situations[normal].can / impact.overview
- 種類: 言い切り
- 指摘: 「Claude Desktop から 10 問を投げ」は、資格情報マネージャを読めること（premises P8・確かさ 1）とプロンプトを選べること（P9・確かさ 1）が両方要る。S4・D9・coverage.not_examined は未確認と書いているが、`can` は `basis: spec` で無条件に言っている。
- 直し方の案: `can` に「Claude Desktop が資格情報を読め、プロンプトを出せれば（確認バッチ 12.1 で確かめる）」を付ける。
- 処置: fixed: situations[normal].can と overview に「Claude Desktop が資格情報を読め、プロンプトを出せれば（確認バッチ 12.1）」を付け、basis を unconfirmed にした

## R8 — 形 A の「記録はファイルに書かない」は、採点の答えの文と AI のアプリの側を落としている
- 対象: impact.memory[0].text / impact.rules[R10].rule
- 種類: 言い切り
- 指摘: spec `ai-access`:13 は「応答と手元の採点の記録のほかに保存しない」と例外を持ち、`ratings.jsonl` は記録の中身を含みうる答えの文を書く（memory[1] もそう書いている）。memory[0] の「AI の衛星はファイルに記録を書かない」と R10 の「読んだ記録をファイルに書かない」はこの例外を落としている。また、ツールの応答を受けた AI のアプリが会話やログを PC に残すかは、ローカル AI の場合も含めて調べておらず、coverage.not_examined にも無い（not_examined は提供元の保存だけ。アプリが実際に何を残すかはこのレビューでも確かめていない）。
- 直し方の案: 2 か所に「採点の答えの文を除く」を入れ、AI のアプリが PC に残す会話・ログを not_examined に足す。
- 処置: fixed: memory[0].text と R10.rule に「採点の答えの文を除いて」を入れ、AI のアプリが PC に残す会話・ログを coverage.not_examined に足した

