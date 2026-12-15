# 整合の確認 2026-12-09（旧要件の凍結・数字の区分・既知の矛盾・成功の基準）

- 基準: `e9265b12b71a418ec8cf9a497fd7cc8c934b96c8`..`32a79166cafdeb088e657eb273f9f2992046dee5`

機械の入力（基準の commit で走らせた写し）:

- `req_impact.py . --base e9265b12b…`: 改訂した要件 3 件・扉 0 項。NFR-8（`docs/stories/INDEX.md` 347・375）、NFR-9（`docs/brief.md` 72・`docs/handoff/ST31.md` 8・10・12・24・40・49・`docs/production-prep.md` 73・`docs/stories/INDEX.md` 55・`docs/stories/stories.json` 755・`openspec/specs/device-collection/spec.md` 1723）、NFR-11（`docs/brief.md` 73・`docs/stories/INDEX.md` 347・376）。§1.1 と冒頭の 3 節は ID を持たないので一覧に出ない
- `check_chain.py .`: FAIL 1 件「整合の確認の後に要件が変わった（この監査を名指ししない改訂）: NFR-11, NFR-8, NFR-9」（この監査で鮮度が閉じる）。warn 1 件は FR-109 の SHALL 2 つ（改訂と無関係）。warn 10（判断より新しい訂正）は 0 件 —— 理由は K2

## C1. NFR-9 を目安と読む処置が、ST31 の完了の判定と申し送りの「月 100 円の上限」、および 2026-12-06 の本人の選択を受けていない
- 重大度: 中
- 文書: docs/stories/stories.json:768
- 要件: NFR-9
- 根拠: requirements.md:51「NFR-9 | 「月 100 円の上限は変えない」と、ブリーフの「目安」（2026-12-05 本人） | 項目に印。目安として読む」・requirements.md:1495「月 100 円前後は目安…越えそうなら本人に知らせて本人が判断する」。一方 stories.json:768 ST31 の done「月あたりの費用が 100 円以内に収まっている」（judged 2026-10-17）、docs/handoff/ST31.md:10「完了の判定「月 100 円以内」に収まる保管の形を決める（上限は変えない。NFR-9 の★ 2026-10-17）」、docs/handoff/ST31.md:50「月 100 円の上限の中で台帳を拠点外に載せるかを決め直す（ST45 の深掘り Q5 で本人が決めた…）」。後者は `openspec/changes/archive/2026-12-08-st45-satellite-read-gate/deep.md` Q5 で本人が 2026-12-06（`deep-answers-3.txt`・`-4.txt`）に選んだ推奨の文面で、ブリーフの目安（2026-12-05）より日付が新しい。冒頭の優先 2「本人の決定は、日付の新しいものが勝つ」をそのまま当てると、処置「目安として読む」が逆になる。既知の矛盾の表はこの 12-06 の選択を挙げていない。ST31 は upstream の枝 `docs/st31-upstream`（未 merge）で走っている（C10）
- 直すところ: その文書（stories.json の ST31 の done・docs/handoff/ST31.md の 10・50 行）。12-06 の「上限の中で」が上限の意味の決定か推奨の文面の写しかを本人に確かめるなら requirements の既知の矛盾の表にも
- 機械: できない（ST31 の judged 2026-10-17 より新しい NFR-9 の改訂は印が ★ でないので `reqparse.stale_judgments` が見ない。K2）
- 行き先: ask

## C2. §1.1 の本人の成功の定義を、本人が確認していない案の「成功の基準」に置き換えた
- 重大度: 中
- 文書: docs/requirements.md:62
- 要件: —（§1.1）・NFR-13・NFR-14・NFR-24
- 根拠: requirements.md:62「→ 製品ブリーフ…の「成功の基準」（2026-12-09）に置き換え。以下の本人の逐語と成功の定義は経緯として残す」・requirements.md:50「§1.1 に置き換えの印。本人の逐語は経緯として残す」・requirements.md:43「成功の判定 | ブリーフの「成功の基準」の測り方」。一方 brief.md:14「## 成功の基準（2026-12-09 案。本人の確認後に日付を確定）」。§1.1 の成功の定義は「本人の言葉そのまま」（requirements.md:80）。冒頭の優先 2・4（本人の決定は新しいものが勝つ／AI が置いたものは最も弱い）に照らすと、確認前の案が本人の決定を経緯へ下げている
- 直すところ: requirements（§1.1 の印と既知の矛盾の行を「案の確認後に置き換え」にするか、本人の確認を先に取る）／その文書（brief.md の日付の確定）
- 機械: できない
- 行き先: requirements

