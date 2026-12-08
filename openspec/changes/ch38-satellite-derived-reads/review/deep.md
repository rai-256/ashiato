# CH38 深掘りの問いの独立検査（deep-review）

対象: `openspec/changes/ch38-satellite-derived-reads/deep-questions.json`（Q1〜Q3）・`defaults.md`（C1〜C15）・`premises.md`（P1〜P7）。
正典とコードは origin/main（1883674a4。ST45 の archive の後）を読んだ。lookback は `/home/yosis/dev/lookback` の作業ツリー（`docs/checks/` は README だけ）。

## 手順ごとの記録（一覧を見る前に、手順 1〜5 を独立にやり直した）

- 手順 1（要件どうしの衝突）: 3 件。(i) 「本体と同じ答え」（依頼「なぜ」・C5）と、正典 `data-sensitivity`「返さなかった記録があることも知らせない」（spec.md:1917）が、日ごとの稼働で衝突する。本体の稼働状況は消した記録も数える（coverage.rs:723-728）→ R1。(ii) 正典 `data-sensitivity`「衛星が記録を読む経路を…1 つにする」（spec.md:1872）は、この change で書き換えることになるが、defaults に無い → R8。(iii) lookback FR-19 の「読める全期間の滞在」（`stay` には書庫の訪問も入る）と、C5 の「本体が導いた滞在だけ」→ R7
- 手順 2（扉の幅）: 扉 #15 の「消した滞在の時間の座標を除く」は、場所の記録では解析した値の全部（名前を含む）を空にする。導いた結果に名前を使うかどうかで読み方が 2 つに分かれる → R2。扉 #27（台帳）→ R3・R4
- 手順 3（新たに立つ一方通行）: 外に出るもの（日ごとの稼働の 8 状態と、記録ではない材料）→ R1。台帳の取らない行（Q2 にある）と、追記のみの台帳の行の形（無い）→ R3。契約に凍る意味（最初に居た日に書庫の訪問を数えるか）→ R7
- 手順 4（日常）: 滞在を 1 件消すと、場所が衛星から丸ごと消える → R2。台帳の量（Q2）→ R5
- 手順 5（既存コードと要件）: grep で確かめた。`places_view` は原文（`raw`）を読み、印を見ない（places.rs:1214-1246）。稼働状況は `core.event`・`core.heartbeat`・`core.drop_report`・`core.coverage_span`・登録簿から作る（coverage.rs:675-768・390-405）→ R1・R6
- 手順 6（過去の取りこぼし）: `python3 scripts/upstream_misses.py report` の観点のうち、次の 3 つが当てはまる。「書き直せない記録の形を新しく決めるときは、形の凍結を問いにする」（ST33 Q12）→ R3。「見積もり・根拠を実物で測っていない」の族（3 件）→ R5。「後処理で安全性を保証する設計では、外へ出る経路を挙げる」（ST22 Q6）は、ゲートを通す既定（C7）で閉じている。そのため指摘にしない。ほかの観点（時計・インストーラ・CI・印の操作の画面など）は、この change に対象が無い
- 手順 7（族の網羅）: Q2「台帳の記録の行」には兄弟が 2 つある。リクエストの行の形（どの口か・どの種類か）と、記録の行の列（返していない記録の表現のハッシュ）で、どちらも一覧に無い → R3。Q3「名前の無い所」の兄弟として、書庫の訪問の滞在（R7）・消した滞在の時間で中身を空にされた場所（R2）・印の付いた座標の記録（C7 で閉じている）を見た
- 手順 8（前提の確かさ）: P1〜P6 は確かさ 2、P7 は 1。`loss` のある Q2 は P5（2）と P7（1）に乗っている → R4・R5。確かめ方と確かさの段の食い違いは無い（どれも「読んだ」= 2）。P3・P4 の「何が依るか」の列は、C の番号が defaults と合わない → R9

