# ST45 spec の独立レビュー（spec-review）

対象: `openspec/changes/st45-satellite-read-gate/`（proposal・design・tasks・specs 2 つ・deep・defaults・premises）、`docs/stories/ST45.md`、`docs/requirements.md`、`docs/stories/INDEX.md`、`openspec/specs/`、前提の delta（`docs/briefs/deps/ST38@aff8e8d/`・`ST24@c78e62d/`）。
mode は通常の `spec`（観点 6 は対象外）。

## 機械の検査（最初に写す）

- `openspec validate st45-satellite-read-gate --strict` → `Change 'st45-satellite-read-gate' is valid`。INFO 1 件:「Archive would refuse … MODIFIED failed for header "### Requirement: 衛星は自分の資格情報で、読む種類と書く種類を宣言する" - not found」。この Requirement は ST38 の delta の ADDED で、main の正典にまだ無いため（ST38 の archive の後なら通る。requires に ST38 がある）
- `python3 scripts/check_chain.py .` → `chain: OK (0 件 / 未回収 0 件 / warn 1 件)`。warn は FR-109（ST45 と無関係）。観点 8（再生成との一致）は落ちていない
- `python3 scripts/check_scenarios.py . st45-satellite-read-gate` → `FAIL (担保なし 67 件)`。内訳を突き合わせた: 54 件はこの change で新しく置く Scenario で、54 件とも `tasks.md` のどれかの Task が名指している（tasks.md:13 の数と一致）。残る 13 件は ST38 由来の Scenario（宣言の口 7・画面 6）で、印は ST38 の実装（`aff8e8d`）の木にあり、この木に無いだけ。spec の段では想定どおり
- `python3 scripts/review_triage.py . st45-satellite-read-gate` → `triage: FAIL (1 件)`: `deep.md R6: kind=daily は仮でしか閉じられない。`fixed D<n> 仮` と書き…`（R1）
- `python3 scripts/spec_overlap.py candidates . st45-satellite-read-gate` → 候補 12 件（ST24 1・ST38 11）。観点 7 で判定した
- `python3 scripts/wording.py <change>/specs/*/spec.md <change>/design.md` → 227 件（R22）

---

## R1. review/deep.md R6（kind: daily）の処置が `fixed D<n> 仮` の形でなく、triage が落ちている
- 成果物: openspec/changes/st45-satellite-read-gate/review/deep.md
- 根拠: `python3 scripts/review_triage.py . st45-satellite-read-gate` → `[FAIL] deep.md R6: kind=daily は仮でしか閉じられない`。review/deep.md:94 の処置は `fixed defaults.md C18・premises.md`。spec の段が C18 を design D19（仮）（design.md:177-182。反転条件あり）に写したので、写し先が既にある
- kind: technical
- 提案: review/deep.md R6 の処置を `fixed D19 仮` の形に書き直し、triage を通す。
- 処置: fixed D19 仮 —— review/deep.md R6 の処置を `fixed D19 仮` に書き直した（D19（仮）に反転条件あり）

## R2. 欄を抜く規則の座標の見つけ方が書き出しより狭く、Q1 で本人が選んだ「書き出しと同じ範囲」に届かない（数の組・名前の規則に無い名前の座標は渡りうるが、Scenario が無い）
- 成果物: openspec/changes/st45-satellite-read-gate/specs/data-sensitivity/spec.md
- 根拠:
  - deep-questions.json:30。本人が選んだ Q1 の案の得は「消した時間の居場所が、**どの記録からも**衛星に渡らない。**書き出しと同じ範囲になる**」。deep.md:85 も「書き出しが緯度経度と読む欄をすべて抜く（場所の記録・ST39 で衛星が書く記録も入る）」と書いている
  - 書き出しは消した時間の記録を、(1) `NO_COORD_SOURCES` に無いソースなら中身を見ずに除き、(3) 原文の文字全体に座標の並びの式を当てる。JSON の数の組（`[35.6812,139.7671]`）も原文の文字としてこの式に掛かる（`crates/server/src/export/excluded.rs:376-412`）。整合の確認 C1 も、名前が一覧に無い ST39 のソースは書き出しが除くと書いている（docs/audit/2026-12-04-st45-consistency.md:34）
  - 門の規則は、名前の欄（`^(lat|lon|lng|latitude|longitude)(e7)?$` の完全一致。data-sensitivity spec:99・:170）と、**文字列の葉**に当てる座標の形（design.md:133-134）だけ。数の値で持つ座標（`{"position": [35.6812, 139.7671]}`・GeoJSON の `coordinates`）と、前置きつきの名前（`start_lat` のような名前は書庫の取り込みが実際に作る。`crates/server/src/archive/worker.rs:599-606`・:701-702）は、どちらの規則にも掛からない
  - 今あるソースで、位置のソースの外にこの形を持つものは見つけていない（`start_lat` を作るのは書庫の位置のソースだけで、消した時間には印で返らない。data-sensitivity spec:51。場所の記録は `lat`・`lon`。`crates/server/src/places.rs:237-238`）。渡りうるのは、ST39 で衛星が書くソースと、収集アプリが後から足す欄
  - 消した時間の Requirement（spec:168-178）も位置を承認していない衛星の Requirement（spec:95-106）も、この 2 つの形を扱う Scenario を持たない
