# ST27 深掘りの独立検査（第 1 回）

検査対象: `deep-questions.json`（Q1〜Q3）・`defaults.md`（C1〜C12）・`premises.md`（P1〜P7）。
問いの一覧を見る前に、Story・ブリーフ・申し送り・CH48・正典・要件・既存コードから手順 1〜5 をやり直し、その後で突き合わせた。

## 手順ごとの結果（要約）

- 手順 1（要件どうしの衝突）: 3 件。10 問すべてが主観を要するのに外部 AI は主観を読めない（R2）／ブリーフの価値観 2 と PERM-3 の外部 AI の承認（R3）／PERM-14 の「取り違えると外へ出る」と C2 の「同じ 1 つのプログラム」（R1）
- 手順 2（扉の幅）: 扉 #15 の「既定の承認」は、今は空の種類「健康」に後から入る記録にも効く（R4）。扉 #26 の 10 問は C9 で固定の文のまま投げられ、幅は無い。扉 #4 は人物のソースが 0 本で、C10 の (a) が「不足」と出す（解釈の幅は無い）
- 手順 3（新たに立つ一方通行）: 外部への送信（Q3 が扱う）に加えて、「外部 AI の提供元に実際に何が渡ったか」が記録されない（R5）、10 問の答えと採点が記録されない（R6）、消せない台帳が読む量に比例して積み上がる（R8）
- 手順 4（日常に影響する選択）: PC からしか使えない（Q1 が扱う）。1 年分の問いの待ち時間と台帳の量（R8）、本人の AI の利用枠（R13）
- 手順 5（既存コードが要件を満たしていない箇所）: 最初の承認（PERM-3〜6）は `migrations/202612031200_satellite_kinds.sql:258-267` が FR-88 の表と一致する（外部 AI 8・ローカル AI 15）。AI の宣言は `crates/server/src/satellite_api.rs:343` が 409 `builtin_satellite` を返す（C3 と一致）。NFR-14 の (a) を判定するコードは無い（`grep -rn "QS-\|NFR-14" crates web/src tools` で出るのはコメントだけ）。これは ST27 が作るもので、欠陥ではない。前提の食い違いは R7・R9
- 手順 6（過去の取りこぼし）: 「申し送りの全項目を突き合わせる」（st12 Q13）は当てはまる → 申し送りの 6 節（C3・ST29 R8・C6・ST38・C4・CH48）は、C1〜C12・Q1〜Q3 のどれかがすべて受けていた（該当なし）。「確かさ 3 以下の前提に乗る仮の決定は、確かめる前に外へ出る写しを数える」（st53 Q14）は C5 に当てはまる → R8。「外へ出ないと言うときは全区間を並べる」（ch21 Q-G2）は Q3 の第 3 案「何も外へ出ない」に当てはまる → R1。「実物の形式・環境が未確認」の族は C7・C9 に当てはまる → R10
- 手順 7（族の網羅）: Q3 は「外部 AI の資格情報で何が出るか」を問う。兄弟の (a) ローカル AI の資格情報を外部の AI のアプリに設定した場合 → R1、(b) 承認済みの種類に後から記録が入る場合 → R4、(c) AI の衛星の手元に写しが残る場合 → R5 が一覧に無い
- 手順 8（前提の確かさ）: P6 の確かさ 4 は、示された試験の範囲より広い（R9）。P5 の「中身の形」は確かさ 3 のまま、`loss: exported` の Q3 に載っている（R9）

不要・文字で決めさせている画面の問い・既定の無い問い・不可逆の記述が無い: 該当なし（確かめた範囲: Q1 は Story と CH48 の本人の決定が「GO で本人に聞く」と残している。Q2 は本人しか知らない事実で `before.assume` がある。Q3 は外部への送信で、物差しの「本人の決定が覆っていても事前に聞く」に当たる。画面の構造を問う問いは無い。3 問とも推奨がある。Q3 の 3 案はどれも `irreversible` か `cost` を持つ）。

---

