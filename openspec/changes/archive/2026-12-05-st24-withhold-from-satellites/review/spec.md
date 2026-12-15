# ST24 spec レビュー（st24-withhold-from-satellites）

対象: proposal.md / specs/**/spec.md / design.md / tasks.md、docs/stories/ST24.md・docs/stories/INDEX.md（未 commit の訂正の節と capability 表）・docs/handoff/ST45.md・docs/handoff/ST32.md（未 commit の追記）。
mode: `spec --draft`（deep.md の Q1〜Q3 は答え待ち・推奨で書いた版）。

## 機械の検査（先に写す）

- `openspec validate st24-withhold-from-satellites --strict` → `Change 'st24-withhold-from-satellites' is valid`
- `python3 scripts/check_chain.py .` → `chain: OK (0 件 / 未回収 0 件 / warn 1 件)`（warn は FR-109 の SHALL 2 つ。ST24 と無関係）
- `python3 scripts/check_scenarios.py . st24-withhold-from-satellites` → `scenarios: FAIL (担保なし 62 件 / 名無しの確認待ち 0 件)`。
  62 件はこの change の新しい Scenario の全数（data-sensitivity 41・browsing-views 13・data-durability 2・MODIFIED で足した 6）で、試験がまだ無い段の状態。
  tasks.md の Task 1〜9 が 62 件をすべて名指ししていることを突き合わせた（spec の `#### Scenario:` と tasks.md の `Scenario: …` の差は、MODIFIED の既存 Scenario だけ）。R にしない
- `python3 scripts/review_triage.py . st24-withhold-from-satellites` → `triage: FAIL (5 件)`:
  `deep.md R1 / R2 / R3 / R7 / R8: escalated なのに deep.md に R<n> が無い`（R1 に書いた）
- `python3 scripts/spec_overlap.py candidates . st24-withhold-from-satellites` → `[]`（origin/main で走っている ch21・ch27・ch28・st30 の delta と名前の重なりなし。ch28 は `distribution` だけ）

## R1. review_triage が FAIL: escalated の R1/R2/R3/R7/R8 が deep.md に無い
- 成果物: openspec/changes/st24-withhold-from-satellites/deep.md
- 根拠: `python3 scripts/review_triage.py . st24-withhold-from-satellites` → FAIL 5 件。`scripts/review_triage.py:13`「escalated → deep.md に指摘 id（R<n>）が書かれている」・:642-644。deep.md（19 行）は Q1〜Q3 の問いと答え待ちだけで R の番号を 1 つも持たない。review/deep.md の処置は R1・R2・R3・R8 が「Q1 の族に載せ」、R7 が「Q3 の選べること」
- kind: technical
- 提案: deep.md の Q1 と Q3 に、族として載せた review/deep.md の R1・R2・R3・R8（Q1）、R7（Q3）を 1 行ずつ名指しする（例「族: review/deep.md R1 / R2 / R3 / R8」）。draft の段でも triage は閉じない
- 処置: fixed deep.md （Q1 に review/deep.md R1 / R2 / R3 / R8、Q3 に R7 を「同じ族として載せた独立検査の指摘」で名指しした）

## R2. design D21（仮）・D17（仮）が、spec の「すでに印のある記録」「印を外す」の振る舞いと食い違い、台帳の行の有無が design にだけある
- 成果物: openspec/changes/st24-withhold-from-satellites/design.md / specs/data-sensitivity/spec.md
- 根拠: specs/data-sensitivity/spec.md:8「すでに印のある記録に印を付けることを求める THE SYSTEM SHALL 印も付けた時刻も書き換えず、印を付けた件数 0 …、台帳に行を足さない」/ design.md:123（D21）「`withheld_by` が `'user:span'` なら `'user'` に移し（付けた時刻は最初のまま）、台帳に行を積む（件数 0）」/ specs/record-envelope/spec.md:19「印（付けた時刻と付け方）」—— 付け方は印の一部なので、D21 は「印を書き換えず」「台帳に行を足さない」の両方に反する。
  design.md:104（D17）「`withheld_by` を `'user:span'` に移して…台帳に『外す（1 件）』の行を積み、外した件数 0」—— specs/data-sensitivity/spec.md:258-261 の Scenario は件数 0 と印が残ることだけで、付け方の移りと台帳の行は spec に無い。
  さらに「滞在の印で付いた記録に後から 1 件で印を付け、滞在の印を外す」順（D21 が効く順）の Scenario が無い（:191-194 は 1 件が先の順だけ）。D21 が無いと :8 に従って何も起きず、滞在の印を外したときに 1 件で付けたつもりの印まで外れる
- kind: technical
- 提案: :8 を「印のある記録」の場合分けにする（1 件で付いている → 何もしない / 滞在の時間帯でだけ付いている → 付け方を 1 件へ移し、時刻は動かさず、台帳に行を積む）。D17 の台帳の行も「印は、1 件ずつは外せない」の Requirement に書く。Scenario「滞在の印の後に 1 件で付けた位置の印は、滞在の印を外しても残る」を足す
- 処置: fixed specs/data-sensitivity/spec.md （1 件で付けた印 / 時間帯からだけの印の場合分け。台帳の行と件数 0 を書いた。「印を外す」の 1 件の印は付け方を時間帯へ移して台帳に「外す」。Scenario「滞在の印の後に 1 件で付けた位置の印は、滞在の印を外しても残る」を足した）・D21（仮）・D17（仮）・tasks 4.1

## R3. 「重なる 2 つの時間帯の一方を外しても…」の前提（2 本目の時間帯）が、spec の別の文の下では作れない
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/data-sensitivity/spec.md
- 根拠: :199「WHEN 滞在を作り直す THE SYSTEM SHALL …印の時間帯と少しでも重なる滞在…に印を付ける」—— 作り直しで 10:30〜11:30 になった別の滞在は、10:00〜11:00 の有効な時間帯と重なるので作り直しの時点で印を持つ。:8 は「すでに印のある記録に印を付ける」と何も変えず台帳にも足さないので、:198「滞在に印を付ける → 時間帯として持つ」が 2 本目の時間帯を作るかが読めない。:240-243 の THEN（10:30〜11:00 の位置が印を持ったまま）は 2 本目の時間帯があることを当てにしている
- kind: technical
- 提案: 「時間帯でだけ印の付いた滞在に印を付けると、その滞在の時間帯を新しく持つ」を :198 か :8 の場合分けに書く（R2 と同じ直し）。または Scenario の WHEN を、作り直しで重ならない 2 つの滞在から組み直す
- 処置: fixed specs/data-sensitivity/spec.md （時間帯からだけ印を持つ滞在に 1 件で付けると新しい時間帯を持つ、を場合分けに書き、Scenario の WHEN を「時間帯の印を持つ別の滞在にも 1 件で付ける」に直した）

## R4. 元の滞在が統合で吸収されると画面から、本文ごと消されると口からも、時間帯で付いた印を外せない
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/data-sensitivity/spec.md / specs/browsing-views/spec.md
- 根拠: specs/data-sensitivity/spec.md:247「…作り直しで印を持った滞在）を指す THEN …409 で断り、外すには元の滞在の印を外すことを理由として返す」/ :71「本文ごと消した記録…を 404 で…断る」/ openspec/specs/derived-records/spec.md:248-250（統合で重なりの小さい側の滞在は「滞在の読み出しに現れない」）/ design.md:97（時間帯の表は `stay_id`＝印を付けた元の滞在だけを持つ）。
  印を付けた滞在が統合で吸収されると、画面に残る統合後の滞在は時間帯でだけ印を持ち、外すと 409、元の滞在は画面に出ない（吸収された滞在の識別子を外す口が受けるかは spec にも design にも書かれていない）。印を付けた滞在を消してから本文ごと消すと、外す口は 404 で、時間帯は有効なまま残り、作り直しと後から届く位置に印を付け続ける。defaults.md C11・design.md:71・:160 の「外せば戻る（失うものは無い）」が、この 2 つの場合に成り立たない。
  画面の側も、409 を受けたときの振る舞いが browsing-views に無い（:62 の「失敗をその場に出す」だけ）。割れた滞在の片方（識別子を継がない側）でも同じ 409 になる
- kind: technical
- 提案: 時間帯でだけ印を持つ滞在の「外す」を、その滞在に重なる有効な時間帯をやめる操作として受ける（確認は同じ）か、409 の応答に今も読める滞在を返して画面がそれを示すかを決め、Requirement と Scenario（吸収された滞在・割れた側・本文ごと消した滞在の 3 つ）を足す
- 処置: fixed D17 仮（時間帯からだけ印を持つ滞在の「外す」は、重なる有効な時間帯のうちその滞在の時間に入る部分だけをやめる（残りは時間帯として持ち続ける。本人が指していない時間の印を外さない）。滞在以外は 409 に今読める滞在の識別子を添え、画面はその時刻を出す。本文ごと消して読める滞在が無い場合は厳しい側に残ることを Risks と D17 の「残るもの」に書いた。Scenario「統合された滞在から外すと時間帯ごと印が外れる」「割れた滞在の片方から外しても、もう片方は印を持つ」と browsing-views の 409 の文）

## R5. 統合で広がった部分に後から届いた位置は、次の作り直しまで印が無い
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/data-sensitivity/spec.md
- 根拠: :200「印の時間帯に入る位置の記録が取り込みの口へ届く → …印を付け」/ :201「後から届いた記録への印を、その日の滞在の作り直しの成否に依存させない」/ :207「統合で印の時間帯より広がった滞在は丸ごと印ありになり、広がった部分の位置にも印が付く」/ :210-213（10:00〜11:00 の印が統合で 10:00〜12:00 の滞在に広がる）。
  時間帯は 10:00〜11:00 のままなので、統合の後に 11:30 の位置が届くと :200 は付けず、:199 の次の作り直しでだけ付く。印のある滞在の中に印の無い位置が、作り直しが失敗した日には残り続ける —— :208 が避けたと書いている穴（ST22 R8）と同じ形。defaults.md C11 は広がった部分の位置と後から届いた記録をそれぞれ決めたが、その組み合わせは決めていない（ST45 の後は外へ出る）。厳しい側（付ける）は C11 が既に選んでおり、失うものは無いので人間に聞く問いではない
- kind: technical
- 提案: 後から届いた記録の判定を「有効な時間帯に入る」から「有効な時間帯か、時間帯で印を持つ滞在の時間に入る」へ広げるか、統合の作り直しで時間帯を広げるかを決める（どちらも厳しい側で失うものは無いので仮でよい）。Scenario「統合で広がった部分に後から届いた位置は印を持って入る」を足す
- 処置: fixed D29 仮（後から届いた記録は「有効な時間帯か、印を持つ滞在の時間」で判定。Scenario「統合で広がった部分に後から届いた位置は印を持って入る」）

## R6. 書庫を読み込んで印の時間帯に入る書庫の位置・位置の欄を持つ書庫の項目に、印を付ける段が無い
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/data-sensitivity/spec.md / design.md
- 根拠: specs/data-sensitivity/spec.md:153（範囲に書庫の位置・位置の欄を持つ書庫の項目を含める）と :200（後から届くのは「取り込みの口へ届く」位置の記録だけ）。:220-238 の Scenario はどれも取り込みの口へ送る位置。design.md:119（D20）も取り込みの口と `mark_late_arrivals` だけ。
  正典の削除は、書庫から入る記録を別に扱っている: openspec/specs/record-deletion/spec.md:826-829（「端末の位置・書庫の位置・位置を持つ書庫の項目」が届いたとき、「書庫から入った記録は、格納の後のまとまりで…」）・:848-850（Scenario「本文ごと消した時間に書庫から入った位置は本文が消える」）。
  コードでも削除の後着は経路が 2 つある: 取り込みの口は `stay_store::settle_arrival`（crates/server/src/lib.rs:2070-2081）、書庫は格納の直後の `stay_store::mark_archive_arrivals`（crates/server/src/stay_store.rs:999-1008「書庫 1 冊の格納を commit した直後に、消した滞在の時間帯と重なる書庫の位置へ印を付ける」）。design.md:119（D20）は前者の隣だけを名指す。
  印を付けた後に書庫を読むと、その時間帯の書庫の位置は次の作り直しまで印が無い（作り直しが走らなければ残る。ST45 の後は外へ出る）。厳しい側は C11 の「後から届いた位置にも付ける」で既に決まっていて、失うものは無い
- kind: technical
- 提案: 書庫の読み込みでも、格納と同じか直後のまとまりで時間帯と照らして印を付けることを Requirement に足し、Scenario「印の時間帯に書庫から入った位置は印を持つ」を置く。design D20 と Task 4 に `mark_archive_arrivals` の隣を置き場として足す
- 処置: fixed D20 （書庫の読み込みは格納の直後のまとまりで `mark_archive_arrivals` の隣。Requirement に 1 文と Scenario「印の時間帯に書庫から入った位置は印を持つ」、tasks 4.1）

## R7. 気分の印が「最新の 1 件」だけに付き、同じ日の前の答えと、印の後の書き直しに印が無い
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/browsing-views/spec.md
- 根拠: specs/browsing-views/spec.md:41-44「その日の気分の欄の『衛星に出さない』を押す → その日の最新の気分の記録に印が付く」・:46-49（滞在の気分も最新の 1 件）/ openspec/specs/subjective-log/spec.md:72（同じ値を書き直しても 1 件増える）・:494-495（紐づけ先ごとに前/後ごとの最新と、記録の全部を返す）・:507（前と後は別々の最新）/ docs/stories/ST24.md の価値「ある日の日記のように、この 1 件だけはどこにも出したくない」・PERM-2「ある日の日記」。
  (1) 前と後の最新が 1 日に 2 件あるとき、どちらに付くかが Scenario から決まらない（検証不能）。(2) 同じ日に先に書いた答えは印なしのまま残り、PERM-4 でローカル AI の衛星に最初から承認される種類なので ST45 の後に出る。(3) 印の後に書き直すと新しい最新は印なしで、欄から「出さない」が消える。
  deep の Q1 の族（印を付けた時間帯の中のほかの記録）にも defaults にも、この兄弟（同じ紐づけ先の前の答え・後の書き直し）は無い
- kind: daily
- 提案: 気分の欄の印の対象を「その紐づけ先（日・滞在）の記録の全部、前/後とも」にするか、最新の 1 件だけにするかを決める。前者は厳しい側で失うものは無いので、design に仮の D を立てて閉じられる（反転条件: 本人が最新の 1 件だけを出さないにしたいと言ったら）。後の書き直しに印を引き継ぐかも同じ族として決め、Scenario に前/後と書き直しの場合を書く
- 処置: fixed D30 仮（気分の印は紐づけ先の全部・前と後・書き直した前の答えに付き、後から書いた気分にも付く。外すと全部。data-sensitivity に Requirement 1 本と Scenario 3 本、browsing-views の気分の Scenario を直し、tasks 2.2）