- kind: conflict
- 提案: 消した時間の Requirement に、「書き出しが緯度経度を持つとみなすソース（一覧に無いソースを含む）の記録は、消した時間なら名前と文字列の規則で見つからない座標も渡さない」の形を足す。方法は、解析した値を空にするか、数の組にも形を当てるかの 2 つで、どちらを採るかで渡る中身が変わるので design の D 番号（仮）で決める。数の組の材料の Scenario を 1 本置く。
- 処置: fixed D24 仮 —— design D24（仮）を足した: 消した滞在の時間では、書き出しの `NO_COORD_SOURCES` に無い論理ソース（一覧に無い新しいものを含む）の `payload` を `{}` にし、ある論理ソースは名前と文字列の欄を除く。data-sensitivity の Requirement を 2 つの場合に書き直し、数値の配列 `position` を持つ材料の Scenario（`登録簿のどの論理ソースからも、消した滞在の時間の座標は渡らない`）を置いた。数値だけの配列にも座標の形を当てる（D14（仮）・data-sensitivity の欄の除去の Requirement）ので、`NO_COORD_SOURCES` の論理ソースでも配列の座標は渡らない。残る見落とし（規則に無い名前の数値 `start_lat` など。位置を承認していない衛星と、消した時間の `NO_COORD_SOURCES` の論理ソース）は Risks に書いた

## R3. 消した時間の規則について deep.md が約束した「登録簿の全論理ソースを分類し尽くす試験」と、幅の読み方ごとの Scenario が無い
- 成果物: openspec/changes/st45-satellite-read-gate/specs/data-sensitivity/spec.md
- 根拠:
  - deep.md:85（整合の確認 C1）は「試験は登録簿の全論理ソースを分類し尽くす形（書き出しの `COORD_SOURCES` / `NO_COORD_SOURCES` と同じ）」を spec の段に写すと書く。全ソースの Scenario は位置の承認の規則の側（spec:162-166）にだけあり、消した時間の規則（spec:168-214）には無い。tasks.md:80-81 の Task 6 にも無い
  - spec:171 は幅の読み方を 4 つ挙げる（終わりの時刻の列か鍵・続いた時間の鍵・出来事 1 点・次の記録まで）。記録が消した時間より前に始まり、幅で重なる Scenario は「次の記録まで」の 1 本（spec:186-190）だけで、「続いた時間の鍵」と「終わりの時刻」で境目をまたぐ場合は Scenario が無い。整合の確認 C2 が挙げた例（09:58 に始まる 5 分の動画。audit:43）もここに当たる（spec:180-184 の動画は 10:20 に始まり、始まりで既に中に入る）
  - deep.md:14 が族の兄弟として名指した `c01-image` の Scenario が無い
- kind: technical
- 提案: 消した時間の Requirement に、登録簿の全論理ソースに消した時間の中の座標つきの記録を 1 件ずつ置き、どのソースからも座標が渡らないことを見る Scenario を 1 本足す。消した時間の前に始まり、`duration_ms` で重なる動画の Scenario も 1 本足す。
- 処置: fixed 6.1 —— Scenario `登録簿のどの論理ソースからも、消した滞在の時間の座標は渡らない`（全論理ソースを DB から読む。c01-image も含む）と `消した時間の前に始まり、長さで重なる動画の中身も渡さない`（`duration_ms`）を足し、Task 6 が名指す

## R4. 正典「本システムは記録の写しを拠点外に置かない」が例外を AI だけにしたままで、ST45 が開ける衛星の読み出しと食い違う（INDEX が ST45 に宛てた C21）
- 成果物: openspec/changes/st45-satellite-read-gate/specs/data-sensitivity/spec.md
- 根拠:
  - docs/stories/INDEX.md:148「K3（素の表を引かせない強制）と C21（`data-sensitivity` の Purpose と NFR-15 の写し）は ST45 の上流で扱う」。docs/audit/2026-10-11-consistency.md:438 も「ST45 読み出しの門と台帳（C6 / K3 / C21）」。`grep -rn "K3\|C21\|NFR-15" openspec/changes/st45-satellite-read-gate/` は 0 件
  - 正典 openspec/specs/data-sensitivity/spec.md:377-379 は、例外を「**感度で許した外部 AI** の問い合わせに答えること」だけにしている。要件 NFR-15 の ★ 2026-10-11（docs/requirements.md:1597）は「承認した種類の記録を衛星が持ち出すことも当たらない」まで例外を広げた。衛星に記録を渡す最初のエンドポイントはこの change が作る。正典をこのままにすると、AI でない衛星（「旅行メモ」など）への読み出しが、正典の文の上では違反になる。Purpose（:6「記録ごとの感度とプラグインの権限」）も古い。ST38・ST24 の delta もこの Requirement を触っていない
- kind: technical
- 提案: data-sensitivity に「本システムは記録の写しを拠点外に置かない」の MODIFIED を足し、例外を NFR-15 の ★ 2026-10-11 の「承認した種類の記録を衛星が持ち出すこと」に合わせる（要件は既に決まっているので、正典を写すだけ）。
- 処置: fixed specs/data-sensitivity/spec.md —— 正典「本システムは記録の写しを拠点外に置かない」の MODIFIED を足し、例外に NFR-15 の ★ 2026-10-11（承認した種類の記録を衛星が読むこと）を写した。proposal の Capabilities に MODIFIED 1 を書いた

