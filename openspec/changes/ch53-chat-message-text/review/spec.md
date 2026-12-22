# CH53 spec-review（`spec --draft`。Q1・Q2 は推奨の答えで書かれた版）

2026-12-23。

## 機械の検査

| 検査 | 結果 |
|---|---|
| `openspec validate ch53-chat-message-text --strict` | rc=0（valid） |
| `python3 scripts/check_chain.py .` | rc=0（OK。warn 1 件は FR-109 で、この change と無関係） |
| `python3 scripts/check_scenarios.py . ch53-chat-message-text` | rc=1（担保なし 94 件・名無しの確認待ち 0 件）。実装の前なので試験の印が無いのは当然。実装の後も残るものは R11 |
| `python3 scripts/review_triage.py . ch53-chat-message-text` | **rc=1（2 件）**。R1 |
| `python3 scripts/spec_overlap.py candidates . ch53-chat-message-text` | rc=0。**候補 1 件**（`st27-ai-satellite`）。呼び出し元の「0 件」とは違う。観点 7 で判定した |
| `python3 scripts/spec_merge.py dropped openspec/changes/ch53-chat-message-text` | rc=0（落とした Scenario は無い） |
| `python3 scripts/provisional.py check openspec/changes/ch53-chat-message-text` | D3・D4・D6・D9・D17 に別の席の確かめが無い（merge gate の前の deep-review が書くもの。この段の指摘にしない） |
| `python3 scripts/wording.py …` | `data-sensitivity/spec.md:19` の 2 語（どちらも正典から写した文）。R16 |

---

## R1. `review_triage.py` が落ちている。review/deep.md の R2 と R10 の処置の指す先が、機械の見る形になっていない
- 成果物: openspec/changes/ch53-chat-message-text/review/deep.md・deep.md
- 根拠: `python3 scripts/review_triage.py . ch53-chat-message-text` が rc=1。「deep.md R2: escalated なのに deep.md に R2 が無い」「deep.md R10: 仮決めの指す先は design.md の D<n> でなければならない（defaults.md）」
- kind: technical
- 提案: deep.md の Q2 に出所として `review/deep.md R2` を書く。R10 の処置は、design に写した `D17` を指す形に直す
- 処置: fixed deep.md —— Q2 に出所として review/deep.md R2 を書き、review/deep.md の R10 の処置を D17 を指す形に直した

## R2. 取りこぼした期間がある日の状態と週の文字が、正典・FR-54 と design D15 で食い違う。新しい Scenario はどちらになるかを言っていない
- 成果物: openspec/changes/ch53-chat-message-text/specs/collection-coverage/spec.md（169 行の Scenario）・design.md（D15）
- 根拠: 正典 `openspec/specs/collection-coverage/spec.md`「ソース × 日 の状態は 8 つのいずれかに決まる」の (6) は、ソースを限らずに「端末が取りこぼしとして残した期間がその日に重なれば『動いていたが取れない状態だった』」とし、(7) の生存信号より先に見る。`docs/requirements.md` の FR-54 ★ 2026-10-13（ST14 の深掘り Q7 の本人の決定。置き換えの印は無い）も同じで、週の文字に期間を出すと書く。この change は `c01-message`・`c02-message` に `gap` を足すので、文のとおりなら、PC を夜に止めた日のうちメッセージが無い日は「取れない状態だった」になる。一方 D15 は「週の文字の対象は `c01-app-usage` のまま変えない」とし、コードも `c01-app-usage` で始まるソースしか見ない（`crates/server/src/coverage.rs:25`・`:841`）ので、実装は「動いていた・記録なし」を返す。delta はこの Requirement に触れず、Scenario は「『記録あり』ではない」としか言わないので、どちらの実装でも通る。D15 の中身は画面に見える振る舞いで、design にだけあると正典から落ちる
- kind: conflict
- 提案: メッセージの `gap` を日の状態と週の文字に効かせるかを決め、「ソース × 日 の状態は…」を MODIFIED で足して、Scenario の THEN を 8 つのうちの 1 つの名前にする。効かせないなら、(6) をアプリ利用に限ると明記し、FR-54 に置き換えの印を置き、ST14 Q7 の決定（理由は、取得元が消すアプリ利用の話）がメッセージに及ばない理由を D15 の出所に書く
- 処置: fixed D15 仮 —— メッセージの期間は日の状態と週の文字に効かせないと決め、「ソース × 日 の状態は…」を MODIFIED にして (6) をアプリ利用に限り、Scenario の THEN を「動いていた・記録なし」にした。FR-54 に置き換えの印を置いた

