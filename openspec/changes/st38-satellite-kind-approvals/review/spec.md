# ST38 spec の独立レビュー（spec --draft。第 1 回の推奨で書いた版）

対象: `openspec/changes/st38-satellite-kind-approvals/` の proposal.md・specs/data-sensitivity/spec.md・specs/satellite-platform/spec.md・design.md・tasks.md・deep.md・premises.md、
`docs/stories/ST38.md`・`docs/handoff/ST38.md`、この版で足した `docs/handoff/ST39.md`・`ST45.md`・`ST24.md`・`ST27.md` の末尾の節（`git diff 40d9a9c8d..HEAD -- docs/handoff/`）。
deep.md の `（答え待ち・推奨: …）` の印と、要件の改訂が答えの後になることは指摘しない（呼び出し元の指示）。

## 機械の検査

| コマンド | 結果 |
|---|---|
| `openspec validate st38-satellite-kind-approvals --strict` | valid |
| `python3 scripts/check_chain.py .` | chain: OK（0 件。warn 1 件は FR-109 で ST38 と無関係） |
| `python3 scripts/check_scenarios.py . st38-satellite-kind-approvals` | FAIL: 担保なし 61 件。上流の段なので試験が無いのは想定どおり。61 本はすべて tasks.md のどこかの Task が名指ししている（突き合わせの台本で確かめた。名指しの漏れ 0・正典との名前の重なり 0） |
| `python3 scripts/review_triage.py . st38-satellite-kind-approvals` | **FAIL 4 件**: `deep.md R2/R3/R4/R5: escalated なのに deep.md に R<n> が無い` → R1 |
| `python3 scripts/spec_overlap.py candidates . st38-satellite-kind-approvals` | `[]`（候補 0 件） |
| `python3 scripts/wording.py <change>/specs/*/spec.md <change>/design.md` | 155 件（「合言葉」85・「…の口」約 50・「応答の見出し」2・「道」2 ほか）→ R18 |

MODIFIED 3 本の写しは、正典 `openspec/specs/satellite-platform/spec.md` の同名の Requirement と突き合わせた（difflib）。差は、合言葉の SHALL 3 行・導出元・★ の注記・「ST42 の時点で」→「ST38 の時点で」・節の頭の括弧書き・発行の欄の合言葉・足した Scenario 4 本だけで、今の Scenario 20 本は一字一句同じ。

---

## R1. review_triage が FAIL: escalated の R2〜R5 が deep.md に名指しされていない
- 成果物: openspec/changes/st38-satellite-kind-approvals/deep.md
- 根拠: `python3 scripts/review_triage.py . st38-satellite-kind-approvals` → `[FAIL] deep.md R2: escalated なのに deep.md に R2 が無い`（R3・R4・R5 も同じ）。review/deep.md:37（R2 → Q1）・:45（R3 → Q2）・:53（R4 → Q6）・:60（R5 → Q4）。deep.md の Q1〜Q7 の節には R の番号が無く、C の表が R1・R6〜R11・R14・R15 を引くだけ（deep.md:44-58）
- kind: technical
- 提案: deep.md の Q1・Q2・Q4・Q6 の節に、出どころの R（`- 出た指摘: review R2` など）を 1 行ずつ足す。record の段が答えを書き換えるときにその行を消さない
- 処置: fixed deep.md —— Q1・Q2・Q4・Q6 の節に「出た指摘: review/deep.md R2 / R3 / R5 / R4」を 1 行ずつ足した（答えの行は変えていない。deep_draft.py status は drafted のまま）

## R2. 衛星向けの契約を 1.1 に上げると、正典の 4 つの Scenario が `1.0` を固定したまま偽になる
- 成果物: openspec/changes/st38-satellite-kind-approvals/specs/satellite-platform/spec.md・tasks.md
- 根拠: 正典 openspec/specs/satellite-platform/spec.md:413（ページは「版 `1.0`」を含む）・:441（`info.version` は「大きい版 1 の版（`1.0`）」）・:475（`/satellite/v1/me` の本文 `"api_versions": [{"version": "1.0", "sunset": null}]`）・:726（`unsupported_version` の本文 `[{"version": "1.0", …}]`）。
  この 4 本が属する Requirement（「衛星向けの API の契約を…分けて生成し…」「衛星向けの口は道に大きい版を持ち…」「衛星は自分が誰かと…」「サーバに無い版や外した版を呼ばれたら…」）は、この change の MODIFIED に無い。
  change の spec:59-62・design D15 は `versions.json` を `1.1` にする。試験も `crates/server/src/st42_tests.rs:134`（`assert_eq!(…["info"]["version"], "1.0")`）・`:542`・`:797` が `1.0` を固定している。
  tasks.md:60 は `satellite_routes_tests.rs`・`st42_tests.rs` を「宣言の口を数えて通るように直す」とだけ書き、版の固定値には触れない。
  （:445 の「一覧を `1.1` に書き換えた木」は、`tools/check-satellite-contract.sh:636` の自前の材料が `1.0` なので、偽にならない）
- kind: technical
- 提案: 4 本の Requirement を MODIFIED に写し、Scenario の `1.0` を「`versions.json` の大きい版 1 の版」に置き換える（版を上げるたびに正典を直さなくてよい形）か、`1.1` と書く。Task 4 に、`st42_tests.rs` の 3 か所と、各 Scenario の担保を合わせて直すことを書く
- 処置: fixed specs/satellite-platform/spec.md —— 版の値 `1.0` を名指しする正典の 5 本（指摘の 4 本と、「壊す変更は新しい大きい版として出し…」の `今の木では、どの版も外す日を持たず…`）を MODIFIED に一字一句写し、その値だけを `1.1` に直した。Task 5 に `st42_tests.rs` の版の固定値を直すことを書き、design D15 に理由を書いた