## R1. ローカル AI の資格情報を外部の AI のアプリに設定すると主観・写真が外へ出るのに、C2 が見張りの無い形を自律で決めていて、問いにも無い
- 成果物: openspec/changes/st27-ai-satellite/defaults.md
- 根拠: docs/requirements.md:1489-1496（PERM-14「MCP の向こうのモデルが手元のものか外部のものかは、本体からは判定できない。…取り違えると、ローカル AI だけに承認した主観・写真が外へ出る」）/ defaults.md C2（「同じ 1 つのプログラムを使い、どちらとして読むかは設定した資格情報で決まる」。振り分け: 自律）/ migrations/202612031200_satellite_kinds.sql:262-267（ローカル AI は主観・写真・写真の位置・スクリーンショット・個人属性を含む 15 種類）/ deep-questions.json Q3 の第 3 案の gain「何も外へ出ない」は、ローカル AI として設定したアプリが本当に手元で動くときだけ成り立つ / `.harness2/docs/ask-human.md` の足した 3 行の 1 行目（外部への送信に触れる案は AI が決めない）
- kind: irreversible
- loss: exported
- 提案: C2 は「同じプログラムを使う」だけでなく、取り違えへの見張りの有無を決めているので、自律から外す。案（例: ローカル AI の資格情報で動くときは、MCP の接続の初めに相手のアプリが名乗る名前を見て、提供元のクラウドで動くアプリなら断る／どちらの衛星として読んでいるかを毎回の道具の応答に出す／見張らない）を Q2 か Q3 に足すか、新しい Q にする。Q3 の第 3 案の gain に「ローカル AI として設定したアプリが手元で動く場合に限る」を足す。
- 処置: escalated Q4 —— 事前の問い Q4（ローカル AI の資格情報の取り違えの守り方。kind irreversible・loss exported）を足した。defaults.md C2 から「ローカル AI として動く条件」を外し、Q4 に委ねると書いた

## R2. 固定した 10 問はすべて主観を要するのに、Q2 の推奨（外部 AI だけ）のままだと、どの問いにも主観の記録が渡らない
- 成果物: openspec/changes/st27-ai-satellite/deep-questions.json
- 根拠: docs/requirements.md:1670-1679（QS-1〜QS-10 の「必要なデータ種」の列に、10 問すべてで主観（FR-36・FR-37・FR-39・FR-41）がある）/ openspec/specs/data-sensitivity/spec.md:1105-1108（外部 AI に `subjective` の承認なし）/ deep-questions.json Q2 の `before.assume`「ローカル AI はまだ使っていない」と推奨 / Q3 の why「10 問のうち『どう感じたか』を聞く部分は外部 AI では答えられない」（数を書いていない）/ docs/brief.md の成功の基準「(a) が足りて (b) が低いなら渡し方の問題」/ defaults.md C10（(a) は本体がすべての記録を見て判定する。承認の有無は分けない）
- kind: conflict
- 提案: Q2 の points（と Q3 の points）に「10 問すべてが主観を要し、外部 AI だけでは主観が渡らないので、NFR-14 の (b) はどの問いも主観抜きで答えることになる」を書く。C10 の表に、AI の衛星ごとの承認の有無の列も足し、(b) が低い原因を「収集の不足」「承認していない」「渡し方」の 3 つに分けられるようにする（再計算で戻るので自律でよい）。
- 処置: fixed D11 仮 —— （spec の段で design D11（仮）と台帳に写した） Q3 の why を「10 問はどれも主観を要するので、外部 AI だけでは、どの問いも気持ち抜きの答えになる」に直した。C10 の判定に「承認」の列（外部 AI・ローカル AI のそれぞれが読む承認を持つか）を足し、(b) の低さを「収集の不足」「承認していない」「渡し方」に分けて見られるようにした

## R3. Q3 の推奨の出所は PERM-3 だけを挙げ、ブリーフの価値観 2「私的データを外へ出さない。便利さより先」と、ぶつかったときの決まりを示していない
- 成果物: openspec/changes/st27-ai-satellite/deep-questions.json
- 根拠: docs/brief.md:46（価値観 2）/ docs/brief.md:86-88（「目的・価値観…は、このブリーフが正」）/ docs/requirements.md:1403-1424（PERM-3 の補足。2026-09-12〜10-01 に、QS-7・QS-10・QS-1〜5 に答えるため題名・URL・滞在・場所を外部 AI 側に置いた本人の決定）/ deep-questions.json Q3 の第 1 案の gain「要件の本人の決定（PERM-3）どおり」
- kind: conflict
- 提案: Q3 の why に、2 つの出所（PERM-3 の本人の決定・ブリーフの価値観 2）が引き合うことと、どちらの日付が新しいかを書く。推奨の理由がそのうえで PERM-3 を取るなら、その理由も書く（ブリーフの成功の基準の「衛星（AI を含む）が承認された範囲で」が根拠になりうる）。人間が何を選ぶかは書かない。
- 処置: escalated Q3 —— 引き合い（PERM-3 の本人の決定とブリーフの価値観 2）は Q3 で本人に聞く。Q3 の why に、ブリーフの価値観 2「私的データを外へ出さない。便利さより先」と、ぶつかったときは価値観（ブリーフ）が正であることを足した