## C3. ブリーフの成功条件 1 の言い換え「主なソースごとに、取れた日」が NFR-13 と正典の数え方と違う
- 重大度: 中
- 文書: docs/brief.md:21
- 要件: NFR-13
- 根拠: brief.md:21「判定は NFR-13: 主なソースごとに、取れた日が分母の 95 % 以上」。requirements.md:1521-1526「Must のソース（位置・アプリ利用・写真・ウィンドウ・ブラウザ履歴）を主語で 2 つに仕分け…利用が主語…取得できる状態の生存信号（FR-78）があった日」、正典 openspec/specs/collection-coverage/spec.md:660-663「Must の 5 ソース…利用が主語（アプリ利用・写真・ウィンドウ・ブラウザ履歴）は取得できる状態の生存信号があった日」。「取れた日」は記録が取れた日と読め、ST02 の深掘りで 4 回訂正して外した読み（撮らなかった日・PC を開かない日が未達に積もる）に戻る。ブリーフ自身が「判定の方法ごと引き継ぐ」（brief.md:16）と書き、優先 1 でブリーフが最上位なので、言い換えが判定式より強く読まれうる
- 直すところ: その文書（brief.md:21 を「Must の 5 ソースすべてが、主語ごとの達成日で分母の 95 % 以上。数え方は NFR-13・正典 collection-coverage」に）
- 機械: できない
- 行き先: docs

## C4. ブリーフが成功条件 2 を衛星だけに置き、NFR-14 の (a)（データ種の機械判定）と本体側の切り分けを落とした
- 重大度: 中
- 文書: docs/brief.md:25
- 要件: NFR-14・FR-59
- 根拠: brief.md:25-26「衛星（AI を含む）: …AI に聞いて満足のいく答えが返る（十分な文脈を渡せている）ことは、その 1 つ（旧成功条件 2。判定は NFR-14: 固定した 10 問を 6 か月ごとに本人が採点）」。requirements.md:1607-1610「(a) 各問が必要とするデータ種が揃っているかを機械的に判定し、(b) …本人が 5 段階で採点する。(a) が不足なら収集の問題、(a) が足りて (b) が低いなら渡し方（A-01）の問題と切り分ける」。A-01 は「自宅 PC（S-01 内）」（requirements.md:105）で本体の部品、(a) は収集（本体）の判定。ST27 の done（stories.json:653）「固定した 10 問を投げて、必要なデータ種が揃っているかが機械的に判定できる」も本体の Story。ブリーフの「どこで見るか」の衛星の行（brief.md:36）も「10 問の採点」だけで (a) が無い。成功の基準の本体 1〜4 のどれにも「十分な文脈を渡せる」（成功条件 2 の括弧）が無い
- 直すところ: その文書（brief.md の成功の基準。NFR-14 の (a) と A-01 の渡し方を本体の側に残すか、衛星に置く理由を書く）
- 機械: できない
- 行き先: docs

## C5. NFR-8 を止める根拠に挙げた「AI の利用料を数えないブリーフの方針（2026-12-06）」がブリーフに無い
- 重大度: 中
- 文書: docs/requirements.md:1493
- 要件: NFR-8
- 根拠: requirements.md:1493「→ 本人に確認中（2026-12-09）。AI の利用料を数えないブリーフの方針（2026-12-06）との関係が決まるまで、守るべき要求としては使わない」・requirements.md:53 同旨。brief.md の 2026-12-06 の記述は brief.md:64「本人が開発に使う時間は週 15 時間前後（目安）。AI の稼働時間は数えないが、AI の利用枠を使い切って開発が止まることは避ける（2026-12-06 本人）」だけで、費用（利用料）を数えないとは書いていない（`grep -rn 利用料 docs` は requirements.md の 2 行だけ）。また「置き換えの印の無い項目は引き続き有効」（requirements.md:18）・優先 2（本人の決定は新しい本人の決定でだけ負ける）に対し、本人の決定の無いまま本人の制約を「守るべき要求としては使わない」にしている
- 直すところ: requirements（NFR-8 の印と既知の矛盾の行の根拠を、実在する出所に直すか、確認が済むまで有効のまま読む）
- 機械: できない
- 行き先: requirements

