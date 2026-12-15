# ST38 深掘りの独立レビュー（deep-review）

対象: `openspec/changes/st38-satellite-kind-approvals/deep-questions.json`（Q1〜Q6）・`premises.md`・`proto.html`、呼び出し元が示した聞かない既定 C1〜C9。
手順 1〜5 は問いの一覧を見る前にやり直し、その後で一覧と突き合わせた。

## 手順の記録（やり直した結果）

- 手順 1（要件どうしの衝突）:
  (a) FR-62「衛星が登録される時に宣言を要求する」と、ST29 の登録（本人が画面で名前と識別子だけを入れる。`crates/server/src/satellite_admin.rs:110-114`・`:204-275`）・FR-97「衛星が宣言を増やす（更新）」がずれる。衛星が宣言を送れるのは資格情報を設定した後だけ → R5。
  (b) FR-94（衛星が作った種類を、本人の確認なしで登録した衛星に承認する）と PERM-9（承認する操作には確認）。FR-94 は ST39 の範囲（`docs/stories/ST39.md:3`）なので、ST38 には持ち込まない。
  (c) PERM-3「収集した記録は外部 AI に承認」と FR-88 の表の「検索・視聴の履歴 = 未決」。PERM-3 は「FR-88 の表のとおり」と書いているので、衝突しない。
- 手順 2（扉 #15 の幅）: 「既定は厳しい側」は種類の単位で決めてある。一方、**実行時に増える論理ソースがどの種類に入るか**は扉の文からは決まらない → R1。PERM-9 の「明示的な確認」がボタンを押し直すだけなのか、合言葉を入れ直すのかも決まっていない → Q3 が拾っている。
- 手順 3（新たに立つ取り消せない決定）: 種類の割当て（外へ出る範囲が決まる）→ R1・R2・R3。最初の承認を移行で入れること（当て直したときの振る舞い）→ R8。承認の台帳の現在の状態の決め方 → R9。本体の種類の名前が衛星向けの契約に固まること → R10。表の型や保存の形式で、新しく捨てるもの・変換するものは見当たらない（承認・宣言は追記のみで持つ前提。C2）。
- 手順 4（日常）: 承認待ちを本人がどう知るか → R7。承認のたびに合言葉を入れ直す手間 → Q3 の cost に書いてある。
- 手順 5（既存コードが要件を満たしていない箇所）: FR-102 → `core.source` に種類の列が無い。さらに `crates/server/src/archive/worker.rs:1118-1134` が実行時に `core.source` へ行を足している（R1）。FR-62 → 登録の口は名前と識別子だけを受け取る（`satellite_admin.rs:110-114`）。PERM-9 → 資格情報の発行はログインだけで通る（`satellite_admin.rs:367`。P5 と一致）。FR-29 → `core.satellite` に利用者識別子の列が無い（`migrations/202610241200_satellite_credentials.sql:7-15`）→ R14。
- 手順 6（過去の取りこぼし）: 次の 2 つの観点がこの Story に当てはまる。「送らずに止める決定は、止めたことを本人がどう知るかを兄弟の問いにする」→ R7。「時刻で並べる決定には、時計が戻る場合を族に入れる」→ R9。「新しい保存先は削除・書き出し・可視化の全経路を確かめる」→ C9 が拾っているが、列の分が抜けている（R11）。ほかの観点（Android の intent・Docker・provisional.py の rests_on など）は、この Story の範囲に当たる部品が無い。
- 手順 7（族の網羅）: Q2 の族（種類をまたぐ位置）は、URL の座標の兄弟が抜けている → R3。Q3 の族（拾った携帯から外へ出す操作）は、既に発行された資格情報の兄弟と、「出さない」の印を外す操作（ST24。同じ PERM-9）の兄弟が抜けている → R4。
- 手順 8（前提の確かさ）: P2（確かさ 2）と P3（確かさ 2）に、loss のある Q2・Q1 が載っている。`premises.md` 末尾の「P2〜P6 は失い方に効かない」は P2・P3 について誤り → R3・R12。マイアクティビティの製品の一覧という外の形式に依る決定（C1）について、前提の行が無い → R1。
- 申し送りの拾い方: `docs/handoff/ST38.md` の節は 7 ではなく **9**（`grep -n '^## '` で 9 行）。9 節すべてが問いか C に拾われている。拾い先は、st12 の後続 → Q1、st17 C6 → C1、st33 C8 → Q5、st12 C1 → Q2・C8、st09 R21 → C1・C8、st29 C14 → C2、st29 R1 → Q5、st11 R3 → C1、st59 R5 → Q3。ただし st59 R5 の「決めること」の 2 つめは拾われていない（R4）。