## R3. マイアクティビティの製品を `search-watch` と `unclassified` 以外へ選び直すと、居た位置と URL の座標が欄の表から外れて、抜かれずに渡る
- 成果物: openspec/changes/st38-satellite-kind-approvals/specs/data-sensitivity/spec.md
- 根拠: spec:78-82（選び直せる先は `unknown_kind` と `photo-location` 以外の全種類。`browser-history`・`app-usage`・`health` へも移せる）。spec:125（欄の表は「`search-watch` と `unclassified` の論理ソース」の `locationInfos` と `titleUrl` の座標を `location` に属させる。種類で引く）。design D6:77-79（`core.kind_field` の鍵は `source_kind_id`）。
  たとえば製品「ショッピング」を `browser-history` に選び直すと、その記録の `locationInfos` に当たる欄の行が無い。`browser-history` は外部 AI に最初から承認されている（spec:144）ので、ST45 と ST27 の後には、位置を承認していなくても居た位置が外部 AI に渡る。Q2 の推奨（居た位置も URL の座標も抜く）と食い違う
- kind: irreversible
- loss: exported
- 提案: 欄の表の鍵を、種類でなく論理ソースの族（`c03-myactivity-*`・`c03-youtube-*`・`c03-chrome-history`）にするか、選び直せる先を「欄の表がその欄を持つ種類」に絞る。Scenario「`browser-history` に選び直した製品の `locationInfos` も位置の種類に属する」を足す。ST45 の申し送りの「`search-watch`・`unclassified` の …」（docs/handoff/ST45.md の ST38 の節）も同じに直す
- 処置: fixed D20 仮 —— 欄の表を論理ソースの名前の形（名前か前置き）で引く形にし、選び直しても居た位置と URL の座標は `location` のまま（失わない側）。Scenario「別の種類に選び直した製品の居た位置も、位置の種類に属する」を足し、docs/handoff/ST45.md の ST38 の節も同じに直した。provisional.jsonl に載せた

## R4. 最初の 2 つの AI の、承認していない種類と取り消した種類の状態が spec で決まっておらず、design D8 と spec の本文が食い違う
- 成果物: openspec/changes/st38-satellite-kind-approvals/specs/data-sensitivity/spec.md・design.md
- 根拠: spec:240（承認待ち = 宣言していて、承認されておらず、見送っていない）と spec:148（AI は未分類を除く全種類を宣言したとみなし、承認待ちに数えない）を合わせると、外部 AI の `search-watch`・`person` などは承認待ちに当たる。:148 はそれを例外にしているが、その種類の状態を決めていない。
  spec:243 の状態は「承認済み・承認待ち・見送り」の 3 つだけ。spec:242 は「本人が取り消した種類は見送りと同じに扱う」なのに、design D8:96 は「AI は見送りの印が付かず『承認していない』になる」と書いている（4 つめの状態）。
  移行の直後に `pending_total` が 0 になる Scenario も無い。spec:395-399 は「どの衛星にも承認待ちが無い」を GIVEN にしているだけで、AI の 16 種類が承認待ちに数えられると、更新した日からどの画面にも帯が出る
- kind: technical
- 提案: 状態に「承認していない（`not_approved`）」を足すか、AI の承認していない種類を「見送り」と書くかを spec の本文で決める（D8 は仮のまま、spec:242 に AI の例外を書く）。Scenario「移行の後、衛星の承認待ちの件数は 0 で、帯は出ない」と「外部 AI の `location` を取り消すと、状態は <決めた値> で、承認待ちの件数は 0 のまま」を足す
- 処置: fixed D8 —— 最初の 2 つの AI の承認していない種類の状態を `not_approved`（内部の `GET /satellites` だけ）と spec の本文に書き、D8 と揃えた。Scenario「移行の後、衛星の承認待ちの件数は 0」「外部 AI の承認を取り消すと、承認していない状態になり、承認待ちは増えない」を足した

## R5. 移行の当て直しと既存の DB: 27 本と製品の行のほかに空の行が残ると `NOT NULL` で起動が落ち、既存の製品の行の埋め方と、取り込み直しで種類が戻らないことに Scenario が無い
- 成果物: openspec/changes/st38-satellite-kind-approvals/design.md・specs/data-sensitivity/spec.md
- 根拠: design D2:44-45（27 本を「`kind_id IS NULL` の行だけ」埋める → 挿入の前のトリガ → 移行の終わりで `NOT NULL`）・D3:52（実行時の製品の行は `display_name` から埋める）。27 本でも製品の行でもない既存の行（ORDER で ST38 より前に入る、走っている Story の移行が足す論理ソース）は、トリガが挿入にしか効かないので空のまま残り、`SET NOT NULL` が落ちる。
  移行は起動のたびに当たる（design:14）ので、サーバが起動しなくなる。D2:46 は「試験が落ちて気づく」と書くが、実際に落ちるのは移行。spec:46-47 は「種類を指さずに**足される**」と「空の行だけ埋める」だけを言い、残った空の行をどうするかを言っていない。
  本人の状態が戻らないこと: 種類の表示名（D1 の `ON CONFLICT (id) DO NOTHING`）・選び直した種類（spec:68-72）・取り消した最初の承認（spec:159-163）は Scenario がある。一方、**書庫を取り込み直しても選び直した種類が戻らない**こと（D3:51）、本番の DB にある製品の行の埋め方（D3:52。本人の書庫のマップ 10,495 件の行が対象）、欄の表の行が当て直しで増えないことには Scenario が無い
- kind: technical
- 提案: spec:47 に「`NOT NULL` にする前に、残った空の行を `unclassified` で埋める」を足す。Scenario を 3 本足す:「移行の前からある製品『マップ』『検索』の行は、移行の後それぞれ `unclassified`・`search-watch` になる」「`location` に選び直した製品の項目を持つ書庫をもう一度取り込んでも、種類は `location` のまま」「移行を 2 回当てても欄の表の行の数は同じ」
- 処置: fixed D2 —— spec に「移行の前からある製品の行を製品名で埋める」「残った空の行を `unclassified` で埋めてから必須にする」「取り込みで既にある製品の種類を書き換えない」を足し、Scenario 4 本（移行の前からある製品の行・表に無い論理ソースと起動・書庫の取り込み直し・欄の表の当て直し）を足した。D2 の「試験が落ちて気づく」を直した