## C6. 「§1〜§2 はブリーフに置き換わった」と「印の無い項目は引き続き有効」がぶつかる（印は §1.1 だけ）
- 重大度: 中
- 文書: docs/requirements.md:24
- 要件: —（§1.2〜§2）
- 根拠: requirements.md:24「この文書の §1〜§2 はブリーフに置き換わった」・brief.md:4「旧要件の §1〜§2 はこの文書に置き換わる」。一方 requirements.md:18「置き換えの印の無い項目は、引き続き有効な約束として読む」で、印は §1.1（requirements.md:62）だけ。§1.3 の記号と呼び名の表・§1.4 の設計思想（「列は day one で決める」「衛星のために本体の表を足さない」）・§2（利用者は D-01 ごとに 1 名、PERM-1）はブリーフに無い。§1.3 の表は機械の入力でもある（harness2 `scripts/reqparse.py:91-92` `names()`「§1.3 の表の「記号」と「呼び名」の列」）。既知の矛盾の表（requirements.md:54）自身も §1.3 を生きた項目として扱っている
- 直すところ: requirements（置き換えたのは §1.1 と §2 の何か、を名指しする。§1.3・§1.4 は有効と書く）／その文書（brief.md:4）
- 機械: 安く捕まえられる（`reqparse.names()` が空でないのに「§1〜§2 置き換え」と書く文を見る検査は作れるが、意味の判定はできない）
- 行き先: requirements

## C7. 既知の矛盾の「タイムライン」の処置が、本人が本体に残すと決めた 1 日の画面（FR-56・ST25）を受けていない
- 重大度: 中
- 文書: docs/requirements.md:54
- 要件: FR-56・FR-58
- 根拠: requirements.md:54「§1.3 の画面（V-01）の「タイムライン」 | …「眺める・分析する画面の作り込みは衛星」（2026-12-05） | 本体の画面は基本の操作と管理まで。触るときに正典で確かめる（語で探すは 2026-12-02 に本人が本体に置くと決めた。FR-58）」。requirements.md:1847（引き渡し RUN-20261117-ashiato-satellite-lookback の作らないもの。Gate I 承認済み・本人の判断 2026-12-02）「本体の 1 日の画面（ST25）を消す・置き換えること」。FR-56（requirements.md:875）は印が無く有効。ブリーフは「作り込み」を衛星へ、本体の基本の操作性は下げない（brief.md:49-50）で、1 日の画面を本体から外すとは言っていない。処置「基本の操作と管理まで」はブリーフより強く、FR-56 と 12-02 の決定を名指ししない
- 直すところ: requirements（処置に FR-56・ST25 の 1 日の画面は本体に残る〈2026-12-02〉を足す）
- 機械: できない
- 行き先: requirements

## C8. 冒頭の優先の 5 番目がブリーフの規則と違う（「同じ。正本はブリーフ」と書きながら）
- 重大度: 中
- 文書: docs/requirements.md:28
- 要件: —
- 根拠: requirements.md:22「製品ブリーフ…の「ぶつかったとき」と同じ。正本はブリーフ」・requirements.md:28「食い違いを見つけたら置き換えの印で正す」。brief.md:88「判別できない矛盾は AI が勝手に決めない。影響が大きければ本人に聞き、小さければ新しい側に寄せて change の記録に残す」。requirements.md:15 は印を置くのを「change が項目を変えたら」に限っている。5 番目は、change の外で・本人に聞かずに印を置く読みを許す。ブリーフの「判別できない矛盾は本人に聞く」が要件の側に写っていない
- 直すところ: requirements（5 番目をブリーフの 2 行に揃える）
- 機械: できない
- 行き先: requirements

