# ST27 spec の独立検査（spec --draft。第 1 回の推奨で先に書いた版）

検査対象: `proposal.md`・`specs/ai-access/spec.md`（新規）・`specs/satellite-platform/spec.md`・`specs/data-sensitivity/spec.md`（MODIFIED）・`design.md`・`tasks.md`・`provisional.jsonl`。
突き合わせた材料: `deep.md`・`deep-questions.json`・`defaults.md`・`premises.md`・`review/deep.md`・`docs/stories/ST27.md`・`docs/handoff/ST27.md`・`docs/requirements.md`（NFR-14・質問セットの表）・正典 `satellite-platform`・`data-sensitivity`・`derived-records`・`docs/brief.md`・既存のコード。
観点 6 は `--draft` のため見ない。

## 機械の検査

| コマンド | 結果 |
|---|---|
| `openspec validate st27-ai-satellite --strict` | `Change 'st27-ai-satellite' is valid` |
| `python3 scripts/check_chain.py .` | `chain: OK (0 件 / 未回収 0 件 / warn 1 件)`（warn は FR-109。この change と無関係） |
| `python3 scripts/check_scenarios.py . st27-ai-satellite` | `scenarios: FAIL (担保なし 43 件)` —— 43 件はこの change の `ai-access` 42 本と `satellite-platform` で足した 1 本。テストを書く前の上流では予想どおりで、43 件とも tasks のどれか 1 つの Task が名指ししていることを確かめた（`grep -cF` で 42 本とも 1 回ずつ） |
| `python3 scripts/review_triage.py . st27-ai-satellite` | `triage: FAIL (10 件)` → R1 |
| `python3 scripts/spec_overlap.py candidates . st27-ai-satellite` | `[]`（0 件） |
| `python3 scripts/wording.py …/specs/**/spec.md …/design.md` | 12 件 → R14（要件や正典の言い回しをそのまま引いたものは除いた） |

---

## R1. review_triage が 10 件で落ちる。`review/deep.md` の処置が spec の段の D<n> を指しておらず、escalated の R1・R4 が deep.md から引けない
- 成果物: openspec/changes/st27-ai-satellite/review/deep.md
- 根拠: `python3 scripts/review_triage.py . st27-ai-satellite` → `deep.md R1: escalated なのに deep.md に R1 が無い` / `R2・R8・R13: 仮決めの指す先は design.md の D<n> でなければならない` / `R3: kind=conflict は仮でしか閉じられない` / `R4: escalated なのに deep.md に R4 が無い` / `R5・R6: loss=uncaptured は … fixed で閉じられない`。review/deep.md:34・57・65・79・114 の処置は `fixed defaults.md C<n> 仮` のままで、spec の段で写した先（design.md の対応表 :144-159）を指していない。deep.md:5-23 の Q3・Q4 は R4・R1 を名指ししていない
- kind: technical
- 提案: 処置を design の D<n> に向け直す（R2→`fixed D11 仮`、R5→D9（仮）、R6→D10（仮）、R8・R13→D6（仮）・D7（仮））。R3 は中身が Q3 の問いの文の直しで、引き合いは Q3 が本人に聞いているので `escalated Q3` にする。deep.md の Q3・Q4 に「review R4」「review R1」を書き足す。R5・R6 は loss=uncaptured のまま「失わない側を選んだ仮」で、D9・D10 は provisional.jsonl に載っているので、処置の書式を合わせれば通るはず。直した後に triage をもう一度走らせて確かめる。
- 処置: fixed review/deep.md —— 処置を design の D<n> に向け直した（R2→D11 仮・R5→D9 仮・R6→D10 仮・R8→D6 仮・R13→D7 仮・R12→D2 仮）。R3 は `escalated Q3`。deep.md の Q3 に「元の指摘: review/deep.md R3・R4」、Q4 に「R1」を書き足した。台帳の D9・D10 の source を review/deep.md#R5・#R6 に直した。review_triage の deep.md の行は 0 件

## R2. `phone_app_time` は 366 日分の `app-usage` を読むが、衛星向けの API は論理ソースで絞れない。1 日ごとのまとめだけでなく、携帯のアプリの利用のイベント（1 イベント 1 件）を 1 年分すべて読み、消せない台帳に積む
- 成果物: openspec/changes/st27-ai-satellite/specs/ai-access/spec.md / design.md
- 根拠: specs/ai-access/spec.md:199（`phone_app_time`（`c01-app-usage-rollup` だけを使い …期間は 366 日まで））/ design.md:72（`phone_app_time` … `app-usage` のうち `c01-app-usage-rollup` だけ、366 日）/ migrations/202612031200_satellite_kinds.sql:95（`c01-app-usage` と `c01-app-usage-rollup` はどちらも種類 `app-usage`）/ 正典 satellite-platform/spec.md:870-872（`GET /satellite/v1/records` の絞り込みは `kind`・`from`・`to` だけで、1 回のリクエストで指定できる種類は 1 つ。論理ソースでは絞れない）/ collector-android/…/AppUsageRecord.kt:12（「1 イベント = 1 記録」）/ 正典 data-sensitivity/spec.md:2189（返した記録 1 件ごとに台帳に 1 行。:2195 で更新・削除を拒む）/ 同じ表の `read_records` は `app-usage` を 7 日までにしている（design.md:71）/ provisional.jsonl D6 の keeps「消せない台帳に 1 問ごとに数十万行が積み上がるのを避ける」
- kind: technical
- 提案: 衛星の側で `logical_source` を見て捨てても、読み込みと台帳の行は 1 年分の生のイベントの量になり、D6（仮）が理由にした「生の記録を長い期間で読まない」と食い違う。どちらかにする: (a) `phone_app_time` の期間を `read_records` の `app-usage` と同じ上限にする、(b) 1 年分が要るなら、本体に論理ソースで絞る（か 1 日ごとのまとめだけを読む）口を足す別の change を D6 の反転条件として立て、この Story では (a) を取る。どちらでも、Scenario「携帯のアプリの時間は 1 日ごとのまとめから数える」の材料に `c01-app-usage` の生の記録を混ぜ、二重に数えないことも固定する。provisional.jsonl の D6 の chosen・keeps も合わせる。
- 処置: fixed D6 —— 案 (a) を取った。`phone_app_time` の期間を 31 日にし、`c01-app-usage-rollup` だけを数えて `c01-app-usage` は読んでも数えないことを要求に書いた。Scenario を「携帯のアプリの時間は 1 日ごとのまとめから数え、1 回ごとの利用の記録を二重に数えない」（生の記録を材料に混ぜる）に直し、31 日の Scenario に `phone_app_time` を足した。1 年分が要るなら、衛星向けの API に論理ソースで絞るパラメータを足す change を D6（仮）の反転条件に書いた。台帳の D6 の chosen も直した