## R4. Q3 の「健康」は今は記録が 0 本の種類で、8 種類のまま渡すと、後で健康データの取り込み（ST34）が入れた睡眠・心拍がそのまま外部 AI へ出る。そのことが問いに無い
- 成果物: openspec/changes/st27-ai-satellite/deep-questions.json
- 根拠: `grep -rhoE "'c0[0-9]-[a-z-]+'|'s01-[a-z-]+'" migrations/*.sql`（`health` の種類に属する論理ソースは無い。`c01-health-permission` は `operation`）/ migrations/202612031200_satellite_kinds.sql:260（外部 AI に `health` を承認）/ docs/stories/INDEX.md:58（ST34「健康データを取り込む」FR-73。未着手）/ deep-questions.json Q3 の図（健康を「外部 AI にも渡る」に置く）と points（今の中身に触れない）
- kind: irreversible
- loss: exported
- 提案: Q3 の points に「健康は今は記録が無い。健康データの取り込みができると、睡眠・心拍などが問いを待たずに外部 AI へ渡る」を足す。第 1 案の harm.when にも書く。同じ族として「承認済みの種類に新しい論理ソースが入ると、そのまま外部 AI に渡る」を 1 行置く。
- 処置: escalated Q3 —— Q3 の要点と why に、種類「健康」は今は 0 本で、ST34 などの収集が入ると問われずに外部 AI へ渡ることを書いた。第 2 案を「稼働状況と健康を外して使い始める（6 種類）」に直した

## R5. 外部 AI の提供元に実際に何が渡ったかが、どこにも残らない（本体の台帳は AI の衛星が読んだ分だけを持つ）。AI の衛星の手元に写しを残すかも決めていない
- 成果物: openspec/changes/st27-ai-satellite/defaults.md
- 根拠: docs/requirements.md:1479-1485（PERM-13 の使い道に「外部 AI に実際に何が渡ったかの確認」「記録していなかった期間は後から作れない（扉 #27）」）/ defaults.md C4（前の日まで広げて読み、重なるものだけを AI に渡す）・C5（1 年分を読んでまとめた値だけを渡す）—— どちらも、読んだ分と提供元へ渡した分が食い違う / migrations/202611201000_satellite_read_ledger.sql:26-35（台帳が持つのは本体が返した記録の識別子だけ）/ defaults.md に AI の衛星の手元の保存（キャッシュ・道具の呼び出しの記録）を決めた行が無い
- kind: irreversible
- loss: uncaptured
- 提案: AI の衛星が、道具の呼び出しごとに「どの道具を・どの資格情報で・何件を AI に渡したか（識別子か件数）」を手元に残すかを Q にする。残す側は本体の外に記録の写し（少なくとも識別子・まとめた値）を置くことになり、消した記録が届かない（データの写しの置き場の選択）ので、失わない側が安いとは限らない。残さない側は、PERM-13 の「何が渡ったか」が「読んだ分以上」でしか言えなくなる。あわせて「AI の衛星は記録の中身を手元に保存しない」を defaults に置く（置かないなら理由）。
- 処置: fixed D16 仮 —— （D9 の仮は独立の席が否としたので直し、直した選択を D16（仮）として台帳に載せ直した。確かめはこれから） （spec の段で design D9（仮）と provisional.jsonl に写した） 失わない側（残す側）を選んだ仮。spec の段で design の D<n>（仮）と provisional.py add に写す。defaults.md に C13（仮）を足した: AI の衛星は道具の呼び出しごとに時刻・道具・引数・本体への求め・返した件数を手元の追記のみのログに残し、中身の写しは残さない（残す側＝後から作れないものを失わない側。中身は本体の台帳と求めから辿れる）。中身の写しを残すかは、要るとなったときに本人に問う反転条件にした