## R6. 観測できる振る舞いが design にだけあり、archive すると正典から落ちる
- 成果物: openspec/changes/st38-satellite-kind-approvals/design.md
- 根拠:
  - D12:125「一部の取り消しが落ちたら、落ちた行を一覧に残し『取り消せなかった資格情報があります』と出す」（画面の文言と振る舞い。spec:64-92 に無い）
  - D13:131 の断る順（ログインの印 → 呼び出し元の種類 → JSON か → 回数の制限 → 合言葉）。衛星の資格情報で JSON でない本文を送ったときに 403 と 415 のどちらを返すかが、この順で決まる。spec:179 は各状態を並べるだけで順を言わない
  - D14:138-141 の応答の欄（`pending_total`・`declared`・`origin`・`reassignable`・`field_only`・`fields[].part/path`）。画面と e2e がこの名前に依る。spec:8・:243 は「持たせる」とだけ言い、欄の名前を言わない
  - D10:112-113「承認・見送り・取り消しをしたら読み直す」（帯の件数がすぐ減る）。spec:381-399 に、承認した後に帯の件数が減る Scenario が無い
  - D9:106「選び直しの欄は『衛星と資格情報』の節の後」（置き場所）
  - D3:50 の製品名の一覧 `["YouTube", "検索", "Search", "Google 検索", "Chrome"]`。どの製品が外部 AI に渡らない側に入るかを決める一覧で、spec:76 は「YouTube・Google 検索・Chrome」とだけ書く
- kind: technical
- 提案: それぞれを spec の Requirement の本文か Scenario に移す（D12 の文言・D13 の順・D14 の欄の名前・D10 の読み直し・D3 の一覧）。design には、なぜその形かだけを残す
- 処置: fixed specs/data-sensitivity/spec.md —— D12 の文言（satellite-platform の Requirement と Scenario「取り消せなかった資格情報は一覧に残る」）・D13 の断る順（承認・発行・選び直しの 3 つの口の本文）・D14 の欄の名前（`GET /kinds`・`GET /satellites`）・D10 の読み直し（帯の Requirement と Scenario「設定画面で承認すると、帯の件数がその場で減る」）・D9 の置き場所・D3 の製品名の一覧を spec に移した。design には理由だけを残した

## R7. 新しい 3 つの口（承認・発行・選び直し）が読み出しの記録に残す行の結果が決まっておらず、選び直しの口は記録に残すことが spec に無い
- 成果物: openspec/changes/st38-satellite-kind-approvals/specs/data-sensitivity/spec.md・specs/satellite-platform/spec.md
- 根拠: spec data-sensitivity:183（承認と取り消しを「1 行残す」）・satellite-platform:101（発行を「1 行残す」）。行の結果の値（`ok` / `unauthorized` / `login_throttled` / `forbidden`）と状態の書き方は決めていない。ST59 の同じ形の口は正典 data-sensitivity:220 で決めている。
  選び直しの口（spec:78-82）は、記録に残すことを本文で言っておらず、design D13:132 にだけ口の名前 `source-kind` がある。
  正典の「誰がいつ読んだかを、追記のみの読み出しの記録に残す」（data-sensitivity:210）が残す求めの一覧にも、この 3 つは入っていない（MODIFIED に無い）
- kind: technical
- 提案: 正典の「誰がいつ読んだか…」を MODIFIED に写し、承認・取り消し・見送る・発行・選び直しの求めと、行の結果の値（正典:220 と同じ割り当て）を足す。選び直しの口の Requirement に「成功も失敗も 1 行残し、合言葉を残さない」と Scenario を足す
- 処置: fixed specs/data-sensitivity/spec.md —— 正典「誰がいつ読んだかを、追記のみの読み出しの記録に残す」を MODIFIED に写し、承認・取り消し・見送る・発行・選び直しの求めと、行の結果の割り当て（ST59 と同じ）と口の名前を足した。Scenario「承認・発行・選び直しの求めの行の結果は、返した状態のとおりに残る」と、選び直しの口の記録の本文と Scenario を足した

## R8. 失敗の数えを共有する口の並びが、3 か所で違う
- 成果物: openspec/changes/st38-satellite-kind-approvals/specs/data-sensitivity/spec.md・specs/satellite-platform/spec.md
- 根拠: data-sensitivity:81（選び直し: 「ログインの口と共有」だけ）・:180（承認: ログイン・収集アプリの設定の文字列・合言葉と収集アプリの値を変える口。発行と選び直しが無い）・satellite-platform:100（発行: 上の 4 つ + 承認の口。選び直しが無い）。design D13:131 は「同じ照合（失敗の数えの共有）」で 1 つの数え。
  spec のとおりに作ると、発行の口で回数の制限まで失敗した後も、承認の口は合言葉を照らし続けられる
- kind: technical
- 提案: 3 か所を「画面の合言葉を照らすすべての口（ログイン・…・承認・発行・選び直し）で 1 つの数えを共有する」に揃える。Scenario「発行の口で回数の制限まで失敗した後、同じ窓のうちに承認を求めると 429」を 1 本足す
- 処置: fixed specs/data-sensitivity/spec.md —— 3 か所を「画面の合言葉を照らすすべての口（ログイン・収集アプリの設定の文字列・変える口・承認・発行・選び直し）で 1 つにする」に揃え、Scenario「発行の口で回数の制限まで失敗すると、承認の口と選び直しの口も断る」を足した