## R3. D8 は「本体の滞在は 1 日を越えない」を前提にしているが、正典は長い滞在に上限を置いていない。家で過ごした週末のように 24 時間を越える滞在が、`place_time` と `day` から黙って抜ける
- 成果物: openspec/changes/st27-ai-satellite/design.md
- 根拠: design.md:92（「1 日を越えて続く滞在は数えない側に倒す（本体の滞在は日をまたいでも 1 日を越えない前提…）」）/ 正典 derived-records/spec.md:40-43「長い滞在は区切られない」（滞在を区切るのは位置の記録が 10 分以上途切れたときと半径を出たときだけ。crates/server/src/stay.rs:82-103・:308-313）。長さの上限を置く規則は無い / design.md:170（Risks「本体の滞在の作り方で越えないなら起きない」—— 確かめていない）/ specs/ai-access/spec.md:208 は「design … D8（仮）」と書くが、design.md:90 の D8 は仮の印が無く、tasks.md:16 の仮の一覧にも provisional.jsonl にも無い / defaults.md C4 の出所（申し送り CH48 C4）は「期間を広げて読む」までで、広げる幅は AI の推論
- kind: technical
- 提案: D8 を `D8（仮）` にして provisional.py add で台帳に載せ、前提を premises に置く（本番の DB で最長の滞在の長さを数える、が確かめ方）。広げる幅を前提に合わせて決め直すか、数え落としうることを道具の応答に書く（例: 「期間の始まりより N 日以上前から続く滞在は数えていない」）。24 時間を越える滞在が期間をまたぐ Scenario を足し、どう扱うかを固定する。
- 処置: fixed D8 仮 —— D8 を D8（仮）にし、広げる幅を 7 日にして、応答に「期間の始まりより 7 日以上前から続く滞在は数えていない」と書くことを要求に入れた。premises P10（本番の滞在は 7 日を越えない。確かさ 1）と確認バッチ 12.3（本番の最長の滞在を数える）を足し、provisional.py add D8 --source review/spec.md#R3 で台帳に載せた。Scenario「24 時間を越えて前から続く滞在も、期間に重なる部分を数える」を足した

## R4. `pc_app_time` の区間の切り方が、届く記録の形と合っていない。1 時間ごとの時計のずれの記録が前景の区間を切り、PC を分けるための `device_id` は衛星向けの API の記録に無い。切り方の規則は design にしか無い
- 成果物: openspec/changes/st27-ai-satellite/design.md / specs/ai-access/spec.md
- 根拠: design.md:77（「同じ PC（`device_id`）の次のウィンドウの記録（前景かどうかを問わない…）の出来事の時刻まで、1 区間は 60 分で切る」）/ crates/collector-windows/src/contract.rs:30-50（ウィンドウの記録の種類は `foreground`・`idle`・`powered-off`・`excluded`・`clock-skew`）・:191-200（`clock-skew` の契機に `Hourly`）・clock_record.rs:32 と contract.rs:361（時計のずれの記録も `c02-window` の記録として送る）/ 正典 satellite-platform/spec.md:979（衛星に返す記録の欄は `id`・`logical_source`・`kind`・`event_time`・`end_time`・`tz_offset_min`・`tz_id`・`origin`・`schema_version`・`payload` だけで、`device_id` は無い。:996 で端末の名前が出ないことを固定）・contract.rs `WindowPayload`（payload にも端末を見分ける欄が無い）/ specs/ai-access/spec.md:200 の要求は「前景の合計の分」としか言わず、区間の切り方・60 分・期間の終わりの扱いが Scenario にも要求にも無い
- kind: technical
- 提案: 区間を切る記録を決め直す（`foreground`・`idle`・`powered-off`・`excluded` は切り、`clock-skew` は切らない、など）。PC が 2 台以上あるときの扱い（衛星からは見分けられないので、1 本の並びとして扱うと分かったうえで決める、または承認と照らして別の手段を探す）を決める。規則は要求に書き、Scenario に「前景の途中に時計のずれの記録が挟まっても区間が切れない」と「60 分で切る」を足す。
- 処置: fixed D6 —— 区間を `foreground`・`idle`・`powered-off`・`excluded` で切り、`clock-skew` で切らないことにした。記録に `device_id` が無いので、2 台以上の PC も 1 本の並びとして数え、応答にそう書く（PC を分ける必要が出たら別の change。D6（仮）の反転条件）。規則を要求に移し、Scenario「時計のずれの記録は、前景の区間を切らない」「前景の 1 区間は 60 分で切る」を足した