## R6. NFR-14 の (b)（10 問の AI の答えと本人の採点）を、どこに残すか・6 か月ごとに誰が促すかが決まっていない
- 成果物: openspec/changes/st27-ai-satellite/defaults.md
- 根拠: docs/requirements.md:1649-1653（NFR-14「6 か月ごとに…(b) 実際に AI へ投げた答えを本人が 5 段階で採点」）/ docs/brief.md の「どこで見るか」の表の衛星の行（「10 問の採点（6 か月ごと）」）/ defaults.md C9（定型の問いを持つだけ）・C10（(a) だけ）/ AI の答えは、モデルと記録が変わると後から同じものを作り直せない
- kind: defer
- loss: uncaptured
- 提案: (b) の答えの文と採点を残す置き場（例: `docs/observations/` に回ごとのファイル、本体には入れない）と、6 か月の促し方（例: 確認バッチ・知らせを作らない）を defaults に足す。残す側が安く範囲を越えないなら仮で進めてよい（失わない側）。完了の判定が (a) しか見ていないことも design に書く。
- 処置: fixed D17 仮 —— （D10 の仮は独立の席が否としたので直し、直した選択を D17（仮）として台帳に載せ直した。確かめはこれから） （spec の段で design D10（仮）と provisional.jsonl に写した） 失わない側（残す側）を選んだ仮。spec の段で design の D<n>（仮）と provisional.py add に写す。defaults.md に C14（仮）を足した: (b) の答えと採点は AI の衛星の道具で本人の PC の手元の追記のみのファイルに残し、repo・GitHub には置かない。6 か月ごとに促す仕組みは範囲を広げるので作らず、受け皿へ回す候補とした

## R7. C10 は本体に内部の API を足すのに、C1・`makes`・Q1 の context は「本体（サーバ）には何も足さない」と書いている
- 成果物: openspec/changes/st27-ai-satellite/defaults.md
- 根拠: defaults.md C1（「本体（サーバ）には何も足さない」）/ defaults.md C10（「本体の内部の API（画面のログインで通る）が、10 問ごとに要るデータ種と…を返し」）/ deep-questions.json `makes`「本体には何も足さない」・Q1 の context「どちらも本体（サーバ）には何も足さない」/ openspec/specs/data-sensitivity/spec.md:427（記録を読むには画面の合言葉のログインが要る）—— `tools/` のスクリプトがその内部の API をどう認証するかが書かれていない
- kind: premise
- 提案: C1 を「衛星向けの API と契約 v1 は変えない。AI の問い合わせの API は足さない」に狭め、C10 の内部の API の追加を明記する。`makes` と Q1 の context を同じに直す。C10 に、スクリプトが画面のログインを要る口をどう呼ぶか（本人が合言葉を入れる・画面に足す）を書く。
- 処置: fixed defaults.md C1・C10 —— C1・`makes`・Q1 の context を「本体に AI のための API は足さない（足すのは C10 の (a) の判定の内部の API だけ）」に直した。C10 に、`tools/` のスクリプトが画面のパスワードを入力で受けてログインすることを書いた

## R8. C5 のまとめる道具は 1 年分の生の記録を読むので、書き換えも削除もできない台帳が問いのたびに数十万行ずつ増え、1 問に数百回の求めがかかる。P7 は既存のコードから桁を出せる
- 成果物: openspec/changes/st27-ai-satellite/defaults.md
- 根拠: collector-android/app/src/main/kotlin/dev/ashiato/collector/LocationFix.kt:14（`FIX_INTERVAL_MS = 60_000`。位置は最大 1,440 件/日 ≒ 52 万件/年）/ openspec/specs/satellite-platform/spec.md:870-871（1 回 1,000 件・1 回 1 種類）/ migrations/202611201000_satellite_read_ledger.sql:26-35・41-59（返した記録 1 件ごとに 1 行。UPDATE・DELETE・TRUNCATE を拒む）/ premises.md P7「未確認（本番の件数を数えていない）」確かさ 1 / 本体がまとめた値を返す口はもうある（`/satellite/v1/place-periods`・`stay-places`。論理ソース `c01-app-usage-rollup`）
- kind: daily
- 提案: P7 を既存のコードの間隔から件数の桁を出して確かさ 3 に上げ、C5 に「1 年分を聞く道具は、本体がまとめた口（場所ごとの期間・滞在ごとの場所・アプリの利用のまとめ）を先に使い、生の位置・ウィンドウを長い期間で読まない」と、1 問あたりの台帳の行数と求めの回数の見込みを書く。台帳が消せないことを C5 の反転条件に入れる。本体にまとめる口を足す必要が出たら別の change（C5 のとおり）。
- 処置: fixed D6 仮 —— （spec の段で design D6（仮）と台帳に写した）C5（仮）を、本体にある集計（`place-periods`・`stay-places`・`c01-app-usage-rollup`）を先に使い、生の記録を読む道具は 1 回に読む期間に上限を置く形に直した。P7 を `LocationFix.kt:14` から出した桁（年に約 52 万件。確かさ 3）に直した