## R3. 種類の分からないブラウザの通知を保存しない規則が design D10 にだけあり、Q2 で本人に見せた範囲を越えてメッセージを失う
- 成果物: openspec/changes/ch53-chat-message-text/design.md（D10）・specs/desktop-collection/spec.md（145 行）
- 根拠: D10「対応の分からないブラウザの通知は…実行ファイルかプロセス名の登録が 1 つでもあれば保存せず、除外として数える」。無関係なアプリ（例: パスワード管理ソフト）を 1 つ登録しただけで、対応表に無いブラウザの Discord・X のメッセージが全部落ち、後から戻らない。Q2 の問いは「除外に登録したアプリや題名に当たる通知」だけを聞いており、当たっていない通知を落とすことは書いていない。spec にも無いので、archive で正典から落ち、試験も無い。データを失う側の決定を AI が自律で決めている（`.harness2/docs/ask-human.md`「足した 3 行」の 1 つ目）
- kind: technical
- 提案: 失わない側に倒す。当てられない登録では落とさずに保存し、対応表を履歴と同じ 6 つ（`crates/collector-windows/src/exclusion.rs` の `hits_history`: Chrome・Edge・Brave・Vivaldi・Opera・Firefox）にそろえる。残る穴（対応の分からないブラウザは実行ファイルの登録で除外できない）は spec の注記と README に書く。落とす側を採るなら、Q2 の要点に足して本人に聞き、spec の SHALL と Scenario にする
- 処置: fixed D10 —— 名前の分からないブラウザの通知は保存する側に変え、対応表を履歴と同じ 6 つにした。spec の注記と Scenario 3 件を足した

## R4. 13.3 の「AI に聞くと答えが返る」は、まだ実装の無い ST27 の AI の衛星が要る。requires は空で、この change だけでは確認できない
- 成果物: docs/changes/CH53.md（`requires`・完了の判定）・openspec/changes/ch53-chat-message-text/tasks.md（13.3）
- 根拠: 本体は AI の問い合わせの API を持たない（正典 `satellite-platform`）。AI のアプリから記録を読む経路は `st27-ai-satellite` が作る MCP のプログラムで、そのタスクは 14 件とも未着手（`grep -c '\- \[ \]' openspec/changes/st27-ai-satellite/tasks.md` = 14、`[x]` = 0。origin/main も同じ）。ST27 の proposal は「AI のアプリからそれを呼ぶものが無い」と書く。CH53 が先に入ると、確認バッチの 13.3 は実行できない
- kind: technical
- 提案: 13.3 を、この change だけで確かめられる形にする（承認した衛星の資格情報で、その日の `conversation` を読み、保存したメッセージが返る）。AI に聞く確認は ST27 が入った後の確認として分けて書く。今の形のまま残すなら、requires に ST27 を足す
- 処置: fixed 13.3 —— 承認した衛星の資格情報で読む確認に変え、AI に聞く確認は ST27 の後に分けた。CH53.md の完了の判定も直した

## R5. 13.1 の手順に「許可した後の更新」が無く、Scenario「携帯の収集アプリの更新の後、許可し直さなくても通知が保存される」を誰も確かめない
- 成果物: openspec/changes/ch53-chat-message-text/tasks.md（13.1 と、その下の Scenario 2 件）
- 根拠: 13.1 の順は、更新 → 開いて許可 → 携帯の再起動 → 受信。更新は許可の前にしか無い。Scenario の GIVEN は「通知へのアクセスを許可した端末で、収集アプリを更新した」。`check_scenarios.py` は人間の確認待ちに名前があるだけで通すので、確かめていないことが機械に出ない。更新はエミュレータでも起こせる（許可は 11.1 が `cmd notification allow_listener` で行う）
- kind: technical
- 提案: 更新の Scenario は Task 11 に移し、許可した後に上書きで入れ直して受信する計測テストにする。人間に残すなら、13.1 に「許可した後にもう一度更新し、開かずに 1 件受け取る」を足す
- 処置: fixed 13.1 —— 許可した後にもう一度更新し、開かずに受け取る手順を足した