## R8. defaults C3 の「消去の台帳は親の印に従う」が design と specs と ST45 への申し送りに無い
- 成果物: openspec/changes/st24-withhold-from-satellites/design.md / docs/handoff/ST45.md
- 根拠: defaults.md C3 の見出し「履歴の版・消去の台帳は親の印に従う」/ PERM-2（docs/requirements.md:1254-1255「履歴に残した前の版と、消去の台帳は『記録』ではないので自分の印を持たず、親の記録の印に従う。読み出しは必ず親と束ねた形を通す」）/ design.md:35（D3 の見出しは「履歴の版・文字起こし…写真の原本」で消去の台帳が落ちた）/ `grep -n 消去の台帳` で specs の ADDED にも docs/handoff/ST45.md の追記にも無い（正典で消去の台帳に触れるのは書き出しに入れないこと data-durability:380 だけ）
- kind: defer
- 提案: 消去の台帳を衛星が読む形が要るか（衛星に出すものか）を D3 に 1 行で書き、要るなら ST45 への申し送りに「消去の台帳は親の記録の印で束ねる」を足す。要らないなら C3 の見出しとの違いの理由を書く
- 処置: fixed D3 （design.md の D3 に消去の台帳はいまどこにも出ず、衛星に出す形は作らないこと、出すなら親の印で束ねることを書いた）・docs/handoff/ST45.md

## R9. 滞在に印を付けたときの「印を付けた件数」が何を数えるかが決まっておらず、Task 2 と Task 3 で意味が変わる
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/data-sensitivity/spec.md / tasks.md
- 根拠: specs/data-sensitivity/spec.md:5「印を付けた件数とともに 200 で返す」/ :36-39 Scenario「消した滞在の識別子を指定して印を付け … 件数 1 で成功」/ design.md:127（D22: 時間帯の印は消した記録にも付く —— 滞在と一緒に消えた位置にも付く）/ :161-194 の滞在の印の Scenario はどれも件数を言わない / tasks.md:44「この Task では滞在も 1 件として扱う（滞在の時間帯は Task 3）」。
  件数が滞在と位置の合計なら、Task 3 の後に :39 の「件数 1」が落ちる。滞在の 1 だけなら、位置に付いた件数は応答から読めない
- kind: technical
- 提案: 件数を「指定した記録の 1 件（時間帯で付いた位置は数えない）」か「印が付いたすべての記録」かを Requirement に書き、滞在の印の Scenario のどれかに件数を置く。:36-39 の Scenario は Task 3 の後でも同じ件数になる形にする
- 処置: fixed specs/data-sensitivity/spec.md （件数は指定した 1 件だけ。滞在の印の Scenario に件数 1 を置いた）・D16（仮）

## R10. 「作り直しで統合された滞在も印を持つ」が主張を 2 つ束ね、しかも統合で識別子が変わる場合を試さない
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/data-sensitivity/spec.md
- 根拠: :210-213 THEN「統合された 10:00〜12:00 の滞在は印を持ち、11:05〜12:00 の位置の記録も印を持つ」—— 前段は滞在、後段は defaults C11 の「広がった部分の位置」（review/deep.md R2 で escalated）で、別の決定。
  さらに 10:00〜11:00（60 分）と 11:05〜12:00（55 分）の統合は、openspec/specs/derived-records/spec.md:210 により印を付けた滞在の識別子を継ぐので、作り直しが同じ識別子の行の印の列に触れなければ、時間帯の仕組みが無くても前段が通りうる。C11 が守りたい「統合で別の識別子の滞在に吸収されたとき」（:206）を試していない
- kind: technical
- 提案: 2 本に割る（「統合された滞在も印を持つ」「統合で広がった部分の位置も印を持つ」）。前段は、印を付けた滞在が短い側で吸収される組み合わせ（例: 10:00〜10:30 に印、10:35〜12:00 と統合）にする
- 処置: fixed specs/data-sensitivity/spec.md （2 本に割り、吸収の側は印を付けた短い滞在が相手の識別子に吸収される組み合わせにした）

## R11. Requirement の本文だけが言っていて Scenario が言っていない文
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/browsing-views/spec.md / specs/data-sensitivity/spec.md
- 根拠:
  - browsing-views:59「時刻順の記録 1 件・その日の気分・滞在の気分に、同じ形のチェックと確認を置く」—— 外す確認の Scenario（:78-86）は滞在だけ。PERM-9 の確認が、要件の例「ある日の日記」（気分）で e2e に掛からない。口の側の確認（`confirmed`）は画面が常に添えれば素通りする
  - browsing-views:58（畳んだ行の中の 1 件・気分の欄の閉じた行に「出さない」）、:55（付けるときに添え書きを出さない）、:63（衛星がまだ読まないことを書かない。D10・C10）
  - data-sensitivity:71（外す口の他の利用者の記録・API の合言葉）—— 付ける口には :51-64 の Scenario があり、緩める向きの外す口には無い
  - data-sensitivity:200「取り込みの口の応答を変えない」、:267「消した記録を出さない規則を印の有無で変えない」、:101「台帳の行を記録の読み出しに出さない」
- kind: technical
- 提案: 少なくとも「気分の印を外そうとするとその場で確認が出て、やめると外れない」と「外す口は API の合言葉では 403」を Scenario にする。:63 は `messages.ts` を見る検査か e2e の文言の否定で担保する
- 処置: fixed specs/data-sensitivity/spec.md （specs/browsing-views/spec.md も。「API の合言葉では印を外せない」「他の利用者の記録の印は外せない」「気分の印を外そうとするとその場で確認が出て、やめると外れない」の Scenario を足した。:63 の文言は tasks 8.1 の検証に messages.ts の grep を足した。:55・:58・:100・:200・:267 は Requirement の文のまま e2e と試験が見る範囲で担保する）

## R12. Q3 の推奨の形の「閉じた行の右に」が spec に写っていない
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/browsing-views/spec.md
- 根拠: deep.md Q3 の推奨の形「付いた記録は閉じた行の右に『出さない』の文字」/ deep-questions.json Q3 の choices「閉じた行での見せ方: 行の右に『出さない』の文字（推奨）」/ specs/browsing-views/spec.md:58「閉じた行…に、文字『出さない』を出し」・:73-76 Scenario も「閉じた滞在の行に文字『出さない』が出る」で、位置が無い（design.md:90 D15 には「右」がある）
- kind: technical
- 提案: :58 と :76 に「行の右端に」を足す（e2e が位置を測れる形にする）。そうしないと画面がどこに置いても spec が落ちない
- 処置: fixed specs/browsing-views/spec.md （「閉じた行の右端に」を Requirement と Scenario に足した）・tasks 8.1

## R13. tasks の依存順と検証の抜け
- 成果物: openspec/changes/st24-withhold-from-satellites/tasks.md
- 根拠:
  - tasks.md:73（Task 5）「本文ごと消した滞在の錠が印の列を見ないことをここで確かめる。拒まれたら D22（仮）の反転条件に従い、時間帯の印を本文ごと消した行に付けない形へ直す」—— その前提で書く時間帯の印は Task 3（:54）・Task 4（:62）。拒まれると Task 3・4 を作り直すことになる。確かめは Task 3 より前（Task 1 の移行の試験）に置く
  - tasks.md:81（Task 6）「Task 1 の移行に足すか、この Task で同じ移行に足す」—— 置き場が未決。Task 1 を当てた開発の DB に対して、当て済みの移行の中身を後から変えることになる
  - tasks.md:34（Task 1）「書き出しの列の分類…に印の 2 列を足す（足さないと書き出しが分類の欠けで落ちる）」のに、:38 の検証に書き出しの試験が無い（書き出しの試験は Task 7 の :92 が初めて）
- kind: technical
- 提案: 本文ごと消した行への印の書き込みが通ることの確かめを Task 1 の試験へ移す。ビュー 2 つは Task 1 の移行に置くと決める。Task 1 の検証に Task 7 と同じ `cargo test -p ashiato-server export`（`-- --list` で 1 本以上）を足す
- 処置: fixed tasks.md （本文ごと消した行への印の書き込みの確かめを Task 1 へ移した。ビュー 4 つは Task 1 の移行に置くと決めた。Task 1 の検証に書き出しの試験を足した）

## R14. INDEX の capability 表と proposal の数が、この change の delta と合っていない
- 成果物: docs/stories/INDEX.md / openspec/changes/st24-withhold-from-satellites/proposal.md
- 根拠: docs/stories/INDEX.md:100（`desktop-collection` の行に ST24）・:103（`derived-records` の行に ST24）が残ったまま、同じ差分の注記 :153「`derived-records` と `desktop-collection` には delta を置かない」。proposal.md の BREAKING の節「記録の表に列を 1 つ足し、表を足し」に対し、design.md:95 は列 2 つ（`withheld_at`・`withheld_by`）と表 2 つ（台帳・時間帯）
- kind: technical
- 提案: INDEX の 2 行から ST24 を外すか、行に「（delta なし。:152 の注記）」を添える。proposal を「列を 2 つ足し、表を 2 つ足し」に直す
- 処置: fixed proposal.md （docs/stories/INDEX.md: `desktop-collection` と `derived-records` の行から ST24 を外し、注記にそう書いた）・proposal.md（列 2 つ・表 2 つ、ADDED 10 本）

## R15. 文: 「確かめた印」が「出さない印」と同じ語で別物を指す。spec にハーネスの内部の呼び名が入る
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/data-sensitivity/spec.md / specs/subjective-log/spec.md / specs/browsing-views/spec.md / design.md
- 根拠:
  - data-sensitivity:66「印を外すには、外すことを確かめた印が要る」・:76「確かめた印を添えると印が外れる」・:81 ほか —— 1 文の中で「印」が確認の指定と出さない印の 2 つを指す。正典では「削除の印」「画面のログインの印」も既にあり、読み手が取り違える
  - ハーネスの内部の呼び名が正典へ入る: data-sensitivity:157「深掘り Q1（推奨。答え待ち。`loss: exported`）」・:205「review/deep.md R2」・:250「design D17（仮）」、subjective-log:83 の ★ 注記「ST24 の深掘りの独立検査 R5 が使い捨ての Postgres で確かめた」、browsing-views:32・:65「答え待ち」。archive の後は design と review が正典から落ち、「答え待ち」は古くなる
  - data-sensitivity:153「滞在の基準のソース」がこの spec で定義されず、同じ文の「携帯の位置」と同じものか別のものかが読めない（正典 record-deletion:396・:449 の組の呼び名は「滞在・位置・書庫の位置・書庫の項目」）。design.md:11 は 4 組と書いて 3 つしか挙げていない
  - `python3 scripts/wording.py specs/*/spec.md design.md` の当たり: data-sensitivity:3・:10・:200・:223・:233「口」、:69・:247「断り」、browsing-views:100「口」、design.md:8・:12・:48・:79・:119・:125・:127「口」、:50「の道」、:98・:104「断り」（data-sensitivity:10 の「API の合言葉で通る口は…」は正典の Requirement 名の逐語なので除く。「合言葉」の当たり data-sensitivity:10・:61・:63・design.md:50 は正典の Requirement 名と同じ「API の合言葉」の語で、言い換えではないので挙げない）
- kind: technical
- 提案: 確認の指定は「確認済みの指定」など別の語にする（PERM-9 の「明示的な確認」に寄せる）。導出元は「深掘り Q1」「深掘り C11」までにして、`loss:`・review の R 番号・design の D 番号・「答え待ち」を spec から外す（record の段で書き換える前提でも、archive に残らない形にしておく）。「滞在の基準のソース」は正典の組の呼び名で書き、4 組を同じ名前で挙げる
- 処置: fixed specs/data-sensitivity/spec.md （specs・design・tasks: 「確かめた印」を「確認済みの指定」に。spec から `loss:`・review の R 番号・design の D 番号・「答え待ち」と「Q の答えが推奨と違えば」の注記を外した。「滞在の基準のソース」は「その滞在を作った元の位置の記録（携帯の位置）」とし、範囲を 3 つと書いた。「口」「断り」「道」を API・拒否・認可へ。残る「合言葉」と data-sensitivity:11 の「る口」は正典の Requirement 名の逐語）

## R16. ST45 への申し送りの「門は記録の列だけを見ればよい（時間帯と照らし直さない）」は、印の付け漏れの穴と design D19 の反転条件の下で成り立たない
- 成果物: docs/handoff/ST45.md
- 根拠: docs/handoff/ST45.md の追記「滞在の印は時間帯で持つ（ST24 C11）: …門は記録の列だけを見ればよい（時間帯と照らし直さない）」/ design.md:115（D19（仮）の反転条件「印を付ける段を作り直しの後の別のまとまりに分け、その間は**読み出しの側で時間帯と照らす**」）/ R5・R6（統合で広がった部分と書庫から入る位置は、次の作り直しまで列に印が無い）。
  ST45 の上流がこの文を前提に門を作ると、列に印がまだ無い行が衛星へ出る（ST45 の後は戻らない）。D19 が反転すれば、文は逆向きになる
- kind: technical
- 提案: 申し送りの文を「門は記録の列を見る。列が時間帯より遅れて付く経路（D19 の反転・R5・R6 で残るもの）があれば、門の側でも有効な時間帯と照らす」に直すか、R5・R6 を閉じて列が常に揃うことを Scenario で固定してから、いまの文を残す。どちらにするかを D10 に書く
- 処置: fixed D10 （docs/handoff/ST45.md: 列が付く経路を Scenario で固定したこと、書庫は格納の直後のまとまりで付くこと、D19 が反転したら門の側でも時間帯と照らすことを書いた）・D10

## R17. design にだけ書かれた観測できる振る舞い（D22・D25・D16）が specs に無い
- 成果物: openspec/changes/st24-withhold-from-satellites/design.md / specs/data-sensitivity/spec.md / specs/browsing-views/spec.md
- 根拠:
  - design.md:127（D22（仮））「時間帯の印は、時間帯に入る消した記録・本文ごと消した記録にも付ける」—— specs/data-sensitivity/spec.md:14 は 1 件の口で消した記録に付けられることだけ、:263-280 は印を付けた後に消す順だけで、時間帯の印が消した記録に付くことは spec に無い（戻したときに印があるかを決める振る舞い）
  - design.md:142（D25（仮））「口の応答が返るまでチェックを押せなくし」—— specs/browsing-views/spec.md:62 は失敗したときに戻すことだけ
  - design.md:98（D16（仮））「`withheld_by_stay`（409。元の滞在の識別子を添える）」—— specs/data-sensitivity/spec.md:247 は「外すには元の滞在の印を外すことを理由として返す」だけで、どの滞在かを返すかが無い（R4 の画面の振る舞いの手がかりになる）
  `openspec archive` は main specs しか更新しないので、この 3 つは正典から落ちる
- kind: technical
- 提案: D22 は data-sensitivity「印は、消す・戻す・本文ごと消すで変わらない」に「時間帯の印は、時間帯に入る消した記録にも付き、戻したときに印を持つ」を Requirement と Scenario で足す。D25 は browsing-views の 3 本目に「応答が返るまで同じチェックを押せない」を足す。D16 の 409 は「元の滞在の識別子を返す」を :247 に足す
- 処置: fixed specs/data-sensitivity/spec.md （specs/browsing-views/spec.md も。D22: 時間帯の印は消した記録・本文ごと消した記録にも付く Requirement の文と Scenario「消した滞在に印を付けて戻すと、その時間の位置も印を持つ」（消すのは滞在単位なので、滞在を消してから印を付けて戻す形にした）。D25: 応答が返るまで押せない文と Scenario「応答を待つ間はチェックを押せない」。D16: 409 は今読める滞在の識別子を返す文と Scenario の THEN）