## R9. P6 の確かさ 4 は示した試験より広く、P5 の「中身の形」は確かさ 3 のまま外部への送信の問いに載っている
- 成果物: openspec/changes/st27-ai-satellite/premises.md
- 根拠: premises.md P6（`records`・`stay-places`・`place-periods`・`me` を AI の資格情報で読めることを `ch48_ai_satellite_tests.rs` で確かさ 4）/ `grep -n "satellite/v1/" crates/server/src/ch48_ai_satellite_tests.rs` → `/satellite/v1/records` と `/satellite/v1/mcp` だけ。`stay-places`・`place-periods`・`me` を AI の資格情報で呼ぶ試験はこのファイルに無い / premises.md P5「4（種類への入り方）/ 3（中身の形）」と Q3（`loss: exported`）の points「どの項目（睡眠・心拍・歩数など）を許したかと、その時刻」/ collector-android/app/src/test/kotlin/dev/ashiato/collector/HealthPermissionRecordTest.kt がある（中身の形は試験で 4 に上げられる）
- kind: premise
- 提案: P6 は `records` だけを 4 にし、残りの 3 つは「衛星に共通の実装を辿った（3）」と書くか、AI の資格情報で 3 つを呼ぶ試験を出所にする。P5 の中身の形は HealthPermissionRecordTest を走らせて 4 にしてから Q3 に載せる（筆者がコードを辿った範囲では、`HealthPermissionRecord.kt:31-41,77-83` の欄と Q3 の points は合っている）。
- 処置: fixed premises.md —— P6 を「records は 4、stay-places・place-periods・me は AI の資格情報では試していないので 2」に分け、AI の資格情報での試験を tasks に置くと C1 に書いた。P5 は「中身の形は 3、Q3 が依るのは種類への入り方（4）で、中身の形は説明に使うだけ」と premises.md に書いた

## R10. C7（資格情報マネージャ）と C9（定型の問い）が依る、AI のアプリの実物の振る舞いが premises に無い
- 成果物: openspec/changes/st27-ai-satellite/premises.md
- 根拠: defaults.md C7（Claude Desktop が起動した AI の衛星が、Windows の資格情報マネージャから値を読める前提）・C9（MCP の prompts を AI のアプリから選べる前提）/ premises.md P1〜P7 のどれもこの 2 つを扱わない / P1 の設定ファイルの場所 `%APPDATA%\Claude\…` は公式文書を読んだだけ（確かさ 2）で、入れ方（配布の形）によって場所が変わるかを見ていない
- kind: premise
- 提案: premises に「Claude Desktop が起動した MCP のプログラムが、同じ利用者の資格情報マネージャを読める」「Claude Desktop が MCP の prompts を本人に選ばせる」の 2 行を足し、確かめ方と確かさを書く。どちらも誤っていても失うものは無い（確認バッチで動かない形で分かる）ので、確かさが低いままでも仮でよい。P1 に、入れ方による設定ファイルの場所の違いを確かめたかを書く。
- 処置: fixed premises.md —— premises.md に P8（Claude Desktop が起動した MCP のプログラムから資格情報マネージャを読める。確かさ 1）と P9（Claude Desktop が prompts を出す。確かさ 1。出なければ 10 問を返す道具を足す）を足し、確認バッチの準備で実物で確かめると書いた。C7・C9 はどちらも作り直せる既定で、失うものに載せていない