不要（要件・扉・本人の決定から一意に出るのに問うている）: 該当なし。Q3 は依頼の「場所の識別子と名前」から出るようにも読める。ただし依頼の「何を」は「本人の決定ではない」と書かれているので、問いのまま残してよい。
文字で決めさせている画面の問い・既定の無い仮の問い・説明の無い言葉・開発の文になっていない・問いと IMP の言い直し: 該当なし（`scripts/wording.py` は rc=0。Q1・Q3 には `recommended` があり、IMP は無い）。

---

## R1. 日ごとの稼働は記録の外の材料から作り、消した記録も数えるので、C6〜C8 が成り立たない。Q1 の「3 つとも作る」に失うもの（外へ出る）が書かれていない
- 成果物: openspec/changes/ch38-satellite-derived-reads/deep-questions.json
- 根拠: crates/server/src/coverage.rs:723-728（「`core.event_live` ではなく `core.event`」。消した記録も「記録あり」に数える）・:742（`core.heartbeat` の `capturable`・`attempts`・`blockers` で ②・③ を決める）・:675（`core.drop_report`。⑤）・:682・:768（`core.coverage_span` の `stopped`。④）・:390-405（登録簿の `collection_started_on`・`retired_on`。⑦⑧）。これらは `GET /satellite/v1/records` で読めない（記録の表ではない。`satellite_read.rs:419` は `core.event_live` だけを引く）。正典 data-sensitivity spec.md:1917（返さなかった記録があることも知らせない）・spec.md:1088（外部 AI は最初から `operation` を承認済み）。docs/requirements.md:901（FR-88 の「稼働状況」は生存信号・離席・PC の停止・収集の除外を含む）
- kind: irreversible
- loss: exported
- 提案: Q1 の「3 つとも作る」に `irreversible` と `harm` を足す（生存信号・取れない理由・破棄・停止から導いた状態が、`operation` を承認した衛星に渡る。最初から承認している外部 AI にも渡る）。C8 の理由「衛星が自分で計算できる範囲を越えない」は (c) には当たらないので、(a)(b) に限ると書く。C6 の (c) の承認の規則と、消した記録を数えるかどうか（本体と同じにすると消した記録の存在が渡り、正典に反する。正典に従うと本体と食い違う）は、正典から一つに決まらない。C から外し、(c) を作るときの A の問いにする。premises に「稼働状況の材料は記録ではない」の行を足す
- 処置: escalated Q1 —— Q1 を A（loss: exported）にし、「3 つとも作る」に取り消せないことと harm を足して本人に見せる。context に材料が記録でないこと（premises P8）を書いた。defaults.md C6・C8 も直した（日ごとの稼働の承認は作ると決まったら次の回に問う。C8 は (a)(b) に限る）

## R2. 滞在を 1 件消すだけで、場所の名前や座標が衛星から消え、その場所が導いた結果から丸ごと外れる。C7・C14 の帰結として書かれていない
- 成果物: openspec/changes/ch38-satellite-derived-reads/defaults.md
- 根拠: crates/server/src/export/excluded.rs:64-78（`s01-place` は幅を「次の記録まで」で読む）・:189（次の記録が無ければ、読んだ時点まで続く）・:128-136（`s01-place` は緯度経度を持つ側なので、解析した値の全部を空にする）。正典 data-sensitivity spec.md:2057-2058 と Scenario spec.md:2088（消した滞在の時間に作った場所の記録の `payload` は `{}`）。places.rs:799-812（:809。名前の記録が無い場所は `place_out` が `None`。座標が無ければ版も無い）
- kind: daily
- 提案: C7 か C15 に、帰結を 1 行で書く。帰結は「最後に書いた場所の記録の幅は今まで続くので、その後に本人が滞在を 1 件でも消すと、その記録（名前・座標・広さのどれか）が衛星から読めなくなる。場所は C14 で場所として扱われず、当たっていた滞在は `null`（初めての場所の判定にも効く）」。premises に `s01-place` の幅の規則の行を足す。この代償が lookback の使い道に対して大きすぎると判断するなら、「名前は座標ではないので使う」側との A の問いにする（そちらの loss は exported）。正典の Scenario がこれを「除き過ぎの側」として受け入れていることも context に引く
- 処置: fixed D2 仮 —— defaults.md C7 に帰結を書き、premises.md P9 を足した。spec の段が design D2（仮）に写した（反転条件: lookback の試作で、最後に書いた場所が消える頻度が使い道を損なうと分かったとき、場所の記録の幅の読み方を正典ごと見直す）。A にはしない: 緩める側は正典（ST45 Q1・消した滞在の時間の除去）を変え、影響は最後に書いた場所の記録 1 件に限られ、次に場所の記録を書けば戻る