## R6. D13 は「求めた」の印を説明を出した時に付ける。同じ画面で前に直した不具合の形で、説明を読まれないまま二度と出なくなる
- 成果物: openspec/changes/ch53-chat-message-text/design.md（D13）
- 根拠: `MainActivity.kt` の `askToExemptOnce` の注記: 印は本人が答えたときに立てる。「出しただけで立てると…画面が作り直される（回転・プロセスの終了）とダイアログは消えて印だけが残り、自動の案内が一度も読まれないまま二度と出ない」。D13 はその逆。ほかに 2 つ、今のコードとの当たりが決まっていない。(1) 同じ `start()` が一時停止の除外のダイアログを出しうるので、新しい端末では 2 つが重なる（spec が避けているのは利用状況の設定画面だけ）。(2) `start()` は出す行が無ければ `finish()` で画面を閉じるので、常駐の通知の操作から開いた説明（ランチャーの起動でない）は、出した直後に閉じうる
- kind: technical
- 提案: 印は本人が答えた時（進む・あとで・閉じた）に付ける。1 回の起動で出すダイアログは 1 つにして順番を決め、説明を出している間は画面を閉じないと D13 に書く。Task 10.1 に、出している最中に画面が作り直されても次にもう一度出る試験を足す
- 処置: fixed D13 —— 印は本人が答えた時に付け、案内は 1 回に 1 つ、出している間は画面を閉じないとした。spec に Scenario 3 件を足した（10.1）

## R7. 何件目か（`nth`）を数える範囲が spec と design で違い、携帯では読み方によって同じ発言が 2 件になりうる
- 成果物: openspec/changes/ch53-chat-message-text/design.md（D5）・specs/device-collection/spec.md（86 行）
- 根拠: spec は「同じ発言が **1 つの通知に**複数あるとき」、D5 は「**1 回に読んだ一覧の中で**」。携帯は、通知が出た時は 1 つの通知を読み、30 分ごとと読み始めは残っている全部を読む（D11・spec）。同じ発言が 2 つの通知（会話の通知とまとめの通知など）に入っていると、D5 の数え方では、1 つずつ読んだ時は両方 1 件目、全部を読んだ時は 1 件目と 2 件目になり、2 件目の原文は新しいので記録が増える。D5 の「同じ通知を読み直せば同じ原文になる」が成り立たない
- kind: technical
- 提案: 携帯の `nth` は 1 つの通知の中で数えると D5 に書く（spec に合わせる）。PC は 1 回の一覧のままでよい。「出た時に読んだ後、全部を読み直しても増えない」試験を 8.2 に足す
- 処置: fixed D5 —— 携帯は 1 つの通知の中で数える。「残っている通知を全部読み直しても増えない」の Scenario を足した（8.2）

## R8. 通知の出し直しで変わりうる「会話の名前」が原文に入っていて、変わると同じ発言が全部もう 1 度記録になる。Task 1.3 の調べ方では分からない
- 成果物: openspec/changes/ch53-chat-message-text/design.md（D4）・tasks.md（1.3）
- 根拠: D4 は、会話の形の通知の題名と未読の数を「出し直しで変わりうる値」として原文から外す一方、`conversation` と `sender` は原文に入れる。重複は論理ソース・時刻・原文で決まる（`crates/server/src/ingest.rs` の `content_hash_of`）ので、会話の名前に未読の数が入るアプリや、会話名・表示名を変えた場合に、一覧に残る最大 25 件が全部増える。増えた記録は消せない。アプリごとの中身は未確認（premises P4 の確かさ 1）で、Task 1.3 が見るのは欄の名前・型・長さだけ、端末がつながらなければ「未確認」のまま進める
- kind: technical
- 提案: 1.3 に「同じ会話に 2 件目が来たとき、会話の名前と発言者の欄の値が変わるか（同じ／違うだけを出す）」を足す。未確認のまま進むなら、`conversation` は `payload` にだけ置くか、控えの側で時刻・発言者・本文が同じ発言を既に記録済みとみなす規則を D5・D7 に書き、名前が変わっても増えない Scenario を足す
- 処置: fixed D4 —— 会話の名前を原文から外して解析した値にだけ置き、原文には shortcut id を置く。名前が変わっても増えない Scenario と、1.3 の調べを足した

