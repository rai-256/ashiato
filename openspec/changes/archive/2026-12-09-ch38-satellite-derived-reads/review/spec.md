# CH38 spec レビュー（独立。spec --draft の版）

対象: `proposal.md`・`specs/satellite-platform/spec.md`・`specs/data-sensitivity/spec.md`・`design.md`・`tasks.md`・`docs/changes/CH38.md`。
照合先: `deep.md`（Q1〜Q3 は答え待ち・推奨で記述）・`defaults.md`（C1〜C18）・`premises.md`・`review/deep.md`・正典 `openspec/specs/`（ST45 の archive を含む）・
`crates/server/src/{satellite_read,places}.rs`・`migrations/202611201000_satellite_read_ledger.sql`。

## 機械の検査

| コマンド | 結果 |
|---|---|
| `openspec validate ch38-satellite-derived-reads --strict` | `Change 'ch38-satellite-derived-reads' is valid` |
| `python3 scripts/check_chain.py .` | `chain: OK (0 件 / 未回収 0 件 / warn 1 件)`（warn は FR-109。この change とは関係しない。change なので観点 8 の再生成は無い） |
| `python3 scripts/check_scenarios.py . ch38-satellite-derived-reads` | `FAIL (担保なし 23 件)`。23 件は全部この change が足す Scenario で、tasks の Global Constraints が数える 23 本と同じ（上流の段では試験がまだ無いので、想定どおり） |
| `python3 scripts/review_triage.py . ch38-satellite-derived-reads` | `FAIL (3 件)`: `deep.md R1: escalated なのに deep.md に R1 が無い` / `deep.md R2: design.md の D1 に「仮」の印が無い` / `deep.md R3: escalated なのに deep.md に R3 が無い` → R8 |
| `python3 scripts/spec_overlap.py candidates . ch38-satellite-derived-reads` | `[]`（0 件） |
| `python3 scripts/wording.py <change>/specs/*/spec.md <change>/design.md` | rc=1。当たりのほとんどは、MODIFIED で写した正典の文（「口」「道」「求め」「大きい版」）。新しく書いた文の分は R11 |

---

## R1. 正典 satellite-platform「衛星の資格情報では、まだどの口も通らない」が、衛星向けの契約に載る口を ST45 の 3 つと書き、「衛星が記録を読む経路は、このエンドポイントだけ」と言ったまま残る
- 成果物: openspec/changes/ch38-satellite-derived-reads/specs/satellite-platform/spec.md
- 根拠: 正典 openspec/specs/satellite-platform/spec.md:260（「ST45 の時点で衛星向けの契約に載るのは、自分が誰かを確かめるエンドポイント・…宣言するエンドポイント・…記録を読むエンドポイント…で」）・:272（★ ST45「衛星が記録を読む経路は、このエンドポイントだけにする」）。この change の delta はこの Requirement を MODIFIED にしていない（`grep -n "まだどの口も通らない" specs/satellite-platform/spec.md` が 0 件）。同じ形の列挙を持つ「衛星向けの API の契約を…分けて生成し」は MODIFIED で「CH38 の時点では…」に直している（delta :185）。data-sensitivity の MODIFIED（delta :7）は経路を 2 種類に広げた
- kind: technical
- 提案: 「衛星の資格情報では、まだどの口も通らない」を MODIFIED に足し、:260 の列挙を「CH38 の時点で」と 2 つのエンドポイントを含む形に直す。★ ST45 の注は残し、★ CH38 で経路を広げたことを添える（C17 の書き換えの範囲に入る）
- 処置: fixed specs/satellite-platform/spec.md —— 「衛星の資格情報では、まだどの口も通らない」を MODIFIED に足し、契約に載るエンドポイントの列挙を「CH38 の時点で」と 2 つを含む形に直し、★ CH38 で経路を広げたことを添えた