## R9. Requirement の本文だけが言い、Scenario が言っていないこと
- 成果物: openspec/changes/st38-satellite-kind-approvals/specs/data-sensitivity/spec.md・specs/satellite-platform/spec.md
- 根拠:
  - data-sensitivity:6「本体の種類の名前を登録した後に変えない」（名前を変える更新が拒まれる Scenario が無い）
  - :81-82 選び直しの 429 と、400 `unknown_kind`（知らない名前・`photo-location`）
  - :179 承認の口の 401（ログインの印が無い）・415（JSON でない）。:181 外した衛星への 409 `removed`
  - :183 取り消しの求めも記録に残る（Scenario :231-234 は承認の求めだけ）
  - :241 見送った種類が、宣言から外されてもう一度宣言されると承認待ちに戻る（:254-258 は承認の行だけを見る）
  - :276 外す・取り消す・見送るは行に時刻と理由を付けるだけ（:297-300 は消せないことだけ）。:278 新しい行が利用者識別子を持つ
  - 見送った種類・取り消した種類を、もう一度承認できるか（本文も言っていない。D4 の状態の決め方では承認できる）
  - satellite-platform:99 発行の口の 415。:70 一覧を閉じるか別の画面へ移ると出さない
  - satellite-platform:216 節の頭に足した括弧書き「承認しても、読み出しと書き込みの口ができるまで渡らない」（Scenario :232-235 は前の文のまま）
- kind: technical
- 提案: 上をそれぞれ Scenario にする（1 本に 1 つ）。もう一度承認できるかは、本文に「見送り・取り消しの後も、宣言されている限り承認できる」と書いて Scenario を置く
- 処置: fixed specs/data-sensitivity/spec.md —— 挙がった項目を Scenario にした（名前を変えない・選び直しの 400・承認の 401 と 415・外した衛星の 409・取り消しと見送るの記録・見送りが外されてもう一度宣言されると戻る・行に時刻と理由と利用者識別子・もう一度承認できる（本文にも書いた）・発行の 415・別の画面へ移ると一覧は出ない・節の頭の文）。選び直しの 429 は R8 の Scenario が確かめる

## R10. 数と文言が具体でなく、真偽が決まらない Scenario がある
- 成果物: openspec/changes/st38-satellite-kind-approvals/specs/data-sensitivity/spec.md
- 根拠:
  - :132-135「`photo`・`video`・`screenshot` の撮影位置の欄が並び」: 欄の名前も数も書いていない。design D6:78「名前は Task 1 が `media.rs` の解析から写す」で、実装がどの欄を載せても（1 つだけでも）緑になる。申し送り docs/handoff/ST38.md:49 は撮影位置を「解析した値の `lat` / `lon`・原文の EXIF の GPS の欄・動画の入れ物の位置・D-02 の原本の EXIF」と 4 つ挙げているが、spec:124 は原本（D-02）を挙げていない（R17）
  - :353-356「居た位置と URL の座標が位置の種類として抜かれることが出る」: 出る文言が無い。また Q2 の答えの中身が Q7 の画面の Requirement に入っていて、Q2 を写し直すと画面の Scenario も直すことになる（R11）
  - :266-270「取り消した種類は承認待ちに戻らない」: WHEN は取り消して一覧を読むだけで、衛星が同じ宣言を送り直す手順が無い。送り直したら承認待ちに戻る作り方でも緑になる（:260-264 の見送りは送り直しを含む）
- kind: technical
- 提案: 撮影位置の欄を `part` と `path` の組で列挙し、行の数を書く（今は Task 1 で決まる名前なら、Task 1 が spec を直すと tasks に書く）。中身を開いたときの文言を「居た位置と URL の座標は『位置』として扱います」のように逐語で決める。:266 の WHEN に「『旅行メモ』が同じ宣言をもう一度送り」を足す
- 処置: fixed specs/data-sensitivity/spec.md —— 欄の表を 32 行の表で列挙し（収集アプリが原文に写すタグ・列を `MediaMetaReader.kt`・`MediaListing.kt`・`MediaRecord.kt` で読み（確かさ 2。premises P9）、`exif.GPS*` の前置きでまとめた。検索・視聴の履歴の座標は URL 以外の欄にも入るので `*#coords` にした（P10））、Scenario は表とちょうど一致することを見る形にした。中身を開いたときの文を逐語で決めた。取り消した種類の Scenario の WHEN に同じ宣言の送り直しを足した

## R11. 答えを 1 つだけ写し直すときに直す場所が、反転条件に挙がっていない（Q7 の反転条件は誤り）
- 成果物: openspec/changes/st38-satellite-kind-approvals/design.md・proposal.md
- 根拠:
  - Q1: D5:73 の反転条件は「24 行にする」だけ。spec では :144・:146 のほか、Scenario :157（8 種類）・:163（ほかの 7 種類）・:168（23 行）・:170-173（後から承認できる。Q1 で「承認する」なら成り立たない）と、docs/handoff/ST27.md の「外部 AI に 8 種類」が変わる
  - Q2: D6:83 は表の行だけ。spec:125・Scenario :137-140・:353-356（画面）と docs/handoff/ST45.md が変わる
  - Q3: D13:134 は口と画面の確認だけ。名前に「合言葉」を含む Scenario が約 20 本ある（:190・:196・:202・:214・:220・:98・:104・:110・:330・:336・:370、satellite-platform:153・:158・:164・:272 など）。名前を変えると試験の印も変わる。「承認だけ」なら satellite-platform の MODIFIED 2 本（発行と設定画面）は正典に戻すことになる
  - Q4: D7 に反転条件が無い（spec satellite-platform の ADDED 1 本と、data-sensitivity の承認待ちの Requirement が丸ごと依る）
  - Q5: 「未分類」は proposal:14 では Q5 の推奨、deep.md の C1 では Q5 と無関係の既定（規則に当たらないものは未分類）として書かれている。Requirement の名前「承認の単位になる種類を登録簿に 17 持ち…」（spec:3）にも数が入っている。D3:55 の反転条件（全部を `search-watch` に）は、未分類の種類が残るのかを言っていない
  - Q7: D9:108 は「画面だけで、行と口は変わらない」と書くが、「見送る」は Q7 の推奨の形の一部で、口（spec:241 の `…/dismiss`）・宣言の行の `dismissed_at`（D4）・衛星向けの契約の状態の値 `dismissed`（satellite-platform:6。版 1 に固まる）・D18（取り消し = 見送り）に入っている