## R9. PC の「上限まで溜まっていた」の数え方が、対象の外の通知を数えないこととぶつかり、ブラウザでは取りこぼしを見つけられない
- 成果物: openspec/changes/ch53-chat-message-text/specs/desktop-collection/spec.md（266 行）・design.md（D14・D3）
- 根拠: spec は「1 つのアプリの初めて見る通知が 20 件以上」で、対象のアプリに限っていない。文のとおりなら、無関係なアプリの通知 20 件で `c02-message` に `gap` が残り、対象の外の通知の件数に触れることになる（「件数を…どこにも残さない」、D3「対象の外の件数を数える変数を持たない」）。対象だけを数えると、ブラウザは全サイトの通知で上限の 20 件を分け合うので、X の通知が押し出されても 20 件に届かず期間が残らない。20 件という値も確かさ 1（premises P10）で、Task 1 の表題は P10 を確かめるとするが、1.1〜1.3 に上限の確かめ方が無い
- kind: technical
- 提案: SHALL を「対象のアプリの通知」に限り、ブラウザの通知ではこの判定が効かないことを注記に書く。1.1 の出力に、対象のアプリごとの件数が 20 を超えることがあるかを足す
- 処置: fixed D14 —— 対象のアプリ（ブラウザを除く）に限り、ブラウザで分からないことを spec に書いた。1.1 に 20 件を超えるかの確かめを足した

## R10. 対象とみなすサイトの一覧が design D3 にだけある
- 成果物: openspec/changes/ch53-chat-message-text/specs/device-collection/spec.md・specs/desktop-collection/spec.md・design.md（D3）
- 根拠: 受け付けるか捨てるかを決める `discord.com`・`x.com`・`twitter.com`・`line.me` とその下位ドメイン（末尾の一致は `.` の境界）は観測できる振る舞いだが、spec は「差出人のサイトが Discord・LINE・X と分かるもの」とだけ言う。Scenario は `x.com` の 1 つ。下位ドメインと、似た名前（`notx.com`）を断ることは、実装が変わっても spec が落ちない
- kind: technical
- 提案: 2 つの spec の SHALL にサイトの一覧と一致の規則を書き、「`notx.com` は残らない」か「`web.x.com` の形は残る」の Scenario を足す
- 処置: fixed D3 —— specs/device-collection と specs/desktop-collection に、 サイトの一覧と一致の規則を SHALL にし、似た名前と下位ドメインの Scenario を足した

## R11. Task の検証のうち 5 つが、書いたとおりに走らせても確かめたことにならないか、成り立たない
- 成果物: openspec/changes/ch53-chat-message-text/tasks.md（1.1・1.2・7.1・9.1・12.1）
- 根拠:
  - 1.1: `cargo check … --example ch53_probe` を Linux で走らせると、`windows` crate は Windows 向けだけの依存（`crates/collector-windows/Cargo.toml`）なので、通知を読む部分は型も見られずに rc=0 になる。型を見るコマンドは `docs/testing.md` にある（`--target x86_64-pc-windows-gnu`）。12.3 の clippy も同じで、D8 の読み手を手元で見る検証がどの Task にも無い
  - 1.2: Scenario「PC の収集アプリの実行ファイルから、ほかのアプリの通知を読める」を premises.md の文字だけで済ませている。`check_scenarios.py` はコードの拡張子の印か、人間の確認待ちの節しか数えないので、12.3 の rc=0 が成り立たない。grep も「通知 22 件・ほかのアプリ 0 件」で通る
  - 7.1: `PC で対象の外のアプリの通知はどこにも残らない` の THEN は生存信号の中も見るが、`c02-message` の生存信号は次の 7.2 で作る
  - 9.1: `tools/check-source-intervals.sh` は 4 つの決まったソースしか比べないので、新しいソースを足しても何も確かめない
  - 12.1: 携帯の 2 つの Scenario を「収集アプリの記録を作る関数の出力で」縦串に流すとあるが、`tools/smoke.d/` に gradle を呼ぶものは無く、CI の `smoke` の job も Rust しか入れない。Kotlin の出力をどう縦串へ渡すかが書かれていない
- kind: technical
- 提案: 1.1 と、読み手を書く Task に `cargo clippy -p ashiato-collector-windows --all-targets --target x86_64-pc-windows-gnu -- -D warnings` を足す。1.2 は `ch53_probe.rs` に Scenario の印を置き、「ほかのアプリ N 件」の行を grep する。対象の外の Scenario は 7.2 へ移す。9.1 の 2 つ目の検証は消すか、台本に新しいソースを足す。12.1 は、Kotlin の単体テストが原文を固定の見本ファイルと突き合わせ、縦串が同じ見本を 2 回送る、のように両側をつなぐ形を書く
- 処置: fixed 1.1 —— 1.2・7.1・7.2・9.1・12.1 も同じく直した。 Windows 向けの clippy を足し、印を ch53_probe.rs に置き、対象の外の Scenario を 7.2 へ移し、効かない検証を消し、縦串は単体の試験と共有する見本を送る形にした