## R2. 滞在の場所のエンドポイントが台帳に `used` で残す記録の範囲（ページの滞在＋読める場所の記録の全部）が design D12（仮）にしか無い
- 成果物: openspec/changes/ch38-satellite-derived-reads/design.md
- 根拠: design.md:119-123（D12（仮）「場所の記録は全期間の読めるものを全部使い、`used` で残す。滞在はそのページの分だけ」）。specs/data-sensitivity/spec.md:76 は「計算の材料にした記録…1 件ごとに」とだけ言い、滞在の場所で何が材料かを言わない。`used` の行を確かめる Scenario（data-sensitivity :169-173）は場所ごとの期間だけで、滞在の場所の `used` の行を確かめる Scenario は無い。台帳の行は衛星の外から観測できる振る舞い（書き出しに全列で入る。正典 data-sensitivity :2218）で、`openspec archive` は design を正典に写さない
- kind: technical
- 提案: satellite-platform「衛星は滞在ごとに、どの登録した場所に当たるかを読める」か data-sensitivity の台帳の Requirement に、「滞在の場所の材料は、そのページの滞在と、その衛星が読める場所の記録の全部（全期間）」を SHALL で書き、滞在の場所の 1 ページの `used` の行の数（滞在の数＋場所の記録の数）を確かめる Scenario を 1 本足す（D12 は（仮）のまま反転条件を残す）
- 処置: fixed D12 仮 —— satellite-platform「衛星は滞在ごとに…」に「1 回のリクエストの材料は、そのページの滞在と読める本体の場所の記録の全部」を SHALL で足した。1 ページの used の行の数は tasks 6.1 の印なしのテストで確かめる（滞在の数と場所の記録の数の和は材料の件数に依る値で、Scenario の固定の数にしにくい）

## R3. Q2 の context は「滞在の場所はどの案でも滞在と場所の名前の記録を指す行で済む」と本人に見せるが、推奨で書いた仕様（D12）は 1 ページごとに場所の記録の全部を `used` で残す
- 成果物: openspec/changes/ch38-satellite-derived-reads/deep-questions.json
- 根拠: deep-questions.json Q2 の context「滞在の場所（Q1 の (a)）は 1 件が 1 つの滞在を指すので、どの案でも滞在の記録と場所の名前の記録を指す行を残せる。差が出るのは、多くの滞在をまとめた場所ごとの期間」・Q2 の推奨の cost「全期間の滞在の数だけ行が増える」。design.md:121-122（D12 の帰結「ページごとに場所の記録の数だけ `used` の行が増える」）。tasks.md:101（9.1 は場所ごとの期間 1 回あたりだけを数え、滞在の場所のページあたりの量を数えない）
- kind: premise
- 提案: Q2 の推奨の cost に「滞在の場所でも、1 ページごとに読める場所の記録の全部（名前・座標・広さ・補足の変更ごとに 1 件）が行になる」を足す。9.1 で数える量に、滞在の場所の 1 ページあたりの `used` の行（場所の記録の件数）も入れる
- 処置: escalated —— 第 1 回の問いはまだ本人に渡していないので、Q2 の context と推奨の cost を直して同じ 1 枚で見せる（滞在の場所でも 1 ページごとに場所の記録の全部が行になる）。deep.md の Q2 に R3 を書いた。tasks 8.1 で滞在の場所の 1 ページあたりの量も数える

## R4. 最後に書いた名前・座標の記録が衛星から `{}` になったときの戻り方が design D2（仮）と spec で食い違い、座標の戻り方はどこにも Scenario が無い
- 成果物: openspec/changes/ch38-satellite-derived-reads/design.md
- 根拠: design.md:45（D2「名前か座標が読めなくなった場所は場所として扱わず（当たっていた滞在は `null`）、広さが読めなければ前の広さか既定の 100 m に戻る」）。specs/satellite-platform/spec.md:8（「場所の名前は、読める名前の記録のうち最後に書いたもの」= 前の名前の記録が読めれば、その名前で場所として扱う）。defaults.md:17（C7「場所として扱われないか前の値に戻る」）。crates/server/src/places.rs:808（`place_out` は渡された記録の最後の名前を使う）・:584-590（版の終わりは「後に書いた版の区切り」なので、移った後の座標の記録が落ちると、前の座標の版が今まで続く）。このため、移転の後に滞在を 1 件消すと、移る前の座標の近くの滞在がその場所に当たり、移った先の滞在は当たらなくなる。名前を付け直した場所は、前の名前で衛星に返る。spec の Scenario はどれもこの場合を固定していない（「原文には名前があっても…」は名前の記録が 1 件だけの場合）
- kind: daily
- 提案: D2 の文を spec と同じ「読める記録の中で最後のもの（前の名前・前の座標の版・前の広さか既定の 100 m）に戻る。名前か座標の記録が 1 件も読めなければ場所として扱わない」に直す。座標の記録が落ちて前の版が続く場合と、名前を付け直した場所が前の名前で返る場合の Scenario を 1 本ずつ足す（どちらも記録を読むエンドポイントで読める範囲を越えないので、除き過ぎの側の帰結として書く）
- 処置: fixed D2 仮 —— D2 を「読める記録の中で最後のものに戻り、名前か座標の記録が 1 件も読めなければ場所として扱わない」に直し、移転の後の帰結を書いた。spec の SHALL に同じ規則を書き、Scenario「最後に書いた座標や名前の記録が読めないときは、読める中で最後の記録で当てる」を足した