## R5. まとめる道具が、1 つの種類の中にある別の論理ソースと重複の行を見分けていない。`place_time` は Google のタイムラインの訪問も滞在として数え、`site_visits` は 2 台の PC から届いた同じ訪問を 2 回数える
- 成果物: openspec/changes/st27-ai-satellite/specs/ai-access/spec.md / design.md
- 根拠: migrations/202612031200_satellite_kinds.sql:93（種類 `stay` には `s01-stay`・`c03-timeline-visit`・`c03-legacy-visit` が入る）/ 正典 satellite-platform/spec.md:1192（`stay-places` が場所を当てるのは `s01-stay` だけ）/ 同:873（画面が 1 件にまとめる重複の行 —— 2 台の PC から届いた同じ訪問 —— を、衛星にはまとめずに 1 行ずつ返す）/ design.md:72・78 と specs/ai-access/spec.md:198-201 は材料の論理ソースも重複の扱いも書いていない / Scenario の材料（:214・:232）はどちらも 1 つの論理ソースだけ
- kind: technical
- 提案: `place_time` と `day` が数える滞在を `s01-stay` に限るか、タイムラインの訪問をどう数えるか（場所の名前が当たらない行として出す・同じ時間に重なれば数えない）を要求に書く。`site_visits` は重複の行をどう畳むか（画面と同じ規則か、畳まないことを応答に書くか）を決める。それぞれ、別の論理ソース・重複の行を材料に混ぜた Scenario を足す。
- 処置: fixed D6 —— `place_time` と `day` は `s01-stay` だけを数え、`site_visits` は URL と出来事の時刻が同じ行を 1 回に数えることを要求と design D6（仮）に書いた。Scenario「場所ごとの時間は、タイムラインの訪問を数えない」「同じ訪問の重複の行は 1 回に数え、前置きの違うホスト名は分ける」を足した

## R6. 試験用のサーバに逃がした書き分け自体は筋が通るが、まとめる道具は本物の本体の記録の形で 1 度も試されない。試験用のサーバの記録の形は、実装する人が収集アプリのコードから読んで自分で作る
- 成果物: openspec/changes/st27-ai-satellite/tasks.md / specs/ai-access/spec.md
- 根拠: specs/ai-access/spec.md:149（承認・印・台帳の振る舞いは本体の試験が持ち、ここでは AI の衛星がそれをどう扱うかを試す、という書き分け。これは正典 satellite-platform/spec.md:43-49 と data-sensitivity の Scenario が本体の側を衛星すべてに課しているので妥当）/ tasks.md:73（ウィンドウ・閲覧履歴・1 日ごとのまとめの欄を `crates/collector-windows`・`collector-android` の送る形から読み、試験用のサーバはその形の記録を返す）/ 正典 satellite-platform/spec.md:979（衛星に返る `payload` は、解析した値から欄を除いたもの）/ tasks.md:108（縦串の台本が本物の本体で試すのは `read_records` と起動時の確かめと `tools/question-set.sh` だけ。`stay_places`・`place_periods`・`place_time`・`phone_app_time`・`pc_app_time`・`site_visits`・`day` は本物の本体で 1 度も呼ばれない）/ specs/ai-access/spec.md:161-163（試験用のサーバの上で「主観の記録が 2 件ある」を GIVEN に置くが、試験用のサーバは 403 を返すだけで、2 件は試験の条件として意味を持たない）
- kind: technical
- 提案: Task 9 の縦串に、収集アプリの本物の取り込み口の形で入れた記録（既存の `tools/seed.d` か取り込みの API）に対して、写す道具とまとめる道具を 1 回ずつ呼び、具体の値（`pc_app_time` のアプリの名前と分・`site_visits` のホスト名・`place_time` の場所の名前）が返ることを見る検査を足す（印なしの検査でよい）。試験用のサーバの上の Scenario の GIVEN は「試験用のサーバが `subjective` に 403 `not_approved` を返す」のように、試験用のサーバが何を返すかで書く。
- 処置: fixed 9.1 —— 縦串に「本物の記録の形での確かめ」（取り込みの API に収集アプリと同じ形で入れた記録に対して 10 個のツールを 1 回ずつ呼び、具体の値を見る）を足した。試験用のサーバの上の「承認されていない種類」の GIVEN を、試験用のサーバが 403 `not_approved` を返す形に直した

## R7. Task 5 の検証が、Task 6 で作る `record_rating` を前提にしている。Task 6 で手元のログを足すと、Task 3〜5 の試験が本人の状態のフォルダに書くか落ちる
- 成果物: openspec/changes/st27-ai-satellite/tasks.md
- 根拠: tasks.md:74（Task 5 のテストに Scenario「道具を呼んでも、衛星向けの API のほかへリクエストを出さない」を置き「全 10 個の道具を 1 回ずつ」）/ 10 個目の道具 `record_rating` は tasks.md:81 の Task 6 で足す（Task 4 と 5 で足すのは 4 + 5 = 9 個）/ tasks.md:80（Task 6 で、ログに書けなければ道具のエラー。置き場の既定は `%LOCALAPPDATA%` か `$XDG_STATE_HOME`（design.md:98））/ Task 3〜5 のテストの書き方に `--state-dir` の指定が無い（tasks.md:57・66・74）
- kind: technical
- 提案: その Scenario を Task 6 へ移すか、Task 5 では 9 個の道具で試し、Task 6 で `record_rating` を足して同じ試験を 10 個に広げると書く。Task 3 の時点から、道具を呼ぶ試験はすべて一時フォルダの `--state-dir` で AI の衛星を起こす、と Global Constraints に書く。
- 処置: fixed tasks.md —— 全ツールを通す 3 本の Scenario を Task 6（10 個目の `record_rating` を作る Task）へ移した。Global Constraints に「AI の衛星を起こす試験は Task 3 から全部、一時フォルダの `--config-dir` と `--state-dir` で起こす」を足した。Task 3 の途中の 401 の Scenario は、その時点にある `whoami` で確かめ、Task 4 で広げると書いた

## R8. `GET /question-set` の認可は、衛星の資格情報の Scenario しか無い。API の合言葉・印の無いリクエストの断り方と、読み出しの記録に残ることは、要求の本文か design にしか無い
- 成果物: openspec/changes/st27-ai-satellite/specs/ai-access/spec.md
- 根拠: specs/ai-access/spec.md:315（「API の合言葉のリクエストは内部の読み出しと同じく断る」—— 返す状態の番号を書いていない）/ Scenario は :349-352 の衛星の資格情報の 1 本だけ / design.md:114（「読み出しの記録（誰がいつ読んだか）はほかの内部の読み出しと同じく残る」—— 観測できる振る舞いが design だけにある）/ 正典 data-sensitivity/spec.md:427-441（印の無い求めは 401、API の合言葉で通る口は許可の一覧だけ）・:211-216（断った求めも読み出しの記録に 1 行）
- kind: technical
- 提案: Scenario を 2 本足す:「印の無いリクエストは 401」「API の合言葉のリクエストは 403（許可の一覧の外）」。読み出しの記録に口の名前つきで 1 行残ることを要求の本文に移し、Scenario か既存の読み出しの記録の検査で固定する。
- 処置: fixed specs/ai-access/spec.md —— 要求に「印の無いリクエストは 401、衛星の資格情報と API キーは 403」と「読み出しの記録に 1 リクエスト 1 行」を書き、Scenario「ログインの印の無いリクエストと API キーでは、揃っているかのエンドポイントは通らない」「揃っているかのエンドポイントを読むと、読み出しの記録に残る」を足した（Task 7）