- kind: technical
- 提案: D5・D6・D13・D7（新設）・D9 の反転条件に、変わる Requirement と Scenario の名前を列挙する。D9 の「行と口は変わらない」を「見送るを外す形なら、見送るの口・`dismissed` の状態・D18 も外す（契約が main に入る前に限る）」に直す。未分類が C1 と Q5 のどちらに依るかを 1 つに決めて proposal・deep・design に揃える
- 処置: fixed design.md —— D3・D5・D6・D7（新設）・D9・D13 の反転条件に、変わる Requirement と Scenario を列挙した。D9 の「行と口は変わらない」を、見送るを外すなら口・`dismissed`・D18・D21 も外す形に直した。「未分類」は C1 の既定とし、proposal の書き方を揃えた

## R12. 「見送った種類がいつ承認待ちに戻るか」が、Q7 の推奨の文と spec で違う
- 成果物: openspec/changes/st38-satellite-kind-approvals/specs/data-sensitivity/spec.md・deep.md
- 根拠: deep.md:41（Q7 の推奨の形）「見送るを押した種類は…**次に宣言が増えるまで**承認待ちに出さない」。spec:241「見送った種類は、**宣言から外されてもう一度宣言されるまで**承認待ちに戻らない」。
  deep の文は「衛星の宣言がほかの種類で増えたら、見送った種類も承認待ちに戻る」とも読める。本人は deep の文を見て答える
- kind: conflict
- 提案: spec の読み方（その種類が外されて、もう一度宣言されたときだけ戻る）を deep.md の推奨の形の文と proto に書き、本人が同じ文を見て答えるようにする。逆の読み方なら spec:241 と Scenario :260-264 を直す
- 処置: fixed D21 仮 —— spec の読み方（その種類が外されてもう一度宣言されたときだけ戻る）を採り、Q7 の推奨の形の文を `deep-questions.json` の draft・deep.md・proto.html で同じに直した。D21 に反転条件を書いた

## R13. Task の順が依存の順になっていない
- 成果物: openspec/changes/st38-satellite-kind-approvals/tasks.md
- 根拠: Task 1（tasks.md:37-38）の試験「種類の表示名を変えても、宣言と承認は同じ種類を指したまま」は宣言と承認（Task 4・5）が要る。「移行の後、2 つの AI の承認は最初の表のとおり」「取り消した最初の承認は…」は「衛星の一覧を読む」（spec:156・:162）で、一覧に承認を足すのは Task 5（tasks.md:70）。Task 1 の検証（`st38_registry_` が 10 本以上で緑）は Task 5 より前には通らない。
  Task 6（発行に合言葉）は、資格情報を発行して使う Task 4・5 の試験より後にある。Task 4・5 の試験は合言葉なしの発行で書かれ、Task 6 でもう一度直すことになる
- kind: technical
- 提案: Task 1 の該当 3 本を Task 5 へ移すか、Task 1 の試験は DB を直に読む形に限ると書く。Task 6 を Task 4 の前へ移す
- 処置: fixed tasks.md —— 承認と衛星の一覧を使う 3 本を Task 6・7 へ移し、発行の合言葉を Task 4（宣言・承認より前）に移した。承認を Task 6（口と状態）と Task 7（宣言の増減・外す・行）に分けた

## R14. 発行に合言葉が要るようになると、Task 6 の直す範囲の外にある縦串と録画が落ちる
- 成果物: openspec/changes/st38-satellite-kind-approvals/tasks.md
- 根拠: tools/smoke.d/202610241500_st29-satellite-credentials.sh:27（`-d '{"label":"縦串"}'` で発行。合言葉が無い）・tools/recording/st29/st29-satellites.rec.ts:65（`{ label }` で発行）。
  Task 6（tasks.md:80）が直すのは `crates/server/src/*_tests.rs` と `testdb.rs` だけ。web/e2e/settings-satellites.spec.ts:61 は Task 8（tasks.md:101）が直す。Task 10（tasks.md:114-117）は `tools/smoke.sh` を走らせないので、落ちたまま完了できる
- kind: technical
- 提案: Task 6 に縦串の台本と録画の台本を直すことを足し、検証に `scripts/quiet-run smoke -- tools/smoke.sh` rc=0 を足す
- 処置: fixed 4.1 —— Task 4 に縦串の台本と録画の台本の発行に合言葉を付けることを書き、検証に `scripts/quiet-run smoke -- tools/smoke.sh` を足した（Task 11 にも足した）

## R15. e2e の本数の下限が、試験の題に「Scenario」があるときだけ数えられる
- 成果物: openspec/changes/st38-satellite-kind-approvals/tasks.md
- 根拠: tasks.md:103・:110（`npx playwright test st38-approvals --list | grep -c "Scenario"` が 13 / 16 以上）。`--list` が出すのは試験の題で、`// Scenario:` の印（コメント）は出ない。題の規約はこのファイルに無い（既存の web/e2e/settings-satellites.spec.ts:110 は題を「Scenario 9.2: …」としている）
- kind: technical
- 提案: Global Constraints に「e2e の試験の題は `Scenario <Task 番号>: ` で始める」と書くか、下限の数え方を `grep -c "// Scenario:" web/e2e/st38-approvals.spec.ts` に替える
- 処置: fixed tasks.md —— Global Constraints に「e2e の本数は `// Scenario:` の印で数える」を書き、Task 9・10 の下限を `grep -c "// Scenario:" web/e2e/st38-approvals.spec.ts` に替えた