## R3. 追記のみの台帳に、導いた結果を読んだリクエストの行をどの形で残すかが問われていない。今の形では、どの口で読んだかが残らない
- 成果物: openspec/changes/ch38-satellite-derived-reads/deep-questions.json
- 根拠: migrations/202611201000_satellite_read_ledger.sql:6-23（`satellite_read_request` は口の列を持たず、種類は `kind_id` 1 つ。`result` の CHECK は records の口の 7 値だけ）・:26-35（`satellite_read_record.repr_sha256` は NOT NULL で 64 桁の 16 進。返していない記録には値が無い）・:38-51（更新と削除を拒む）。正典 data-sensitivity spec.md:2130-2131（台帳の対象は「衛星向けの記録を読むエンドポイント」）。upstream_misses の観点「書き直せない記録の形を新しく決めるときは、形の凍結を問いにする」（ST33 Q12）
- kind: irreversible
- loss: uncaptured
- 提案: Q2 の兄弟として、リクエストの行に「どの口か・どの種類を使ったか・期間」を残すかを足す（Q2 に含めてもよい）。導いた結果を今のリクエストの表に `kind_id` NULL で書くと、読めなかった種類の行（`unknown_kind`）と見分けられない。後から列を足しても、足す前の行は埋まらない。記録の行についても、返していない記録の表現のハッシュと「除いた欄」を何とするか（新しい表か・列の意味を変えるか）を、Q2 の選択肢の `cost` か context に書く。全記録の書き出し（`satellite_read_*.jsonl`）の形が変わることも書く
- 処置: escalated Q2 —— Q2 の context に、記録の行の形が新しく要ることと、リクエストの行にエンドポイント・使った種類を残すこと（defaults.md C16。残す側で失わない）を書いて本人に見せる

## R4. Q2 の推奨の得「今の台帳の約束がそのまま守られる」は、台帳の形と合わない。Q2 が乗る P5 は確かさ 2 のまま
- 成果物: openspec/changes/ch38-satellite-derived-reads/deep-questions.json
- 根拠: 正典 data-sensitivity spec.md:2131（記録の行は「返した 1 件の表現のハッシュ」を持つ）。migrations/202611201000_satellite_read_ledger.sql:32（`repr_sha256` NOT NULL）。premises.md の P5（確かさ 2。台帳の表の形と制約を見ていない）
- kind: premise
- 提案: 案 1 の `gain` から「今の台帳の約束がそのまま守られる」を外す。代わりに「正典の台帳の Requirement を、返していない記録の行にも広げる（行の形は新しく決める）」を `cost` に書く。P5 に移行のファイルの表の形（列・NOT NULL・CHECK）を足し、台帳の試験を走らせるか表を読んで確かさを上げる。上げられないなら、Q2 は確かさ 2 の前提に乗っている、と premises の注に書く
- 処置: fixed deep-questions.json —— Q2 の推奨の gain から「今の台帳の約束がそのまま守られる」を外し、cost に行の形を新しく決めて正典を広げることを書いた。premises.md P5 に表の形（移行の 6-51 行）を足した。確かさは 2 のままで、注に書いた

