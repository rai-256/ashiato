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