## R16. 要件に写すもの（proposal の record の節）に、FR-88 の「検索・視聴の履歴」の行の中身の直しが無い
- 成果物: openspec/changes/st38-satellite-kind-approvals/proposal.md
- 根拠: docs/requirements.md の FR-88 の表で「検索・視聴の履歴」の行は「（YouTube の検索と視聴・**マイアクティビティ**・Takeout の Chrome の履歴）」で、マイアクティビティの全体を含む。Q5 の推奨（spec:76）ではマイアクティビティのうち YouTube・Google 検索・Chrome だけがここに入り、ほかは未分類。
  proposal:65 は FR-88 に「『未分類』の行を足す（Q5）」とだけ書き、この行の括弧の中身を直すとは書いていない。答えの後に要件と spec が食い違って残る
- kind: technical
- 提案: proposal:65 に「検索・視聴の履歴の行の『マイアクティビティ』を『マイアクティビティの YouTube・Google 検索・Chrome』に直す（Q5）」を足す
- 処置: fixed proposal.md —— record の段に「検索・視聴の履歴の行の括弧の『マイアクティビティ』を『マイアクティビティの YouTube・Google 検索・Chrome』に直す（Q5）」を足した

## R17. 撮影位置のうち原本（D-02）の EXIF を欄の表にも ST45 への申し送りにも入れていない
- 成果物: openspec/changes/st38-satellite-kind-approvals/specs/data-sensitivity/spec.md・docs/handoff/ST45.md
- 根拠: docs/handoff/ST38.md:49（st09 R21: 撮影位置は「解析した値の `lat` / `lon`・原文の EXIF の GPS の欄・動画の入れ物の位置・**D-02 の原本の EXIF**」）。spec:124 は「解析した値の緯度・経度と、原文の位置の欄」だけ。docs/handoff/ST45.md の ST38 の節も、原本のファイルに触れていない。
  ST45 が写真の原本を渡す口を作ると、写真の位置を承認していない衛星に、ファイルの中の EXIF の位置が渡る
- kind: technical
- 提案: spec:124 か ST45 への申し送りに「原本のファイルを渡すときは、写真の位置を承認していない衛星には EXIF の位置を落として渡すか、原本を渡さない」を足す。この Story で欄の表に書けない（ファイルの中の場所）なら、申し送りにだけ書く
- 処置: fixed specs/data-sensitivity/spec.md —— 原本のファイルの EXIF は記録の欄でないので欄の表に載せないと spec に書き、原本を渡すときの扱いを docs/handoff/ST45.md の ST38 の節に足した

## R18. 新しく書いた文に、一般的な技術用語を言い換えた語が多い（低）
- 成果物: openspec/changes/st38-satellite-kind-approvals/specs/data-sensitivity/spec.md・specs/satellite-platform/spec.md・design.md
- 根拠: `python3 scripts/wording.py …` が 155 件。新しい文で目立つのは「画面の合言葉」（= Web のパスワード）・「…の口」（= API / エンドポイント）・「応答の見出し」（= HTTP ヘッダー。data-sensitivity:183・satellite-platform:101）・「道」（= URL パス）・「小さい版」（= マイナーバージョン）・「壊す変更」（= 破壊的変更）。
  deep.md の問い（:17・:30-32）は「パスワード」と書き、spec と design は「合言葉」と書いていて、本人が問いと spec を突き合わせるときに同じものだと読み取る手間がかかる。
  `.harness2/skills/story-upstream/SKILL.md:23-25`（一般的な技術用語はそのまま使う。言い換えは仕様の正確さを下げる）。正典の Requirement の名前を逐語で引いた箇所と、MODIFIED で正典から写した行は除く
- kind: technical
- 提案: ADDED の本文・Scenario と design の新しい文で、「パスワード」「API」「エンドポイント」「HTTP ヘッダー」「URL パス」「マイナーバージョン」「破壊的変更」を使う。正典の語との揃え方は、正典の名前を引く箇所だけ今のまま残す
- 処置: fixed specs/data-sensitivity/spec.md —— 新しく書いた文（ADDED の本文と Scenario・MODIFIED に足した Scenario・design・tasks・proposal）の「合言葉」を「パスワード」に（Scenario の名前 18 本も。tasks の名指しも同じに直した）、「応答の見出し」を「HTTP ヘッダー」、「小さい版」を「マイナーバージョン」、「壊す変更」を「破壊的変更」に直した。変えていないもの: 正典から写した文と Requirement の名前の引用（正典の語のまま）・画面に実際に出る文字列「合言葉が違います」（`web/src/messages.ts:162`）・「API の合言葉」（収集アプリの資格情報を指す正典の語）・「口」（正典と MODIFIED の写しがこの語で書かれ、置き換える範囲が広い）。proposal の頭に語の対応を書いた

## R19. ST39 へ移した 2 つの節が docs/handoff/ST38.md に移した印なしで残っている（低）
- 成果物: docs/handoff/ST38.md
- 根拠: docs/handoff/ST39.md の追加の節（「ST38 への申し送り `docs/handoff/ST38.md` の 2 つの節を、ST39 に移す」）。docs/handoff/ST38.md:26（st33 C8）・:63（st29 R1）の節は元のまま残っていて、移したことが書かれていない。ST38 の次の段（record の段・下流）がこの 2 節を自分の宿題として拾い直せる
- kind: technical
- 提案: docs/handoff/ST38.md の 2 つの節の頭に「→ ST39 へ移した（ST38 の深掘りの C10。docs/handoff/ST39.md）」を 1 行足す
- 処置: fixed proposal.md —— docs/handoff/ST38.md の 2 つの節（st33 C8・st29 R1）の頭に「→ ST39 へ移した（C10）」を足した（change の中の指す先として、申し送りの一覧を持つ proposal の Impact を指す）

---

## 観点ごとの確かめた範囲