---

## R1. 実行時に増えるマイアクティビティの論理ソースに、種類を決める規則が無い（C1 の「28 本」と試験は移行で入るソースしか見ない）
- 成果物: openspec/changes/st38-satellite-kind-approvals/deep-questions.json
- 根拠: `crates/server/src/archive/worker.rs:1118-1134`（`ensure_myactivity_source` が、書庫を読むたびに `INSERT INTO core.source` を発行する。製品ごとに 1 行）・`:1792-1800`。`crates/server/src/archive/myactivity.rs:4-22`（製品名から `c03-myactivity-<…>` を作る。ASCII でない製品名は sha256 の頭を使う）。`crates/server/src/archive/classify.rs:101-112`（YouTube だけのファイル以外は、どの製品も `MyActivity`）。`docs/requirements.md:686-687`（本物の書庫に、マップのマイアクティビティ 10,495 件・マイアクティビティの Chrome 359 件）。移行が入れる論理ソースは 27 本（`grep -A20 'INSERT INTO core\.source' migrations/*.sql` の重複を除いた数）で、C1 の「28 本」とは合わない。本番の DB にある実行時のソースは数えていない
- kind: irreversible
- loss: exported
- 提案: A の問いを 1 つ足す。「書庫で新しく見つかったマイアクティビティの製品（Google 検索・マップ・今後増える製品）を、どの種類に入れるか」。選択肢は、検索・視聴の履歴に自動で入れる / どの衛星にも承認していない種類に入れて本人が画面で割り当てる、など。Q1 で外部 AI に承認すると、本人が見ていない製品も自動で外へ出る点を書く。C1 は、名前の列挙ではなく前置き（`c03-myactivity-%`）で割り当てる規則にし、`ensure_myactivity_source` が種類を入れるようにする。「全論理ソースが種類を持つ」の試験は、実行時に足す経路も通す。`premises.md` に、実物の書庫に出たマイアクティビティの製品の一覧（外の形式）を足す
- 処置: escalated Q5 —— A の問い Q5（マイアクティビティの製品ごとの種類。推奨: 知らない製品は「未分類」に入れ本人が選ぶ）を足した。premises.md に P7（実行時に足す・実物の件数）を足した。C1 は名前の列挙でなく規則で割り当て、`ensure_myactivity_source` も種類を入れ、「全論理ソースが種類を持つ」の試験は実行時の経路も通す（spec の段で C1 に書く）

## R2. Q1 の context が対象を「4 つ」と書いているが、マイアクティビティの YouTube 以外の製品（Google 検索の検索語・マップ・Chrome）も検索・視聴の履歴に入る
- 成果物: openspec/changes/st38-satellite-kind-approvals/deep-questions.json
- 根拠: deep-questions.json:31（「対象の論理ソースは…マイアクティビティの YouTube・書庫の Chrome の履歴の 4 つ」）。一方 :14 の decide は「マイアクティビティ」とだけ書く。C1 の割当て（書庫の YouTube・マイアクティビティ・Chrome → 検索・視聴の履歴）と proto.html:148 の種類の中身も「マイアクティビティ」全体を指す。製品ごとのソースは R1 の根拠のとおり実行時に作られ、classify.rs の試験材料も製品「検索」（classify.rs:137-139）
- kind: premise
- loss: exported
- 提案: Q1 の context の列挙を直す。points に「マイアクティビティの Google 検索の検索語・マップで見た場所（約 1 万件）も、この種類に入る」を足す。本人が YouTube と Chrome だけを思い浮かべて答えないようにする。R1 の問いを足すなら、Q1 から参照する
- 処置: escalated Q1 —— Q1 の decide と context に、マイアクティビティの YouTube・Google 検索・Chrome を挙げ、それ以外の製品（マップなど）は Q5 で問うと書いた