## R12. Requirement の本文だけが言っていて、Scenario の無い約束がある
- 成果物: openspec/changes/ch53-chat-message-text/specs/desktop-collection/spec.md・specs/device-collection/spec.md
- 根拠: 対応する Scenario が見つからないもの —— PC: 取得できない理由 4 つのうち `notification-read`（読み取りの失敗）／ブラウザとプロファイルの組の登録を通知に当てないこと／実行ファイルの**パス**の登録がファイル名で当たること（窓は完全一致なので当て方が違う）／`c02-message` の生存信号が 6 時間ごとであること／画像を入れないこと。携帯: 進み具合の通知と複数の通知のまとめが増えないこと（Scenario は常駐だけ）／`gap` の出来事の時刻が期間の終わりであること。また「PC で除外の登録が壊れている間は通知を保存しない」は、保存しないことと理由が載ることの 2 つを 1 つの THEN に束ねている
- kind: technical
- 提案: 少なくとも `notification-read`・プロファイルの登録・パスの登録の 3 つに Scenario を足し、束ねた 1 件を 2 つに分ける。残りは既にある Scenario の THEN に欄を足せば足りる
- 処置: fixed specs/desktop-collection/spec.md —— notification-read・パス・プロファイルの Scenario を足し、束ねた 1 件を分けた。画像・まとめの通知・期間の出来事の時刻も Scenario に入れた。6 時間ごとの送信は、生存信号の Scenario の「契機」として既存の `tools/check-source-intervals.sh` ではなく 7.2 の試験が見る

## R13. PC の「本文」の欄が、spec にはあり design D4 の記録の形には無い
- 成果物: openspec/changes/ch53-chat-message-text/design.md（D4）
- 根拠: spec（desktop-collection の 6 行）は「題名と本文を別の欄に持たせる」とし、最初の Scenario も本文「10 時に駅で」を持つと言う。D4 の PC の原文は `texts`（順のままの配列）で、解析した値に足すのは `service`・`is_message`・`time_basis` と、Discord の `sender`・`conversation`・`title`。本文をどの欄に置くかが無い。衛星が読むのは解析した値だけなので、携帯（`text`）と違う名前になると、読む側が 2 通りを扱う
- kind: technical
- 提案: PC の解析した値に `title` と `text` を置き、携帯と同じ名前にすると D4 に書く。文字の欄が 3 つ以上のときの分け方（1 つ目が題名、残りが本文など）も書く
- 処置: fixed D4 —— PC の解析した値に、携帯と同じ名前の title と text を置く

## R14. 続きの change の登録が archive の条件なのに、登録する Task も担い手も書かれていない
- 成果物: docs/changes/CH53.md（archive の判定）・openspec/changes/ch53-chat-message-text/tasks.md
- 根拠: CH53.md「Q1 の答えが『分ける』なら、続きの change（書き出しファイルの取り込みと同じ発言のまとめ）が登録されている」。defaults C12 も「続きを登録しないままだと、本人が決めた範囲が減ってしまう」と書く。tasks.md の 1〜13 に登録の項目は無く、`openspec validate` も他の検査もこれを見ない
- kind: technical
- 提案: Q1 の答えを写す段（record）の仕事か、tasks.md の 1 項目かに決めて書く。登録したら、続きの change の番号を CH53.md に書き、それを検証にする
- 処置: fixed 12.3 —— 登録は答えを写す段が行い、番号が CH53.md にあることを検証にした

## R15. 種類の数「17」を書いた所のうち、Task 2.2 が挙げていないものがある
- 成果物: openspec/changes/ch53-chat-message-text/tasks.md（2.2）
- 根拠: `openspec/specs/data-sensitivity/spec.md:1396` の Scenario「承認の欄は触れる大きさと幅の下限を守る」の WHEN は「種類 17 の状態」で、`web/e2e/st38-approvals.spec.ts:120`・`:291` が同じ 17 種類の並びを持つ。`crates/server/src/approvals.rs:85` の注記も「種類は 17 個」。どれも落ちはしないが、種類が増えて縦に伸びた画面の幅と大きさを誰も測らない
- kind: technical
- 提案: 2.2 に `approvals.rs` の注記を、4.1 に st38 の画面の試験へ「会話」を足すことを加える。正典の Scenario の数は、この change で直すか「種類が全部ある状態」に言い換えるかを決める
- 処置: fixed 2.2 —— 4.1 も。 注記と st38 の画面の試験を足し、正典の Scenario の「種類 17」を「本体の種類が全部ある状態」に直した