## C9. 数字の区分の分類が NFR の本文・出所と合わない所がある
- 重大度: 低
- 文書: docs/requirements.md:39
- 要件: NFR-3・NFR-17・NFR-21・NFR-9・NFR-11・NFR-1・NFR-2・NFR-4・NFR-10
- 根拠: (1) requirements.md:39「本人が採った基準 | 外部の基準（WCAG 2.2 など）を本人が選んだもの | … | NFR-17〜NFR-23」だが、NFR-17（requirements.md:1653-1654「出所: 本人の一次発話 RT01」）と NFR-21（requirements.md:1682-1684「出所: 本人の逐語…この要件は数値を持たない」）は外部の基準でない。NFR-19・NFR-22・NFR-23 は本人が選んだ記述が本文に無い（本人の選択の記述は NFR-18 の AA・NFR-20 だけ）。(2) NFR-3（requirements.md:1467）がどの区分にも無い。(3) requirements.md:38「本人の制約 | 本人しか変えられない」に NFR-9・NFR-11 が入らず「本人の目標・目安」にあるが、brief.md:60「## 制約（本人しか変えられない）」は運用費と開発時間をそこに置く。(4) requirements.md:32-34 は FR の数字にだけ「出所の書かれていない数字は…AI の既定として扱う」を当て、本文に出所の無い NFR-1・NFR-2・NFR-4・NFR-10 を「本人の目標・目安」としている（出所は未確認の節）。(5) NFR-11 の印（requirements.md:1503）は「AI の稼働時間は数えない」を 2026-12-05 としているが、brief.md:64 では 2026-12-06
- 直すところ: requirements（表の区分と項目）
- 機械: 安く捕まえられる（区分の表の項目の集合が NFR-1〜NFR-26 を覆うかは、表を読む数行の検査で見られる。中身の正しさはできない）
- 行き先: requirements

## C10. 走っている Story の枝 2 本が、凍結した要件へ ★ と本文の書き換えを持っている（印のみ）
- 重大度: 中
- 文書: docs/requirements.md:14
- 要件: NFR-9・FR-68・FR-69・FR-70・FR-109・FR-136・FR-137
- 根拠: requirements.md:14「この文書に新しい FR・NFR・★ の追記をしない」・requirements.md:16「本文は書き換えない」・requirements.md:19「★ の注記（2026-12-09 より前）は…残す」。未 merge の枝 `docs/st31-upstream`（b85477c39、2026-12-05）は requirements.md に ★ 2026-11-30 を 17 行足し FR-69 の本文を書き換える（ST31 の深掘り Q1・Q2・Q4・Q5・Q7・Q9・Q14。NFR-9 には「越えても送り続け、そのときに上限を見直す」「2026-10-17 の「端末が数えた量で費用を試算し直してから決める」は…当てない」）。`docs/st64-upstream`（2026-12-05）は FR-137 の本文を書き換え ★ 2026-12-05 を足す。凍結の節は、凍結の前の日付の本人の決定が走っている枝から入るときの扱いを書いていない。NFR-9 の既知の矛盾の行（requirements.md:51）は ST31 の 2026-11-30 の本人の決定を挙げていない。失われるもの: 無い（本人の答えは各枝の deep.md に残る）。ほかに CH35（`openspec/changes/ch35-surface-undelivered-records`。brief.md:32 が見る場所に挙げる）と CH21（`ch21-trial-use-before-verify`。AGENTS.md:25 の /tsukau の差し込み口を作る）が走っている
- 直すところ: requirements（凍結の前に本人が決めて走っている枝にある ★・本文の書き換えの受け方を 1 行足す）
- 機械: 安く捕まえられる（凍結の印がある repo で、未 merge の `docs/st*-upstream` 枝の requirements.md の差に `★` や本文の書き換えがあれば並べる。`git diff $(git merge-base) <枝> -- docs/requirements.md`）
- 行き先: requirements

## C11. 印の無い言い直しが旧い読み（上限・制約）のまま残る
- 重大度: 低
- 文書: docs/requirements.md:1740
- 要件: NFR-8・NFR-9・NFR-11
- 根拠: requirements.md:1740（§5 技術的制約）「週 15 時間・開発費 月 2,000 円・運用コスト 月 100 円以内（NFR-8 / NFR-9 / NFR-11）」・requirements.md:140（§2）「個人開発。週 15 時間（NFR-11）」・docs/stories/INDEX.md:347-348「NFR-8（開発費 月 2,000 円以内）と NFR-11（…週 15 時間）の 2 件。これは…プロジェクトの制約」・INDEX.md:375-376。改訂は NFR-8 を「本人に確認中」、NFR-11 を「目安」とした（requirements.md:1493・1503）が、言い直しの側に印が無く、§5 の行は「印の無い項目は有効」で読まれる
- 直すところ: requirements（§5 の行に印）／その文書（INDEX.md の「Story の対象外」の説明）
- 機械: できない
- 行き先: requirements