## R5. INDEX が ST45 に宛てた K3（素の表を引かせない強制）の判断が、design にも defaults にも無い
- 成果物: openspec/changes/st45-satellite-read-gate/design.md
- 根拠: docs/stories/INDEX.md:148（R4 と同じ行）。docs/audit/2026-10-11-consistency.md:313-321 の K3 は、アプリの役割が `core.event` を直に読める（`grants.sql`）ので、「ビューを通せば済む」前提で絞る読み出しを作ると素の表を読む経路が残る、と書く。design D11（仮）は今読める記録を `core.event_live` で読み、仲間の印を素の `core.event` で引く（design.md:108）。強制する・しないの判断と、その理由がどこにも無い
- kind: technical
- 提案: design に D 番号で、強制するか（読む役割を分け、ビューにだけ SELECT を出す）、規約で守るか（理由と、`FROM core.event` を許すファイルの一覧を grep で見る検査の有無）を書く。この change で扱わないなら、宛てる Story を INDEX:148 に書き直す。
- 処置: fixed D26 —— design D26 を足した: DB の役割で強制せず、`satellite_api.rs` に `core.event` が無いことを grep で見るテストを置く（Task 3.1）。理由と反転条件（衛星向けのエンドポイントが増えたら役割とビューで強制）を書いた

## R6. 台帳の「抜いた理由」の値が、spec の Scenario と design・tasks とで違う
- 成果物: openspec/changes/st45-satellite-read-gate/specs/data-sensitivity/spec.md
- 根拠: spec:242「抜いた欄の一覧は `lat` と `lon` を理由 `photo-location` で持つ」。design.md:169 は `{"path": "/lat", "reason": "kind:photo-location" | "no-location" | "erased-stay"}`、tasks.md:23 は「抜いた理由 `kind:<種類の名前>`・`no-location`・`erased-stay`」。design どおりに作ると、この Scenario の試験は値で落ちる（欄の場所も `lat` と `/lat` で違う）。台帳は書き出しに全列で出し（Q2）、追記のみなので、一度書いた値は直せない
- kind: technical
- 提案: 理由の値（3 種の文字列）と欄の場所の書き方（JSON Pointer）を spec の Requirement（spec:219）に書き、Scenario の値をそれに合わせる。
- 処置: fixed D18 仮 —— 理由の値（`kind:<種類の名前>`・`no-location`・`erased-stay`）と場所（JSON Pointer。値全体を `{}` にしたときは空の文字列）を data-sensitivity の台帳の Requirement に書き、Scenario `除いた欄の一覧は、場所と理由を持つ` を `/lat`・`/lon` が `kind:photo-location` の形に合わせた。D18（仮）と tasks の名前の統一も同じ値

## R7. 「表現のハッシュは応答に載せた記録の文字列の SHA-256」の Scenario は、どのバイト列にハッシュを当てるかを決めていない
- 成果物: openspec/changes/st45-satellite-read-gate/specs/data-sensitivity/spec.md
- 根拠: spec:219「応答の本文に載せたその記録の JSON の文字列そのものの SHA-256」・spec:241「応答の本文の `records` の 1 件目の JSON の文字列を取り出して」。応答を JSON として読んで文字列にし直すと、欄の順と空白が変わる（design.md:73 自身が「文字列にし直すと欄の順がずれてハッシュが合わなくなる」と書く）。どのバイト列かを決めないと、試験が文字列にし直す実装を選んでも、偶然の一致で緑になっても、Scenario からは区別できない。衛星の作り手や本人が書き出しの台帳と照らすときも同じ
- kind: technical
- 提案: 「応答の本文のバイト列のうち、`records` の n 件目の値に当たる部分（文字列にし直さない）の SHA-256」と書き、Scenario もそのバイト列を切り出して計算する形にする。
- 処置: fixed D6 —— 表現のハッシュを「レスポンスの本文から `records` のその記録の値に当たるバイト列を切り出した SHA-256」と Requirement に書き、Scenario も切り出して計算する形にした。D6 に埋め込みで整形し直さないことを書いた

## R8. 版 1 に凍る時刻の書き方と `end_time` の意味が design D6 にだけあり、D6 の「ミリ秒まで」は Scenario の値と合わない
- 成果物: openspec/changes/st45-satellite-read-gate/design.md
- 根拠: design.md:71「`event_time`・`end_time` は UTC の RFC 3339（ミリ秒まで。`Z`）」「`end_time` は列の `end_time` だけを返し、解析した値の終わりの鍵から作らない」。satellite-platform spec:99 は「UTC の RFC 3339」「記録が終わりの時刻を持たなければ `null`」だけを書き、spec:114 の Scenario は `event_time は 2026-11-10T00:00:00Z`（小数の秒なし）。ミリ秒を常に出す実装（`…00:00:00.000Z`）ではこの Scenario が落ち、出さない実装では D6 と食い違う。`duration_ms` を持つ動画が「終わりの時刻を持つ」かも spec からは決まらない。spec:105 は「欄の名前・型・終わりの時刻が無いときの表し方は版 1 の中で変えない」と書いている。凍る値の書き方を design に置くと、`openspec archive` で正典から落ちる
- kind: technical
- 提案: 時刻の文字列の形（小数の秒の桁を固定するか、0 なら省くか）と、`end_time` は記録の終わりの時刻の列だけから作ることを satellite-platform の「版 1 の記録の形」の Requirement に書き、Scenario の値をそれに合わせる。
- 処置: fixed D6 —— 時刻は UTC・秒の小数 6 桁ちょうど・`Z`（`2026-11-10T00:00:00.000000Z`）、`end_time` は列だけから作ることを satellite-platform「版 1 の記録の形」の Requirement に書き、Scenario の値を合わせ、`続いた時間のキーだけを持つ記録の end_time は null` を足した。D6 の「ミリ秒まで」を直した