## R9. design にだけある観測できる振る舞いがある（archive で正典から落ちる）
- 成果物: openspec/changes/st27-ai-satellite/design.md
- 根拠: design.md:61（D5: 道具の途中で 401 が返ったら、その道具と以後の道具も同じエラー）/ design.md:85（D7: 続きの印は 16 個まで、古いものから捨て、捨てた印は「続きの印が古い」のエラー）/ design.md:78（D6: `site_visits` は `www.` を外さない）/ design.md:52（D4: `initialize` の版の受け方）/ specs/ai-access/spec.md にはどれも無い（:144 は「プロセスが動いている間だけ使える」まで）
- kind: technical
- 提案: AI から見える返り方（途中の 401 の後の振る舞い・古い続きの印のエラー・ホスト名の数え方）は要求の本文と Scenario に移す。版の受け方のように AI のアプリとのつなぎの中身にとどまるものは design に残してよい。
- 処置: fixed specs/ai-access/spec.md —— 途中の 401 の後の振る舞い・続きのトークンは 16 個まで・`www.` を外さない数え方を要求に移し、Scenario「動いている途中で資格情報が取り消されると、以後のツールはエラーになる」「古い続きのトークンはエラーになる」「同じ訪問の重複の行は 1 回に数え、前置きの違うホスト名は分ける」を足した。`initialize` の版の受け方は AI のアプリとのつなぎの中身なので design D4（仮）に残した

## R10. 要求の本文だけが言っていて Scenario が言っていないことと、1 つの THEN に主張を束ねた Scenario がある
- 成果物: openspec/changes/st27-ai-satellite/specs/ai-access/spec.md / specs/satellite-platform/spec.md
- 根拠: ai-access/spec.md:87（道具の応答の「どれにも」役を持たせる —— Scenario は :102・:193・:269 の 3 つの道具だけ）/ :146（期間を日本時間の日で受け、+09:00 の 0 時から次の日の 0 時にする —— tasks.md:67 の追加の試験だけで Scenario が無い）/ :205（まとめる道具の 200 行を越える分 —— tasks.md:75 の追加の試験だけ）/ :286（採点の道具の説明の文 —— 試験も無い）/ :204（期間に重なる滞在を数える —— `day` の Scenario が無い）/ satellite-platform/spec.md:75（1 つの THEN に 3 回の応答と台帳の 2 行の主張を束ねている）/ ai-access/spec.md:28（URL の道と `Authorization` の 2 つ）
- kind: technical
- 提案: 本文だけにある 5 つに Scenario を足すか、Scenario にしないものは本文から design へ移す。束ねた Scenario は、片方だけ壊れても落ちるように主張ごとに分ける（少なくとも台帳の行の主張は別にする）。
- 処置: fixed specs/ai-access/spec.md —— 本文だけにあった 5 つに Scenario を足した（「どのツールの応答も、動いている役を持つ」「日本時間の日で渡した期間は…」「まとめた行が 200 を越えると…」「採点のツールの説明は…」「1 日の様子は、前の日から続く滞在も持つ」）。satellite-platform の束ねた Scenario を 3 本（`me`・導いた結果・台帳の行）に分け、ai-access の URL パスと `Authorization` も 2 本に分けた

## R11. 導いた結果のエンドポイントは、呼ぶたびに全期間の滞在と場所の記録を `used` として台帳に残す。`day` や `place_time` を何度も呼ぶと、そのたびに全期間の行が足されるが、design の見積もりに入っていない
- 成果物: openspec/changes/st27-ai-satellite/design.md
- 根拠: 正典 satellite-platform/spec.md:1197（`stay-places` の計算の材料は `from` より前に始まる滞在を含む全部と、場所の記録の全部（全期間）で、材料の全部が台帳の役割 `used` の行になる）/ 正典 data-sensitivity/spec.md:2190 / design.md:169（Risks「1 年の滞在とまとめは数千件」—— 1 回の呼び出しの返す量だけを見ている）/ design.md:74（`day` は `stay-places` を読む。QS-8 は日付を変えて何度も呼ばれうる）
- kind: technical
- 提案: 1 回の呼び出しで台帳に足される行の見積もりに `used` を入れ直す（全期間の滞在の数 × 呼び出しの回数）。抑えるなら、プロセスの中で同じ `stay-places` の結果を使い回す（ファイルには書かない）など、D6（仮）・D7（仮）の範囲で決める。
- 処置: fixed D7 仮 —— 同じ引数の `stay-places`・`place-periods` の結果をプロセスの中で 10 分だけ使い回すことを D7（仮）に足し、Risks に `used` の行の見積もり（2 年で 1 回あたり約 3,700 行、10 問で約 11 万行）を入れた。実際の量は確認バッチ 12.2 で本番の台帳の増え方を数えて Risks に書く

## R12. 確認バッチ 12.2 で本人が `tools/question-set.sh` を走らせる前提（どの機械から・どの本体へ・要る道具）が書かれていない
- 成果物: openspec/changes/st27-ai-satellite/tasks.md
- 根拠: tasks.md:105（接続先の既定は `.env` のサーバの接続先 —— 開発の DB）/ tasks.md:131（本人が `tools/question-set.sh` の表を見る）/ tools/web-login.sh:8-10（`jq` と `curl` を使い、パスワードは `WEB_PASSWORD` から読む）/ 本番の本体は Windows のインストールした形（`crates/installer`）で、本人の PC に repo・bash・`jq` があるかは premises に無い
- kind: technical
- 提案: 12.2 に、どの機械から `--server <本番の接続先>` で走らせるかと、要る道具（bash・curl・jq）を書く。`tools/web-login.sh` は `WEB_PASSWORD` を環境変数で読むので、`question-set.sh` が「環境変数から読まない」を守るには、受けた値を export しないシェルの変数として渡すことを 9.1 に書く。
- 処置: fixed 12.2 —— 12.2 に、repo のある開発の PC（WSL。bash・curl・jq）から `--server <本番の本体の接続先>` で走らせると書いた。9.1 に、パスワードを `jq -Rnc '{password: input}'` に標準入力で渡し、子プロセスの引数と環境変数に載せない（`web-login.sh` の `login` を呼ばない）と書いた