## R5. 滞在の場所のカーソルを記録を読むエンドポイントに渡す側は、spec が何も言わず、今のコードでは通る
- 成果物: openspec/changes/ch38-satellite-derived-reads/specs/satellite-platform/spec.md
- 根拠: design.md:114-116（D11（仮）「記録を読むエンドポイントのカーソルと混ぜない」）。spec :11 と Scenario「滞在の場所のパラメータの誤りとカーソルの誤りは拒否される」（:67-71）は、記録を読むエンドポイントのカーソルを滞在の場所に渡す向きだけを書く。crates/server/src/satellite_read.rs:278-324（`CursorBody` は `deny_unknown_fields` を持たず、`v`・`kind`・`from`・`to` だけを比べる）。滞在の場所のカーソルが同じ版で `kind` に `stay` を持ち、エンドポイントの欄を足しただけなら、`GET /satellite/v1/records?kind=stay` は同じ `from`・`to` でそれを受ける。記録を読むエンドポイントの振る舞いは変えない約束（CH38.md:78）なので、この向きの扱いを決めておく必要がある
- kind: technical
- 提案: 記録を読むエンドポイントが滞在の場所のカーソルを受けたときの結果（`invalid_cursor` にするか、受けてよいか）を spec に書き、Scenario の WHEN に逆の向きを足す。拒むなら、滞在の場所のカーソルを今のデコードが読めない形（別の `v` か `kind` の値）にする、と design D11 に書く
- 処置: fixed D11 仮 —— 逆の向きも invalid_cursor にする。滞在の場所のカーソルの kind の欄に種類の名前に無い値（`@stay-places`）を入れ、記録を読むエンドポイントの読み方を変えずに拒否させる。spec の SHALL と Scenario の WHEN に逆の向きを足した

## R6. Requirement の本文だけが言い、Scenario が言わないことがある（導いた結果のエンドポイントで台帳に書けないときの 500 を含む）
- 成果物: openspec/changes/ch38-satellite-derived-reads/specs/data-sensitivity/spec.md
- 根拠:
  - data-sensitivity delta :79（「書けなければ記録を返さずに 500…結果 `internal` のリクエストの行を書き直す」）と satellite-platform delta :133（読み出しの記録に書けないときの 500 と 1 行）。導いた結果のエンドポイントについての Scenario が無く、tasks.md:76・79 は「印なしのテスト」に置く。「台帳に行の無い記録は導いた結果の計算に入らない」（delta :91）は、この change が守る中心の約束で、Scenario が無いと実装がこれを外しても spec は落ちない
  - satellite-platform delta :9（承認・印・消した状態をカーソルを付けたリクエストでも確かめる）、:7（代表点を持たない滞在は `null`）、:8（場所の名前は読める名前の記録のうち最後に書いたもの）、:8 と :79 の「知らない名前のクエリパラメータは無視する」。どれも Scenario が無い
  - defaults.md:17（C7「名前の記録に印があれば、その名前は使わない」）は spec の一般の規則（:7「記録を読むエンドポイントが返す場所の記録から」）には入っているが、場所の記録に印を付けた場合の Scenario が無い（印の Scenario は滞在に付けた場合だけ。data-sensitivity delta :54-58）