## R16. 新しい名前で書き直す Requirement に、API を「口」と呼ぶ文が残っている
- 成果物: openspec/changes/ch53-chat-message-text/specs/data-sensitivity/spec.md（15 行・19 行）
- 根拠: `python3 scripts/wording.py` が 19 行の「宣言の口」を挙げる。15 行の「画面のログインで読める口（`GET /kinds`）」も同じ。正典から写した文だが、REMOVED と ADDED で新しい Requirement として書くので、ここで直せる（19 行の「壊す変更」は、他の Requirement の名前の逐語なのでそのままでよい）
- kind: technical
- 提案: 「画面のログインで読めるエンドポイント（`GET /kinds`）」「宣言のエンドポイント」に直す
- 処置: fixed specs/data-sensitivity/spec.md —— 2 か所を「エンドポイント」に直した

---

## 観点ごとの確かめ

- **観点 1**: Q1 は proposal・CH53.md の範囲に、Q2 は desktop-collection の除外の Requirement に写っている。Q1・Q2 の答えに数値は無い。要件へ戻すものは `docs/requirements.md:1889` の置き換えの印が入っており、★ の追記や新しい FR は無い（`git diff docs/requirements.md` は 1 行）。残る食い違いは R1・R2・R3
- **観点 2**: R2・R10・R12
- **観点 3**: R2・R3・R10。specs のディレクトリ 4 つは、proposal の Capabilities・CH53.md の `capability` と一致する。`external-ingestion` を外し `collection-coverage` を足した理由は proposal に書かれている
- **観点 4**: R4・R5・R11・R14・R15。「人間の確認待ち」の物理の理由は全部名付けられている（名無し 0 件）
- **観点 5**: 完了の判定は書かれていて、Q1・Q2 の推奨と合う。「壊してはいけないもの」のうち、対象の外の通知・未承認・1 秒ごとの観測・位置とアプリ利用の継続・消した滞在の座標は Scenario になっている。依頼の範囲を越える機能は見つからなかった（携帯と PC の受信のほかは、読めていないことの報告と除外だけ）。担保の穴は R4・R14
- **観点 6**: 該当なし（`--answers` ではない）

## 観点 7: 走っている change との前提関係
- st27-ai-satellite / 外部 AI とローカル AI は、最初の承認を 1 回だけ持つ: 独立（ST27 は注記の言い回しだけを直し SHALL と Scenario を変えない。CH53 は承認しない種類に `conversation` を足すだけ。正典を base に 2 つの塊を `git merge-file` で合わせて衝突 0 件。確認バッチの 13.3 だけが ST27 を要る件は R4）

## 観点 8 から 10

- **観点 8**: R16。design・新しい Requirement に、ハーネスの内部の呼び名と、意味の読めない比喩は見つからなかった
- **観点 9**: 該当なし（`explain.md` は無い）
- **観点 10**: R2（D15 の出所が本人の決定と食い違う）・R3（D10 がデータを失う側を自律で決めている）。D6・D17 は仮で `look` が付いている。D9 は間隔の値で、`look` が無くてよい。D8 は、収集アプリの実行ファイルで読めないと分かったら止めて本人に問う形で、範囲を黙って狭めていない。聞きすぎは見つからなかった

## コードと突き合わせて食い違いが無かったもの

`export/excluded.rs` の 2 つの一覧の作り（D16。`gap` は `END_KEYS` の `end` が先に効く）・`outage.rs` の 5 組と、数を固定した試験・`coverage.rs` の 2 組（D15 の数え方の側）・`data_kind` の削除を拒むトリガ（D18）・識別子の無い記録の重複の鍵（D5）・登録簿の取り方の既定（D2）・`exclusion.rs` の 5 つの形と、履歴が取得のたびに登録を読み直すこと（D10）・PC の生存信号が区間の間の理由の和で決まる作り（D11）・`LocationService` が未送信を開く唯一の書き手であること（D12。先例の `HealthRecordHandoff.kt` はメモリだけなので、ファイルに書く所は新しく作る）