## R13. tasks の検証の抜け: Task 1 の Windows だけの試験は Linux の検証で 0 本でも通り、Task 11 に SPDX の検査が無い
- 成果物: openspec/changes/st27-ai-satellite/tasks.md
- 根拠: tasks.md:35-38（`#[cfg(windows)]` の `st27_cred_` は Linux の `cargo test -p ashiato-winsvc` で走らず、本数の確かめも無い。Task 10 の検証は ci.yml の grep だけ（:115））/ tasks.md:120-125（Task 11 の検査の並びに `tools/check-spdx.sh` が無い。CI は .github/workflows/ci.yml:1053-1054 で走らせる。新しい crate と台本はすべて SPDX の見出しが要る）
- kind: technical
- 提案: Task 1 の検証に `grep -c 'fn st27_cred_' crates/winsvc/src/credential.rs` が 1 以上であることを足す（走るのは CI の Windows の job と明記する）。Task 11 に `tools/check-spdx.sh` を足す。
- 処置: fixed 1.1 —— Task 1 の検証に `grep -c "fn st27_cred_"` が 1 以上を足し、走るのは CI の Windows の job と書いた。Task 2 と Task 11 に `tools/check-spdx.sh` を足した

## R14. 新しく書いた文に、一般的な技術用語を言い換えた語がある
- 成果物: openspec/changes/st27-ai-satellite/specs/ai-access/spec.md / specs/satellite-platform/spec.md / design.md
- 根拠: `python3 scripts/wording.py …` → ai-access/spec.md:17「資格情報つきの口」・:349 Scenario 名「揃っているかの口」・satellite-platform/spec.md:51・:71 の Scenario 名「確かめる口と導いた結果のエンドポイント」（同じ名前の中で「口」と「エンドポイント」が混ざり、「確かめる口」が `GET /satellite/v1/me` だと読めない）・design.md:31・:134 / 読んで拾ったもの: 「道具」（MCP の tool。ふつうは「ツール」）、「定型の問い」（MCP の prompts。ふつうは「プロンプト」）、「続きの印」（`next_page`。ふつうは「続きのトークン」か「カーソル」）、「網で待ち受けない」（ai-access/spec.md:12・:30。「ネットワークで待ち受けない」）、design.md:99 の「本体への求め」（ほかの箇所は「リクエスト」）
- kind: technical
- 提案: 「口」は「エンドポイント」に（Scenario 名は印の名前と一緒に直す。satellite-platform の Scenario は「AI の資格情報で `GET /satellite/v1/me` と導いた結果のエンドポイントを読める」など）。MCP の語は初出で「ツール（tool）」「プロンプト（prompts）」と書き、以後もその語を使う。「続きの印」「網」「求め」も同じ方針で揃える。
- 処置: fixed specs/ai-access/spec.md —— 新しく書いた文の「口」をエンドポイントに、「道具」をツールに、「定型の問い」をプロンプトに、「続きの印」を続きのトークンに、「網」をネットワークに、「求め」をリクエストに、「API の合言葉」を API キーに、「台本」をスクリプトに揃えた（ツールとプロンプトは初出で MCP の tool・prompts と書いた）。Scenario の名前は tasks の名指しと一緒に直した。MODIFIED で写した正典の本文の言い回しは変えていない

## R15. Scenario に実装の名前（crate の名前と cargo のコマンド）が入っている
- 成果物: openspec/changes/st27-ai-satellite/specs/ai-access/spec.md
- 根拠: ai-access/spec.md:21-22（「workspace の依存の一覧（`cargo metadata`）で … 本体のサーバの crate（`ashiato-server`）は依存に無い」）
- kind: technical
- 提案: Scenario は「AI の衛星のプログラムの依存に本体のサーバのコードが無い」と振る舞いの言葉で書き、`cargo metadata` と crate の名前は tasks（2.1 にもう書いてある）に置く。
- 処置: fixed specs/ai-access/spec.md —— Scenario を「AI の衛星のプログラムは本体のサーバのコードに依存しない」（組み立てに使う依存を全部辿る）に直し、`cargo metadata` と crate の名前は tasks 2.1 に置いた

---

## 観点ごとの該当なし