- kind: technical
- 提案: 少なくとも、(1) 導いた結果のエンドポイントで台帳の記録の行の表に書けないときは 500 で場所も滞在も返さず、`internal` の 1 行だけが残る、(2) 名前の記録に「出さない」の印がある場所は導いた結果に出ない、の 2 本を Scenario にする。tasks の 6.1 で「印なし」にしている 500 のテストに、その印を置く
- 処置: fixed 6.1 —— data-sensitivity に Scenario「導いた結果のリクエストで台帳に書けないときは、場所も滞在も返さず internal の 1 行だけが残る」「名前の記録に「出さない」の印がある場所は、その名前で返らない」を足し、6.1 で印を置く。カーソルを付けたリクエストの再確認と代表点の無い滞在は、ST45 の同じ関数を通るので 6.1 の印なしのテストに置いた（関数の既存の Scenario が担保する）

## R7. 「壊してはいけないもの」のうち 2 つが Scenario になっていない
- 成果物: docs/changes/CH38.md
- 根拠: CH38.md:79（「既存の行は記録を読むエンドポイントの行として読める」）→ spec では data-sensitivity delta :91 の ★ の注（SHALL でない）にだけあり、tasks.md:34 は「印なし」のテストに置く。CH38.md:82（「消した記録…が衛星に渡らないこと（導いた結果を通しても）」）→ 導いた結果について、印（delta :54）と消した滞在の時間（delta :60）の Scenario はあるが、滞在の記録そのものを消した場合の Scenario が無い。あわせて CH38.md:89「既存の衛星のテスト…が今のまま通る」と、tasks.md:85（7.1 は st42・st38 の既存のテストの版の値を `1.3` に書き換える）は言っていることが違う
- kind: technical
- 提案: data-sensitivity の台帳の Requirement に「移行の前に書いた行は、エンドポイント `/satellite/v1/records`・使った種類はリクエストした種類・役割 `returned` として読む」を SHALL で書き、Scenario にする（tasks 1.1 の印なしのテストに印を置く）。「消した滞在は導いた結果の計算に入らない」の Scenario を 1 本足す。完了の判定の「今のまま通る」は、「版の値だけを `1.3` に直して通る」に直す
- 処置: fixed 1.1 —— 台帳の Requirement に「列を持つ前の行は records の行として読む」を SHALL で書き、Scenario「エンドポイントの列を持つ前に書いた台帳の行は…」を足して 1.1 で印を置く。Scenario「本人が消した滞在は、導いた結果の計算に入らない」を足した。完了の判定の文を「版の値だけを 1.3 に直して通る」に直した

## R8. review/deep.md の処置が指す D の番号が design と合わず、triage が落ちている
- 成果物: openspec/changes/ch38-satellite-derived-reads/review/deep.md
- 根拠: `review_triage.py` の FAIL 3 件。review/deep.md:35（R2「fixed D1 仮…design D1（仮）に写す」）→ design では D2（仮）（design.md:39）。D1 は「仮」でない Q1 の決定。review/deep.md:71（R7「fixed D2 仮…design D2（仮）に写す」）→ design では D8（仮）（design.md:97）。review/deep.md:28・43（R1・R3 は `escalated Q1`・`escalated Q2`）→ deep.md:5-13 の Q1・Q2 に R1・R3 への言及が無い
- kind: technical
- 提案: R2 の処置を `fixed D2 仮`、R7 の処置を `fixed D8 仮` に直す。deep.md の Q1・Q2 に、どの指摘から問いを直したか（R1・R3）を triage が読める形で書き、`review_triage.py` を通す
- 処置: fixed review/deep.md —— R2 の処置を fixed D2 仮、R7 を fixed D8 仮に直した。deep.md の Q1・Q2 に問いを直した指摘（R1・R10・R3）を書いた