## K1. 凍結の印と置き換えの印を数える機械は、ashiato2 が指す harness2 にまだ無い
- 重大度: 中
- 文書: docs/requirements.md:17
- 要件: —
- 根拠: requirements.md:7「<!-- harness2:requirements-frozen -->」・requirements.md:17「機械（`review_triage.py`）は ★ と同じく改訂の印として数える」。ashiato2 の `.harness2` は `/home/yosis/dev/harness2`（main 188c06eae）を指し、そこの `scripts/reqparse.py` に `FROZEN`・`REPLACED` は 0 件、`requirements-frozen` を読む台本・agent・skill も 0 件。実装は `/home/yosis/dev/harness2-foundation` の commit していない作業（枝 `feat/frozen-requirements-and-brief`。`scripts/reqparse.py:24-31`・ADR `docs/adr/202612090000-frozen-requirements-and-brief.md`）にだけある。いまの関門は凍結を知らず、`requirements` の行き先も ★ の追記も止めない
- 直すところ: コード（harness2 の当該枝を先に merge するか、merge まで requirements.md:17 を「harness2 の改訂の後」と書く）
- 機械: 捕まえられた（この確認で `grep -c FROZEN` を当てた。merge の順は関門が見ない）
- 行き先: harness

## K2. 今回の印は機械の読む形でなく、判断の古さの検査（warn 10）にも掛からない
- 重大度: 中
- 文書: docs/requirements.md:1493
- 要件: NFR-8・NFR-9・NFR-11
- 根拠: 改訂が置いた印は「→ 本人に確認中（2026-12-09）」（1493）・「→ ブリーフの「制約」「数字の扱い」（2026-12-05 本人）」（1495）・「→ ブリーフの「制約」（2026-12-05 本人）」（1503）・「→ 製品ブリーフ…に置き換え」（62）。harness2-foundation `scripts/reqparse.py:26` の `REPLACED = re.compile(r"→\s*CH\d{2,}\s*[（(]\s*(\d{4}-\d{2}-\d{2})")` は CH 番号の付いた印しか拾わず、`reqparse.revised()` は NFR-8・NFR-11 を改訂の無い項目と読む。さらに `stale_judgments`（同 :125）は `STAR.findall` だけで、置き換えの印も見ない（requirements.md:17「★ と同じく改訂の印として数える」は check_chain の warn 10 には当たらない）。そのため ST31（judged 2026-10-17、satisfies NFR-9）は C1 の前提の変化があっても warn 10 に出なかった。requirements.md:15 が定めた形（`→ CH<NN>（日付）で <ID> の …`）も、同じ commit の印が守っていない
- 直すところ: requirements（CH の無い改訂の印の形を決めて書く）／コード（`stale_judgments` に `REPLACED` と CH の無い日付つきの印を足す）
- 機械: 安く捕まえられる（`reqparse` に「`→` で始まり日付を持つ行」を印として数える正規表現を足し、`stale_judgments` にも当てる）
- 行き先: harness

## K3. AGENTS.md の企画の材料「/tsukau の結果」は、この repo ではまだ作れない
- 重大度: 低
- 文書: AGENTS.md:25
- 要件: —
- 根拠: AGENTS.md:25「AI の試用（`/tsukau`）の結果と違和感の候補: `~/.local/state/harness2/tsukau/ashiato2/`（実行ごとのフォルダ）」。harness2 README.md:614 は差し込み口 `tools/tsukau/tsukau.json` を要るとするが、この checkout にも `/home/yosis/dev/ashiato2` にも `tools/tsukau` は無く（走っている CH21 の枝が作る）、`~/.local/state/harness2/tsukau/ashiato2` も無い
- 直すところ: leave（CH21 の merge で埋まる。企画の席は空のフォルダで止まらないかだけ見る）
- 機械: できない
- 行き先: leave: CH21 の merge で試用の置き場ができる。企画の席は空のときに「新しい事実が無かった」と書く