- 観点 1（deep の決定が正典に写っているか）: R3 の D8 の仮の印の食い違い以外は該当なし（確かめた範囲: Q1 推奨 A → ai-access の 1 つ目の要求と D1。Q2 → tasks 12.1。Q3 推奨「8 種類のまま」→ data-sensitivity の最初の承認の SHALL・Scenario は変えず、注記の ★ ST27 だけ。Q4 推奨 B → ai-access「外部 AI として動くのが既定…」の要求と Scenario 5 本。C1〜C15 → design の対応表 :144-159 のとおり D<n> に写り、数値（7・31・366 日、200 件、365 日、1〜5 点）は Scenario にある。`docs/requirements.md` は凍結されており、この change は触っていない —— `git diff --stat 2273dfdd7..HEAD` と作業木に requirements.md の差分なし）
- 観点 3（置き場）のうち Capabilities の一致: 該当なし（proposal の 1 つの New と 2 つの Modified が specs/ の 3 つのディレクトリと一致。`ai-access` は INDEX.md:109 で ST27 のもの。前倒しなし）。MODIFIED の 3 つの要求は、正典との差分が注記と ★ と足した Scenario 1 本だけで、SHALL は変わっていない（要求ごとに正典と diff した）
- 観点 5（Story と要件）: 該当なし（check_chain の観点 8 は OK。価値・完了の判定（ST27.md:93-98）は推奨の答えと食い違わない。specs が満たすのは satisfies の FR-59・FR-60（CH48 の置き換え先）・NFR-14・PERM-3〜6 と、それに従う既存の制約（PERM-7・PERM-13・PERM-14）で、Story と深掘りの外の機能は足していない。手元のログ・採点の道具・承認の列・loopback の決まりは、どれも review/deep.md R2・R5・R6・R11 から仮か自律で置いたもので、NFR-14 と既存の制約の範囲の中）
- 観点 7: 該当なし（spec_overlap.py candidates が 0 件）
- 観点 9: 該当なし（`explain.md` が無い）
- 観点 10（人間に聞くかの振り分け）: R3（D8 の幅は出所に覆われない AI の推論で、自律でなく仮にする）以外は該当なし（確かめた範囲: 自律の D1・D5 は深掘り Q1・Q4 の推奨、D12 は C3（ST38 D8（仮）と正典）、D14 は C11・C12（申し送り CH48）、D15 は正典 data-sensitivity の収集側の決まりで、出所が決定を覆う。外部への送信は Q3・Q4 で事前に聞いていて、D6・D7 は渡す量を減らす側。手元のログ・採点のファイルは本体の外の写しだが、外部へは送らず、review/deep.md R5・R6 が失わない側の仮として扱っている。D3・D6・D11 に `--look` がある。聞きすぎ: 該当なし —— 4 問とも外部への送信か、本人しか知らない事実か、Story が本人に残した範囲）

## 下流の答えの写し（2026-12-23）

検査対象: `spec --answers Q1,Q4,Q1` の未 commit の差分（`design.md` の D18・`tasks.md` の Task 13・`proposal.md` の Impact の 1 行）。base は b21e8fa56。答えが写ったかの判定は `review/answers.md`。
答えの番号のない R8・R9・R11・R12・R3・R4・直しの注意（`deep-answers-4.txt`）は名指しに入っていないので、写ったかを見ていない。

### 機械の検査

| コマンド | 結果 |
|---|---|
| `openspec validate st27-ai-satellite --strict` | `Change 'st27-ai-satellite' is valid`（rc=0） |
| `python3 scripts/check_chain.py .` | `chain: OK (0 件 / 未回収 0 件 / warn 1 件)`（rc=0。warn は FR-109 で、この change と無関係） |
| `python3 scripts/check_scenarios.py . st27-ai-satellite` | `scenarios: OK`（rc=0。4766 件・担保あり 4764・人間の確認待ち 2。待ちの 2 件は `device-collection` と `desktop-collection` のもの） |
| `python3 scripts/review_triage.py . st27-ai-satellite` | `triage: FAIL (17 件)`（rc=1）。17 件とも `review/code.md` の「処置 fixed に re-review の判定が無い（settle_review が判定する）」で、R1・R2・R5・R6・R10・R13〜R24。この後の settle の段が判定するもので、今回の写しとは関係しない |
| `python3 scripts/spec_overlap.py candidates . st27-ai-satellite` | `[]`（0 件） |
| `python3 scripts/evidence.py lint openspec/changes/st27-ai-satellite` | `[OK]`（rc=0。Task 13 の検証コマンドは抽出できる） |
| `python3 scripts/tasks_phase.py …/tasks.md --unwaited` | `13.1`（Task 13 は「人間の確認待ち」の節の後ろにあるが、実装の Task として読まれる） |
| `python3 scripts/wording.py …/design.md …/specs/*/spec.md` | 3 件。`data-sensitivity/spec.md:116`・`satellite-platform/spec.md:16`・`:44` で、どれも今回の差分の外（MODIFIED で写した正典の文） |

## R16. `place` を 365 日で切らないことが design D11（仮）とコードにだけあり、spec は今も「直近 365 日に入るもの」と言っている
- 成果物: openspec/changes/st27-ai-satellite/specs/ai-access/spec.md
- 根拠: specs/ai-access/spec.md:413 は `collected` を、どの種類も「出来事の時刻が直近 365 日に入るものが 1 件以上あるか」と決めている。design.md の D11（仮）は 2eedf7eed で「ただし `place` は … 消していない場所の記録が 1 件以上あることを使う」に変わり、コードも `$1 = 'place' OR e.event_time >= now() - interval '365 days'`（crates/server/src/question_set.rs。同じ commit）。`git diff e6f4c177b -- …/specs` は空で、spec は直っていない。review/code.md R2 の提案は「D11（仮）と spec の要求の文を直し、境い目の試験を足す」だった。archive は spec だけを正典に移すので、このままでは正典がコードと食い違う。本人が合意した GO 資料の IMP-03（1 年より前に登録したきりの場所は「不足: place」になる）も、いまの振る舞いと違う。今回の差分の外で、直前の写しからの差分を読んで見つけた
- kind: technical
- 提案: spec の `collected` の文に `place` の例外（消していない場所の記録が 1 件以上あるか）を書き、Scenario（400 日前に登録した場所と直近の滞在・主観で、`QS-1` の `place` の `collected` と `complete` が真）を 1 本足して、試験に印を置く。settle の R2・R19 の処置と一緒に直す。
- 処置: fixed specs/ai-access/spec.md —— `collected` の文に `place` の例外を書き、Scenario「365 日より前に登録した場所も、揃っているに数える」を足した。試験は Task 14