## 該当の無い観点

- 観点 1（deep の決定が写っているか）: R1・R8・R12 のほかは該当なし（確かめた範囲: Q1 推奨 → data-sensitivity「滞在に印を付けると、その時間の位置の記録にも印が付く」と D13・Task 3、Q2 推奨 → browsing-views「1 日の画面から印を付けられる記録」と D14・Task 9、Q3 推奨の形 → browsing-views の 3 本目と D15・Task 8（24 CSS px・確認の文面・やめる・畳んだ行は 1 件ずつは Scenario にある）、C1〜C12 → D1〜D12 と specs、C10 → docs/handoff/ST45.md、C12 → docs/handoff/ST32.md。要件へ戻すものは無い（推奨のままなら PERM-2・PERM-9 の字どおり、と proposal に書いてある）。覆した当初案は無い）
- 観点 3（置き場）: R2・R14・R17 のほかは該当なし（確かめた範囲: specs に関数名・crate 名・列名は無い。proposal の Capabilities 6 つと specs のディレクトリ 6 つは一致。MODIFIED の 5 本は正典の本文を残して文を足しただけ（`difflib` で照合）。design の D18 は spec:155・:240-243、D19・D20 は spec:199-201、D23 は browsing-views:56 の文面の固定に対応がある）
- 観点 4（tasks）: R9・R13 のほかは該当なし（確かめた範囲: Task 1〜10 の全てにコマンドと rc の終了条件があり、cargo の件数の下限は Scenario の数と合う（7・16・7・9・6・4・5、計 54）。画面は e2e で、人間の確認待ちは要らない）
- 観点 5（Story）: R7 のほかは該当なし（確かめた範囲: check_chain は OK。docs/stories/ST24.md には未 commit の差分が無い（`git status`）。ST24.md の「壊してはいけないもの」の「既定の感度の値（読み替える。…）」は、値を残して印と読まない C1 と矛盾しない（読み替える＝印なしと読む。docs/requirements.md:1863 の扉 #15 と同じ意味）。ST24.md の完了の判定 3 つは data-sensitivity の 1〜4 本目と record-envelope「内容ハッシュが同じ…」で満たされる。satisfies の PERM-2・PERM-9 の外を specs が満たそうとはしていない（PERM-15 は ST45 への申し送り）。browsing-views の追加は前倒しでなく理由が INDEX の注記にある）
- 観点 6: 該当なし（spec --draft。--answers ではない）
- 観点 8（文）: R15 に書いた

観点 7: 該当なし（spec_overlap.py candidates が 0 件）

## R18. 統合後の滞在から印を外しても、吸収された元の滞在は印を持ったまま残り、後着の判定（D29）がその時間に印を付け続ける —— 「統合された滞在から外すと時間帯ごと印が外れる」の THEN と食い違う
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/data-sensitivity/spec.md / design.md
- 根拠: specs/data-sensitivity/spec.md:286（時間帯でだけ印を持つ滞在を外すと「その滞在と、その時間の位置の記録…の印を外す」—— 吸収された元の滞在の印には触れない）/ :216「印の時間帯か、**印を持つ滞在の時間**に入る位置の記録が取り込み API へ届く → 印を付け」・design.md:160-162（D29（仮）「印を持つ滞在（`withheld_at` が空でない滞在）の時間も判定に入れる」）/ openspec/specs/derived-records/spec.md:248-260（吸収された滞在は読み出しから外れるが行は消えず、基準を戻すと同じ識別子で戻る）。
  :298-301 の Scenario では、10:00〜10:30 の元の滞在は 1 件で付けた印（`'user'`）を持ったまま吸収されている。統合後の滞在から外した後も元の滞在の `withheld_at` は空でないので、D29 の判定では 10:15 に後から届いた位置が「印を持つ滞在の時間」に入って印を持つ。THEN の「その後に届いた 10:15 の位置の記録も印を持たない」と両立しない。
  基準を戻して元の滞在が読み出しに戻ると、滞在は「出さない」なのに、その時間の位置は外れたままになる。これは :169（滞在に印 → その時間の位置にも印）と合わない状態
- kind: technical
- 提案: 統合後の滞在から外すとき、外す時間帯を作った元の滞在（吸収されたもの）の印も同じまとまりで外すと :286 に書く。あわせて :216 と D29 の「印を持つ滞在」を「読み出しに出る（吸収されていない）滞在」に限るかを決め、Scenario「統合された滞在から外した後に基準を戻すと、戻った元の滞在も印を持たない」を足す
- 処置: fixed D17 （統合後の滞在から外すと、その時間の吸収された滞在の行の印も外す。D29 の「印を持つ滞在」は今読める滞在に限った。spec の文と Scenario「統合された滞在から外すと時間帯ごと印が外れる」の THEN に吸収された滞在の行を足した）

## R19. 1 日の画面には 409 になる操作が無いので、browsing-views の 409 の文は試せない。409 で返す「今読める滞在」が無いときも決まっていない
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/browsing-views/spec.md / specs/data-sensitivity/spec.md / tasks.md
- 根拠: specs/browsing-views/spec.md:63「409 で断られたときは…応答が返した滞在の時刻をその場に出す」・tasks.md 8.1（同じ振る舞いを実装させ、e2e の Scenario は無い）。409 になるのは「時間帯でだけ印を持つ、滞在以外の記録」だけ（specs/data-sensitivity/spec.md:285）。1 日の画面で操作できるのは滞在・時刻順の 1 件（PC のウィンドウ・ブラウザ履歴・携帯の前景）・気分（browsing-views:29）で、時刻順の 1 件と気分には滞在の印が付かない（data-sensitivity:171）。滞在は :286 で 200 になるので、画面から 409 に届く操作が無い。
  さらに :285 は「重なる有効な時間帯と時間が重なる、今読める滞在の識別子を返す」としか言っていない。:286 で外した残りの時間帯や、元の滞在を本文ごと消した時間帯（design.md:107「残るもの」）のように、今読める滞在が無い場合に何を返すかが無い
- kind: technical
- 提案: browsing-views:63 と tasks 8.1 の 409 の項を外す（画面に位置の操作を足す Story が持つ）か、残すなら届く操作を名指す。:285 に「今読める滞在が無ければ、滞在の識別子を返さずに 409（時間帯は外せない）」を書き、design D17 の「残るもの」に、:286 の残りの時間帯も入ると足す
- 処置: fixed D17 （1 日の画面の操作はどれも 409 にならないので、browsing-views と tasks 8.1 から 409 の表示を外し、design に API の利用者向けと書いた。今読める滞在が無いときは空の一覧を返すと spec に書いた。tasks 2.2 の置き場も ingest.rs に直した）

## 処置の再確認

確かめた範囲（`git diff c84877569` と未 commit の直しを含む今の成果物）:
- 機械: `openspec validate --strict` → valid。`review_triage.py` → `triage: OK`（指摘 25 件・仮決め 5 件）。`check_scenarios.py` → 担保なし 76 件（data-sensitivity 53・browsing-views 15・data-durability 2・MODIFIED で足した 6。すべてこの change の新しい Scenario で、試験がまだ無い段の状態）
- spec と tasks の名指し: 新しい Scenario 76 本が、tasks.md のどこかの Task にちょうど 1 回ずつ名指しされている（2 つの Task に重なるものは無い）。cargo の件数の下限は Task ごとの Scenario の数に合う: 1.1 が 8（Scenario 5 本と、ほかの 3 本）、2.1 が 18、2.2 が 3、3.1 が 7、4.1 が 16、5.1 が 6、6.1 が 4、7.1 が 5、合わせて 67 で、10.1 の `-ge 67` と一致する。e2e の 12 本（8.1 の 7 本・9.1 の 5 本）と、7.1 の読み出し 3 本で browsing-views の 15 本になる
- 作れない前提: 「重なる 2 つの時間帯の一方を外しても…」（:278-281）は、元の滞在が縮み、隣の滞在が 10:30〜11:30 へ伸びて識別子を継ぐ作り直しで組める。「統合で吸収された滞在の印は統合後の滞在に残る」（:228-231）は derived-records:248-250 の重なりの規則で組める。「消した滞在に印を付けて戻すと…」（:263-266）は件数の規則（:5）と矛盾しない
- 正典との矛盾: 気分の書き込みは正典 subjective-log「主観の記録を積む」の取り込み口を通るので、:355 の「保存と同じまとまりで印を付ける」は書き込みの経路に置ける。前と後が別々に最新を持つことや、書き直すと 1 件増えることを、気分の Requirement（:352-375）は変えていない。MODIFIED の 5 本は正典の本文を残したまま
- 各 R の処置が指摘を閉じたか:
  - R1〜R3、R5〜R17 は閉じた
  - R4 は、統合された滞在と割れた滞在については閉じた（:286、Scenario :298-306）。吸収された元の滞在の印が残る点は R18、今読める滞在が無い 409 は R19 として新しく立てた
  - 確かめた中身: R2 は :8-9・:287 の場合分けと :38-41。R3 は :9 と :280。R5 は :216・:238-241・D29。R6 は :217・:258-261・D20・tasks 4.1。R7 は :352-375・browsing-views:40-48・D30。R8 は D3 と ST45 の申し送り。R9 は :5・:180。R10 は :228-236。R11 は :103-111・browsing-views:109-112・tasks 8.1 の grep。R12 は browsing-views:57・:77。R13 は tasks 1.1。R14 は INDEX の 2 行と proposal。R15 は spec の中にハーネスの内部の呼び名が無いこと（grep 0 件）、`wording.py` の残りが「合言葉」と Requirement 名の逐語だけであること。R16 は ST45 の申し送り。R17 は :218・:263-266、browsing-views:61・:104-107、:285・:296

## spec --answers Q3 の差分のレビュー（2026-12-03）

確かめた範囲: `git diff HEAD -- openspec/changes/st24-withhold-from-satellites/`（未 commit。design.md・proposal.md・specs/browsing-views/spec.md・tasks.md）と未追跡の provisional.jsonl（D31）。差分の外の既存の指摘は見直していない。

機械の検査（先に写す）:
- `openspec validate st24-withhold-from-satellites --strict` → `Change 'st24-withhold-from-satellites' is valid`
- `python3 scripts/check_chain.py .` → `chain: OK (0 件 / 未回収 0 件 / warn 1 件)`（FR-109。ST24 と無関係）
- `python3 scripts/check_scenarios.py . st24-withhold-from-satellites` → `scenarios: FAIL (担保なし 78 件 / 名無しの確認待ち 0 件)`。試験がまだ無い段の状態で、78 件は tasks.md:14 の数と合う。
  spec の `#### Scenario:` のうち tasks.md に名前が出てこないのは MODIFIED の既存の Scenario だけ。browsing-views の 17 本はすべて Task 7.1・8.1・9.1 に名前がある
- `python3 scripts/review_triage.py . st24-withhold-from-satellites` → `triage: OK`（指摘 27 件・仮決め 5 件）
- `python3 scripts/wording.py …/specs/browsing-views/spec.md …/design.md` → design.md:51 の「合言葉」だけ（差分の外）
- `python3 scripts/spec_overlap.py candidates . st24-withhold-from-satellites` → `[]`（観点 7 は該当なし）

## R20. まとめての付け外しの途中で失敗したときの扱いが、design D31（仮）と spec で食い違っている。押せなくなる範囲も design にしか無い
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/browsing-views/spec.md / design.md
- 根拠: specs/browsing-views/spec.md:66「印の付け外しに失敗したとき、ボタンの状態を求める前に戻し」/ design.md:172-176 D31（仮）「途中で失敗したら、そこで止め、それまでに成功した記録の状態はそのまま画面に出し…送る前の状態に戻さない」。
  spec:66 は 1 件の操作とまとめての操作を分けていないので、まとめの途中で失敗したときに「求める前に戻す」と読める。そう読むと D31 と逆になる。
  D31 の「送っている間はまとめのボタンと中の 1 件のボタンを押せなくする」も、spec:65 では「同じボタンを押せなくする」までしか書いていない。中の 1 件のボタンが押せなくなることは design と tasks 9.1 にしか無い。
  どちらも画面で確かめられる振る舞いだが、Scenario が無い（観点 3。R17 と同じ型）
- kind: technical
- 提案: spec:66 の対象を 1 件の操作に絞る。まとめの操作については「途中で失敗したらそこで止め、成功した記録は応答のとおりに出し、失敗をその場に出す」と「送る間は中の 1 件のボタンも押せない」の 2 文を足す。Scenario「まとめて付ける途中で失敗すると、そこまでに付いた印は残る」を足し、tasks 9.1 の e2e で名指す（`page.route` で 3 件目を失敗させる）
- 処置: fixed D31 仮（spec の失敗の文を 1 件の操作に絞り、まとめの途中の失敗と送る間に中の 1 件も押せないことを D31（仮）の中身として spec に足した。Scenario「まとめて付ける途中で失敗すると、そこまでに付いた印は残る」を足し、tasks 9.1 で名指した）

## R21. 答えにもどの D にも無い `aria-pressed` の文が spec と tasks に入っている（属性の名前が spec に入り、文字が変わるボタンと重なる）
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/browsing-views/spec.md / tasks.md
- 根拠: specs/browsing-views/spec.md:53「ボタンの文字を「衛星に出さないを外す」…に変え、印の有無をボタンの押された状態（`aria-pressed`）でも示す」/ tasks.md:105（8.1「`aria-pressed` で印の有無を示す」）。出所は proto.html:241（`aria-pressed="${on}"`、文字は `label+"を外す"`）。
  この文は、本人の答えの文（deep-answers-1.txt:4-12。proto.html:333-342 が組む playground の出力）にも、design のどの D（D15・D23・D25・D31 を含む）にも無い（`grep -n "aria-pressed\|押された状態" design.md` → 0 件）。そのため review/answers.md では、答え以外の変更でどの決定にも当たらないものとして数えた。
  `aria-pressed` は実装の属性名でもある（観点 3）。この文の Scenario も無い（Scenario「キーボードだけで印を付けられる」は印が付くことしか見ない）。
  加えて、ここでは確かめていない外部の出典として、WAI-ARIA Authoring Practices の Button パターンが、トグルボタン（`aria-pressed`）では状態が変わってもラベルを変えないよう求めていると記憶している。そのとおりなら、文字が変わり、しかも押された状態を持つボタンは、読み上げで状態が二重に伝わる
- kind: technical
- 提案: 本人の答えは「付いた後は「衛星に出さないを外す」のボタンに変わる」なので、文字が変わる形を残し、spec:53 と tasks 8.1 から `aria-pressed` を外す（状態は文字で伝わる）。外せば、答え以外の変更は D23・D25・D31（どれも仮）だけになり、review/answers.md を取り直すと決定の行を書ける。残すなら D<n>（仮）に置き、APG との関係を確かめてから書く
- 処置: fixed specs/browsing-views/spec.md （`aria-pressed` の文を spec と tasks 8.1 から外した。状態は本人の答えどおりボタンの文字で伝える）