## R9. 依存の順: 経路を足す Task 4・5 が、契約を上げる Task 7 より先にあり、その間は経路と契約の一致の試験が落ちたままになる
- 成果物: openspec/changes/ch38-satellite-derived-reads/tasks.md
- 根拠: 正典 satellite-platform Scenario「サーバの経路は、2 つの契約の口と生存確認と版の受け口を合わせたものにちょうど一致する」（openspec/specs/satellite-platform/spec.md:436）。tasks.md:58（4.1 で router に経路を足す）・:67（5.1）・:84（7.1 で `SatelliteApiDoc` に載せる）。4.1・5.1 の検証は `ch38_stay_places_`・`ch38_place_periods_` だけを走らせるので、`st42_` が赤のまま Task が完了になる
- kind: technical
- 提案: 4.1・5.1 で経路を足すときに `SatelliteApiDoc` にも載せる（版の値と生成し直しは Task 7 に残す）か、4.1・5.1 の検証に `st42_` の経路の試験を足す
- 処置: fixed 4.1 —— 経路を足す Task で契約にも載せる形に組み直した（版を 1.3 に上げるのは Task 4、Task 5 は同じ版で場所ごとの期間を足す）。4.1・5.1 の検証に契約の検査と st42_ を足した

## R10. Scenario の名前・THEN が、確かめる中身とずれている（低）
- 成果物: openspec/changes/ch38-satellite-derived-reads/specs/satellite-platform/spec.md
- 根拠:
  - :533 の Scenario「衛星向けの契約は宣言の口を載せ、版は 1.2」の THEN は `1.3` を確かめる（design.md:106 が理由を書いているが、正典を読む人には名前と THEN が食い違って見える）
  - :101-105「当たった滞在の無い場所は返らず、滞在が無ければ since は null」は GIVEN に滞在が 1 件も無いので、「滞在はあるが当たらない場所は返らない」を確かめていない（1 Scenario に 2 つの主張）
  - :43-47「同じ材料で、本体の場所の画面と同じ場所に当たる」の THEN は場所ごとの件数だけを比べる。件数が同じでも、滞在の割り当てが入れ替わっていれば同じ場所には当たっていない
  - :49-53 は「名前の無いよく居た所」と「書庫の訪問」の 2 つの主張を 1 本にしている
- kind: technical
- 提案: 2 つ目は、当たる滞在のある場所と無い場所が両方ある GIVEN に分ける。3 つ目は THEN に場所ごとの合計の分（`minutes`）も足し、件数と分の両方が画面と同じであることを確かめる。4 つ目は 2 本に分ける。1 つ目は design D9 の制約のままでよいが、正典の Requirement の ★ に「名前の版は過去の値」と書いてあることを確かめる（delta :492 にある）
- 処置: fixed 4.1 —— 場所の画面との一致の Scenario に合計の分を足し、名前の無い所と書庫の訪問、当たらない場所と since の null をそれぞれ 2 本に分けた。版の名前の Scenario は design D9 のまま（★ に過去の値だと書いてある）

## R11. 新しく書いた文に、日常語の比喩（「門」「口」「小さい版」）が入っている（低）
- 成果物: openspec/changes/ch38-satellite-derived-reads/design.md
- 根拠: specs/data-sensitivity/spec.md:16（★ CH38「門を当てた後の値から計算する」）。design.md:5・41・49-56・82・90（「門」「門の関数」「門を当てた後」）・:33（「口が 1 つ増える」）・:9・105（「小さい版を上げる」）・:154（「新しい口を呼ばない」）。proposal.md:15・18・50。spec の本文はほかの所で「エンドポイント」「マイナーバージョン」を使っており、同じものを 2 つの言い方で書いている。「門」は ST45 の「1 つの関数」（正典 data-sensitivity :1877）のことか、エンドポイント全体のことかが読み分けられない
- kind: technical
- 提案: 「門」→「承認・印・欄の除去を当てる関数（`satellite_read.rs` の 1 つの関数）」か「アクセス制御」、「口」→「エンドポイント」、「小さい版」→「マイナーバージョン」に直す（MODIFIED で正典から写した文は対象外）
- 処置: fixed design.md —— 新しく書いた文の「門」「口」「小さい版」を「承認・印・欄の除去を当てる関数」「エンドポイント」「マイナーバージョン」に直した（proposal・tasks・data-sensitivity の ★ も）。MODIFIED で写した正典の文は変えていない