## R3. Q2 は `locationInfos`（13 件）だけを問い、URL に入った座標（約 1.5 万件）を、削除のために出した本人の決定（P2、確かさ 2）を流用して外している
- 成果物: openspec/changes/st38-satellite-kind-approvals/deep-questions.json
- 根拠: deep-questions.json:62（「地図で見た場所（URL の座標。約 1.5 万件）は、2026-10-13 の決定どおり位置に含めない」）。その決定は FR-50 の削除の連鎖の範囲についてのもので、理由は「『そこにいた』記録ではない」（docs/requirements.md:685-688）。衛星に渡すかどうかの判断ではない。premises.md の P2（確かさ 2）と、末尾の「P2〜P6 は、問いの選択肢の失い方には効かない」は、Q2 の対象の範囲を P2 が決めている点で誤り
- kind: irreversible
- loss: exported
- 提案: Q2 の族に兄弟の問いを足す。「マップ・Chrome の項目の URL に入った座標を、位置を承認していない衛星に渡すとき抜くか（または、マップの製品を位置の種類に入れるか）」。足さないなら、Q2 の points を「削除の範囲の決定（2026-10-13）を流用している。渡す範囲としては未決」と書き換え、本人が選べるようにする。premises.md の P2 の「何が依るか」に loss: exported を書き、末尾の注記を直す
- 処置: escalated Q2 —— Q2 の decide・points を、居た位置と URL の座標の両方を問う形にし、選択肢を 3 つ（両方抜く（推奨）/ 居た位置だけ抜く / 抜かない）にした。premises.md の P2 を「削除の範囲だけの決定。渡す範囲は Q2 で問う」に直し、末尾の注記を直した

## R4. st59 R5 の「締め出したとき、既に発行された衛星の資格情報をどうするか」が、問いにも C にも無い（Q3 は発行の前で止める側だけ）
- 成果物: openspec/changes/st38-satellite-kind-approvals/deep-questions.json
- 根拠: docs/handoff/ST38.md:84-90（決めることは 2 つ:「発行に合言葉の入れ直しを求めるか」と「締め出しのときに衛星の資格情報の一覧（発行した日時）を見せるか」）。openspec/specs/data-sensitivity/spec.md:824（「衛星の資格情報は、この口で変わらない（ST38 へ申し送り）」）。Q3 の points :3 はこの穴を書いているが、選択肢はどれも塞がない。拾った人が先に発行した 1 本は、本人が合言葉を変えても、Q3 でどれを選んでも残り、ST45 の後に読める
- kind: irreversible
- loss: exported
- 提案: Q3 の兄弟として A を 1 つ足す。「画面の合言葉を変えるとき、衛星の資格情報をどうするか」。選択肢は、一覧（発行日時・最後に使った時刻）を出す / 全部取り消す / 何もしない。あわせて、同じ PERM-9 を満たす ST24（「出さない」の印を外す確認）に Q3 の答えの形を申し送ることを、C か「後続へ送るもの」に書く
- 処置: escalated Q6 —— A の問い Q6（パスワードを変えたとき衛星の資格情報をどうするか。推奨: 変えた後に一覧を出しまとめて取り消せる）を足した。ST24 への申し送り（「出さない」の印を外す確認を Q3 の答えの形に揃える）は deferred ST24 —— spec の段で `docs/handoff/ST24.md` に書く（ST24 は tasks.md がまだ無い）

## R5. Q4 の推奨は、FR-62「登録の時に宣言を要求する」と、Story の完了の判定「登録の時に…宣言させる」の読み替えになるが、それを書いていない
- 成果物: openspec/changes/st38-satellite-kind-approvals/deep-questions.json
- 根拠: docs/requirements.md:828-829（FR-62）、docs/stories/ST38.md の完了の判定 1 項め、`crates/server/src/satellite_admin.rs:110-114`（登録の口が受け取るのは名前と識別子だけ）、`:367`（資格情報の発行は登録の後の別操作）。推奨の側（衛星が自分の資格情報で送る）では、登録してから衛星に資格情報を設定するまでの間、宣言の無い衛星が登録簿に居る
- kind: conflict
- 提案: Q4 の points に「推奨の側では、本人が衛星を登録した時点では宣言が無く、資格情報を設定した後に届く。FR-62 の『登録の時』と完了の判定の文を、この順に合わせて直す」を足す。宣言がまだ届いていない衛星を画面でどう見せるかは、Q6 の承認待ちの見せ方に含める
- 処置: escalated Q4 —— Q4 の points に、推奨の側では宣言が資格情報の設定の後に届き、要件の「登録の時」を読み替えて直すことを足した。宣言が未着の衛星の見せ方は Q7 の draft と proto に入れた