## R11. AI の衛星が本体へ平文でつなぐことを止める決まりが無い（Q2 の第 2 案は別の PC から私設網を通る）
- 成果物: openspec/changes/st27-ai-satellite/defaults.md
- 根拠: openspec/specs/data-sensitivity/spec.md:79-88（収集側は loopback 以外へ平文で送らない。網の手段を差し替えたときに記録が平文で流れるため）/ openspec/specs/data-sensitivity/spec.md:12-14（本体は loopback でだけ待ち受け、網の内側からは暗号化された中継でだけ受ける）/ deep-questions.json Q2 の第 2 案「本体とは別の、私設網の中の PC」/ defaults.md に AI の衛星のつなぎ先の決まりが無い
- kind: technical
- 提案: 「AI の衛星は、つなぎ先が loopback でなく暗号化されていない形のとき起動しない（収集側と同じ）」を defaults に足す。出所は正典の収集側の要求で、厳しい側（記録も資格情報も平文で流れない）なので外への送信を増やさない。
- 処置: fixed defaults.md C15 —— defaults.md に C15（自律）を足した: 接続先が loopback 以外で暗号化されていない形のとき AI の衛星は起動しない（正典 data-sensitivity「収集側は loopback 以外へ平文で送らない」の PC の収集器と同じ決まり）

## R12. C8 は AI の衛星を公開する配布物に足すのに、その許諾と配布の道具への影響を書いていない
- 成果物: openspec/changes/st27-ai-satellite/defaults.md
- 根拠: defaults.md C8（「配布物には、本体とは別の実行ファイルとして足し」）/ Cargo.toml:8（workspace の許諾は `AGPL-3.0-only WITH …`。`crates/*/Cargo.toml` は `license.workspace = true`）/ openspec/specs/satellite-platform/spec.md:326-327（衛星を本体の派生物にしないことを、有料のまま配れるための約束にしている）/ docs/release.md:42（配布物が 1 つでも欠けたら公開しない）
- kind: technical
- 提案: C8 に、AI の衛星の crate の許諾（workspace をそのまま継ぐか）と、配布物の検査・許諾の一覧・依存の脆弱性の検査に新しい実行ファイルとその依存（MCP の部品）を足すことを書く。許諾は継げば後から緩められる。
- 処置: fixed D2 仮 —— （spec の段で design D2（仮）と台帳に写した） C8（仮）を、この Story では公開の配布物にもインストーラにも入れない形に直し、許諾は workspace と同じ AGPL-3.0、配布物の許諾の一覧・配布の道具は変わらず、脆弱性の検査は workspace 全体に当たると書いた

## R13. 外部 AI の会話は本人の AI の利用枠を使うが、開発と同じ枠かは本人しか知らず、C5 の上限の決め方にも Q2 にも出てこない
- 成果物: openspec/changes/st27-ai-satellite/deep-questions.json
- 根拠: docs/brief.md:69（「AI の利用枠を使い切って開発が止まることは避ける（2026-12-06 本人）」）/ defaults.md C5（1 回の応答で AI に渡す量の上限。値の根拠が無い）/ deep-questions.json Q2（使う AI のアプリを聞くが、契約・枠を聞かない）
- kind: daily
- 提案: Q2 の points か `before.assume` に「その AI のアプリの契約が開発に使う枠と同じか」を足し、C5 の上限の反転条件に「開発の枠を圧迫したら下げる」を入れる。
- 処置: fixed D7 仮 —— （spec の段で design D7（仮）と台帳に写した）C5 に「AI に渡す量は本人の AI の利用枠を使うので小さく保つ」を、Q1 の context に「A では衛星の側でまとめてから渡すので AI に渡す量を小さく保てる」を足した。利用枠が開発と同じかは答えを変えないので問いにしない（どちらでも小さく保つ側を取る）

## R14. Q3 の「どれくらい困るか」に、出所の無い言い切りと、確かめていないことでない文がある
- 成果物: openspec/changes/st27-ai-satellite/deep-questions.json
- 根拠: Q3 第 1 案・第 2 案の harm.who「本人の会話の履歴にも残る」—— premises.md・Story・要件のどれにも無い（会話の保存は harm.unknown で「確かめていない」としている）/ 第 2 案の harm.unknown「外すと、AI が収集の止まった日を見分けにくくなる程度の差」は確かめていないことではなく、案の cost
- kind: premise
- 提案: 「本人の会話の履歴にも残る」を unknown へ移すか、出所（AI のアプリの公式文書）を premises に足す。第 2 案の「見分けにくくなる」は cost に移す。
- 処置: fixed deep-questions.json —— Q3 の「どれくらい困るか」から「本人の会話の履歴にも残る」を外し、第 2 案の unknown を確かめていないこと（提供元の保存と学習への利用）だけにした