## R12. 場所の材料を本体の場所の記録（`s01-place`）に絞ることが、spec にも tasks にも書かれていない（低）
- 成果物: openspec/changes/ch38-satellite-derived-reads/tasks.md
- 根拠: tasks.md:41（2.1 の絞り込みは「導いた結果は `s01-stay`・`origin='derived'`」で、`place` には絞り込みが無い）。design.md:56（`place` は種類で呼ぶ）。spec :7（「本人が登録した場所のうち…」）。正典 satellite-platform の宣言の例（openspec/specs/satellite-platform/spec.md:1024 `{"kind": "place", "origin": "authored"}`）のとおり、衛星は本体の種類 `place` を書く種類として宣言できる。衛星の書き込み（ST39）が入ると、`place` の種類に `s01-place` 以外の記録が入り、導いた結果の的と `used` の行に混ざりうる（data-sensitivity delta :173 の「5 行」が崩れる）
- kind: technical
- 提案: spec の 2 つの Requirement に「場所の記録は論理ソース `s01-place` の記録だけ」を足し、tasks 2.1 の絞り込みの引数に `s01-place` を入れる
- 処置: fixed 2.1 —— spec の 2 つの Requirement に本体の場所の記録（`s01-place`）だけを使うことを書き、tasks の 2.1 と Global Constraints の絞り込みに `s01-place` を入れた

---

観点 1（deep の決定が正典に写っているか）: R8 のほかに該当なし（確かめた範囲: deep.md の Q1〜Q3 の推奨が specs・design・tasks・CH38.md の完了の判定に写っていること —— Q1 は satellite-platform の ADDED 2 本と design D1・Non-Goals、Q2 は data-sensitivity delta :76・:91 と D5・D6、Q3 は spec :7 と Scenario :49。答えに数値は無い。覆した当初案は無い。change なので要件へ戻すものは無い）。

観点 3（置き場の誤り）: R1・R2・R4 のほかに該当なし（確かめた範囲: design D1〜D12 のうち観測できる振る舞い —— D4 のエラーの順・D8・D10・D11 は spec にある。specs に関数名・crate 名・列名は無い（`s01-stay`・`derived`・`origin` は版 1 の記録の形と論理ソースの表にある語）。proposal の Capabilities と `specs/` のディレクトリは一致。change は INDEX に行を持たない）。

観点 4（tasks の検証）: R9 のほかに該当なし（確かめた範囲: 1.1〜8.1 はどれもコマンドと rc=0 と `-- --list` の下限を持つ。下限は今のコードで足りる —— `st45_` 88 本・`st42_` 36 本・`st38_declare_` 10 本・`places_tests` 158 本。`satellite_api` の bin と `tools/check-{log-private,secrets,satellite-contract,openapi}.sh` はある。9.1 は「物理: realdata」と書いてある）。

観点 5（change の依頼との一致）: R3・R7 のほかに該当なし（確かめた範囲: CH38.md の「完了の判定」は空でなく、deep の推奨・specs と合う。「価値と保守の負担」の読み口ごとの 1 行は design D1 の表にある。依頼の「何を」(c) を作らないのは Q1 の推奨と D1 の延期に依る。写真・SDK・1 日の並びは入っていない。本体に表を足さない（列を足すだけ））。

観点 6: 該当なし（spec --draft。`--answers` の呼び出しではないので answers.md は書かない）。

観点 7: 該当なし（spec_overlap.py candidates が 0 件）。走っている ch21（distribution・verify-environment）・ch30（data-durability・device-collection）・ch33（collection-coverage・device-collection）は、この change の 2 つの capability と Requirement を持たず、名指しもしない。ch30 は `lib.rs` の router に内部のエンドポイント `GET /media/storage` を足し、衛星の資格情報を拒否する（ch30 delta data-durability :133・:172）。この change は衛星向けの契約に足すので、どちらの順で入っても意味は変わらない（独立）。この change が当てにする ST45 は archive 済みで main にある。requires が空のままで足りる。

---

（以下は `spec --answers Q3` の確かめで足した指摘。2026-12-08。観点 6 の結果は review/answers.md）