## R6. Q5 は Story の割り振りで既に決まっていて、問う幅が無い
- 成果物: openspec/changes/st38-satellite-kind-approvals/deep-questions.json
- 根拠: docs/stories/ST39.md:3（`satisfies` に FR-94）、docs/stories/INDEX.md:63。docs/handoff/ST38.md:67 は「ST38 で種類の登録の口を作るとき」と条件付きで、作ることを求めていない。Q5 の why（:187）も「どちらで作っても記録は失わない」と書いている
- kind: defer
- 提案: Q5 を問いから外し、C にする（「衛星が作る種類は ST39。st29 R1 と st33 C8 を `docs/handoff/ST39.md` へ移す。この Story の宣言は本体の 16 種類だけを名指しでき、知らない名前は断る」）
- 処置: fixed deep-questions.json —— Q5（衛星が作る種類）を問いから外し C にした（C10: 衛星が作る種類と名前の検査、座標と幅の宣言は ST39。st29 R1・st33 C8 は spec の段で `docs/handoff/ST39.md` へ移す。この Story の宣言は本体の種類だけを名指しでき、知らない名前は断る）

## R7. 宣言が増えて承認待ちになったとき、本人がそれに気づく手段が無い（Q6 は設定画面の中の見せ方だけを扱う）
- 成果物: openspec/changes/st38-satellite-kind-approvals/deep-questions.json
- 根拠: FR-97（docs/requirements.md:832。増えた種類は未承認）。承認待ちの間、衛星のその種類の読み書きは断られる（FR-63・FR-64）。Q6 の choices（:220-222）は、設定を開いた後の並べ方だけを扱う。`python3 scripts/upstream_misses.py report` の「送らずに止める決定を問うときは、止めたことを本人がどう知るか（知らせ・ログ・何も無し）を同じ問いか兄弟の問いにする」に当たる
- kind: daily
- 提案: B を 1 つ足し、推奨を付ける（承認待ちがあれば、設定の外（画面の頭や日の画面）に件数を出す / 設定を開いたときだけ見える）。あわせて、proto の「見送る」を押した種類の状態（承認待ちのまま残るか、見送りとして残し、次の宣言の増加まで出さないか）を、Q6 の choices か C2 の台帳の状態に足す
- 処置: escalated Q7 —— 画面の問い（Q7）の choices と proto の軸に「承認待ちの知らせ（どの画面でも帯 / 設定だけ）」を足し、draft に「見送った種類は承認していないとして残り、次に宣言が増えるまで承認待ちに出さない」を書いた

## R8. C3 の「当て直しても増えない」だけでは、本人が取り消した最初の承認が起動のたびに戻る作り方を防げない
- 成果物: openspec/changes/st38-satellite-kind-approvals/deep-questions.json
- 根拠: migrations/202610241200_satellite_credentials.sql:3（「migrate() は起動のたびに全版を当てる」）、migrations/ORDER:3。承認を追記のみの台帳で持ち（C2）、最初の承認を「その衛星・種類に生きた承認が無ければ入れる」形で書くと、本人が外部 AI の位置を取り消した後、次の起動で承認が戻る
- kind: irreversible
- loss: exported
- 提案: C3 を「最初の承認は固定の行として 1 回だけ入れ、本人が取り消したものは当て直しても戻らない」と書き直す。「最初の承認を取り消して移行を当て直しても、承認が戻らない」の Scenario を置く
- 処置: escalated Q1 —— Q1 の context に「最初の承認は 1 回だけ入れ、取り消したものは起動し直しても戻らない」を書いて本人に見せる。C3 も直す: 最初の承認は「最初の承認を入れた」印で 1 回だけ入れ、本人が取り消したものは当て直しても戻らない。その Scenario を置く（spec の段）