## R9. 「欄ごと抜く」が入れ子と配列で何を消すかは design D14（仮）にだけあり、spec の Scenario は頂上の欄しか見ない
- 成果物: openspec/changes/st45-satellite-read-gate/specs/data-sensitivity/spec.md
- 根拠: design.md:133「その文字列を持つ一番近いオブジェクトの項目を消す（文字列が配列の中なら、その配列を持つ項目ごと）。解析した値の頂上が文字列・配列のときは、値全体を空のオブジェクトにする」・design.md:72「抜いた後に空になったオブジェクトもそのまま渡す」。どれも衛星が受け取る中身を決める振る舞いで、版 1 の記録の形に載る。spec:100 は「欄ごと抜く」とだけ書き、Scenario（spec:120-160・:186-214）は頂上の `url`・`title`・`note`・`lat` だけを見る。書庫の項目の `details` は配列（`crates/server/src/archive/worker.rs:960`・:985）で、配列の中のオブジェクトの文字列に座標があるときに、そのオブジェクトの項目だけが消えるのか `details` ごと消えるのかが、spec からは決まらない（design の読み方では前者。配列の直下の文字列なら後者）
- kind: technical
- 提案: 「欄」の定義（一番近いオブジェクトの項目・配列なら配列を持つ項目・頂上が文字列か配列なら `{}`・空になったオブジェクトは残す）を Requirement に書き、配列の直下の文字列と、配列の中のオブジェクトの文字列の Scenario を 1 本ずつ置く（どこまで消えて、何が残るかを THEN に書く）。
- 処置: fixed D14 仮 —— 「欄」の定義（一番近いオブジェクトのキー・配列なら配列を持つキー・一番外側が文字列か配列なら `{}`・空のオブジェクトは残す）を data-sensitivity の Requirement に書き、Scenario `配列の中の文字列に座標があれば、その配列を持つキーごと除く`（配列直下の文字列と配列の中のオブジェクトの両方）を足した

## R10. 同じ内容の行を畳まずに 1 行ずつ返すことは design D7（仮）にだけあり、spec に無い
- 成果物: openspec/changes/st45-satellite-read-gate/design.md
- 根拠: design.md:77「同じ内容のハッシュの行・2 台の PC から届いた同じ訪問は、畳まずに行ごとに返す」、:81「変わる Requirement と Scenario: 無い（畳まないことを名指しする Scenario は無い）」。返す件数と識別子を決める、衛星から見える振る舞いである。後から畳むと、同じ求めの件数が変わる（版 1 の中で変えられない側）
- kind: technical
- 提案: satellite-platform の記録を読む Requirement に「同じ内容の行も 1 行ずつ返す」を書き、印の無い重複 2 行がどちらも返る Scenario を置く（D7 は（仮）のまま、反転条件の先を spec に名指す）。
- 処置: fixed D7 仮 —— satellite-platform の記録を読む Requirement に「重複の行をまとめずに 1 行ずつ返す」を書き、Scenario `印の無い重複の行は、まとめずにどちらも返る` を足した。D7（仮）の「変わる Requirement と Scenario」を名指しに直した

## R11. 本人が決めた Q3（期間は始まりの時刻）が、仮の D4（仮）の中に入っている
- 成果物: openspec/changes/st45-satellite-read-gate/design.md
- 根拠: design.md:50「### D4（仮）. 引数・期間・断りの順（Q3・C13）」。中身は半開の期間・オフセット必須・期間の長さの上限なし・種類は 1 つ・知らない引数は無視（AI の既定）で、見出しは Q3 も出所に挙げる。（仮）の D の変更は合意を引き継ぐ扱いになるので、Q3 の意味を D4 の中で変えても聞き直しにならない形に読める
- kind: technical
- 提案: 期間を出来事の時刻（始まり）で決めることを、（仮）でない D に分ける（または D4 に「Q3 の部分は仮でない」と書く）。期間の長さの上限を置かないこと・種類は 1 つ・知らない引数は無視も版 1 に凍るので、R12 と同じく spec にも書く。
- 処置: fixed D25 —— Q3 の期間の当て方を仮でない D25 に分けた。種類は 1 つ・期間の長さに上限を置かないを Requirement に書き、知らないパラメータを無視する Scenario を足した（R12）

## R12. Requirement の本文だけが言い、Scenario が無い主張がある（実装が落としても spec が落ちない）
- 成果物: openspec/changes/st45-satellite-read-gate/specs/data-sensitivity/spec.md・specs/satellite-platform/spec.md
- 根拠:
  - PERM-13 の「**いつ**」: data-sensitivity spec:218 は求めの行に「時刻」を持たせるが、台帳の Scenario（spec:232-270）はどれも時刻の列を見ない。同じく「書いた順の番号」「書いたサーバの版」「続きの位置（読めたときだけ）」にも Scenario が無い。PERM-13 は「記録していなかった期間は後から作れない」と書いている
  - 抜いた理由の `位置の承認が無い`・`消した滞在の時間`（spec:219）は、spec:242 の `photo-location` の 1 つしか Scenario が無い
  - 求めの行の結果 `invalid_query`・`field_only_kind`・`invalid_cursor`（spec:218）に Scenario が無い（spec:248 は `not_approved`・`ok` 0 件・`unknown_kind` だけ）
  - 作り直しで消えた滞在の時間では抜かない（spec:173）。tasks.md:81 は試験を置くが印なし
  - 知らない名前の引数は無視する（satellite-platform spec:17）
  - 記録を読む口で読み出しの記録の行を書けないとき（satellite-platform spec:636。defaults C17・review/deep.md R8 の場合）。Scenario は台帳の表に書けない場合（data-sensitivity spec:250-254）と、確かめる口の場合（satellite-platform spec:659-663）だけ