## R22. Requirement の名前の「チェック」を残すことは、合意を引き継ぐうえでは妥当だが、正典に食い違った名前とハーネスの事情が残る
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/browsing-views/spec.md / design.md
- 根拠: specs/browsing-views/spec.md:50（名前「印の付け外しは、詳細の中のチェックで行い、外すときだけその場で確かめる」）・:71「名前は GO 資料の参照のために変えない」/ design.md:93（D15）。
  理由は機械で確かめられた。go.json の要点のうち、この名前を引くのは screen.2・screen.3・screen.4・impact.rules.R6・impact.findings.IMP-04・impact.acceptance.1。前の 5 つは refs.decisions に Q3 か D23・D25（仮）を持つが、impact.acceptance.1（「画面の Scenario が本物のブラウザの e2e … で通る」）は refs.decisions が空。
  `scripts/agreement.py` の carry（:283-287）は、refs が許された答えと決定に当たらないまま中身が変わった点を見つけると引き継がない。だから名前を変えると、Q3 に依らない acceptance.1 が変わり、合意を聞き直すことになる。
  一方で、ADDED の Requirement なので archive すると名前ごと正典（openspec/specs/browsing-views）に入る。本文（:52「ボタンを置き」）と食い違う名前と、:71 の「GO 資料の参照のため」という、ハーネスの都合が仕様に残る（観点 8）
- kind: technical
- 提案: どちらを取るかは決めず、得失を並べる。(a) 名前を残す: 聞き直しは要らないが、食い違った名前が正典に残る。:71 の後半（GO 資料の参照のため）は design D15 にだけ置き、spec の文は「名前の「チェック」は印を切り替える操作を指す」に留める。(b) 名前を「…詳細の中のボタンで行い…」に変える: acceptance.1 が変わるので合意を聞き直す。(c) 今は残し、archive の後の change で RENAMED にする: 聞き直しは無く、食い違いはその change までの間だけ残る
- 処置: fixed specs/browsing-views/spec.md （(a) を取った。名前は残し、spec の注記は「名前の「チェック」は印を切り替える操作を指す（形はボタン。design D15）」に留め、GO 資料の参照の理由は design D15 にだけ置いた）

## R23. 本文だけが言っていて Scenario が言っていないことがある。新しい Scenario 2 本は 1 つの THEN に主張を 3 つ束ねている
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/browsing-views/spec.md
- 根拠: 本文だけにあるもの —— :53 時刻順の記録 1 件のボタンの文字が「出さないを外す」に変わること（Scenario「時刻順の 1 件に印を付けられる」:35-38 は印が付くことしか見ない）。
  :56 の <対象> のうち「この 1 件」「この滞在の気分」の確認文（Scenario は「この滞在とその時間の位置」:87 と「この日の気分」:127 だけ）。
  :63 まとめて外す確認で「やめる」を選ぶと外れないこと（Scenario「まとめて外すときは 1 回だけ確かめる」:109-112 は「外す」だけ）。
  束ねているもの —— :102「確認は出ずに、中の 5 件の全部が印ありになり、ボタンの文字が…に変わる」と :112「確認は 1 回だけ出て、その文面は「5 件の印を外しますか。」で、外した後は中の 5 件の全部が印なしになる」。どちらも 3 つを言っていて、1 つが落ちても残りで緑に見える（観点 2）
- kind: technical
- 提案: 「この 1 件」の確認文と「出さないを外す」の文字を見る Scenario を 1 本足す。「まとめて外す確認でやめると、5 件とも印が残る」を足す。:102・:112 は、確認が出ないこと／全件の状態／文字・文面に分けるか、e2e でそれぞれを別の assert にすると tasks 9.1 に書く
- 処置: fixed specs/browsing-views/spec.md （Scenario「時刻順の 1 件の印を外すときも短く確かめる」「まとめて外す確認でやめると印は残る」を足した。束ねた THEN は tasks 9.1 で別々の assert にすると書いた。「この滞在の気分」の確認文は、気分の確認の形が「この日の気分」の Scenario と同じ部品なので Scenario を足さない）

## R24. spec に実装の名前 `core.event_folded` が入っている
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/browsing-views/spec.md
- 根拠: specs/browsing-views/spec.md:72「同じ内容の記録を 1 件として読む DB の形（`core.event_folded`）とは別のもの」。ビューの名前は実装の名前（観点 3）。この注記は今回の差分で足された
- kind: technical
- 提案: 「`record-envelope` の『同じ内容の複数行が 1 件として読める』の 1 件にまとめる形とは別のもの」のように Requirement と Scenario の名前で指す。ビューの名前は design（D3・D4）に置く
- 処置: fixed specs/browsing-views/spec.md （`record-envelope` の Requirement の名前で指す形に直した）

## R25. 答えを写した後も、古いまま残った行がある
- 成果物: openspec/changes/st24-withhold-from-satellites/design.md / tasks.md
- 根拠: tasks.md:17「仮: D16〜D30（反転条件は design）」—— D31（仮）が足されたのに範囲が D30 まで。design.md:195「Q1〜Q3 は答え待ち（D13〜D15）」が、次の :196「Q3 は本人の答えが推奨と違い…写した」と食い違う。
  design.md:135 D23（仮）の見出し「外す確認に件数を出さない」が、本文で足した「畳んだ行をまとめて外す確認だけは、外す記録の件数を出す」と食い違う。design.md:87（D14 の答えが「マスタ管理も」だったときの枝）「同じチェックを足す Task」だけが、ボタンへ直されずに残っている（proposal は「印のボタンを足す」へ直した）
- kind: technical
- 提案: tasks.md:17 を「仮: D16〜D31」に、design.md:195 を Q3 の答えを写したことに合わせて直す。D23 の見出しを「外す確認に、まとめて外すとき以外は件数を出さない」の類に、design.md:87 の「チェック」を「ボタン」に直す
- 処置: fixed tasks.md （D16〜D31 に直した）・fixed design.md （Open Questions を答えた後の形に、D23（仮）の見出しを「まとめて外すとき以外は件数を出さない」に直した）。design.md:87 の「チェック」は D14 の、選ばれなかった答えのときの枝で、D14 は仮でない決定なので触らない（答え以外の変更にしない）

## R20〜R25 の処置の後の差分のレビュー（2026-12-03）

確かめた範囲: 前の節で見た差分と、R20〜R25 の処置で変わったところ（spec の 53・66〜68・73・74 行、Scenario 3 本の追加、tasks 8.1・9.1・14・17 行、design の D23 の見出しと Open Questions）。
- `openspec validate st24-withhold-from-satellites --strict` → valid
- `python3 scripts/check_scenarios.py . st24-withhold-from-satellites` → `scenarios: FAIL (担保なし 81 件 / 名無しの確認待ち 0 件)`。試験がまだ無い段で、81 件は tasks.md:14 と合う（browsing-views の `#### Scenario:` は 20 本で、新しい 3 本も tasks 9.1 に名前がある）
- R20〜R25 の処置が指摘を閉じたか: R20・R21・R22・R24・R25 は閉じた。R23 は、「この滞在の気分」の確認文の Scenario を足さない理由が処置に書かれているので閉じた。ただし、束ねた THEN を分ける指示を置く場所が違う（R26）
- `aria-pressed` は spec・tasks・design のどこにも残っていない（grep 0 件）

## R26. 束ねた THEN を別々の assert にする指示が、指示の要らない Scenario の印に付いている
- 成果物: openspec/changes/st24-withhold-from-satellites/tasks.md
- 根拠: tasks.md:119 の括弧「THEN の確認が出ない・全件の状態・文字や文面は別々の assert にする」は、`// Scenario: まとめて付けた後に届いた記録には印が付かない` の後ろにある。
  ところがこの Scenario の THEN（spec:124「先の 5 件は印ありで、後から届いた 1 件は印なし」）には、確認・文字・文面のどれも無い。
  R23 で指したのは「畳んだ行の中の全件にまとめて印を付けられる」（spec:101）と「まとめて外すときは 1 回だけ確かめる」（spec:126）の THEN。この 2 つの印には、括弧の指示が付いていない（tasks.md:117）
- kind: technical
- 提案: 括弧を tasks.md:117 の `// Scenario: 畳んだ行の中の全件にまとめて印を付けられる` と `// Scenario: まとめて外すときは 1 回だけ確かめる` の後ろへ移す
- 処置: fixed tasks.md （別々の assert の指示を「畳んだ行の中の全件にまとめて印を付けられる」「まとめて外すときは 1 回だけ確かめる」の後ろへ移した）

## R27. まとめて付ける途中の失敗の Scenario は「先の 2 件」と言うが、どの順に送るかが spec にも D31 にも無い
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/browsing-views/spec.md / design.md
- 根拠: spec:119「先の 2 件は印ありで、残りの 3 件は印なし」・tasks 9.1（`page.route` で 3 件目を失敗させる）/ spec:68「途中で失敗する … そこで止め」/ design.md:174 D31（仮）「1 件ずつ順に呼ぶ」。
  「順」が画面の並び（時刻の早い順）なのかは決まっていない。決まっていないので、画面のどの 2 件が印ありになるかを THEN から決められない。実装が識別子の順で送っても、`Promise.all` に近い送り方で 3 件目が先に返っても、この Scenario は真偽が定まらない
- kind: technical
- 提案: D31（仮）と spec:68 に「畳んだ行の中の並び（時刻の早い順）に 1 件ずつ送り、前の応答が返ってから次を送る」と書く。THEN を「画面の上から 2 件は印あり、3 件目から下の 3 件は印なし」と、画面の位置で言う
- 処置: fixed D31 仮（送る順を画面の並び順（時刻の早い順）・前の応答を待ってから次と D31（仮）と spec に書き、Scenario の THEN を「時刻の早い 2 件」に直した。tasks 9.1 も同じ）

## R28. spec:66 の「記録 1 件」が、同じ Requirement の「時刻順の記録 1 件」と読み分けにくい
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/browsing-views/spec.md
- 根拠: spec:66「記録 1 件の印の付け外しに失敗したとき、ボタンの状態を求める前に戻し」は、まとめの操作と分けるための言い方で、滞在と気分も含む（Scenario「印の付け外しに失敗するとボタンは元に戻る」は滞在で試す）。
  一方、同じ Requirement の spec:53・59 では、「時刻順の記録 1 件」が時刻順の一覧の 1 行を指す。spec:66 だけを読むと、時刻順の 1 件に限った文とも読める（観点 2・8。重大度は低）
- kind: technical
- 提案: spec:66 を「1 つの記録（滞在・時刻順の 1 件・気分）のボタンで印を付け外しして失敗したとき」のように、まとめの操作でないことを対象の列挙で言う
- 処置: fixed specs/browsing-views/spec.md （失敗の文の対象を「1 つの記録（滞在・時刻順の記録 1 件・その日の気分・滞在の気分）のボタンでの付け外し」と並べて書いた）

## R26〜R28 の処置の再確認（2026-12-03）

- 機械: `openspec validate --strict` → valid。`check_scenarios.py` → 担保なし 81 件（試験がまだ無い段。tasks.md:14 と合う）
- R26 は閉じた（tasks 9.1 の指示が「畳んだ行の中の全件にまとめて印を付けられる」「まとめて外すときは 1 回だけ確かめる」の後ろにある）。R27 は閉じた（D31（仮）・spec:67・spec:120 の THEN・tasks 9.1 が同じ順を言う）。R28 は閉じた（spec:66 が対象を並べる）
- 新しい差分に不備は見つからなかった（R29 は立てない）

## Q4 の写し（1c10a2b37）の差分のレビュー（2026-12-03）

- 機械: `openspec validate --strict` → valid。`check_chain.py` → OK（warn 1 件は FR-109 で、この change に依らない）。`check_scenarios.py` → 担保なし 86 件（試験がまだ無い段。tasks.md:14 の 86 本と合う）。`review_triage.py` → OK。`spec_overlap.py candidates` → 0 件
- 観点 7: 該当なし（spec_overlap.py candidates が 0 件）
- 見た範囲: `git diff HEAD~1 HEAD`（design・proposal・browsing-views・tasks）。前提の確かめに `crates/server/src/day_records.rs:108-111,298-325`・`crates/server/src/archive/mod.rs:22-39`・`crates/server/src/stay_store.rs:916-931`・`web/src/timeline.ts:270-300`・`web/src/DayView.tsx:244-245,587-633`・`proto.html:284-300` を読んだ
- 書庫の記録が滞在の印の範囲に入り、時刻順の記録に出ることは成り立つ。`/day/records` は `ARCHIVE_SOURCES`（`c03-timeline-visit`・`-move`・`c03-legacy-visit`・`-activity`・`c03-myactivity-*`・`c03-chrome-history`・`c03-youtube-*`）を `kind: archive` で返す。このうち前の 4 つは書庫の位置（`archive::LOCATION_SOURCES`）で、後ろの 3 つは位置の欄があれば範囲に入る項目（`item_sources`）。`FOLDABLE_KINDS` には `archive` が入る。
  新しい Scenario のうち「滞在の印で付いた書庫の記録には外すボタンが出ない」と「外しても滞在の印が残る記録は…」は、前提が成り立つ。成り立たないのは R29 の 1 本

## R29. 混ざった畳んだ行の Scenario の WHEN は、記録を行の時間で読む画面では作れない
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/browsing-views/spec.md
- 根拠: spec:155 の WHEN は、10:00 から 11:00 の滞在に印を付けたうえで、9:50・9:55・10:05・10:10・10:15 の 5 件を 1 つの畳んだ行として開く。
  画面は、開いた行の時間だけ時刻順の記録を読む（`web/src/DayView.tsx:244-245` は `/api/day/records?from=<行の始まり>&to=<行の終わり>`）。点の記録は `start >= from && start < to` で絞られる（`crates/server/src/day_records.rs:108-111`）。
  `foldRuns`（`web/src/timeline.ts:278-300`）は、読み込んだ一覧の中でしか畳まない。そのため 9:50 と 9:55 は前の行（移動などの行）に入り、10:00 から 11:00 の滞在の行には 10:05 からの 3 件だけが残る。3 件とも滞在の印だけなので、spec:72 によりまとめのボタンが出ず、WHEN の「まとめて衛星に出さないを外す」を押せない。
  WHEN は作り直しを言っていないので、字のとおりなら滞在の行は 10:00 から 11:00 のままで、5 件は 1 つの畳んだ行に入らない。
  統合で滞在が 9:50 より前まで広がった形を意図しているなら、それを WHEN に書く必要がある。その場合、広がった部分（時間帯の外で、印を持つ滞在の時間の中。data-sensitivity:233「統合で広がった部分の位置も印を持つ」）にある 1 件で付けた印を外したとき、件数 1 で外れるのか、件数 0 で残るのかは spec:287 から決まらない
- kind: technical
- 提案: 5 件を滞在の時間の中に置く。たとえば、同じ製品のマイアクティビティの記録 5 件を 10:05 から 10:25 に並べ、2 件は位置の欄を持たない記録（滞在の印の範囲の外）にして 1 件で印を付け、3 件は位置の欄を持つ記録（滞在の印だけ）にする。
  畳む鍵（`timeline.ts:272` の `runKey`）は位置の欄の有無で分かれないので、5 件は 1 つの畳んだ行に入る。THEN の「印なしになる」2 件は R30 の範囲の限定に依るので、R30 と一緒に直す
- 処置: fixed specs/browsing-views/spec.md （5 件を 10:05〜10:25 の滞在の時間の中に置き、位置の欄を持たない 10:05 と位置の欄を持つ 10:10 に 1 件で印を付ける形にした。R35 の道も同じ Scenario に入れた）