- 観点 1（deep の決定が正典に写っているか）: Q1〜Q7 の推奨と C1〜C11 を 1 件ずつ spec の Scenario・design の D と突き合わせた。Q1 → spec:144-173・D5。Q2 → spec:121-140・D6・ST45 への申し送り。Q3 → spec:179-234・satellite-platform MODIFIED・D13。Q4 → satellite-platform ADDED 1・D7。Q5 → spec:74-119・D3・D19。Q6 → satellite-platform ADDED 2・D12。Q7 → spec:308-399・D9・D10。C1〜C11 は deep.md の表の「効くところ」にすべて当たりがある。
  外れているのは R3（Q2 が選び直しで破れる）・R4（AI の状態）・R12（Q7 の文）。答えごとに直す場所がまとまっているかは R11。数値（8・15・23・17・27・24 px・44 px・360 px・400 日）は Scenario にある
- 観点 2: R4・R8・R9・R10
- 観点 3: R6・R7。spec に関数名・crate 名は無い（論理ソースの名前・原文の欄の名前・API のパスはデータと契約の形なので指摘しない）。proposal の Capabilities と `specs/` のディレクトリは一致し、INDEX.md:107・:111 の capability の表にも ST38 がある。前倒しは無い
- 観点 4: tasks のコマンドの実在を確かめた（`tools/check-openapi.sh`・`check-satellite-contract.sh`（`--self-test` あり）・`check-migrations.sh`・`check-log-private.sh`・`check-secrets.sh`・`check-immutable.sh`・`scripts/quiet-run`・`web/e2e/settings-satellites.spec.ts`・`st59-change-secrets.spec.ts`、crate 名 `ashiato-server`、`npm run lint`。既存の絞り込みの本数は `archive_` 249・`satellite_` 49・`st42_` 36・`export_` 198・`satellite_routes` 2）。
  st38_ の 7 つの絞り込みは、どれも `-- --list` の下限つき。人間の確認待ち 11.1 は realdata の物理を名指している。指摘は R13・R14・R15、版の固定値は R2
- 観点 5: check_chain の観点 8（再生成との一致）は通る。Story の完了の判定の 1 項め（「登録の時に宣言させる」）と Q4 の推奨のずれは、proposal.md:64 が record の段で直すものとして挙げている（指摘にしない）。satisfies（FR-62・FR-88・FR-97・FR-102・PERM-9・PERM-11・PERM-12）の外の要件を満たそうとしている箇所は無い（PERM-3〜6・FR-29・FR-25 は導出元として引くだけ）。PERM-5（人物は最初はどの衛星にも承認しない）は「最初は」の定めで、後から承認できる spec と食い違わない。抜けは R16
- 観点 6: 該当なし（`spec --draft` で、`--answers` ではない）
- 観点 7: 該当なし（`spec_overlap.py candidates` が 0 件）
- 観点 8: R18

---

# 追記: spec --answers Q7 --iwakan の段（2026-12-03）

対象: `git diff HEAD -- openspec/changes/st38-satellite-kind-approvals docs/briefs/ST38-pr.md`（Q7 の答えの突き合わせと、合意の違和感の直し「衛星の小節を見出しで畳む」）。`baf7ee723..HEAD` の commit は deep.md・agreement.json・deep-answers-1.txt の記録だけで、specs・design・tasks の変更はこの差分にだけある。

| コマンド | 結果 |
|---|---|
| `openspec validate st38-satellite-kind-approvals --strict` | valid |
| `python3 scripts/check_chain.py .` | chain: OK（warn 1 件は FR-109 で ST38 と無関係） |
| `python3 scripts/check_scenarios.py . st38-satellite-kind-approvals` | FAIL: 担保なし 88 件（上流の段なので想定どおり。88 本はすべて tasks.md が名指ししている） |
| `python3 scripts/review_triage.py . st38-satellite-kind-approvals` | triage: OK |
| `python3 scripts/spec_overlap.py candidates . st38-satellite-kind-approvals` | `[]` |
| `python3 scripts/wording.py …` | 足した行（spec:243-245・:253・:305-324、design:201-211）に当たり 0 件 |

確かめて問題が無かったもの:
- ST29 が印を持つ「設定画面に「衛星と資格情報」の節がある」の 8 本は、名前も本文も正典（openspec/specs/satellite-platform/spec.md:324-362）と一字一句同じ。足したのは SHALL 3 行（spec:243-245）・★ 1 行（:253）・Scenario 4 本（:305-324）だけ
- tasks の件数: ST38 が印を置く Scenario は 88 本（data-sensitivity ADDED 64・MODIFIED 1、satellite-platform ADDED 13・MODIFIED 10）で、全部 tasks.md が名指ししている。Task 9 の e2e の名指しは 19 本で `-ge 19`、Task 10 の 5 本を足して `-ge 24` と合う。MODIFIED のそのまま写した 55 本も変わらない
- 24 px の下限: 見出しのボタンは「節の操作の対象」に入り、既存の `衛星と資格情報の節は触れる大きさと幅の下限を守る` が測る（web/e2e/settings-satellites.spec.ts:275 は節の中の button・input・a を全部測る）。既存の e2e は小節を `data-testid` で引くので、見出しがボタンになっても印の付いた試験は壊れない
- 承認待ちの帯から節へ移ったとき: 畳んだ小節の見出しにも「承認待ち N」が出る（spec:243・Scenario :310）ので、data-sensitivity の帯の Scenario と矛盾しない
- 承認の確認: data-sensitivity の承認の SHALL（specs/data-sensitivity/spec.md:430 の確認を開き正しいパスワードのときだけ承認・違えば切り替えを戻す、:431 の取り消しは確認なし）と satellite-platform の spec:245「承認の確認を捨てず、開き直すと畳む前のまま出す」は、畳んで開いたあとに同じ確認が続くだけで、承認する条件も取り消しの形も変えない。矛盾は無い
- D22 の反転条件は 2 方向（覚える・最初から畳む）とも書かれ、変わる Requirement と Scenario も名指している（design:210-211）。provisional.jsonl にも載っている