- kind: technical
- 提案: 台帳の Scenario（spec:236）の THEN に時刻・書いた順の番号・サーバの版を足す。続きの求めの行の続きの位置と、残り 3 つの結果、`no-location`・`erased-stay` の理由を見る Scenario を足す。作り直しの滞在・知らない引数・読み出しの記録に書けない場合は、Scenario を 1 本ずつ置く（作り直しは tasks.md:81 の印なしの試験に印を付ける）。
- 処置: fixed 7.1 —— 台帳の Scenario に時刻・書いた順の番号・サーバの版を足し、`カーソルを付けたリクエストは、カーソルの位置を台帳に残す`・`引数の誤りで拒否したリクエストも、結果の種別つきで残る`（`invalid_query`・`field_only_kind`・`invalid_cursor`）・`除いた欄の一覧は、場所と理由を持つ`（`no-location`・`erased-stay`）を足した。作り直しの滞在（`作り直しで消えた滞在の時間では、座標を除かない`。Task 6）・知らないパラメータ（Task 3）・読み出しの記録に書けない場合（satellite-platform の MODIFIED の Scenario。Task 3）も Scenario にした

## R13. 「台帳は記録の読み出しにも衛星にも出ない」の THEN は、求めの行の番号では真偽が決まらない
- 成果物: openspec/changes/st45-satellite-read-gate/specs/data-sensitivity/spec.md
- 根拠: spec:265「どの応答にも台帳の行（求めの行の番号・表現のハッシュ・抜いた欄の一覧）は無い」。求めの行の番号は `bigserial`（design.md:168）で、1 などの小さい整数は、ほかの応答のどこにでも出る。spec:264 の「記録の読み出しの口を全部呼び」も、どの一覧で「全部」を決めるかが無い（satellite-platform spec:223 は「内部の口の契約に載る router のすべての口」と一覧を名指している）
- kind: technical
- 提案: 見る値を、ほかに出ない値（表現のハッシュ・抜いた欄の一覧の JSON Pointer・結果の種別の文字列）に限る。「全部」は内部の口の契約の GET の口の一覧と書く。
- 処置: fixed 7.1 —— THEN を、ほかに出ない値（表現のハッシュの文字列と `no-location`）に限った。「全部」は内部の API の契約に載る GET のエンドポイントと書いた

## R14. 1 つの THEN に主張を束ね、片方だけ通っても緑になる Scenario がある
- 成果物: openspec/changes/st45-satellite-read-gate/specs/data-sensitivity/spec.md
- 根拠: spec:112 は「写真は返る・`lat`/`lon` が無い・DB の記録は `lat`/`lon` を持ったまま」の 3 つを束ねる。最後の「本体の記録を書き換えない」（spec:97）は、ほかに Scenario が無い。spec:254 は 500・本文・台帳の記録の行・求めの行・読み出しの記録の 5 つを束ねる。spec:18 は 2 回の求めを 1 つにまとめている
- kind: technical
- 提案: spec:112 から「DB の記録は書き換わらない」を別の Scenario に分ける。spec:254 は、求めの行と読み出しの記録の行を別の Scenario に分ける。
- 処置: fixed 5.1 —— `欄を除いて渡しても、DB の記録は書き換わらない` を分け（Task 5）、500 の Scenario を `台帳に書けないときは、記録を返さず 500 を返す` と `台帳に書けずに 500 を返したリクエストは、結果 internal の 1 行だけが残る` に分けた（Task 7）

## R15. 観測できない SHALL がある
- 成果物: openspec/changes/st45-satellite-read-gate/specs/data-sensitivity/spec.md
- 根拠: spec:275「台帳を本人が確かめる画面を、この Story では持たない」は、Story の範囲の宣言で、振る舞いとして測れない（後の Story が画面を足すと、正典の SHALL に反する）。spec:7「承認・印・欄の抜き取り・台帳を 1 か所の規則で当てる」は、作りの話（design D2）で、外から測れない
- kind: technical
- 提案: spec:275 は導出元の注記へ移す。spec:7 の「1 か所」は design D2 に任せ、Requirement には「衛星が記録を読む道は記録を読む口の 1 つ」だけを残す。
- 処置: fixed D20 —— 「台帳を本人が確かめる画面を持たない」を SHALL から外し、design D20 と Requirement の注記に移した。「1 か所の規則」は SHALL から外して注記と design D2 に任せ、SHALL には「衛星が記録を読む経路はこのエンドポイントの 1 つ」だけを残した