## R30. D17（仮）に足した「範囲に入らない種類は時間帯の中でも件数 1 で外れる」が、data-sensitivity の Requirement・Scenario と Task 4.1 に無い
- 成果物: openspec/changes/st24-withhold-from-satellites/design.md / specs/data-sensitivity/spec.md / tasks.md
- 根拠: design.md:107 の D17（仮）の末尾は、件数 0 で印を保つのを「滞在の印の範囲（D13）に入る種類」に限る。範囲に入らない種類（PC のウィンドウ・ブラウザ履歴・携帯の前景・位置の欄を持たない書庫の項目）は件数 1 で外れる、と決めた（今回の差分）。
  一方、data-sensitivity:287 は「滞在の時間帯に入っていても 1 件で外せるようにし、外した後も時間帯の印が残っていれば…件数 0」と書き、種類を限っていない。Scenario（spec:308-311）は位置の記録だけを試す。
  Task 4.1（tasks.md:69）も「`'user'` の記録が有効な時間帯に入っていれば `'user:span'` へ移して件数 0」と書く。これを字のとおりに作ると、10:40 の PC のウィンドウの記録は外しても `'user:span'` に移る。
  滞在から外すときに外れるのは「その時間の位置の記録」（data-sensitivity:286）で、`'user:span'` に移った PC のウィンドウの記録を外す道は spec に書かれていない。画面は D32 により「出さない（滞在の印）」を出し、ボタンを出さない。
  観測できる振る舞いが design だけにある（観点 3）。`archive` は main specs しか更新しないので、この限定は正典から落ちる
- kind: technical
- 提案: data-sensitivity:287 を「滞在の印の範囲（「滞在に印を付けると、その時間の位置の記録にも印が付く」と同じ）に入る記録の印は、…」と限り、範囲に入らない記録は時間帯の中でも件数 1 で外れると書く。
  Scenario「滞在の印の範囲に入らない記録は、時間帯の中でも 1 件で外せる」（10:40 の PC のウィンドウの記録に 1 件で印を付け、10:00 から 11:00 の滞在にも付けた後で外す → 件数 1 で外れ、印なし）を足す。
  Task 4.1 の文を D17（仮）に合わせ、印を名指して `st24_span_` の本数（`-ge 16`）、tasks.md:14 の本数（86）、Task 10 の `-ge 68` を 1 つずつ上げる
- 処置: fixed specs/data-sensitivity/spec.md （件数 0 で印を保つのを滞在の印の範囲に入る記録に限り、範囲外は件数 1 で外れると書いた。Scenario「滞在の印の範囲に入らない記録は、時間帯の中でも 1 件で外せる」を足し、Task 4.1・本数（87・-ge 17・-ge 69）を直した）

## R31. 畳まれていない 1 件にボタンを置くことが tasks に無く、Scenario の「開く」は画面に無い操作
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/browsing-views/spec.md / tasks.md
- 根拠: spec:71 は「畳んだ行の中の 1 件も、畳まれていない 1 件も同じ」と言う。spec:150 の WHEN は「1 件だけある…記録（畳まれない）を開く」と言う。
  ところが畳まれない 1 件は、開く操作を持たない `<li>` の文字だけ（`web/src/DayView.tsx:600-603`）。時刻順の記録は、滞在の行を開いたときに出る（`DayView.tsx:397,652`）。
  tasks 9.1（tasks.md:115）は 1 件のボタンを「畳んだ行を開いた中の 1 件ごと」にだけ置く。proto.html:286-300 も畳んだ行の中だけ。閉じた行の「出さない」の文（spec:65）の並びにも、畳まれない 1 件が無い。
  このままだと、畳まれない 1 件に印が無いときと 1 件で付けた印があるときに、何が出るかが決まらない。もともとボタンが無ければ、spec:151 の THEN「ボタンは無く」は何もしなくても通る
- kind: technical
- 提案: tasks 9.1 の置き場を「畳んだ行を開いた中の 1 件と、畳まれない 1 件」に広げ（spec:66 の「時刻順の記録 1 件」はどちらも含む）、spec:65 の閉じた行の並びにも畳まれない 1 件を足す。
  spec:150 の WHEN は「その時間に 1 件だけある…記録（畳まれない）がある滞在の行を開く」に直す
- 処置: fixed D33 仮（畳まれない 1 件の行の右に同じボタンを置く。spec の閉じた行の並びに足し、Scenario の WHEN を「滞在の行を開く」に直し、tasks 9.1 の置き場を広げた。provisional.jsonl に載せた）

## R32. 新しい Scenario の THEN が 3〜4 の主張を束ねているのに、tasks 9.1 に別々の assert の指示が無い
- 成果物: openspec/changes/st24-withhold-from-satellites/tasks.md
- 根拠: spec:146 の THEN は「外すボタンが無い」「それぞれに文字が出る」「まとめのボタンが無い」の 3 つを言う。spec:156 の THEN は「確認の文面」「外す求めが 2 件だけに送られる」「その 2 件は印なし」「3 件は滞在の印のまま」の 4 つを言う。
  R23・R26 で、束ねた THEN には別々の assert の指示を付けると決めた。tasks.md:118 の括弧は、前からある 2 本にだけ付いている（観点 2。重大度は低）
- kind: technical
- 提案: tasks 9.1 の `// Scenario: 滞在の印で付いた書庫の記録には外すボタンが出ない` と `// Scenario: 滞在の印が混ざった畳んだ行のまとめて外すは、…` の後ろにも、同じ括弧（THEN の主張ごとに別の assert にする）を付ける
- 処置: fixed tasks.md （新しい 2 本と混ざった畳んだ行の 1 本に、THEN の主張ごとに別々の assert にする指示を付けた）

## R33. 件数 0 を「滞在の印が残った」と読むと、別の画面で先に外された記録にも「出さない（滞在の印）」が出る
- 成果物: openspec/changes/st24-withhold-from-satellites/design.md / specs/browsing-views/spec.md / tasks.md
- 根拠: D31（design.md:176）は「応答が件数 0 の記録（滞在の印が残った）は「出さない（滞在の印）」の表示に変える」と言う。tasks 9.1（tasks.md:117）も「外す応答が件数 0 なら…変える」と言う。
  ところが件数 0 は、印の無い記録を外すことを求めたときにも返る（data-sensitivity:77）。別のタブで先に外した記録や、滞在の印を外したときに一緒に外れた記録がそれに当たる。
  その記録は衛星に出る状態なのに、画面は「出さない（滞在の印）」と出し、ボタンも消える（緩い側を厳しく見せる誤り）。D17（仮）は、読み込んだ後に付き方が変わった場合の 409 を扱うが、この場合は扱っていない。
  spec:73 は「滞在の印を持ったまま残る（外した件数 0）」と、状態と件数を同じものとして書いている
- kind: technical
- 提案: 件数 0 のときは、その記録の印と付き方を読み直してから表示を決める（または、外す応答に外した後の `withheld_by` を添える。D16（仮））と D31・tasks 9.1 に書く。spec:73 の括弧「（外した件数 0）」は外し、条件を状態だけで言う
- 処置: fixed D25 仮（件数 0 のときは `/day/records` を読み直して `withheld`・`withheld_by` のとおりに出すと D25（仮）に書き、spec の条件を「件数 0 なら読み直す」に直した。D31・D32・tasks 9.1 も同じ）

## R34. まとめて外す前からの Scenario の WHEN が印の付き方を言わず、Q4 の後は付き方で真偽が分かれる
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/browsing-views/spec.md
- 根拠: spec:125 の「まとめて外す確認でやめると印は残る」と spec:140 の「まとめて外すときは 1 回だけ確かめる」の WHEN は、「中の 5 件の全部に印のある畳んだ行」と言う。
  Q4 で spec:70 が「件数は 1 件で付けた印の記録の数」になった。5 件に滞在の印だけの記録が入ると、確認の文は「5 件の…」にならない。全件が滞在の印ならまとめのボタンが出ず（spec:72）、spec:141 の THEN「5 件の全部が印なし」も偽になる。
  試験がどの記録で組むかで、真偽が分かれる（観点 2。重大度は低）
- kind: technical
- 提案: 2 本の WHEN を「中の 5 件の全部に 1 件で印を付けた畳んだ行」と言い直す
- 処置: fixed specs/browsing-views/spec.md （2 本の WHEN を「中の 5 件の全部に 1 件で印を付けた畳んだ行」に直した）

## R35. まとめて外した記録に滞在の印が残る道は、Requirement の本文だけにあって Scenario に無い
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/browsing-views/spec.md
- 根拠: spec:73 は「時刻順の記録 1 件の印を外すこと（1 件のボタン・まとめて外す）が成功し、…滞在の印を持ったまま残る」と、まとめて外す道を名指す。Scenario は 1 件のボタンの道だけを試す（spec:158-161「外しても滞在の印が残る記録は…」）。
  D31（design.md:176）が、まとめの中で応答ごとに表示を変える処理を別に持つのに、試験が無い（観点 2。重大度は低）
- kind: technical
- 提案: R29 の直しの後の畳んだ行で、1 件で付けた位置の欄を持つ記録（滞在の時間の中）を 1 件混ぜる。まとめて外した後、その記録が「出さない（滞在の印）」に変わることを THEN に足すか、別の Scenario にする
- 処置: fixed specs/browsing-views/spec.md （混ざった畳んだ行の Scenario に、まとめて外した 10:10 が「出さない（滞在の印）」に変わることを足した。R29 と同じ直し）


## R29〜R35 の処置の再確認（2026-12-03）

- 機械: `openspec validate --strict` → valid。`check_chain.py` → OK。`check_scenarios.py` → 担保なし 87 件（tasks.md:14 の 87 本と合う。data-sensitivity 54・browsing-views 25）。`review_triage.py` → OK。`spec_overlap.py candidates` → 0 件
- 見た範囲: `git diff 1c10a2b37 ae63c7036`（design・provisional.jsonl・browsing-views・data-sensitivity・tasks）
- R29 は閉じた。5 件は 10:05〜10:25 の滞在の時間の中にあり、同じ製品なので 1 つの畳んだ行に入る（`timeline.ts:272` の `runKey` は位置の欄で分かれない）。
  10:05 は範囲の外で件数 1 で外れ（data-sensitivity の新しい文）、10:10 は件数 0 で滞在の印が残る。THEN の 4 つの主張は spec と D17（仮）・D25（仮）に合う
- R30 は閉じた。data-sensitivity:287-288 が範囲で分け、Scenario「滞在の印の範囲に入らない記録は、時間帯の中でも 1 件で外せる」を足し、Task 4.1 が名指す。本数も 17・87・69 で合う
- R31 は閉じた。D33（仮）で置き場を決めて provisional.jsonl に載せ、spec:65 の閉じた行の並びと spec:150 の WHEN、tasks 9.1 を直した
- R32 は直したが、指示の付け方の範囲が読めない（R36）
- R33 は閉じた。読み直しの仕組みは D25（仮）に書かれ、D31・D32・spec:73・tasks 9.1 が同じことを言う。ただし、読み直して「印が無い」と出す側に Scenario が無い（R37）。読み直す先が「滞在の行」に限られている（R38）
- R34・R35 は閉じた（spec:125・140 の WHEN、混ざった畳んだ行の THEN）

## R36. 別々の assert の指示「この 2 本と次の 1 本」が、どの Scenario を指すか読めない
- 成果物: openspec/changes/st24-withhold-from-satellites/tasks.md
- 根拠: tasks.md:121 の括弧「（この 2 本と次の 1 本は、THEN の主張ごとに別々の assert にする）」は、3 本の印（「滞在の印で付いた書庫の記録には…」「畳まれていない書庫の記録も…」「滞在の印が混ざった…」）の後ろにある。
  直前の 2 本と読むと、R32 で挙げた「滞在の印で付いた書庫の記録には外すボタンが出ない」（THEN が 3 つの主張）が外れる。
  前に書いた括弧（tasks.md:118「この 2 本は…」）は、直前の 2 本を指している（観点 4。重大度は低）
- kind: technical
- 提案: 括弧の中で Scenario の名前を挙げる（「滞在の印で付いた書庫の記録には外すボタンが出ない」「滞在の印が混ざった…」「外しても滞在の印が残る…」は THEN の主張ごとに別々の assert にする）
- 処置: fixed tasks.md （別々の assert にする 2 本を、括弧の中で Scenario の名前で挙げた）

## R37. 件数 0 を読み直して「印が無い」と出す道が、Requirement の本文にだけあって Scenario に無い
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/browsing-views/spec.md
- 根拠: spec:73 は、件数 0 のとき読み直して「印が無ければ印の無い表示に変える」と言う。この道は R33 で挙げた誤り（衛星に出る記録を「出さない」と見せる）を防ぐ側にある。
  Scenario は滞在の印が残る側だけを試す（spec:158-161、混ざった畳んだ行の 10:10）。件数 0 で返ったときに、読み直さず「出さない（滞在の印）」と決め打ちする実装でも、全 Scenario が通る（観点 2）
- kind: technical
- 提案: Scenario「先に外された記録は、件数 0 でも印の無い表示になる」を足す。WHEN は、1 件で印を付けた記録の画面を開いたまま、別の求めでその記録の印を外してから、画面で「出さないを外す」を押して「外す」を選ぶ。THEN は、その記録のボタンが「出さない」になり、文字「出さない（滞在の印）」が出ない。
  tasks 9.1 の e2e の印に足す（別の求めは `page.request` で送る）
- 処置: fixed specs/browsing-views/spec.md （Scenario「外した件数が 0 でも印が無ければ、印の無い表示に変わる」を足し、tasks 9.1 と本数（88）に足した）

## R38. 読み直す先が「開いている滞在の行」に限られ、移動などの行の時刻順の記録が入らない
- 成果物: openspec/changes/st24-withhold-from-satellites/design.md / tasks.md
- 根拠: D25（仮）（design.md:147）と tasks 9.1（tasks.md:117）は、「開いている滞在の行の時刻順の記録（`/day/records`）を読み直す」と言う。
  時刻順の記録は、移動・その他の行を開いたときにも出る（`web/src/DayView.tsx:448` の `RecordsView`）。spec:66 の「時刻順の記録 1 件」と D33（仮）は、どの行の中かを分けない。
  移動の行の中の 1 件で件数 0 が返ったとき、どこを読み直すかが書かれていない（観点 3・4。重大度は低）
- kind: technical
- 提案: D25（仮）と tasks 9.1 の「開いている滞在の行」を「その記録が並んでいる開いた行（滞在・移動・その他）」に直す
- 処置: fixed D25 仮（読み直す先を「その記録が出ている行（滞在の行・移動などの行）」にした。tasks 9.1 も同じ）


## R36〜R38 の処置の再確認（2026-12-03）

- 機械: `openspec validate --strict` → valid。`check_chain.py` → OK。`check_scenarios.py` → 担保なし 88 件（tasks.md:14 の 88 本と合う。browsing-views 26）。`review_triage.py` → OK。`spec_overlap.py candidates` → 0 件
- R36 は閉じた（tasks.md:122 の括弧が Scenario の名前で 2 本を挙げる）
- R37 は閉じた。Scenario「外した件数が 0 でも印が無ければ、印の無い表示に変わる」（spec:163-166）は PC のウィンドウの記録で組む。範囲の外なので、件数 0 になるのは先に外されたときだけで、読み直しの道を確かに通る。tasks 9.1 が名指し、別の求めの送り方も書いている
- R38 は閉じた（D25（仮）と tasks 9.1 の読み直す先が「その記録が出ている行（滞在の行・移動などの行）」になった）
- 新しく足した Scenario の THEN は 3 つの主張を束ねているのに、別々の assert の指示が無い（R39。重大度は低）