## R13. Scenario「登録した場所に当たった滞在は、名前の無い所のまとまりに入らない」の GIVEN の距離が、三角形の不等式に反していて作れない（中）
- 成果物: openspec/changes/ch38-satellite-derived-reads/specs/satellite-platform/spec.md
- 根拠: spec.md:166「「カフェ」から 30 m の滞在 A、11-11 に「カフェ」から 150 m で A から 60 m の滞在 B」。カフェ→B の距離は カフェ→A ＋ A→B = 30 + 60 = 90 m 以下にしかならず、150 m は作れない。試験の材料が書けないか、書いた人が距離のどれかを黙って変えることになり、何を確かめるか（B が A の 100 m 以内にあるのに A のまとまりに入らない）が試験によって揺れる
- kind: technical
- 提案: 一直線に並べた作れる値にする。例: 「カフェ」（広さ 100 m）から 90 m の A（カフェに当たる）と、同じ向きに 160 m の B（A から 70 m。どの登録した場所にも当たらない）。THEN はそのまま（B の `place_id` は B の識別子）
- 処置: fixed specs/satellite-platform/spec.md —— 提案どおり A を「カフェ」から 90 m、B を同じ向きに 160 m（A から 70 m）にした

## R14. Scenario「同じ材料で、本体の場所の画面と同じ場所に当たる」の THEN が、名前の無い所の `place_id` を比べる対象に含むかどうか読めない（低）
- 成果物: openspec/changes/ch38-satellite-derived-reads/specs/satellite-platform/spec.md
- 根拠: spec.md:46-48。GIVEN に「どこにも当たらない滞在」があり、Q3 の写しで、その滞在は `place_kind` `unnamed` と自分の識別子の `place_id` を持つようになった（spec.md:30）。THEN の「場所ごとの、`place_id` がその場所の滞在の件数…は、場所の一覧のその場所の…と同じ」は、`unnamed` の `place_id` に当たる行が場所の一覧（`GET /places`）に無いので、全部の `place_id` で比べると偽、登録した場所だけで比べると真になる。どちらで試験を書いても spec と合う
- kind: technical
- 提案: THEN を「`place_kind` が `registered` の場所ごとの、…」に直す（名前の無い所の一致は Scenario「名前の無い所のまとまりは、本体の画面の名前の無いよく居た所と同じになる」が受け持つ）
- 処置: fixed specs/satellite-platform/spec.md —— THEN を「`place_kind` が `registered` の場所ごとの、…」に限った

## R15. Requirement と Scenario の名前が、Q3 の答えの前の意味（登録した場所だけ・当たらない滞在がある）のまま残っている（低）
- 成果物: openspec/changes/ch38-satellite-derived-reads/specs/satellite-platform/spec.md、openspec/changes/ch38-satellite-derived-reads/specs/data-sensitivity/spec.md
- 根拠: satellite-platform spec.md:3「衛星は滞在ごとに、どの登録した場所に当たるかを読める」・:86「衛星は登録した場所ごとに、最初と最後に居た日と合計の時間を読める」は、本文が名前の無い所も返す（:9・:91）。data-sensitivity spec.md:182 の Scenario「導いた結果の計算に使った記録は、当たらなかったものも含めて全部 used の行で残る」は、GIVEN の「どの場所にも当たらない滞在」（:184）が今は名前の無い所に当たるので、名前の「当たらなかったもの」が何を指すか読めない（材料の 5 行という THEN は変わらない）。どちらも ADDED / この change で足した Scenario なので、名前を直しても既存の印は壊れない
- kind: technical
- 提案: Requirement は「どの場所（登録した場所か名前の無い所）に当たるか」「場所ごとに」の形に、data-sensitivity の Scenario は「結果に名前や場所を出さなかったものも含めて」など、今の振る舞いで読める名前に直す。直したら tasks の名指し（4.1・5.1・6.1）も同じ字で直す
- 処置: rejected: 2 つの Requirement の名前は、登録した場所について言っていることが今も正しく、名前の無い所は新しい Requirement「衛星は、登録した場所に当たらない滞在を、名前の無い所にまとめて読める」が 2 つのエンドポイントにまたがって受け持つ（openspec/changes/ch38-satellite-derived-reads/specs/satellite-platform/spec.md:9 が本文から引き、:144 が新しい Requirement）。名前を変えると、合意した GO 資料（go.json）の Q3 に関わらない点の refs まで書き換わり、答えに依らない変更になる。data-sensitivity の Scenario の「当たらなかったもの」は、登録した場所に当たらなかった滞在（THEN は材料の全部で、名前の無い所に入っても変わらない）として読める