## R9. C2 の台帳で、今の承認を「承認と取り消しの時刻の比較」で決めると、時計が戻ったときに取り消しが効かない
- 成果物: openspec/changes/st38-satellite-kind-approvals/deep-questions.json
- 根拠: C2（承認・取り消しの時刻を持つ追記のみの台帳）。サーバの時刻は `app.now()`（satellite_admin.rs:310 など）。`upstream_misses.py report`「時刻で並べる答えを選ぶ問いには、族に必ず『その時刻を刻む時計が戻る・進みすぎる』を入れる」
- kind: technical
- 提案: C2 に「今の承認は、時刻の比較ではなく、行の状態（承認の行に取り消しの時刻があるか）か追記の順で決める」を足す。時計を戻した後に取り消しても、承認が生きたままにならない試験を置く
- 処置: fixed review/deep.md —— 今の承認は時刻の比較でなく、承認の行に取り消しの印があるか（行の状態）で決める。時計を戻した後の取り消しの試験を置く（spec の段）

## R10. 本体の 16 種類の名前（衛星が宣言と読み出しで名指しする文字列）の形が、問いにも C にも無い
- 成果物: openspec/changes/st38-satellite-kind-approvals/deep-questions.json
- 根拠: FR-101（docs/requirements.md:914-917。衛星が登録する名前の形は扉 #30 で決まった。本体の名前の形は書いていない）。宣言の口（Q4 の推奨）と FR-100 の読み出しで、種類の名前は衛星向けの契約の版 1 に固まる（openspec/specs/satellite-platform/spec.md:497・:637。同じ版の中で壊すと CI が落ち、変えるには新しい大きい版と 6 か月が要る）。proto.html:141 以降は仮の鍵（`loc`・`stay`）を使っている
- kind: technical
- 提案: C に足す。本体の種類の名前は `:` を含まない英小文字・数字・`-`（`name_owner` を通らず、衛星の名前と重ならない形）にする。承認と宣言の行は種類を番号で指し、表示名は後から変えられるようにする。名前の一覧は spec の Scenario に書く
- 処置: fixed review/deep.md —— 本体の種類の名前は `:` を含まない英小文字・数字・`-`。宣言と承認の行は種類を番号で指し、表示名は後から変えられる。名前の一覧は spec の Scenario に書く

## R11. C9 は新しい表だけを挙げ、`core.source` に足す種類の列（書き出しの `sources.jsonl`）を含めていない
- 成果物: openspec/changes/st38-satellite-kind-approvals/deep-questions.json
- 根拠: crates/server/src/export.rs:266-282（`SOURCE_COLUMNS` が列を名前で並べ、書き出しは表の列と突き合わせる。export.rs:110 のコメント「分類・列の突き合わせもこの中で読む」）
- kind: technical
- 提案: C9 を「新しい表（種類・宣言・承認）と、`core.source` に足す種類の列を、書き出しの分類と列の一覧に入れる」にする
- 処置: fixed review/deep.md —— `core.source` に足す種類の列も、書き出しの分類と列の一覧に入れる

## R12. Q1 の points が、確かさ 2 の P3 に載っている
- 成果物: openspec/changes/st38-satellite-kind-approvals/premises.md
- 根拠: premises.md の P3（「実物の書庫での件数は数えていない」・確かさ 2）。deep-questions.json:17（Q1 の points が「書庫の Chrome の履歴は、携帯の閲覧と 90 日より古い分も含む」と言い切っている）。Q1 は loss: exported。2026-10-12 の確認バッチには本物の書庫があった（P1 の出所）
- kind: premise
- 提案: P3 を実物の書庫で確かめる（携帯から来た閲覧の件数と、90 日より古い件数）。確かめられないなら、Q1 の points を言い切りから外し、harm の unknown に移す
- 処置: fixed deep-questions.json —— Q1 の points から言い切りを外し、context に「ST12 の記録にある（件数は数えていない）」と書き、harm の unknown に携帯から来た閲覧の件数を足した。premises.md の P3 に同じことを書いた

## R13. points と context に、説明の無いプロジェクトの語と Story の番号がある
- 成果物: openspec/changes/st38-satellite-kind-approvals/deep-questions.json
- 根拠: 「書庫」（:14・:17・:60。Google Takeout の書き出しのこと。初出で説明が無い）、「ST07 で本人が」（:17）、「ST33 から来た」（:184）、「ST29 の APIで」（:113）、「小節」（:216-224）
- kind: technical
- 提案: 初出で「書庫（Google Takeout の書き出し）」と 1 回言い換える。Story の番号は、何の Story かを括弧で添えるか、外す（「PC のウィンドウと URL を決めたとき（ST07）」など）。「小節」は「衛星ごとの欄」などにする
- 処置: fixed deep-questions.json —— 「書庫（Google Takeout の書き出し）」を初出で言い換え、Story の番号に何の Story かを添え、「小節」を「欄」にした