## R39. 新しい Scenario の THEN が 3 つの主張を束ねているのに、別々の assert の指示が無い
- 成果物: openspec/changes/st24-withhold-from-satellites/tasks.md
- 根拠: spec:166 の THEN は「外す応答は件数 0」「ボタンの文字は「出さない」に戻る」「文字「出さない（滞在の印）」は出ない」の 3 つを言う。
  R33 の誤りを防ぐのは 3 つ目で、ボタンの文字だけを見る試験でも緑になる。tasks.md:122 の括弧は別の 2 本だけを挙げる（R23・R26・R32 と同じ形。観点 2）
- kind: technical
- 提案: tasks.md:122 の括弧に `外した件数が 0 でも印が無ければ、印の無い表示に変わる` を足す
- 処置: fixed tasks.md （別々の assert にする括弧に、この Scenario の名前を足した）


- R39 の処置の再確認（2026-12-03）: 閉じた（8a860dce8。tasks.md:122 の括弧が `外した件数が 0 でも印が無ければ、印の無い表示に変わる` を足して 3 本を挙げる。spec・design は変わらず、新しい不備は無い）


## Q5 の写し（3540a7195）の確かめ（2026-12-04）

- 機械: `openspec validate --strict` → valid。`check_chain.py` → OK（warn 1 件は FR-109。この change と関係しない）。
  `check_scenarios.py` → 担保なし 6 件（3540a7195 で足した 6 本。browsing-views 3・data-sensitivity 3。Task 11 の前なので想定どおり）。
  `review_triage.py` → FAIL 12 件（code.md R1〜R14 の fixed に再判定が無い。settle_review の受け持ちで、この席の対象外）。
  `spec_overlap.py candidates` → 0 件
- 本数: ADDED の Scenario は data-sensitivity 57・browsing-views 29・data-durability 2（`#### Scenario:` を節ごとに数えた）。tasks.md:14 の 57 / 29 / 94 と合う
- D35（仮）の前提は正しい: 離席の行は `leave` の記録から作り（`crates/server/src/day_records.rs:226-233` の許可リスト）、対の `leave` がまだ無い `enter` だけを離席中の行にする（同 :421-458 の `normalize_all`。対の鍵は `(device_id, event_time)`）。
  `leave` の `event_time` は離席の始まり（`crates/collector-windows/src/engine.rs:572-579` の `leave_record(since, …)` は `WindowPayload::new(RecordKind::Idle, since)`）で、`enter` も同じ `since`（同 :331-333・:547-553）。
  停止（`powered-off`）・除外（`excluded`）・取れていない区間（`gap`）は 1 件の記録から 1 行を作る（day_records.rs:234-252・:290-300）ので、対を持つのは離席だけ。
  収集の記録は `device_id` が空にならない（`crates/server/src/ingest.rs:196`）。後から届いた記録に付ける段（`mark_arrivals`）は利用者ごとの錠を取る（`crates/server/src/withhold.rs:294-301`）ので、11.1 が D29（仮）と同じ置き場に置けば、付けると届くが重なっても片割れは残らない
- Task 11 の検証コマンドは実在の形（`crates/server/src/withhold_tests.rs`・`web/e2e/st24-withhold.spec.ts`・`day-timeline.spec.ts`・`day-feeling.spec.ts` はある。`cargo test -p ashiato-server st24_away_pair_ -- --list` はいま 0 本で、11.1 の `-ge 3` が新しい試験を求める）。依存の順（11.1 → 11.2 → 11.3）も合う。人間の確認待ちは要らない
- 観点 3: D34 の観測できる振る舞い（4 つの行のボタンと確認・滞在の印の文字が出ない）は browsing-views に、D35（仮）の対の付け外し・後から届いた記録・読み出しは data-sensitivity にある。新しい specs の文に関数名・列名は無い。proposal の Capabilities と specs のディレクトリは変わっていない
- 観点 5: ST24.md の「完了の判定」（docs/stories/ST24.md:53-57）と Q5 は食い違わない。`satisfies` の外の要件を足していない
- 観点 7: 該当なし（spec_overlap.py candidates が 0 件）
- 観点 8: 新しい文に、日常語への言い換えとハーネスの呼び名は無い（`wording.py` が当てたのは前からある行だけ。「同じまとまりで」「求め」は、この spec が前から使う語（data-sensitivity に「同じまとまりで」が 10 か所）で、新しい言い換えではない）

## R40. 新しい SHALL の「離席…の行」が、1 日の一覧の取れていない時間の行とも読める
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/browsing-views/spec.md / specs/data-sensitivity/spec.md
- 根拠: browsing-views:37 の 2 つ目の SHALL は「PC の離席・PC の停止・PC の除外の件数・携帯の記録が取れていない区間の行に、…ボタン…を、行の右に置く」とだけ言い、時刻順の記録の中の行に限っていない。
  正典の openspec/specs/browsing-views/spec.md:689 は、1 日の一覧の取れていない時間の行（Requirement「取れていない時間は行として出る」）を、まさに「離席・PC の停止・除外・スマホの行」と呼ぶ。
  この一覧の行は記録の識別子を持たず（`web/src/timeline.ts:52-61` の `Gap`。`web/src/DayView.tsx:96` の `GapRow`）、除外は続く記録を 1 行にまとめて件数を足す（正典 :685-686）。そのため「この 1 件」の印を付ける相手が決まらない。
  data-sensitivity:389 の「1 日の画面の読み出しで、離席の行の印の有無を…」も、どちらの読み出しかを言っていない。
  Q5 の族（deep-questions-r3.json の family）も、この一覧の行を「置く」「置かない」のどちらにも挙げていない。これは Q5 の upstream_miss（「全部の種類を『置く』『置かない』のどちらかに書く」）と同じ型（観点 2。重大度は中）
- kind: technical
- 提案: browsing-views:37 を「時刻順の記録のうち、PC の離席…の行に」とし、:38 の「画面に置かない」に「1 日の一覧の取れていない時間の行（記録の識別子を持たず、除外は複数の記録をまとめる）」を理由とともに足す。data-sensitivity:389 は「時刻順の記録の読み出し（`/day/records` の 1 件）」と言う。
  置かなくても、同じ記録は開ける行（滞在・移動・その他・記録なし）の時刻順の記録に出る。時刻順の記録は行の範囲と重なる区間の記録を返し（`web/src/DayView.tsx:262-265`・正典 browsing-views:404）、取れていない時間の行は始まりを含む行の直後に置かれる（正典 :689）。
  届かないのは「消した」の行の時間だけで、この行は開けない（DayView.tsx:247）。ここは前景の記録も同じで、Q5 の 4 つに限らない。そのため kind は technical とした。「消した」の行の時間の記録の扱いを Q5 の範囲と見るなら、premise に上げる
- 処置: fixed specs/browsing-views/spec.md （SHALL を「時刻順の記録のうち」に限り、一覧の取れていない時間の行に置かない SHALL と理由を足した）・specs/data-sensitivity/spec.md（読み出しの SHALL は R43 で消した）・tasks 11.2（`GapRow` に置かない）

## R41. D35（仮）は Q5 で本人に見せた細部（行を作る 1 件に付ける）を広げているのに、そう書いていない
- 成果物: openspec/changes/st24-withhold-from-satellites/design.md
- 根拠: deep.md:66 の推奨の細部と deep-questions-r3.json の context の「案 1 の細部」は、「離席の行は収集アプリが送った『離席から戻った』記録（離席中なら『離席した』記録）に付ける」。本人はこれを見て案 1 を選んだ。
  D35（仮）（design.md:203-207）は対の両方に付け・外し、後から届いた記録にも付けるので、見せた細部より広い。厳しい側で、（仮）の印もあり、provisional.jsonl にも載っている。ただ本文は、Q5 の細部を置き換えたことを言っていない。
  確認バッチと deep-review の席は、本人が見た形との差を D35 の本文から読めない（観点 1）
- kind: technical
- 提案: D35（仮）の本文に 1 行足す。「Q5 で見せた細部（行を作る 1 件に付ける）では、離席の間に付けた印が戻った後の行に出ない。そのため対の両方へ広げた」。provisional.jsonl の `rests_on` は今のままでよい
- 処置: fixed D35 （Q5 で見せた細部を対の両方へ広げた理由の行を足した）

## R42. 対を決める「同じ時刻」が、戻った記録のどの時刻かを言っていない
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/data-sensitivity/spec.md
- 根拠: data-sensitivity:385 は「同じ利用者・同じ端末・同じ時刻の対」と言い、Scenario :396 は「10:10 に離席し 10:20 に戻った PC の『戻った』記録」、:407 は「同じ端末・同じ時刻の『離席した』記録」と言う。
  対が当たるのは、戻った記録が離席の始まりの時刻（10:10）を持つからだ（engine.rs:572-579・day_records.rs:417-425）。ところが正典の desktop-collection:85-99 は、出入りを「その時刻とともに記録する」「そこから出た時刻が…残る」と言い、spec の言葉では戻った記録の時刻は 10:20 と読める。
  そう読んで試験を組むと、:396 の偽データを 10:20 で積んで対が当たらない。spec だけでは真偽が決まらない（観点 2。重大度は低）
- kind: technical
- 提案: :385 を「同じ利用者・同じ端末で、離席の始まりの時刻が同じ対（戻った記録も、離席の始まりの時刻を記録の時刻として持ち、戻った時刻は区間の終わりに持つ）」とする。:396 の WHEN にも「記録の時刻は 10:10、区間の終わりは 10:20」と書く
- 処置: fixed specs/data-sensitivity/spec.md （対の鍵を「離席の始まりの時刻」と言い、Scenario の WHEN に記録の時刻と区間の終わりを書いた）・D35・tasks 11.1（偽データの時刻）

## R43. 読み出しの「対のどちらかに印があれば印あり」を、Scenario が独立に試さない
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/data-sensitivity/spec.md
- 根拠: data-sensitivity:389 は、読み出しで対のどちらかに印があれば離席の行を印ありとする、と言う。これを言う Scenario は :399-402 だけで、その THEN「離席の行は印ありと示される」は、取り込みの段（:386）が戻った記録そのものに印を付ければ、読み出しで対を合わせなくても通る。
  `normalize_all` で `enter` の `withheld_by` を `leave` の行へ合わせる直し（tasks 11.1）を抜いても緑のまま（観点 2。Requirement の本文だけが言っていて Scenario が言っていないこと。重大度は低）
- kind: technical
- 提案: 「離席した記録にだけ印があり戻った記録には無い状態」を試験の中で DB に直接置いて読み出す Scenario を 1 本足す（例:「離席した記録にだけ印があれば、戻った後の離席の行も印ありと示される」）。あるいは、D35 の後ではその状態が起きないとして :389 を消す。
  :389 を残すなら、その状態で印の無い側（戻った記録）を指定して外したときにどうなるかも決める。いまは :77（印の無い記録を外すと件数 0 で何も変えない）と :387（対の両方を外す）のどちらが効くかが書かれていない。画面は印ありと出して「出さないを外す」を置くので、:77 が効くと外せない行が残る
- 処置: fixed specs/data-sensitivity/spec.md （付ける・外す・後から届くで対の印はいつもそろうので、読み出しで対を合わせる SHALL を消し、行を作る 1 件の印をそのまま返すと書いた）・D35・tasks 11.1

## R44. Task 11.1・11.3 の `st24_` の本数の下限 78 は、いまの本数 80 を下回る
- 成果物: openspec/changes/st24-withhold-from-satellites/tasks.md
- 根拠: tasks.md:139・:145・:147 は `cargo test -p ashiato-server st24_ -- --list` が 78 本以上かを見る。いま（3540a7195）の `cargo test -p ashiato-server st24_ -- --list 2>/dev/null | grep -c ": test$"` は 80。
  78 は、code.md:21 の 75 本に 3 を足した数と見える。そうなら、R1〜R14 の処置（e714302d5）で増えた分が入っていない。新しい 3 本が 0 本でも、全体の下限は通る（観点 4。11.1 は `st24_away_pair_` の `-ge 3` が守るので、実害は 11.3 だけ。重大度は低）
- kind: technical
- 提案: 3 か所の 78 を 83（いまの 80 + Task 11.1 の 3 本）にする
- 処置: fixed 11.1 （11.3 も。下限を 83 に）

## R45. Q5 の答えの「確認」と、印の無い離席の行から「付けられる」ことの一部が Scenario に無い
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/browsing-views/spec.md
- 根拠: Q5 の答えは「ほかの 1 件と同じボタンと確認」（deep.md:64）。外すときの確認を言う Scenario は離席の行だけ（browsing-views:54-57）。停止・除外の件数・取れていない区間の行の確認と、4 つのどの行でも「外す」を選んで印が外れることは、どの Scenario にも無い。
  また、Scenario :59 の名前は「…印の無いまま 1 件で付けられる」だが、THEN（:62）はボタンが出ることだけを言い、押して付くことを言わない。
  1 件の行の判定は 1 つの関数（`isMarkable`）にまとまるので、抜けても実装が分かれる余地は小さい（観点 1・2。重大度は低）
- kind: technical
- 提案: :49-52 の Scenario に続けて「4 つの行のどれも、外すときは『この 1 件の印を外しますか。』が出て、『外す』で印が外れる」を 1 本足す（tasks 11.2 で行ごとに別々の assert にする）。:59 の名前は THEN に合わせて「…離席の行には、1 件のボタンが出る」とするか、THEN に「押すと確認なしで印が付く」を足す
- 処置: fixed specs/browsing-views/spec.md （Scenario「停止・除外・取れていない区間の行も、確認で外すを選ぶと印が外れる」を足し、「…印の無いまま 1 件で付けられる」の THEN に押すと確認なしで付くことを足した）・tasks 11.2・Global Constraints の本数（browsing-views 30・計 95）


## R40〜R45 の処置の再確認（2026-12-04）

- 機械: `openspec validate --strict` → valid。`check_chain.py` → OK。`check_scenarios.py` → 担保なし 7 件（前の 6 本と、R45 で足した 1 本。Task 11 の前なので想定どおり）。`review_triage.py` → FAIL 12 件（code.md R1・R2・R5〜R14 の再判定待ち。前と同じで、この席の対象外）。`spec_overlap.py candidates` → 0 件。browsing-views の ADDED の Scenario は 30 本で、tasks.md:14 の 30 / 95 と合う
- R40 は閉じた。browsing-views:37 は「時刻順の記録のうち」に限っている。:39 は一覧の取れていない時間の行に置かないと言い、:43 に理由がある。data-sensitivity の読み出しの SHALL は消えた。ただし :39 の「置かない」は design のどの D にも書かれていない（R46）。:43 の理由の文は「消した」の行の時間では成り立たない（R48）
- R41 は閉じた（design D35 の 1 つ目の項目）。ただし provisional.jsonl の D35 は古いまま（R47）
- R42 は閉じた。data-sensitivity:385 が対の鍵を「離席の始まりの時刻」と言い、戻った時刻は区間の終わりに持つと言う。Scenario :396 の WHEN にも記録の時刻と区間の終わりがある。tasks 11.1 も偽データの時刻を言う
- R43 は閉じた。読み出しで対を合わせる SHALL を消し、「付ける・外す・後から届くのどれでも対の印がそろう」を導出に置いた。片方だけに印がある状態は、印のある戻った記録の後に、その対の離席した記録が届くときにしか生まれない。
  PC の収集は outbox の順に送る（`crates/collector-windows/src/sender.rs:188`・:228。積んだ順を起動をまたいで保つのは `outbox.rs:427-429` の試験）。そのため逆順は、離席した記録だけが個別に断られて後から送り直される場合に限る。重大度は無視できるとして指摘にしない