## R16. tasks の回帰の検証の一部に `-- --list` の下限が無く、0 本でも rc=0 で通る
- 成果物: openspec/changes/st45-satellite-read-gate/tasks.md
- 根拠: AGENTS.md「`cargo test <名前>` 型は `-- --list` で 1 本以上あることも確かめる（0 本でも rc=0）」。tasks.md:58（`satellite_`）・:66（`st24_`）・:82 と :95（`export_`）・:89（`access_`）・:103（`st42_`・`st38_declare_`）は下限を見ない。`st24_` はこの木では 0 本（`grep -rhoE "fn st24_" crates/server/src` は 0）で、ST24 の実装（`c78e62d` では 104 本）を取り込み損ねても緑になる。「壊してはいけないもの」の ST24 の印（ST45.md）を守る検証がこれだけである
- kind: technical
- 提案: 各回帰の検証にも `-- --list | grep -c ": test$"` の下限を付ける（`st24_` は取り込んだ実装の本数、`st38_declare_` も同じ）。
- 処置: fixed 3.1 —— Task 3・4・6・7・8・9（3.1・4.1・6.1・7.1・8.1・9.1）の回帰の検証に `-- --list` の下限を付けた（`satellite_` ≥40・`st24_` ≥104・`export_` ≥136・`access_` ≥10・`st42_` ≥36・`st38_declare_` ≥10。数は gate 済みの SHA と main で数えた本数）

## R17. Task 10 が、前の節の頭の文を確かめる録画の台本と、もう 1 つの古い文を拾わない
- 成果物: openspec/changes/st45-satellite-read-gate/tasks.md
- 根拠:
  - `git grep -n "承認しても" aff8e8db -- web tools` → `tools/recording/st38/st38-approvals.rec.ts:80` が `承認しても、読み出しと書き込みの口ができるまで衛星へは渡りません` を確かめている。tasks.md:110-113 は `web/e2e` の 2 つのファイルだけを直し、残っていないかの grep も `web/src web/e2e` に限る
  - 同じ lead の文（`aff8e8db:web/src/messages.ts:206`）は「いまは衛星の資格情報では、記録を読むことも書くこともできません」も持つ。spec（satellite-platform:248・:318）が求める「読める」と食い違うが、tasks.md:113 の grep は「承認しても、読み出しと書き込みの口ができるまで」しか見ない
- kind: technical
- 提案: Task 10 に録画の台本を直すことを足し、grep の範囲を `web tools` に広げる。「記録を読むことも書くこともできません」が無いことも grep で確かめる。
- 処置: fixed 10.1 —— Task 10 に録画のスクリプト `tools/recording/st38/st38-approvals.rec.ts` を直すことを足し、grep の範囲を `web tools` にし、「記録を読むことも書くこともできません」も無いことを確かめる

## R18. Task 11 の design への書き足しと索引の判断に、終了条件が無い
- 成果物: openspec/changes/st45-satellite-read-gate/tasks.md
- 根拠: tasks.md:118「結果を design.md の D19（仮）の節に書き足す」「索引が無ければ…足す（足したか・足さなかった理由を D21 に書き足す）」。検証は tasks.md:119 の `--self-test` と `check-migrations.sh` だけで、書き足しも `EXPLAIN` の判断もしないまま [x] にできる
- kind: technical
- 提案: 検証に、D19 と D21 の節に書き足した行があることを見るコマンドを足す（例: `grep -q "年の量" design.md` と D21 の節の「足した / 足さない」の行）。`EXPLAIN` の判断の基準（例: 順に全部を読むか）も書く。
- 処置: fixed 11.1 —— Task 11 の検証に、design の D19（仮）に「年の量:」、D21 に「インデックス:」の行があることを見る grep を足した。`EXPLAIN` の基準（1 日分の期間の計画が `core.event` の Seq Scan なら足す）を D21 と Task 11 に書いた

## R19. 台帳の記録の行の表が利用者の識別子の列を持たない（FR-29）
- 成果物: openspec/changes/st45-satellite-read-gate/design.md
- 根拠: docs/requirements.md:399「FR-29: THE SYSTEM SHALL すべてのテーブルに利用者識別子の列を持たせる」。design.md:169 の `core.satellite_read_record` は `request_seq`・`ord`・`event_id`・`content_hash`・`repr_sha256`・`removed` で、`user_id` が無い（:168 の求めの行は持つ）。子の表を例外にする要件の文は無い（docs/audit/2026-10-11-consistency.md:324 の K4 は未決のまま）
- kind: technical
- 提案: `user_id` を足すか、FR-29 の例外として扱う理由を D18（仮）に書く。
- 処置: fixed D18 仮 —— `core.satellite_read_record` に `user_id` を足した（FR-29。リクエストの行と同じ値）。spec の台帳の Requirement の記録の行にも利用者の識別子を書いた

## R20. 古い数と文が残っている
- 成果物: openspec/changes/st45-satellite-read-gate/proposal.md・specs/satellite-platform/spec.md
- 根拠:
  - proposal.md:76「satellite-platform の MODIFIED のうち 7 つは ST38 の delta の Requirement に積む」。ST38 の delta（`docs/briefs/deps/ST38@aff8e8d/…/satellite-platform/spec.md`）に照らすと、ST45 の MODIFIED 9 つのうち 8 つが ST38 の delta の Requirement（ADDED 1 = 宣言・MODIFIED 7）に積む。validate の INFO はこの ADDED の 1 つから出ている
  - satellite-platform spec:352「衛星だけが使う口（この Story では自分が誰かを確かめる口）」。この Requirement は ST45 が MODIFIED しており、ST45 の後は記録を読む口と宣言の口もある