## R17. 離席から同じウィンドウに戻った後を数え直す規則が design D6（仮）とコードにだけあり、spec に無い。design の「leave の時刻」も、どの時刻かが決まらない
- 成果物: openspec/changes/st27-ai-satellite/specs/ai-access/spec.md / openspec/changes/st27-ai-satellite/design.md
- 根拠: specs/ai-access/spec.md:248 の `pc_app_time` は、前景の区間を「次の前景・離席・電源の切れ・収集から外した窓の記録の出来事の時刻まで」とだけ言い、戻った後に数え直すことを書いていない。この文のとおりに作ると、戻った後の時間は落ちる。design.md の D6（仮）は「直前の前景を leave の時刻から再開する」だが、leave の記録の出来事の時刻は離席の始まりで、戻った時刻は `range_end`（crates/collector-windows/src/contract.rs:651-657、crates/ai-satellite/src/lib.rs:1275-1279）。2eedf7eed はこれを出来事の時刻と読んで離席の時間まで数え、1878d8fb6 で直した。文は直っていないので、同じ読み違いがまた起きうる。review/code.md R17 は「spec の数え方の文も合わせて直す」と書いている。今回の差分の外で、直前の写しからの差分を読んで見つけた
- kind: technical
- 提案: spec の `pc_app_time` に「離席から戻った記録があり、新しい前景の記録が無ければ、直前の前景を戻った時刻から数え直す。離席の間は数えない」を足し、Scenario を 1 本足す（試験は 1878d8fb6 が crates/ai-satellite/tests/st27_mcp.rs:2053 から足した。印を置く）。design D6 の「leave の時刻」は「leave の記録の `range_end`（戻った時刻）」に直す。settle の R17 の処置と一緒に直す。
- 処置: fixed specs/ai-access/spec.md —— `pc_app_time` に戻った後の数え方を書き、Scenario「離席から同じウィンドウに戻ると、戻った時刻から数え直す」を足した。design D6（仮）の「leave の時刻」を `range_end` に直した。印は Task 14

## R18. Task 13 の検証は、版を上げずに例外の行を足すだけでも全部通る
- 成果物: openspec/changes/st27-ai-satellite/tasks.md
- 根拠: 13.1 の 4 つの検証に、`org.bouncycastle` が 1.85 になったことを見るものが無い。4 つ目（grep）は、版が 1.79・1.80.2・1.81 のままのいまの木で走らせて rc=0 だった。2 つ目（ロックの一致）と 3 つ目（組み立てと単体試験）も版を見ない。落ちるのは `tools/check-vulns.sh` だけで、これは GHSA-cggx-vw4r-j93f の例外の行を `osv-scanner.toml` に足しても通る。答え（R7）は「まず上げる。壊れる構成だけを例外にする」で、D18 は例外だけの案を「選ばなかった側」に置いている
- kind: technical
- 提案: 4 つ目の検証に、2 つのロックファイル（`collector-android/app/gradle.lockfile`・`collector-android/buildscript-gradle.lockfile`）の両方に `^org.bouncycastle:bcprov-jdk18on:1.85=` の行があることと、`osv-scanner.toml` に `GHSA-cggx-vw4r-j93f` が無いことを足す（D18 の試しでは例外は要らなかった。壊れる構成が見つかったときだけ、理由を付けて検証を直す）。
- 処置: fixed 13.1 —— 4 つ目の検証に、2 つのロックファイルの `org.bouncycastle` が 1.85 だけであることと、例外の表に GHSA-cggx-vw4r-j93f が無いことを足した

### 観点ごとの該当なし（確かめた範囲）

- 観点 1・6（答えが写ったか）: 該当なし。
  Q4（第 1 回。A. 本人の設定に任せる）は、ai-access の要求「外部 AI とローカル AI のどちらとして読むかは、設定した資格情報で決まる」と Scenario 7 本（`役を指定する引数は受け付けない` を含む）、design D3（仮）・D5・Risks、tasks の Global Constraints・2.1・3.1、proposal の Q4 の行にそのまま残っている。推奨の B（`--as local` の切り替え）が残るのは「選ばなかった側」と、断る引数としての記述だけ。
  Q1 の第 1 回（A. PC で動く MCP のプログラムを作る）は、ai-access の 1 つ目の要求（別のプログラム・標準入力と標準出力・待ち受けない）と D1、proposal にある。「更新する」に書き換わった箇所は無い。
  Q1 の第 2 回（R7。更新する）は、D18・Task 13・proposal の Impact にある（ST27 の中で処置・1.85・`--write-locks`・組み立てと単体試験・壊れる構成だけ理由と 90 日以内の期限つきの例外・`tools/check-vulns.sh` の PASS）。D18 と deep.md は、これを本人の決定ではなく AI の技術の判断と書いている。
  答えの文との違いが 1 つある。答えは「11.1 の証跡を残す」だが、Task 13 は `tools/check-vulns.sh` の証跡を 13.1 に残すとしている（済んだ 11.1 の行を書き換えないため、と本文にある）。検査が通ったことの証跡は残るので、写ったと判定した
- 観点 2（Scenario）: 該当なし（今回の差分は specs を変えていない。`git diff -- …/specs` は空。D18 は組み立てと試験の依存の版で、観測できる振る舞いを足さない）
- 観点 3（置き場）: 今回の差分には該当なし（D18 は製品の振る舞いを述べていない。直前の写しからの差分には R16・R17）
- 観点 4（tasks）: R18 以外は該当なし。Task 13 は後の Task を前提にせず、`tools/check-gradle-locks.sh` が HEAD の木を見る（同スクリプトの `check_fresh`）ので先に commit する、も合っている。`:app:assembleRelease` は 13.1 で走らないが、`collector-android/app/build.gradle.kts` に触れるので CI の組み立ての印の検査（.github/workflows/ci.yml:105 の旗と `tools/check-build-stamp.sh:43`）が走らせる
- 済んだ Task と証跡: 変わっていない。`- [x]` の行は HEAD と 1 字も違わず、`tasks.md` の差分は末尾への 10 行の追加だけ。`review/code.md`・`evidence.jsonl`・`plan-corrections.md` は HEAD と同じ
- D18 の事実: ロックファイルの `org.bouncycastle` は `buildscript-gradle.lockfile` の `classpath` と、`app/gradle.lockfile` の `kotlinBouncyCastleConfiguration`・単体試験の構成だけで、`releaseRuntimeClasspath` には無い。osv.dev の GHSA-cggx-vw4r-j93f は `bcprov-jdk18on` の修正版を 1.85 と返す。使い捨ての複製で試した結果（rc=0・例外 7 行）は走らせ直していない
- 観点 5: 該当なし（check_chain は OK。Task 13 は Story の価値と完了の判定に触れず、利用者から見える変化を足さない）
- 観点 7: 該当なし（spec_overlap.py candidates が 0 件）
- 観点 8: 該当なし（D18・Task 13・proposal の 1 行を読んだ。wording.py もこの範囲では 0 件）
- 観点 9: 該当なし（`explain.md` が無い）
- 観点 10: 該当なし（D18 は仮の印の無い決定で、出所のうち AI の答えだけでは覆えないが、AGENTS.md「依存の脆弱性」の「検査が落ちたら互換の範囲で上げる」が決定を覆う。記録を消さず、外へ送らず、配る携帯アプリの依存も変えない）