## R5. Q2 の代償（台帳の量）は仮の 3,000 件から出していて、本人の滞在の件数を測っていない
- 成果物: openspec/changes/ch38-satellite-derived-reads/premises.md
- 根拠: premises.md の P7（確かさ 1。「量は下流が数える」）。deep-questions.json の Q2 の context（「仮に全期間の滞在が 3,000 件」）。tools/st45-ledger-volume.sh（origin/main。本人の DB から台帳の量を見積もる道具。読むだけ）があり、同じ形で `s01-stay` の件数を数えられる。upstream_misses の族「見積もり・根拠を実物で測っていない（3 件）」
- kind: premise
- 提案: 本人に Q2 を見せる前に、本人の DB の `s01-stay`（`origin='derived'`、消していないもの）の全期間の件数と 1 か月あたりの増え方を 1 回数え、P7 を確かさ 4 にする。Q2 の context の数値をその値で置き換える。案 1 の代償は記録の行の大きさ（1 行 271 B の多くは行の頭と索引）に依る。そのため、1 リクエストで使った記録の識別子を 1 行にまとめる形にしたときの量も、`cost` の幅として書く
- 処置: rejected: 量はどの案で何が残るかを変えず、案の間の失い方に効かない。本人の DB を数えるのは ST45 と同じく下流に置く（openspec/changes/st45-satellite-read-gate/defaults.md:25 の C18）。Q2 の context には 3,000 件が仮の値であることと、識別子を 1 行にまとめる持ち方を書いた

## R6. C5（本体と同じ関数を使う）と C7（ゲートを通した記録だけ）は、そのまま組むと食い違う。本体の関数は原文を読み、ゲートは解析した値を空にする
- 成果物: openspec/changes/ch38-satellite-derived-reads/defaults.md
- 根拠: places.rs:1224-1228・1277（`place_records` は `raw` を読み、`stored_record_of` が `parse_place_record(&row.raw, …)` で組む）・:1248-1255（`stays_of` は `event_live` だけで絞り、印を見ない）。satellite_read.rs:468-492（消した滞在の時間の記録は、渡す `payload` を `strip::blank` で空にする。`raw` は空にしない）
- kind: technical
- 提案: C7 に「導いた結果は、ゲートを通した後の解析した値（衛星に渡す形）から計算し、原文は読まない」を足す（原文から組むと、消した滞在の時間に作った場所の名前が渡る）。C5 の「同じ関数」は、照合と合計の純粋な関数（`coord_windows`・`assign`・`summarize`）に限る、と書く。P1 に「本体は原文を読む・印を見ない」を足す
- 処置: fixed defaults.md —— C5（純粋な関数に限り、DB から材料を読む部分は使わない）・C7（ゲートを通した後の解析した値から計算し、原文は読まない）・premises.md P1

## R7. 「初めての場所」の材料に書庫の訪問（Google のタイムライン）を入れるかが、lookback FR-19 と C5 で食い違う。問いも既定の反転の条件も無い
- 成果物: openspec/changes/ch38-satellite-derived-reads/defaults.md
- 根拠: lookback docs/requirements.md:115（FR-19「その週より前の、読める全期間の滞在と比べる」）・:117（FR-20「何週ぶんと比べたかを添える」）。正典 data-sensitivity の論理ソースの表（`stay` = `s01-stay`・`c03-timeline-visit`・`c03-legacy-visit`）。premises.md の P1（本体は書庫の訪問を当てない）。defaults.md の C5・C13
- kind: conflict
- 提案: C5 に反転の条件を添え、`D<n>（仮）` に写す。条件は「最初に居た日は本体が導いた滞在だけから計算する。そのため、書庫で過去の訪問が分かっている場所でも、収集を始めた後の最初の滞在の日になる」。この意味は版 1 の契約に凍る（後から書庫を足すと意味が変わるので、新しい版が要る）ので、C の表の「失わない理由」もそう書き直す。FR-20 の「比べた期間の長さ」をこの口が返すか（返さなければ lookback は全期間の滞在を読む）も、同じ既定に書く
- 処置: fixed D8 仮 —— defaults.md C18（本体が導いた滞在だけ・契約に凍る意味・反転条件）と C13（比べた期間の始まりを返す。FR-20）。spec の段が design D8（仮）に写した