- kind: technical
- 提案: proposal を「8 つ（ADDED 1・MODIFIED 7）」に直す。spec:352 の括弧を、今の口に合わせて直すか外す。
- 処置: fixed proposal.md —— proposal を「MODIFIED 9 つのうち 8 つは ST38 の delta の Requirement（ADDED 1・MODIFIED 7）に積む」に直し、satellite-platform の契約の Requirement の括弧を「ST45 の時点では、自分が誰かを確かめるエンドポイント・宣言のエンドポイント・記録を読むエンドポイント」に直した

## R21. 「記録の封筒の形」（FR-103）を ST39 より先にこの change が決めるが、INDEX は ST39 に宛てたまま
- 成果物: openspec/changes/st45-satellite-read-gate/specs/satellite-platform/spec.md
- 根拠: satellite-platform spec:105「この形が衛星向けの契約の最初の記録の形になり、欄の名前・型・終わりの時刻が無いときの表し方は版 1 の中で変えない」（defaults C9「この形が衛星向けの契約の最初の記録の形（FR-103 の記録の封筒）になり」）。docs/stories/INDEX.md:153「封筒は衛星が書く口を作る ST39 が衛星向けの契約の同じ版に追加として載せる」。INDEX:573-580 の「satisfies に無い条項を ST45 が満たす」の表は FR-50・FR-88 だけで、FR-103 が無い。申し送り（docs/handoff/ST39.md:80）はある
- kind: technical
- 提案: INDEX:573 の表に FR-103（記録の封筒の読む側の形を ST45 が先に凍らせる）の行を足すか、INDEX:153 の注記に ST45 の分を書く。
- 処置: fixed proposal.md —— `docs/stories/INDEX.md` の ★ 2026-11-27 ST42 の注記の後に ★ 2026-12-05 ST45 の注記（FR-103 の読む側の記録の形を ST45 が版 1 の `1.2` に先に凍らせる。書く側は ST39）を足した

## R22. 新しく書いた spec と design の文が、一般的な技術用語を日常語に言い換えている
- 成果物: openspec/changes/st45-satellite-read-gate/specs/data-sensitivity/spec.md・specs/satellite-platform/spec.md・design.md
- 根拠:
  - `python3 scripts/wording.py …` → 227 件。この change で新しく書いた文に限っても、data-sensitivity 22 件・satellite-platform の ADDED（:1-133）11 件・design 35 件ある（「口」→ API / エンドポイント、「求め」→ リクエスト、「断り」→ エラーレスポンス、「道」→ URL パス、「大きい版」→ メジャーバージョン、「台本」→ スクリプト）
  - 網に掛からない言い換えもある: 「まとまり」（トランザクション。data-sensitivity:220・satellite-platform:636）、「続き」「続きの文字列」（カーソル。satellite-platform:9・:16）、「門」（読み出しの認可の関数。design 全体）、「畳んだ仲間」（重複の行。data-sensitivity:48・design.md:77）
  - 同じ change の proposal.md は「エンドポイント」「リクエスト」「トランザクション」「カーソル」「マイナーバージョン」で書いており、成果物の間でも呼び名が割れている
  - 引き継いだ ST38・ST42 の Requirement の文と、要件の Requirement の名前の逐語は数えていない
- kind: technical
- 提案: ADDED の Requirement・Scenario・★ ST45 の注記と design を、proposal と同じ用語（エンドポイント・リクエスト・エラーレスポンス・トランザクション・カーソル・メジャーバージョン）に揃える。「口」は API 全体か 1 つのエンドポイントかが読めない（例: satellite-platform:207）。

---

## 観点ごとの該当なし・確かめた範囲

- 観点 1: R2・R3 のほかは該当なし。確かめた範囲は 4 つ。(a) Q1〜Q4 の答えと効く先を 1 件ずつ spec・design・tasks で引いた。Q1 は data-sensitivity「消した滞在の時間に入る記録から…」、Q2 は「…全記録の書き出しに入れる」と D20・Task 8、Q3 は satellite-platform の期間の 2 つの Scenario（:40-50）、Q4 は「…承認していない種類の欄を抜く」と D13〜D15。(b) 「当初案を覆したもの」は無い（deep.md:71）。(c) 「要件へ戻すもの」の FR-50・FR-88・FR-100 は、requirements.md:714・:915・:922 に ★ 2026-12-04 つきで入っている。本人の決定に数値は無い。1,000 件（C13）は Scenario（satellite-platform:52-62）にある。(d) 申し送り（docs/handoff/ST45.md の st38 C8）と ST38 の spec:176 が「`locationInfos` を持つ項目の試験で確かめる」と書くが、書庫の項目の解析した値は `product`・`title`・`url`・`details` だけで `locationInfos` を持たず（`crates/server/src/archive/worker.rs:982-985`）、原文は渡さない（satellite-platform spec:100）ので、`locationInfos` は衛星に届く道が無い。指摘にはしない
- 観点 3: R6・R8〜R11・R19 のほか、specs に関数名・crate 名・列名は無い（論理ソースの名前・書き出しのファイル名・応答の欄の名前は、外から見える値）。proposal の Capabilities（data-sensitivity ADDED 6 / satellite-platform ADDED 2・MODIFIED 9）は specs のディレクトリと数で一致する。INDEX の capability の表（:107・:111）にも ST45 がある
- 観点 4: R16〜R18 のほか、全 Task にコマンドと rc の終了条件がある。依存の順（Task 1 の表 → Task 2 の関数 → Task 3 の口 → Task 4〜6 の絞り込み → Task 7 の台帳の確かめ）も崩れていない。鍵（内容のハッシュ）の計算を変える Task は無い。実データの確かめ（13.1）は `> 物理: realdata` つきで人間の確認待ちに置かれている。Task 9 の契約の検査の自己試験（`tools/check-satellite-contract.sh` の `new_tree`）は版 1.0 の材料で組むので、1.2 に上げても影響しない（`git show aff8e8db:tools/check-satellite-contract.sh` で確かめた）
- 観点 5: check_chain の観点 8 は通っている。ST45.md の「完了の判定」4 行は、deep の決定（Q1〜Q4）と specs に合う。「壊してはいけないもの」の ST28 の読み出しの記録は satellite-platform:665-669 と Task 3・7、ST24 の印は Task 4 の `st24_` で見る（下限は R16）。satisfies に無い FR-50・FR-88 は INDEX:573-580 に理由がある。C21 は R4、K3 は R5、FR-103 は R21
- 観点 6: 対象外（`--answers` ではない）