## R16. D14（仮）の材料の読み方（`from` より前から、ページの最後の滞在の時刻と識別子まで）を、Task 2 の読み出しの関数が持たない（低）
- 成果物: openspec/changes/ch38-satellite-derived-reads/tasks.md
- 根拠: tasks.md:43（2.1 の関数は「種類と期間を受けて」「ページで区切るか」を選ぶだけ）。tasks.md:62（4.1 は「Task 2 の関数で集めた `s01-stay`（始まりの時刻の順でそのページの最後の滞在までの全部。`from` より前を含む。D14（仮））」）。satellite-platform spec.md:10 は「始まりの時刻の順（同じ時刻は識別子の順）でそのページの最後の滞在までの全部」で、同じ始まりの時刻で識別子が後の滞在は材料に入らない —— 時刻の期間だけでは切れない。Task 2 の試験（ch38_gate_）にもこの切り方は無い。Task 3〜5 の見出しの D 番号にも D13（仮）・D14（仮）が無い（tasks.md:49・:59・:73）
- kind: technical
- 提案: 2.1 に「始まりの時刻と識別子の組を上限にして、最初から読む」呼び方を足し、ch38_gate_ に「同じ始まりの時刻で識別子が後の滞在は材料に入らない」を印なしで足して `-- --list` の下限を 3 に上げる。Task 3 の見出しに D13（仮）、Task 4 に D13（仮）・D14（仮）、Task 5 に D13（仮）を足す
- 処置: fixed 2.1 —— 2.1 に「始まりの時刻と識別子の組を上限にして、最初から読む」呼び方と、上限と同じ始まりの時刻で識別子が後の滞在が入らない試験を足し、`ch38_gate_` の下限を 3 にした。Task 2〜5 の見出しに D13（仮）・D14（仮）を足した

## R17. 名前の無い所の識別子が変わる原因に、滞在の作り直し（遅れて届いた位置・基準の変更）が挙がっておらず、「ほとんど変わらない」の見込みに根拠が無い（低）
- 成果物: openspec/changes/ch38-satellite-derived-reads/design.md
- 根拠: design.md:132（「lookback が毎週読み足す使い方では、ほとんど変わらない」）・:133 と :171（変わる原因は「消す・印を付ける・場所を登録する・座標や広さを変える・承認を変える」で、本人の操作だけ）。本体は滞在を作り直し、どの新しい滞在にも割り当てられなかった滞在に削除の印 `rebuild:absorbed` を付ける（crates/server/src/stay_store.rs:20-22）。正典 derived-records の Requirement「基準を変えて全期間の滞在を作り直せる」（openspec/specs/derived-records/spec.md:127）・Scenario（:234。1 件が 3 件に割れる）。まとまりに最初に入った滞在が作り直しで吸収・分割されると、本人が何もしなくても識別子が変わる。特に lookback の「初めての場所」は、その週に初めて行った所 —— まとまりの最初の滞在がその週にあり、遅れて届いた位置で作り直されやすい所 —— で識別子を使う。Q3 の案の代償「まとめ直しで識別子が変わるときの扱い」の一部が抜けている。spec の本文（spec.md:154「前に始まる滞在が増えた・消えた」）は作り直しも含む書き方なので、spec は落ちない
- kind: technical
- 提案: D13（仮）の識別子の節と Risks に「滞在の作り直し（遅れて届いた位置・基準の変更）でまとまりの最初の滞在が吸収・分割されたとき」を足し、「ほとんど変わらない」は測っていない見込みと書くか消す。tasks 4.1 の契約の説明の「前に始まる滞在や登録した場所が変わると」に「本体が滞在を作り直したとき」を足す
- 処置: fixed design.md —— D13（仮）の識別子の節と Risks に、本体の作り直し（`rebuild:absorbed`・分割）で識別子が変わることを足し、「ほとんど変わらない」を「頻度は測っていない」に直した。tasks 4.1 の契約の説明にも足した