## K4. ブリーフの「どこで見るか」が、まだ無いものを「今ある記録」として挙げる
- 重大度: 低
- 文書: docs/brief.md:28
- 要件: NFR-24・NFR-10
- 根拠: brief.md:28「新しい指標は作らず、今ある記録で見る」。brief.md:32「届かない知らせ（CH35）」は走っている change で main に無い。brief.md:35「NFR-24 の自動テスト（移行のたび）」は `crates`・`tools`・`.github` に NFR-24 のテストが無い（`grep -rn NFR-24` は `tools/requirements_brief.py` の要約だけ。brief.md:24 自身が「ST43 が作る予定」と書く）。brief.md:33 の復元テストの促しも ST32（未着手）の予定。あるものは確かめた: 稼働状況の格子（`web/src/CoverageGrid.tsx`）・バックアップの状態（`crates/server/src/lib.rs:4877` `/backup-status`）・破棄の報告（`crates/server/src/drops.rs`）・読み出しの記録（`crates/server/src/access_log.rs`）
- 直すところ: その文書（表の行に「予定」を付ける）
- 機械: できない
- 行き先: docs

## K5. 本人が読むわかりやすい版の要約が、NFR-8・NFR-9・NFR-11 を旧い読みで、NFR-13 を「取れていること」で出す
- 重大度: 低
- 文書: tools/requirements_brief.py:133
- 要件: NFR-8・NFR-9・NFR-11・NFR-13
- 根拠: tools/requirements_brief.py:133「"NFR-8": "開発費は月 2,000 円以内"」・:134「"NFR-9": "運用コストは月 100 円以内（拠点外バックアップの分だけ）"」・:136「"NFR-11": "開発に充てられる時間は週 15 時間"」・:138「"NFR-13": "…365 日のうち 95 % 以上の日で取れていること"」。改訂の印（確認中・目安）を受けていない。同じ型の前例は `docs/audit/2026-12-06-ch30-consistency.md` C12
- 直すところ: コード（tools/requirements_brief.py の要約）
- 機械: 安く捕まえられる（要約の ID の項目に `→` の印が要件側にあるのに、要約がその commit より古ければ並べる）
- 行き先: fix

## 未確認

- NFR-1・NFR-2・NFR-4・NFR-10 の数字が本人の言葉か。要件の冒頭（requirements.md:4）は文書全体の出所を本人の逐語と詰問としているが、項目の本文に出所が無い。旧 ashiato の `docs/traceability.md:126` は旧 ID の「1 時間以内」を本人（`data/interviews/20260829_113051_broad.json`）としているが、NFR-4（検索 2 秒）の出所は見つけていない
- NFR-26 を「本人の制約」とした根拠。本文の ★ 2026-10-25 は配布と更新の深掘りの追加と書くだけで、本人の選択かは書いていない（AGPL 自体は本人の決定 2026-09-08）
- brief.md:36 の「衛星が読んだ記録の量」を本人が見られる口があるか（台帳 `core.satellite_read_record` はあるが、量を読み出す画面・口は探していない）
- `docs/st31-upstream`・`docs/st64-upstream` が今も答え待ちで走っているか（graph の状態は見ていない。枝が未 merge であることだけ確かめた）

## 触らなくてよいと判断したもの

- docs/production-prep.md:73「鍵管理サービスを使わないのは NFR-9（運用コスト 月 100 円以内）のため」: 扉 #24 の本人の決定（2026-09-08）の理由の記録。目安と読んでも決定は変わらない
- openspec/specs/device-collection/spec.md:1723 の導出元 NFR-9: 量を読み出す口の導出元で、上限を前提にしていない
- docs/stories/ST31.md の NFR-9 の引用が 6 行で切れ、「月 100 円の上限は変えない」の行が落ちた: `make_story.py` の引用の上限（6 行）の振る舞いで、「続きは requirements.md」と案内している
- NFR-6 が「置き換え済み」と「見込み」の両方にある: CH30 の印が一部の置き換えと書いており、残りは見込みとして読める
- NFR-7 の置き換え済み: CH33 の印（requirements.md:1483）どおり device-collection の正典にあり、C-02 に上限を置かない側も desktop-collection の正典（383 行）にある
- ST43 の done「表か列が変わると落ちる」が「成功の判定の数値を設計の制約にしない」とぶつかるか: NFR-24 は数値を持たず、ブリーフの作らないもの「衛星のために本体の表を足すこと」とも揃う
- 正典の Scenario のテストの印の全件の照合: 今回の改訂は正典を変えていない