観点 7 の確かめ: `origin/main` の `st38-satellite-kind-approvals`・`st24-withhold-from-satellites` の delta は、`deps.json` の gate 済みの SHA の写し（`docs/briefs/deps/`）と diff で一致した。この change の MODIFIED 8 つを ST38 の delta の本文と突き合わせると、違いは版の値（1.1 → 1.2）・節の頭の文・記録を読む口の追記・★ ST45 の注記だけだった。ST38 と ST24 はどちらも ST45.md の requires にある。 前提の相手はすべて requires にあるので、観点 7 からは R を立てない。

## 観点 7: 走っている change との前提関係
- st31-offsite-encrypted-copy / 本システムは記録の写しを拠点外に置かない: 独立（R4 の処置で足した MODIFIED。ST31 は restic を子プロセスで起こす SHALL を足し、ST45 は写しに数えないものの一覧に衛星の読み出しを足すだけで、互いの文を当てにしない。archive の時に spec_merge.py が 3-way で合わせる）
- st24-withhold-from-satellites / 滞在に印を付けると、その時間の位置の記録にも印が付く: 前提（「出さない」の Requirement の照らす範囲を、この Requirement の「その時間の位置の記録」の範囲として名指して当てにしている。data-sensitivity spec:50）
- st38-satellite-kind-approvals / 種類をまたぐ欄を登録簿に持つ: 前提（欄の表の 32 行と `*#coords` の読み方を、欄を抜く規則がそのまま使う。data-sensitivity spec:98）
- st38-satellite-kind-approvals / 設定画面の衛星の欄で、宣言された種類を読む・書くで承認でき、取り消しても戻らないことが出る: 前提（MODIFIED した「設定画面に「衛星と資格情報」の節がある」が、承認の欄はこの Requirement だと名指している。satellite-platform spec:265）
- st38-satellite-kind-approvals / 誰がいつ読んだかを、追記のみの読み出しの記録に残す: 前提（衛星向けの口の読み出しの記録の行の形を、この Requirement に合わせると導出元に書いている。satellite-platform spec:638）
- st38-satellite-kind-approvals / 衛星は自分の資格情報で、読む種類と書く種類を宣言する: 前提（ST38 が ADDED した本文の上に、版 1.2 を書き足している）
- st38-satellite-kind-approvals / 衛星の資格情報では、まだどの口も通らない: 前提（ST38 の MODIFIED の本文の上に、記録を読む口を足している）
- st38-satellite-kind-approvals / 設定画面に「衛星と資格情報」の節がある: 前提（ST38 の MODIFIED の本文の上で、節の頭の文を直している）
- st38-satellite-kind-approvals / 衛星向けの API の契約を、内部の口の契約と分けて生成し、Apache-2.0 で公開する: 前提（ST38 が 1.1 にした版を 1.2 に上げている）
- st38-satellite-kind-approvals / 衛星向けの口は道に大きい版を持ち、版の一覧を 1 か所に持つ: 前提（ST38 が 1.1 にした版の一覧の値と食い違いの材料の上に、1.2・1.3 を置いている）
- st38-satellite-kind-approvals / 衛星は自分が誰かと、サーバが受ける版を確かめられる: 前提（ST38 が 1.1 にした確かめる口の応答の版の値を、1.2 に書き換えている）
- st38-satellite-kind-approvals / 壊す変更は新しい大きい版として出し、前の版は 6 か月以上と本人への知らせの後でしか外さない: 前提（ST38 が 1.1 にした今の木の版の一覧の値を、1.2 に書き換えている）
- st38-satellite-kind-approvals / サーバに無い版や外した版を呼ばれたら版の一覧つきで断り、外す日の決まった版は見出しで予告する: 前提（ST38 が 1.1 にした無い版の応答の版の一覧を、1.2 に書き換えている）
- 処置: fixed specs/data-sensitivity/spec.md —— data-sensitivity の全文・satellite-platform の ADDED と ★ ST45 の注記と ST45 が足した SHALL・design・tasks・proposal を、エンドポイント・リクエスト・エラーレスポンス・トランザクション・カーソル・URL パス・メジャーバージョン・テストの語に揃えた。`scripts/wording.py` の残りは、正典と ST38・ST42 の Requirement の名前と文の引用・既存のコードの注記の引用だけ