## R8. 正典 data-sensitivity「衛星が記録を読む経路を 1 つにする」は、この change で書き換わる。defaults にも問いにも無い
- 成果物: openspec/changes/ch38-satellite-derived-reads/defaults.md
- 根拠: 正典 data-sensitivity spec.md:1872（「衛星が記録を読む経路を、衛星向けの記録を読むエンドポイントの 1 つにする」）・:1877（「承認・印・欄の除去・台帳は、サーバの中の 1 つの関数で当てる」）。正典 satellite-platform spec.md:765（台帳と同じトランザクションで書く規則は `/satellite/v1/records` を名指す）
- kind: conflict
- 提案: 依頼の本人の決定（賭け 1 を今始める）から出る書き換えとして、C の表に 1 行足す（出所は依頼と spec.md:1872）。内容は「経路を記録の口と導いた結果の口に広げ、どちらも同じゲートを通す」と「読み出しの記録の行を返す前に同じトランザクションで書く規則を、導いた結果の口にも当てる」。spec の段で MODIFIED にする Requirement を名指す
- 処置: fixed D3 仮 —— defaults.md C17。spec の段が design D3（仮）に写し、正典の 3 つの Requirement を MODIFIED にした（反転条件: 導いた結果を別のゲートで扱うと決めたとき）

## R9. Q1 の推奨の代償と図に、資料と合わない事実がある
- 成果物: openspec/changes/ch38-satellite-derived-reads/deep-questions.json
- 根拠: Q1 の推奨の `cost`「lookback が稼働状況の生の記録から自分で数える」。`operation` に属する論理ソースは `c01-clock`・`c01-health-permission`・`s01-archive-inbox` だけ（正典 data-sensitivity の論理ソースの表）。生存信号は記録ではない（R1 の根拠）。Q1 の図「週のカードの『居た場所』（1 日の画面も）」に対し、lookback docs/requirements.md:88-89（FR-12 の 1 日の画面は「FR-100 の種類と期間の読み出しだけで」が受け入れの条件）。premises.md の P3・P4 の「何が依るか」の列が「C1（承認の組み合わせ）・C2（…自分で読める記録だけ）」で、defaults の番号（C6・C7）と合わない
- kind: premise
- 提案: 推奨の `cost` を次のように直す。「記録の空白は、lookback が各ソースの種類の記録の有無から数える（動いていたが取れなかった日は分からない）か、出さない」。図から「（1 日の画面も）」を外すか、lookback の FR-12 の条件と合わないことを書く。P3・P4 の番号を C6・C7 に直す
- 処置: fixed deep-questions.json —— Q1 の推奨の cost を直し、図から「1 日の画面も」を外した。premises.md P3・P4 の C 番号を C6・C7 に直した

## R10. Q1 の選択肢に「3 つとも今は作らない（M12 の答えまで延期）」が無い。C1 の「作るかは聞き直さない」は、後から足された本人の方針と合わない
- 成果物: openspec/changes/ch38-satellite-derived-reads/deep-questions.json
- 根拠: docs/changes/CH38.md の「価値と保守の負担（2026-12-06 本人）」（「作るのは lookback が今使うものだけ」「作らない・延期・既存の口の活用も可」。commit 0f76cea1a は「机上の確かめの結果」の 4506640f6 より後）。lookback docs/stories/INDEX.md（ST05 は M12 が 2 週続けて「見たい」のときだけ作る）・`docs/checks/` は README だけ（M12 は未確かめ）。Q1 の points の 2 つ目（3 つとも主な使い道は週のカード）
- kind: defer
- 提案: Q1 に「3 つとも延期し、M12 の答えが出たら作り直す」の選択肢を足し、`gain`・`cost` を書く（どの案でも失うものは無いので `open` のまま）。C1 の出所に、本人の方針が「作る・作らない」を読み口ごとに開いたことを書き、C1 が言うのは「机上の基準を満たした」までとする
- 処置: fixed deep-questions.json —— Q1 に「3 つとも延期し、M12 の答えが出てから作る」を足した。defaults.md C1 を「机上の基準は満たした。どれを今作るかは Q1」に直した