- R44 は閉じた（tasks 11.1・11.3 の 3 か所が 83）
- R45 は閉じた。Scenario「停止・除外・取れていない区間の行も、確認で外すを選ぶと印が外れる」（browsing-views:60-63）が足され、「…印の無いまま 1 件で付けられる」の THEN（:68）に押すと付くことが入った。残りは R48
- :39 に Scenario が無いのは、隣の :38（画面に出ていない種類に置かない）と同じ扱いなので指摘しない

## R46. 一覧の取れていない時間の行に「置かない」という決定が、design のどの D にも書かれていない
- 成果物: openspec/changes/st24-withhold-from-satellites/design.md / specs/browsing-views/spec.md
- 根拠: browsing-views:39（R40 の処置で足した SHALL）と tasks 11.2 の「1 日の一覧の取れていない時間の行（`GapRow`）には置かない」は、新しい振る舞いの決定である。`grep -n "一覧の取れていない\|GapRow\|取れていない時間の行" design.md provisional.jsonl` は 0 件。
  この決定は Q5 の答えの写しにも数えられない。Q5 の問い（deep-questions-r3.json）の図と族は、滞在を開いた中の時刻順の記録の行だけを挙げ、一覧の行を「置く」「置かない」のどちらにも挙げていない（R40 の根拠）。
  一方、「時刻順の記録のうち」の限定（:37）は Q5 の範囲をはっきりさせただけなので、写しに数えた。
  観点 6 の規則では、どの D にも当たらない変更があると、答え以外の変更の決定は名指せない。review/answers.md はその行を書いていないので、このままでは合意は引き継がれず、本人に聞き直しになる（観点 3・6）
- kind: technical
- 提案: design に新しい D（仮）（例:「D36（仮）. 1 日の一覧の取れていない時間の行には印の操作を置かない」。理由は識別子が無く除外は複数の記録をまとめること。同じ記録は開ける行の時刻順の記録で付けられること。反転条件は本人が一覧の行でも付けたいと言ったら）を書き、provisional.jsonl に載せる。D34 の中に書くと D34 は仮でないので引き継げない。D（仮）にした後で answers.md を取り直せば、その D を名指せる
- 処置: fixed D36 （一覧の取れていない時間の行に置かない決定を D36（仮）として design に書き、provisional.jsonl に載せた。spec の注記と tasks 11.2 から D36 を指す）

## R47. provisional.jsonl の D35 の chosen が、処置の後の D35 と逆のことを言う
- 成果物: openspec/changes/st24-withhold-from-satellites/provisional.jsonl
- 根拠: provisional.jsonl:4 の D35 の `chosen` は「…読み出しはどちらかに印があれば印あり」のまま。処置の後の design D35（design.md:205）は「読み出しで対を合わせる段は足さない」と言う。作業木の `git status` に provisional.jsonl は無く、R43 の処置で直されていない。
  台帳を読む別の席（deep-review）と確認バッチは、消した段を仮の決定として見る（重大度は低）
- kind: technical
- 提案: provisional.jsonl に D35 の行を足し直す（台帳は追記の形なので、同じ id で新しい `chosen`「対の両方にそろえる（付ける・外す・後から届いた戻った記録に付ける。読み出しは行を作る 1 件の印をそのまま返す）」の行を積む。書き方は既存の D31 の resolve の行にならう）
- 処置: fixed provisional.jsonl （D35 の行は 3540a7195 で積んだばかりで、まだ別の席の確かめを受けていない。provisional.py add は同じ id を 2 度載せないので、その行の chosen を処置の後の形に直した）

## R48. R45 の処置の残り（名前と WHEN の食い違い・4 つの主張の THEN・理由の文の言い過ぎ）
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/browsing-views/spec.md / tasks.md
- 根拠:
  - Scenario の名前「停止・除外・取れていない区間の行も、…」（browsing-views:60）は 3 つの行を挙げるが、WHEN（:62）は離席を含む 4 つの行を言う
  - 「…印の無いまま 1 件で付けられる」の THEN（:68）は 4 つの主張（印が無い・ボタンが出る・『出さない（滞在の印）』が出ない・押すと確認なしで付く）を束ねる。tasks 11.2（tasks.md:141）は、この Scenario に別々の assert の指示を置いていない。押して付くことを見ない試験でも緑になる（R39 と同じ型）
  - :43 の「同じ記録は、その時間を含む行を開いた時刻順の記録に出るので、そこで付けられる」は、「消した」の行の時間では成り立たない。その行は開けない（`web/src/DayView.tsx:247`）。前景の記録も同じだが、文は言い切っている（重大度はどれも低）
- kind: technical
- 提案: :60 の名前を「離席・停止・除外・取れていない区間の行も、…」にそろえる（tasks 11.2 の印の名前も合わせる）。tasks 11.2 の括弧に、:65 の Scenario も 4 つの主張を別々の assert にすると足す。:43 を「…開いた時刻順の記録に出る（「消した」の行の時間を除く。これは前景などの記録も同じ）」とする
- 処置: fixed specs/browsing-views/spec.md （Scenario の名前を「離席・停止・除外・…」にそろえ、注記に「消した」の行の時間を除くと足した）・tasks 11.2 （印の名前と、別々の assert にする 3 つの主張）


## R46〜R48 の処置の再確認（2026-12-04）

- 機械: `openspec validate --strict` → valid。`check_chain.py` → OK。`check_scenarios.py` → 担保なし 7 件（前と同じ 7 本。Task 11 の前）。`review_triage.py` → FAIL 12 件（code.md の再判定待ち。この席の対象外）。`spec_overlap.py candidates` → 0 件。
  `provisional.py check` が落とすのは D35・D36 の「provisional-review.md に別の席の確かめが無い」だけで、これはグラフの deep-review が書くもの。台帳の形（id ごとに 1 行・見出しの（仮）・rests_on の先）は通る
- R46 は閉じた。design D36（仮）（design.md:210-213）が、一覧の取れていない時間の行に置かないことを理由と反転条件とともに書く。provisional.jsonl:5 に載り、rests_on は D34・Q5。browsing-views:43 と tasks 11.2・Global Constraints の仮の一覧（tasks.md:17）が D36 を指す。失う側が無く（API と台帳を変えない画面の置き場）、仮で進めてよい形
- R47 は閉じた。provisional.jsonl:4 の D35 の chosen が「読み出しは行を作る 1 件の印をそのまま返す」になり、design D35 と合う。`provisional.py` は同じ id の行を 2 つ持てない（provisional.py:167）。D35 はまだ別の席の確かめの前なので、行を直す形でよい
- R48 は一部が残る。
  - 名前（browsing-views:60）は WHEN（:62）と同じく 4 つの行を挙げるようになった
  - 理由の文（:43）は「消した」の行の時間を除くと言うようになった
  - 別々の assert の指示は、:60 の Scenario に足された（tasks.md:141）。だが R48 が挙げた :65 の Scenario（THEN :68 が 4 つの主張を束ねる）には足されていない（R49）

## R49. 「…印の無いまま 1 件で付けられる」の 4 つの主張に、別々の assert の指示がまだ無い
- 成果物: openspec/changes/st24-withhold-from-satellites/tasks.md
- 根拠: browsing-views:68 の THEN は 4 つの主張を束ねる（印が無い・『出さない』のボタンが出る・『出さない（滞在の印）』が出ない・押すと確認なしで印が付く）。R48 の 2 つ目の項目はこの Scenario を指していた。
  処置で別々の assert の指示が足されたのは、tasks.md:141 の `離席・停止・除外・取れていない区間の行も、確認で外すを選ぶと印が外れる` だった。同じ行の末尾の `滞在に印を付けた時間の中の離席の行は、印の無いまま 1 件で付けられる` には括弧が無い。
  押して付くことを見ない試験でも緑になる（R39 と同じ型。重大度は低）
- kind: technical
- 提案: tasks.md:141 の末尾の Scenario 名に「（印が無いこと・ボタンが出ること・『出さない（滞在の印）』が出ないこと・押すと確認なしで印が付くことを別々の assert にする）」を足す
- 処置: fixed 11.2 （この Scenario の THEN の 4 つを別々の assert にする括弧を足した）


- R49 の処置の再確認（2026-12-04）: 閉じた。tasks.md:141 の `滞在に印を付けた時間の中の離席の行は、印の無いまま 1 件で付けられる` の後に、THEN の 4 つ（印が無い・『出さない』のボタンが出る・『出さない（滞在の印）』が出ない・押すと確認なしで印が付く）を別々の assert にする括弧がある。`openspec validate --strict` は valid。新しい不備は無い


## `spec --answers Q3,Q5,Q6` の確かめ（2026-12-04）

mode: `spec --answers Q3,Q5,Q6`（第 4 回 Q6「継ぐ（いま作ってある形）」を写した回。対象は HEAD 551a11592 から未 commit の作業木への差分 —— design / proposal / specs/data-sensitivity / tasks）。観点 6 の結果は review/answers.md（Q3・Q5・Q6 とも写った。答え以外の変更は tasks の仮の一覧への D37（仮）の追記だけ）。

### 機械の検査（先に写す）

- `openspec validate st24-withhold-from-satellites --strict` → `Change 'st24-withhold-from-satellites' is valid`
- `python3 scripts/check_chain.py .` → `chain: OK (0 件 / 未回収 0 件 / warn 1 件)`（warn は FR-109。ST24 と無関係）
- `python3 scripts/check_scenarios.py . st24-withhold-from-satellites` → `scenarios: OK`（warn はほかの Story の印だけ）
- `python3 scripts/review_triage.py . st24-withhold-from-satellites` → `triage: FAIL (8 件)`。全部 code.md（R5・R6・R17・R23・R30・R31・R34・R35 の判定の後に db27616 / 369b321 が成果物に触れた）。code の席の再判定待ちで、この席の対象外
- `python3 scripts/spec_overlap.py candidates . st24-withhold-from-satellites` → `[]`
- `python3 scripts/wording.py specs/data-sensitivity/spec.md design.md` → design.md:228「の口」（R54）。spec.md:11 ほかの「合言葉」「る口」は前からある文で、この回の差分ではない
- `python3 scripts/agreement.py spec-digest …` → `7596e11a…`（answers.md と同じ）。`deep_draft.py` の `_reflected(cd, [Q5, Q6])` は True、`reask` は空、`status` は settled

### 観点ごと

- 観点 1: D38 は本人の決定になった（design.md:222 の見出しに（仮）が無い・:224・provisional.jsonl:8 の resolved・tasks.md:16-17）。「D20・D21 が変われば継ぎ方を合わせる」（deep.md:84）は design.md:224 の末尾にある。数値を含む決定は無い。族の 3 つのうち 2 つが Scenario に無い（R51）
- 観点 2: この回の差分は Scenario を足し・変えていない。R51 を除き該当なし
- 観点 3: 置き場の誤りは該当なし（確かめた範囲: この回の design D38 の変更が観測できる振る舞いを足していないこと・specs の変更が導出元の 1 行だけで実装の名前を足していないこと。proposal の Capabilities の節と specs/ のディレクトリはこの回の差分が触れていないので突き合わせ直していない）。proposal:20 の出所の書き方は R53
- 観点 4: Task 12 はコマンドと終了条件を持つ。`[x]` の Task は書き換えられていない。Scenario の本数と Task の名指しが古い（R50）
- 観点 5: check_chain の観点 8 は通っている。docs/stories/ST24.md の「価値」（:14-16）と「完了の判定」（:53-57。1 件に印を付けられ外すときは確認・既にある記録は印なし・履歴の版は親の印）は、Q6 の「継ぐ」と矛盾しない。handoff の古い行は R52
- 観点 6: review/answers.md
- 観点 7: 該当なし（spec_overlap.py candidates が 0 件）
- 観点 8: R54

## R50. tasks の Scenario の本数（95 本）と「全部この Task が名指しする」が、settle で足した 8 本を数えていない
- 成果物: openspec/changes/st24-withhold-from-satellites/tasks.md
- 根拠: tasks.md:14 は「data-sensitivity の ADDED 57 本・browsing-views の ADDED 30 本・data-durability の ADDED 2 本と MODIFIED で足した 6 本、計 95 本 … 全部このファイルのどこかの Task が名指しする」と言う。
  いまの specs の `#### Scenario:` は data-sensitivity の ADDED 64・browsing-views の ADDED 31・data-durability 2・MODIFIED で足した 6 で、計 103 本（awk で `## ADDED Requirements` の節ごとに数えた）。
  tasks.md のどの行も名指していない ST24 の Scenario が 4 本ある（spec の全 Scenario 名を `grep -F` で tasks.md に当てた。MODIFIED の既存の Scenario を除く）:
  `まとめて外す途中で滞在の印が残る記録があっても、後の記録の印が外れたことはその場で出る`（browsing-views）・`統合で広がった部分の位置の 1 件の印を外しても、滞在の印は残る`・`吸収された滞在の気分も、吸収先の滞在の気分と一緒に印を持ち、一緒に外れる`・`別の端末の同じ時刻の離席の記録は、対として扱わない`（data-sensitivity）。
  印は試験にある（withhold_tests.rs:1104・:1672・:3233、web/e2e/st24-withhold.spec.ts:671）ので check_scenarios は通る。この回の Task 12 は D38 の 4 本を名指したが、ほかの 4 本は残った
- kind: technical
- 提案: tasks.md:14 を「data-sensitivity の ADDED 64 本・browsing-views の ADDED 31 本 … 計 103 本」に直す。残りの 4 本は、済んだ Task の `[x]` を書き換えずに、Task 12 に「確かめる Scenario」として名指しを足す（または 12.2 を足す）。`cargo test` と e2e の検証の行を、その 4 本の置き場に合わせる
- 処置: fixed tasks.md （14 行目の本数を 65・31・計 104 に直し、名指しの無かった 4 本を Task 12.2 に置いた）