## R14. 新しい表（種類・宣言・承認）が利用者識別子を持つかが、C に無い（扉 #9 は全テーブルに持つと決めている）
- 成果物: openspec/changes/st38-satellite-kind-approvals/deep-questions.json
- 根拠: docs/requirements.md:1817-1819（扉 #9 は決定済みで、単一利用者でも最初から持つ）、FR-29。`migrations/202610241200_satellite_credentials.sql:7-15`（`core.satellite` に `user_id` が無い。ST29 の時点で既に満たしていない）。`core.source` は `user_id` を持つ（`migrations/202609111111_coverage_rebuild.sql:109`）
- kind: technical
- 提案: C2 に「承認・宣言の行は利用者識別子を持つ（FR-29）」を足す。ST29 と同じく持たないなら、その理由を design に書く
- 処置: fixed review/deep.md —— 種類・宣言・承認の行は利用者識別子を持つ（FR-29）。`core.satellite` が持たないことは ST29 の判断のまま触らず、design に理由を書く（spec の段）

## R15. proto の種類の中身が C1 の割当てと合わない（位置に「タイムラインの生の信号」が無い）
- 成果物: openspec/changes/st38-satellite-kind-approvals/proto.html
- 根拠: proto.html:141（位置 =「携帯の位置・タイムラインの経路と移動・移行前のロケーション履歴と移動」）。C1 は「経路・移動・生の信号 → 位置」。本人は承認する前に、この中身を読んで判断する
- kind: premise
- 提案: proto の中身を C1 の割当てから作り直す（`c03-timeline-signal` を足す）。R1 の実行時のソースも中身に出るようにする

---

## 聞かない既定（C）の確認

> 処置の後の C（spec の段で design の D と deep.md に写す）: C1〜C9 は下の判定どおりに直し、C10（衛星が作る種類は ST39。R6）・C11（本体の種類の名前の形。R10）を足した。
> 問いの番号は処置で変わった: Q5 = マイアクティビティの製品ごとの種類（新）、Q6 = パスワードを変えたときの衛星の資格情報（新）、Q7 = 設定画面の承認の形（旧 Q6）。

- C1: **要修正** —— 実行時に増える `c03-myactivity-*` に割り当てる規則が無い。「28 本」は移行の 27 本と合わず、試験は移行で入るソースしか見ない（R1・R2）。st09 R21・st11 R3 が求めた「各ソースがどの種類に属するか」の Scenario（割当ての表そのもの）も明記する
- C2: **要修正** —— 今の承認を時刻の比較で決めない（R9）。利用者識別子を持つか（R14）。見送った種類の状態（R7）
- C3: **要修正** —— 本人が取り消した最初の承認が、移行の当て直しで戻らないことを明記し、試験を置く（R8）
- C4: 妥当 —— 締める向きの操作だけで、外へ出るものが無い
- C5: 妥当 —— PERM-9 の本文どおり。★の「外へ出す向き」を、書く承認を含まないと読む余地はあるが、確認をかけるのは厳しい側で、失うものが無い
- C6: 妥当 —— 正典の `/satellite/v1/me` は「承認を返さない」（satellite-platform/spec.md:463）なので、承認の有無は宣言の口の応答にだけ載せ、`/me` には足さない
- C7: 妥当 —— FR-25・FR-62 の本文どおり。更新で分類だけを変えた宣言を、C4 と同じ規則（承認待ちに戻すか、断るか）で扱うことを design に書く
- C8: 妥当 —— Q2 と R3 の答えによって、`locationInfos`・URL の座標の欄が足される
- C9: **要修正** —— `core.source` に足す種類の列（`sources.jsonl`）も入れる（R11）
- 処置: fixed proto.html —— 位置の中身にタイムラインの生の信号を足し、検索・視聴の履歴の中身を製品ごとに書き、未分類の種類（Q5 の推奨）を足した