## R20. 畳む Scenario 2 本が、最初から登録されている 2 つの衛星の資格情報の行を当てにしているが、その行は無い
- 成果物: openspec/changes/st38-satellite-kind-approvals/specs/satellite-platform/spec.md
- 根拠: spec:321-324 `畳んだ小節は、設定画面を開き直すと開いている` の THEN は「外部 AI」と「ローカル AI」の「資格情報の行と「資格情報を発行」が見える」。spec:305-308 の THEN も「「外部 AI」の資格情報の行…が見えず」。どちらにも GIVEN が無い。正典 openspec/specs/satellite-platform/spec.md:15「最初から登録しておく 2 つの衛星に、移行で資格情報を入れない」により、何も積まない状態では行が 0 本で、:324 の THEN は偽、:308 の「見えず」は何もしなくても真になる
- kind: technical
- 提案: 両 Scenario に GIVEN（例:「外部 AI」と「ローカル AI」に資格情報を 1 本ずつ発行してある）を足すか、THEN から「資格情報の行」を外して「資格情報を発行」と承認の切り替えで見る
- 処置: fixed specs/satellite-platform/spec.md —— 畳む Scenario 2 本の相手を、資格情報「携帯」を持つ「読書ログ」に替え、GIVEN を足した（最初から登録されている 2 つは「資格情報を発行」で見る）


## R21. `衛星の小節は見出しを押すと畳め、もう一度押すと開く` が 3 つの主張を束ね、「元のとおり」が測れない
- 成果物: openspec/changes/st38-satellite-kind-approvals/specs/satellite-platform/spec.md
- 根拠: spec:305-308。THEN に「1 回目の後は中身が見えない」「ほかの衛星の小節は開いたまま」「2 回目の後は小節の中身が元のとおり見える」の 3 つが入っている。「元のとおり」は何を見れば真かが書かれていない（何が見えれば開いたとするか）
- kind: technical
- 提案: 「元のとおり」を「「資格情報を発行」と承認の切り替えが見える」のように見るものを名指す。「ほかの小節は開いたまま」は別の Scenario に分けるか、残すなら見るもの（「ローカル AI」の「資格情報を発行」が見える）を書く
- 処置: fixed specs/satellite-platform/spec.md —— 「元のとおり」を「携帯」の行・「資格情報を発行」・「外す」がまた見える、ほかの小節は「外部 AI」の「資格情報を発行」が見えたまま、と見るものを名指した


## R22. 畳む SHALL のうち、Scenario が言っていないことがある（Space・支援技術への開閉の伝達・確認と入力途中の欄の保持・頁を移って戻ったとき）
- 成果物: openspec/changes/st38-satellite-kind-approvals/specs/satellite-platform/spec.md・design.md
- 根拠: spec:243 は「Enter と Space でも」「開いているか畳んでいるかを支援技術に伝える」と言うが、Scenario は :313 の Enter だけで、Space と開閉の伝え方（design:203 の `aria-expanded`）を見るものが無い。spec:245 は「発行の欄・発行した値・外すの確認・承認の確認を捨てず」と言うが、Scenario は :316-319 の発行した値だけ。spec:244 は「設定画面を開いたときは」と言うが、Scenario は :323 の読み込み直しだけで、画面の中で別の頁へ移って戻ったとき（状態を画面の枠に持たせると、読み込み直しは通っても残る）を見ない。
  あわせて design:206「畳めるのは衛星ごとの小節だけ。節の頭の文・外した衛星の並び・マイアクティビティの製品の欄は畳まない」は観測できる振る舞いだが specs に無い（観点 3）
- kind: technical
- 提案: 足すなら 2 本程度に絞る: (a) 見出しに Space を押すと畳まれ、ボタンの開閉の状態が「畳んでいる」になる、(b) 承認の確認（パスワードを入れかけ）を開いたまま畳んで開くと、確認と入力が残っている。頁を移って戻るのは :321 の WHEN に「日の画面へ移って設定へ戻る」を足すか別の Scenario にする。design:206 の「畳むのは小節だけ」は spec:243 の SHALL に 1 句足す。Scenario を足すなら、tasks.md の 88 本・Task 9 の `-ge 19`・Task 10 の `-ge 24`・Task 9 の名指し、docs/briefs/ST38-pr.md の 88 本、design D22 と deep.md の「Scenario 4 本」の列挙も合わせる
- 処置: fixed specs/satellite-platform/spec.md —— Scenario `承認の確認を開いたまま Space で畳んでも、もう一度開くと確認は残っている`（Space・`aria-expanded`・入れかけた確認の保持）を足し、読み込み直しの Scenario を `畳んだ小節は、設定画面を読み込み直しても、ほかの頁から戻っても開いている` にして頁を移って戻る場合を入れた。「畳めるのは小節だけ」を SHALL に足した。件数（89 本・-ge 20・-ge 25）・Task 9 の名指し・D22・deep.md・PR 本文を合わせた


## R23. 「開き直す」が、同じ Requirement の中で「画面を開き直す」と「小節を開く」の 2 つの意味で使われている（低）
- 成果物: openspec/changes/st38-satellite-kind-approvals/specs/satellite-platform/spec.md
- 根拠: ST29 の spec:262-263 は「画面を開き直す」「開き直しても値はどこにも出ず」、足した :321 の名前も「設定画面を開き直すと」で、どちらも画面のこと。一方 :316 の名前「発行した値を開いたまま畳んでも、開き直すと値は残っている」と :245・:319 の「開き直す」は小節を開くこと。:316 の名前だけを読むと、ST29 の「開き直しても値はどこにも出ず」と逆のことを言っているように読める
- kind: technical
- 提案: 小節のほうを「見出しを押して開くと」「開くと」に言い換える（:316 の名前・:245・:319）。名前を変えるなら tasks.md の Task 9 の名指しも合わせる
- 処置: fixed specs/satellite-platform/spec.md —— 小節を開く側を「もう一度開くと」に言い換えた（SHALL と Scenario の名前・THEN）。「開き直す」は画面のほう（ST29）だけに残る。tasks の名指しも合わせた