## R51. Q6 の族のうち「同じ内容ハッシュの行が後から届く」2 つを、どの Scenario も試験も名指していない
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/data-sensitivity/spec.md
- 根拠: Q6 の族（deep.md:89・deep-questions-r4.json の family）は「同じ content_hash の行が 1 件ずつ届く」「2 台の PC の同じ訪問」「同じ内容の行が書庫から届く」の 3 つを Q6 で決めると挙げ、答えは「継ぐ」。
  Requirement の本文（data-sensitivity:430-431）は「仲間」一般で言うが、後から届く 3 本の Scenario（:444・:449・:454）の WHEN はどれも「同じ訪問」（時刻と URL が同じ・別の PC）。同じ内容ハッシュの行を名指すのは付けるの Scenario（:439。WHEN :441）だけで、その THEN の外す半分も同じ訪問の 2 行しか見ない（:442）。
  試験も同じで、後から届く 3 本（withhold_tests.rs の `st24_settle_folded_visit_arriving_later_inherits_the_mark`:2528・`st24_settle_archive_store_inherits_fold_mark_in_the_sweep_without_per_row_lock`:2594・`st24_settle_fold_inheritance_upgrades_a_span_mark_to_user`:2719）は、先の行をどれも `visit` で乱数の内容ハッシュ（第 4 引数 `Uuid::new_v4()`）で置き、後の行は同じ時刻と URL の別の端末の訪問（取り込み API・書庫の外部識別子・`visit` の乱数のハッシュ）で、先の行と内容ハッシュのそろう後着の行が 1 つも無い。同じ内容ハッシュの 2 行を置くのは付ける試験（:2474 の `same`）だけで、そこは後着でない。継ぐ段が同じ訪問の畳み方（`withhold.rs` の `fold_group` の 2 つ目）だけを見る形に壊れても、Scenario は全部緑のまま
- kind: technical
- 提案: data-sensitivity に Scenario を 1 本足す（例「印のある記録と同じ内容ハッシュの行が後から届くと印を持つ」。WHEN: 1 件で印を付けた記録と同じ内容ハッシュの行が、取り込み API と書庫の格納の後の見回りで届く / THEN: どちらの行も 1 件で付けた印を持つ）。Task 12 に試験を足す行と本数（`st24_settle_` -ge 12 など）を置く
- 処置: fixed specs/data-sensitivity/spec.md （Scenario「印のある記録と同じ内容ハッシュの行が後から届くと印を持つ」を足した）・12.1 （その試験を足す指示と本数 -ge 12 / -ge 94）

## R52. ST45 への申し送りが、Q6 を「本人に返した」のまま書いている
- 成果物: docs/handoff/ST45.md
- 根拠: docs/handoff/ST45.md:59「**畳んだ行の仲間**（ST24 D38。deep.md Q6 で本人に返した）」。Q6 は deep-answers-5.txt で答えが「継ぐ」になり、design.md:224 は D38 を本人の決定にした。申し送りを読む ST45 は、D38 がまだ仮か未決かと読む（重大度は低）
- kind: technical
- 提案: 括弧を「（ST24 D38。deep.md Q6 で本人が継ぐと決めた）」にする
- 処置: fixed D38 （D38 を引く申し送り docs/handoff/ST45.md:59 の括弧を「本人が継ぐと決めた」に直した）

## R53. proposal は「付ける・外すで仲間がそろう」まで Q6 の本人の答えとして名指すが、Q6 は遅れて届く行だけを問うた
- 成果物: openspec/changes/st24-withhold-from-satellites/proposal.md
- 根拠: proposal.md:20 に足した文は「…付ける・外すで仲間の全部がそろい、印の後に遅れて届いた仲間も印を継ぐ（Q6 の本人の答え・D38）」と、括弧を文の全体に掛ける。
  Q6 の問い（deep-questions-r4.json の question・decide、deep.md:80）は「印を付けた後、その仲間が遅れて届いたとき」だけを問うた。付ける・外すで仲間の全部に付け・外すのは code.md R7 の直し（判定 ADDRESSED）で、design のどの D の節も決定として書いていない（D38 の本文 :226 は R7 を前置きとして引くだけ）。
  data-sensitivity:435 の導出元も Q6 と D38 だけを挙げる。後で「付ける・外す」の形を変えたくなったとき、本人の決定に見えて止まる（重大度は低）
- kind: technical
- 提案: proposal.md:20 の括弧を「（付ける・外すは code.md R7。遅れて届いた仲間は Q6 の本人の答え・D38）」に分ける。data-sensitivity:435 の導出元にも code.md R7 を足す
- 処置: fixed proposal.md （specs/data-sensitivity/spec.md の導出元も。付ける・外すは code.md R7、遅れて届く仲間は Q6・D38 と出所を分けた）

## R54. D38 の「取り込みの口で分ける」が、口を言い換えに使っている
- 成果物: openspec/changes/st24-withhold-from-satellites/design.md
- 根拠: design.md:228「継ぐ場所は取り込みの口で分ける」（`wording.py` が「の口」で拾った）。指しているのは API の 1 つのエンドポイントではなく、1 件ずつ保存する取り込みと書庫の格納という 2 つの経路。D38 はこの回で本人の決定の節になり、ST45 の上流も読む（重大度は低）
- kind: technical
- 提案: 「継ぐ場所は取り込みの経路で分ける」にする
- 処置: fixed design.md （「取り込みの経路で分ける」）


## R50〜R54 の処置の再確認（2026-12-04）

- 機械: `openspec validate --strict` → valid。`check_chain.py` → OK（warn は FR-109）。`check_scenarios.py` → `scenarios: FAIL (担保なし 1 件)`。1 件は処置で足した「印のある記録と同じ内容ハッシュの行が後から届くと印を持つ」で、試験は Task 12.1（`[ ]`）が足す。下流の前の段の状態で R にしない。
  `review_triage.py` → FAIL 8 件（code.md だけ。この席の対象外）。`spec_overlap.py candidates` → 0 件。`wording.py`（data-sensitivity・design・proposal）→ 前からある data-sensitivity:11 の「る口」だけで、design.md:228 は拾わない。spec-digest は `f4b4759b…`（review/answers.md と同じ）
- R50 は閉じた。tasks.md:14 は「data-sensitivity の ADDED 65 本・browsing-views の ADDED 31 本・… 計 104 本」で、数え直した数（data-sensitivity の ADDED 65・browsing-views 31・data-durability 2・MODIFIED で足した 6）と合う。ST24 の Scenario の全部の名前を `grep -F` で tasks.md に当てると、名指しの無いものは 0 件。名指しの無かった 4 本は 12.2（tasks.md:155-159）にあり、済んだ Task の `[x]` は書き換えられていない
- R51 は一部が残る。Scenario（data-sensitivity:459-462）と Task 12.1 の試験の指示は足された。だが WHEN は「同じ内容ハッシュの行」とだけ言い、同じ訪問の畳み方（`withhold.rs:637-645`）でも仲間になる行を除いていない（R55）
- R52 は閉じた。docs/handoff/ST45.md:59 が「deep.md Q6 で本人が継ぐと決めた」
- R53 は閉じた。proposal.md:20 の括弧が「付ける・外すは `review/code.md` R7。遅れて届いた仲間は Q6 の本人の答え・D38」に分かれ、data-sensitivity:435 の導出元も同じ形に分かれた
- R54 は閉じた。design.md:228 が「継ぐ場所は取り込みの経路で分ける」

## R55. 足した Scenario の WHEN は、同じ訪問の畳み方でも通る行を除いていない
- 成果物: openspec/changes/st24-withhold-from-satellites/specs/data-sensitivity/spec.md
- 根拠: 内容ハッシュはソース・時刻・本文から作る（`crates/server/src/ingest.rs:254-262` の `content_hash_of`）。閲覧の訪問（`c02-browser-history` の `visit`）で同じ内容ハッシュの行を作ると、時刻と URL も同じになり、同じ訪問の畳み方（`withhold.rs:637-645` の `folded_visit_sql`）でも仲間になる。
  data-sensitivity:461 の WHEN は「1 件で印を付けた記録と同じ内容ハッシュの行」とだけ言うので、閲覧の訪問で置いた試験でも Scenario を満たす。その試験は、内容ハッシュの畳み方（`folded_by_hash_sql`）が壊れても緑のまま。R51 が挙げた穴は Scenario の文では閉じていない。
  別の訪問にする指示は Task 12.1 の括弧（tasks.md:151「同じ時刻と URL の別の端末の訪問にしない」）にしかない。tasks は archive で正典に残らない（重大度は低）。
  なお、同じ内容ハッシュで外部識別子の違う行は取り込みで保存される（`lib.rs` の `ON CONFLICT (user_id, logical_source, external_id) WHERE external_id IS NOT NULL`。record-envelope「同じ内容の複数行が 1 件として読める」）ので、WHEN が言う行は届きうる
- kind: technical
- 提案: :461 の WHEN を「1 件で印を付けた記録（閲覧の訪問でない記録。例: 携帯の位置）と同じ内容ハッシュの行が…」にする。Task 12.1 の括弧もその種類に合わせる
- 処置: fixed specs/data-sensitivity/spec.md （WHEN を「閲覧の訪問でない記録と、外部識別子が違い同じ内容ハッシュの行」にした）

## R56. 足した Scenario の THEN の台帳の行に、別々の assert の指示が無い
- 成果物: openspec/changes/st24-withhold-from-satellites/tasks.md
- 根拠: data-sensitivity:462 の THEN は 3 つを言う（取り込み API の行が保存の直後に印を持つ・書庫の行が見回りの後に印を持つ・台帳にそれぞれ「付ける」の行が 1 つ）。tasks.md:151 は前の 2 つ（と、書庫の行が格納の直後に印を持たないこと）を別々の assert にすると言うが、台帳の行の数には触れない。台帳を見ない試験でも緑になる（R39・R49 と同じ型。重大度は低）
- kind: technical
- 提案: tasks.md:151 の括弧に「台帳の『付ける』の行が、2 つの行のそれぞれに 1 つあることも別の assert にする」を足す
- 処置: fixed 12.1 （台帳の「付ける」の行を取り込み API の行と書庫の行で別々に assert する指示を足した）

## R57. design の Open Questions の Q6 の行が、足した Scenario を写し先に挙げていない
- 成果物: openspec/changes/st24-withhold-from-satellites/design.md
- 根拠: design.md:252「`spec --answers Q3,Q5,Q6` で D38 を本人の決定とし、`data-sensitivity`『…』の導出元と Task 12 に写した」。R51 の処置で、Q6 の族を名指す Scenario「印のある記録と同じ内容ハッシュの行が後から届くと印を持つ」（data-sensitivity:459）も写し先になった。Q3〜Q5 の行は写した Requirement・Scenario を挙げているので、この行だけ写し先が欠ける（重大度は低）
- kind: technical
- 提案: :252 を「…の導出元と Scenario『印のある記録と同じ内容ハッシュの行が後から届くと印を持つ』、Task 12 に写した」にする
- 処置: fixed design.md （Open Questions の Q6 の行に足した Scenario を挙げた）


## R55〜R57 の処置の再確認（2026-12-04）

- 機械: `openspec validate --strict` → valid。`check_chain.py` → OK。`check_scenarios.py` → FAIL（担保なし 1 件。前と同じく足した Scenario の試験で、Task 12.1（`[ ]`）が足す）。`review_triage.py` → FAIL 8 件（code.md だけ。この席の対象外）。`spec_overlap.py candidates` → 0 件。spec-digest は `04c11bce…`（review/answers.md と同じ）
- R55 は閉じた。data-sensitivity:461 の WHEN が「1 件で印を付けた閲覧の訪問でない記録と、外部識別子が違い同じ内容ハッシュの行」になった。同じ訪問の畳み方（`withhold.rs` の `folded_visit_sql`）は `c02-browser-history` の `visit` どうしだけを仲間にするので、この WHEN の行は内容ハッシュの畳み方でしか仲間にならない。外部識別子が違うことも書かれ、取り込みで保存される条件（`ON CONFLICT … WHERE external_id IS NOT NULL`）と合う。tasks.md:151 の括弧も「先の記録は閲覧の訪問でない種類にする」と合わせてある
- R56 は閉じた。tasks.md:151 の括弧に「台帳の『付ける』の行が取り込み API の行と書庫の行にそれぞれ 1 つあることを別々の assert にする」がある。THEN（:462）の 3 つの主張に、それぞれ assert の指示がある
- R57 は閉じた。design.md:252 が、導出元と Scenario「印のある記録と同じ内容ハッシュの行が後から届くと印を持つ」と Task 12 を写し先に挙げる
- 新しい不備は無い（確かめた範囲: この回の 3 つの処置の差分と、それが触れた data-sensitivity:459-462・tasks.md:151・design.md:252）

## spec --answers Q3,Q7 の確かめ（2026-12-04）

- 機械: `openspec validate --strict` → valid。`check_chain.py` → OK（warn は FR-109）。`check_scenarios.py` → OK。`review_triage.py` → FAIL 33 件（code.md の R48〜R50 などの re-review の判定。この席の対象外）。`spec_overlap.py candidates` → 0 件。`wording.py`（design・browsing-views）→ 「合言葉」を design.md:51・:240〜:270・browsing-views:106 で拾う。正典が「画面の合言葉」110 件・「今の合言葉」39 件で使う既存の語なので R にしない
- 基線は HEAD（ca61716a0）から未 commit の作業木。差分は Q7 の写し（design D40・Risks・Open Questions、browsing-views:106 の導出元、tasks.md:3・:16・:17、docs/handoff/ST38.md・ST24.md）だけ。推奨の案（合言葉の照合・`web_session.rs`・回数の制限）は、D40・Risks・Open Questions・tasks.md:16 の否定の形のほかに無い
- Task を足さないのは妥当。外す API や画面に合言葉を足すと、今の Scenario が赤くなる: data-sensitivity:83-86「確認済みの指定を添えると印が外れる」（識別子と確認済みの指定だけで件数 1）・browsing-views:127-130「確認で外すを選ぶと印が外れる」・:142-145・:162-165（「外す」を選ぶだけで外れる）。答えの振る舞いは前から Scenario で固定されている

## R58. tasks の Global Constraints の仮の一覧に D39（仮）が無い
- 成果物: openspec/changes/st24-withhold-from-satellites/tasks.md
- 根拠: design.md:233「### D39（仮）. 縮んだ滞在を外したとき、今の時間の外に残る自分の時間帯は残す」・provisional.jsonl に D39 の行がある。tasks.md:17 は「本人の答えに依る決定: D13〜D15・D31・D32・D34・D38・D40。仮: D16〜D30・D33・D35〜D37」で、D39 がどちらにも無い。この回の差分は同じ行に D40 を足したが、D39 は HEAD（ca61716a0）の時点から抜けている（R50 の後の D37 の記載漏れと同じ型。重大度は低）
- kind: technical
- 提案: tasks.md:17 の仮の一覧を「D16〜D30・D33・D35〜D37・D39」にする。D39 の本文・Scenario・試験は変えない
- 処置: fixed tasks.md —— tasks.md の Global Constraints の仮の一覧を「D16〜D30・D33・D35〜D37・D39」にした。D39 の本文・Scenario・試験は変えていない。あわせて同じ節の Q6 と Q7 のあいだの「。 /」を「 /」に直した（表記だけ）

## R58 の処置の再確認（2026-12-04）

- R58 は閉じた。tasks.md:17 が「仮: D16〜D30・D33・D35〜D37・D39」になり、design.md の（仮）の見出し（D16〜D30・D33・D35〜D37・D39）と合う。tasks.md:16 の「。 /」→「 /」は表記だけで、Q6・Q7 の文は変わっていない。ほかの成果物（design・specs・handoff）の差分は前の確かめから変わっていない。spec-digest は `bd388539…`（review/answers.md と同じ）