### R16〜R18 の直しの確かめ

- R16: 足りている。spec の `collected` の文・design D11（仮）・`question_set.rs` の `$1 = 'place' OR …` が同じことを言う。足した Scenario は 14.1 が名指ししている。
- R17: 指摘した 2 点（spec の文と Scenario・design の `range_end`）は直っている。Scenario の材料と 45 分は、試験 `st27_sum_pc_app_time_resumes_after_idle` と同じ。足した文をコードと突き合わせて、食い違いが 2 つ見つかった（R19・R20）。
- R18: 足りている。4 つ目の検証は、いまの木で rc=1、ロックファイルの版だけを 1.85 に書き換えた写しで rc=0、その写しに GHSA-cggx-vw4r-j93f の行を足すと rc=1 だった。
- 機械の検査: `openspec validate --strict` は valid、`check_chain.py` は OK、`spec_overlap.py candidates` は 0 件、`evidence.py lint` は OK、`review_triage.py` は 17 件（`review/code.md` の re-review 待ちだけ）。`check_scenarios.py` は担保なし 2 件で、足した Scenario 2 本のとおり（Task 14 で印が入る）。

## R19. 離席の間に前景の記録が届くと、`pc_app_time` は離席の時間を数える。spec の「離席の間は数えない」と合わず、Task 14 の「振る舞いはもう実装してある」も成り立たない
- 成果物: crates/ai-satellite/src/lib.rs / openspec/changes/st27-ai-satellite/tasks.md
- 根拠: 収集アプリは離席の間も前景を見続け、題名・URL・アプリが変われば前景の記録を出す（crates/collector-windows/src/engine.rs の `observe` が、離席の状態に関わらず `observe_foreground` を呼ぶ）。衛星の `pc_app_time` は、前景の記録が来るとその時刻から数え始める（`active = Some((name, Some(at)))`）。leave は出来事の時刻（離席の始まり）で並ぶので、離席の途中の前景より先に処理され、戻った時刻の `range_end` が効かない。HEAD の使い捨ての写しで試した: 9:00 にアプリ A の前景、9:10〜9:40 に離席、9:20 に A の題名だけが変わった前景、9:50 にアプリ B の前景。離席を除けば A は 20 分だが、40 分と返った。いまの試験は、離席の間に前景が届く材料を持たない
- kind: technical
- 提案: 離席の間（enter から `range_end` まで）に届いた前景は、アプリの名前だけを替え、数え始めを戻った時刻にする。`crates/ai-satellite/tests/st27_mcp.rs` に上の材料の試験を足す。14.1 の「振る舞いはもう実装してある」を直し、この直しと試験を 14.1 に入れる。spec に「離席の間に届いた前景は、戻った時刻から数える」と Scenario を 1 本足すと、正典にも残る。
- 処置: fixed 14.1 —— Task 14 に、いまのコードで落ちる試験とコードの直しを入れた。spec に規則と Scenario「離席の間に前景の記録が届いても、離席の間は数えない」、design D6（仮）に数え始めの規則を足した

## R20. spec の「離席から戻った記録があれば、直前の前景を … 数え直し」は、収集から外した窓と電源の切れの後にも当てはまって読める。コードは数え直さない
- 成果物: openspec/changes/st27-ai-satellite/specs/ai-access/spec.md / openspec/changes/st27-ai-satellite/design.md
- 根拠: `pc_app_time` は `powered-off`・`excluded` で直前の前景を忘れ（`_ => active = None`）、その後に leave が来ても数え直さない。HEAD の使い捨ての写しで試した: 9:00 にアプリ A の前景、9:10 に収集から外した窓、9:20〜9:30 に離席、9:50 にアプリ B の前景で、A は 10 分。spec の文のとおりに読むと、9:30 から 9:50 も A に足して 30 分になる。戻った先は外した窓なので、正しいのはコードのほう。design D6（仮）の「新しい前景が無ければ、直前の前景を … 再開する」も同じ読み方ができる
- kind: technical
- 提案: spec の文に「電源の切れか収集から外した窓の記録の後は、次の前景の記録まで数え直さない」を足し、design D6（仮）にも同じ条件を書く。
- 処置: fixed specs/ai-access/spec.md —— 電源の切れか収集から外した窓の後は次の前景まで数えない、と書き、Scenario を 1 本足した。design D6（仮）にも書いた

## R21. tasks の Global Constraints の Scenario の本数が合わず、どの Task も名指ししない Scenario が 1 本ある
- 成果物: openspec/changes/st27-ai-satellite/tasks.md
- 根拠: tasks.md:13 は「新しく印を置く Scenario は 62 本: `ai-access` の ADDED 59 本と … 3 本。全部このファイルのどこかの Task が名指しする」と書くが、`grep -c '^#### Scenario' specs/ai-access/spec.md` は 63（今回の 2 本を足す前は 61）で、合計は 66 本になる。`続きの呼び出しの行から、元の呼び出しと何件目からが引ける` は、tasks.md のどこにも無い。review/code.md R10 が同じ 2 点を指摘し、処置は `fixed D9` だが、tasks.md は直っていない
- kind: technical
- 提案: 本数を 66 本（`ai-access` 63 本と 3 本）に直す。名指しの無い 1 本は、済んだ 6.1 の行を書き換えず、14.1 に「印は `st27_mcp.rs` の `st27_continuation_logs_keep_each_period_offset` にもうある」と書いて名指しする。
- 処置: fixed 14.1 —— 本数を 68 本（`ai-access` 65 本と 3 本）に直し、名指しの無かった Scenario を 14.1 に書いた
