# ST62 deep-review（第 1 回の問い: Q1〜Q5・premises の C1〜C7）

2026-12-03。問いの一覧を見る前に、手順 1〜8 を Story・要件・既存コード・GitHub の実物から組み直し、そのあとで突き合わせた。

| 手順 | 見つけたもの | R |
|---|---|---|
| 1 要件どうしの衝突 | FR-135「組み直さずに・指紋が同じ」と FR-136 の「配布物へ記しを足す」案 / FR-124・FR-129 の凍結と、古い番号へ後から札を付けること / FR-95（衛星の 6 か月）と札を付けた日 | R1・R7・R13 |
| 2 扉の幅 | 扉 34「印と main にだけ開く」と C5（手動実行）。Environment を main に開くことになる / FR-135 の「脆弱性の関門」の範囲（配る依存だけか、開発用も含むか） | R5・R9 |
| 3 新たに立つ一方通行 | 最初の公開（契約の版 1 を閉じる・凍結の始まり・ST57 の更新の確認を持つ組み立てが外に出る）/ 札を付けた日を記録しないこと / 下書きを消すこと | R2・R3・R7・R10 |
| 4 日常 | 札を付けるたびの承認と待ち / 0.1.x の機器に「更新あり」が出る / 例外の表の期限で古い番号に札を付けられなくなる | R3・R9・R15 |
| 5 既存コードと要件 | 更新の確認はタグ名でなく配布物の名前を読む（P8 の誤り）/ `check-satellite-contract.sh` も `v[0-9]*` を数える / `check-artifacts.sh` は正式版・ベータ版の `SOURCE.txt` に `Ref: v<版>` を求める / GitHub に Environment もルールセットも無く、エージェントの token が admin | R4・R6・R7・R8 |
| 6 過去の取りこぼし | 「ST52 の完了の判定が、まだ起きていない本物の操作に乗る」「配った印の数え方が、木の見え方で変わる」「送り先の系統を取り違える」「申し送りの取りこぼし」「他 Story の決定の波及」 | R2・R4・R6・R12・R13 |
| 7 族の網羅 | Q4（古い番号へ戻す）の兄弟: 公開を取り下げる・札を外す・ベータ版を経ずに正式版にする | R11 |
| 8 前提の確かさ | P8 が誤り（確かさ 2）/ GitHub の設定の実物が premises に無い / Q2 が確かさ 2 の P6 と ST61 P5 に乗っている | R4・R6・R16 |

---

## R1. 札を付けられる番号の条件（C6）に、既に札のある番号・HEAD との「移行と送信契約がそろっている」が無い。古い番号へ後から札を付けると、配った DB が分かれる
- 成果物: openspec/changes/st62-promote-labels/premises.md（C6）・openspec/changes/st62-promote-labels/deep-questions.json（Q2 の options[0].gain・Q4）
- 根拠: `tools/check-released-migrations.sh:34-58` は `git tag --merged HEAD --list 'v[0-9]*'` の各印と **HEAD だけ**を比べる。`tools/check-contract-version.sh:118-143` も最後の印と HEAD を比べる。札が 1 つも無い間は移行も封筒も自由に直せる（印 0 個で通る。同 :35-38・:119-120）。開発版に載った移行は `migrations/LINEAGE` で名前と中身を変えられる（`tools/check-nightly-migrations.sh:1-4`）。そのため、番号 0.2.10 と 0.2.20 の間で同じ移行の中身が違うことが起きうる。0.2.20 に札を付けた後で 0.2.10 に札を付けると、両方を入れた DB が分かれる。後から付けた番号が HEAD と違えば、main の CI が直す道の無いまま赤になる（FR-124 ★ 2026-11-21 補足・FR-129）
- kind: irreversible
- loss: exported
- 提案: C6 に機械の関門として足す（札を付ける前に、その番号を札付きとみなして、既に札のある全番号と HEAD を相手に凍結と契約の検査を走らせ、落ちれば何も置かない）。失わない側なので C のままでよい。Q2 の「どれだけ古い番号にも後から札を付けられる」と、Q4 の「古い番号へも動かせる」の得は、この関門で断られる場合を書き足す
- 処置: fixed D2 仮 —— premises.md C6（ラベルを付ける前に、既にラベルのある全番号と HEAD を相手に凍結と契約の検査を走らせ、落ちれば何も置かない）。断る側は失わない。provisional.jsonl に D2 を載せた。spec の段で design に D2（仮）を書く。Q2・Q4 の context に断られる場合を書いた

## R2. 抜け: 最初の本物の札をいつ付けるか。ST62 の完了を確かめる操作そのものが、取り消せない 4 つを一度に起こす
- 成果物: openspec/changes/st62-promote-labels/deep-questions.json（問いが無い）
- 根拠: docs/stories/ST62.md「完了の判定」（本人が札を動かすと配布元に並ぶ）。最初の札では次の 4 つが一度に起きる。(1) 公開する（P1 で今は 0 本）。(2) 送信契約の版 1 を閉じる（FR-130 ★ 2026-11-21、docs/requirements.md:1169）。(3) 移行の凍結が始まる（FR-124 ★）。(4) ST57 の更新の確認（札を読まず、公開されたリリースを全部読む。R4）を持つ組み立てが外に出て、更新しない限り残る。前例: ST52 は確かめを使い捨ての鍵と下書きのリリースで行い、本物の公開を後へ回した（docs/handoff/ST53.md:7・:22「ST52 Task 11」）。`upstream_misses.py report` に族「ST52 の完了の判定が、まだ起きていない本物の操作に乗る」がある
- kind: irreversible
- loss: exported
- 提案: A を足す。「ST62 の確認で本物の番号に札を付けるか」か「下書きか使い捨ての repo で通しを確かめ、最初の本物の札は ST63（更新の確認が札を読む）・ST64（本人の PC と携帯の移り方）の後に本人が付けるか」。前者を選ぶなら、どの番号に付けると契約の版 1 と凍結が決まるかを points に書く
- 処置: escalated Q6 —— deep-questions.json に Q6（A・exported。推奨は使い捨ての場所で確かめ、最初の本物の公開は ST63・ST64 の後）を足した

## R3. 抜け（ST64 との重なり）: 最初の公開リリースが、本人の PC と携帯の 0.1.x に「更新あり」として出る。携帯は上書きできず、入れ直すと未送信を失いうる
- 成果物: openspec/changes/st62-promote-labels/deep-questions.json（問いが無い）・premises.md（C2）
- 根拠: 本人の機器の版の commit（FR-137、docs/requirements.md:1213 以下）。携帯の `dfdec6d15:collector-android/.../UpdateCheck.kt` は、:30 で `/repos/rai-256/ashiato/releases?per_page=20` を読み、:110-117 でタグ名を `nightly` か否かだけに使い、配布物の名前 `ashiato-collector-<版>.apk` の版で比べる。更新の確認は既定で有効（:160 `getBoolean("enabled", true)`）。PC の `de49710d1:crates/update-check/src/lib.rs:10` も同じ道を読む。新しい番号は 0.2.0 から（FR-134 ★）で、0.1.x より新しい。正式な鍵で署名した APK は、debug の鍵の 0.1.0 の上に入らない（FR-137 ★「Android が上書きを拒み、入れ直しになる」）。入れ直す前に未送信を送り切る手順は ST64 の範囲
- kind: irreversible
- loss: discarded
- 提案: 問いを足すか、ST64 へ申し送りを明記する。選択肢は 3 つ。「最初の公開を ST64 の後にする」「0.1.x の確認が拾わない配布物の名前で出す（R4）」「本人に 0.1.x の更新の確認を切ってもらう」。どれを採っても、最初の公開の前に本人の携帯の未送信が 0 件であることを確かめる手順を書く
- 処置: escalated Q6 —— 0.1.x の機器に「更新あり」が出る・携帯の入れ直しで未送信を失いうるを Q6 の points と harm に入れた。移り方の手順は ST64 の範囲で、spec の段で docs/handoff/ST64.md へ申し送る

## R4. 前提が誤り: P8「更新の確認はリリースのタグ名 `v<版番号>` を版として読む」は違う。読むのは配布物（asset）の名前で、C2 の対策はタグ名では効かない
- 成果物: openspec/changes/st62-promote-labels/premises.md（P8・C2）
- 根拠: `crates/update-check/src/lib.rs:93`・`:223-224`（`tag_name` は `nightly` と比べるだけ）・`:231`（`asset_version(component, &asset.name, is_dev)`）・`:302-311`（`ashiato-server-<版>-windows-x86_64.zip`・`ashiato-collector-<版>.apk` から版を読む）。携帯も同じ（R3 の根拠）。番号には `-beta.` が付かない（NFR-25）ので、ベータ版の札だけの番号でも、配布物を素の名前で出せば `candidate_matches`（:292-300）は正式版の候補に数える。対象は 0.1.x と、ST62 で札を付けて配る全部の組み立て（ST63 の組み立てに入れ替わるまで）
- kind: premise
- 提案: P8 を「配布物の名前の版を読む。タグ名と prerelease の旗は見ない」に直し、確かさは試験（`cargo test -p update-check`）で 4 にする。C2 の既定は「ベータ版の札だけの番号の配布物は、今の確認が正式版と読まない名前で出す」にする。あわせて「同じ番号に 2 つ目の札（正式版）を付けたときは、同じ中身を正式版の名前でも置く」と書く。前提を直したうえでなら C のままでよい
- 処置: fixed premises.md P8（配布物の名前を読む、に直した）・C2（配布物の名前を分ける・正式版の名前でも置く）

## R5. 不可逆の記述が誤り: Q1 の推奨「札を付けるときに足す」にも、main に入った変更が鍵を読む道がある。「今の印 v* の公開と同じ守り方のまま」は言い過ぎ
- 成果物: openspec/changes/st62-promote-labels/deep-questions.json（Q1 の options[0].gain・options[1].harm）・premises.md（C5）
- 根拠: C5 は札の操作を GitHub Actions の手動実行（`workflow_dispatch`）にする。手動実行は枝の上で走るので、鍵を置く `release` Environment を「tag `v*` だけ」（`tools/release/check-guards.sh:34-50` が今これを求める）から、main の枝へ開くことになる。承認の後に走る job は、その時の main の workflow と台本（`sign-apk.sh`・`check-vulns.sh` など）を走らせる。機械が merge した PR も入る（CLAUDE.md「見終えた PR は機械が merge」）。承認は実行を通すだけで、中身を読むわけではない。B の harm の when「main に入る PR に鍵を外へ送る手順が紛れたとき」は、A でも札を付けるたびに当たる。違いは、毎回の組み立てで当たるか、承認した回だけ当たるか
- kind: irreversible
- loss: exported
- 提案: Q1 の A に `irreversible`（承認した回に走る main の中身が鍵を読めば外に出る）と harm を足し、gain から「今と同じ」を外す。どの ref の workflow を承認の後に走らせるか（main / 本人しか進められない枝 / 印）を、R6 の問いと一緒に聞く
- 処置: escalated Q1 —— Q1 の A にも irreversible と harm を足し、「今と同じ」を外した。context に「どちらも承認の後は main の中身が走る」を書いた。だれが承認を経ずに公開できるかは Q7。premises.md C5・P5

## R6. 抜け: 承認の守りを移す前提の「判断し直す」が残っている。GitHub の実物には Environment もルールセットも無く、エージェントの token は admin。書く権限があれば承認を経ずにタグと公開リリースを作れる
- 成果物: openspec/changes/st62-promote-labels/deep-questions.json（問いが無い）・premises.md（P10・C4・C5）
- 根拠: 2026-12-03 に、この席（エージェント）の資格情報で確かめた。`gh api repos/rai-256/ashiato/environments` は `[]`、`gh api repos/rai-256/ashiato/rulesets` は `[]`、`gh api repos/rai-256/ashiato --jq .permissions` は `admin:true`。`python3 scripts/imp_ledger.py risks .` は「ST53 IMP-01・IMP-02: 判断し直す（時期 ST54 の上流の合意まで）」を出す。期限は過ぎている。docs/release.md:64「正式な鍵を release に置く前に IMP-01・IMP-02 を判断し直す」。`check-guards.sh:12-33` のルールセットは削除と付け替えだけを見て、作成は見ない（ST52 IMP-01 の経路）。今の更新の確認は、タグ名が `nightly` でない公開リリースなら、どれの配布物でも読む（R4）。そのため Contents の書き込みを持つ token（release.md §3 の差し替え後も持つ）なら、承認の手順を通らずに公開リリースを作れ、PC とサーバの配布物は配る物として読まれる（Windows の配布物には署名の照合が無い）
- kind: irreversible
- loss: exported
- 提案: A を足すか、GO の impact に ST53 IMP-01・IMP-02 を ST62 で判断し直すものとして載せる。聞くことは「札の記録（C1）と公開リリースを作れる者を、承認を経た手順だけに限るか（タグの作成を拒むルールセットと、承認の後にだけ開く書き込みの資格情報。本人が GitHub で設定する）」。premises に GitHub の設定の実物（Environment・ルールセット・token の権限）を 1 行足す
- 処置: escalated Q7 —— deep-questions.json に Q7（A・exported。最初の公開の前に Environment・ルールセット・管理者権限を設定で塞ぐか）を足した。premises.md P11（gh api で確かめた実物。確かさ 5）

## R7. 抜け: C1 の記録に「札を付けた日時」が残る形を決めていない。今の衛星の API の検査は、印の日付を「最初に配った日」として読む
- 成果物: openspec/changes/st62-promote-labels/premises.md（C1・P9）
- 根拠: `tools/check-satellite-contract.sh:427-444`（`first_distribution`）は `git tag --list 'v[0-9]*'` を数える。日付は、注釈つきの印なら作った日と commit の日の遅い方、軽い印なら commit の日。これを FR-95「前の版を 6 か月以上並べる」（docs/requirements.md:935）の起点にする（同 :459-470）。下書きに長く残した番号へ後から札を付けると、軽い印では commit の日が起点になり、実際に配った日より早く前の版を外せてしまう。P9 はこの 3 つ目の検査を挙げていない。C1 の記録の名前が `v[0-9]*` でなければ、この検査は「配った印が無い」で外す作業を全部断る（失わない側だが、気づかれない）
- kind: irreversible
- loss: uncaptured
- 提案: C1 の既定に「注釈つきの印（作った日時と、正式版・ベータ版のどちらの札かを持つ）」と「凍結・送信契約・衛星の契約の 3 つの検査が数える名前」を書く。P9 に `check-satellite-contract.sh` を足す。失わない側なので C のままでよい
- 処置: fixed D1 仮 —— premises.md C1（注釈つきのタグで日時とラベルを持つ・3 つの検査が数える名前）・P9（衛星の API の検査を足した）。日時を残す側を選んだので失わない。provisional.jsonl に D1 を載せた

## R8. 既存コードが FR-127 と C1・C7 に合わない箇所（design で受ける。問いは要らない）
- 成果物: openspec/changes/st62-promote-labels/premises.md（C1・C3・C7）
- 根拠: (1) `tools/release/check-artifacts.sh:184-187` は、正式版とベータ版の検査（`--allow-debug-key` なし）で `SOURCE.txt` に `Ref: v<版>` を求める。番号の組み立ては `Commit: <40 桁>`（同 :326）で、FR-127 ★ 2026-11-21 は正式版・ベータ版も commit で示すとする。今の公開の検査（`release.yml:117-118`）を流用すると落ちる。(2) C1 の記録を `v<番号>` にすると、`release.yml:2-4`（`push: tags: ['v*']`）が残っている間は、記録の印の push が組み直しと公開を起こす（同じ番号で中身の違う物ができる）。(3) 下書きには debug の鍵で署名した APK が `ashiato-collector-<番号>.apk` の名前で並ぶ（`number.sh:57-65`）。下書きをそのまま公開に変えると、この APK が正式版の名前で外に出る。`number.sh place` は下書きでない release を「何も置かない」で止める（:96）
- kind: technical
- 提案: C1・C7 に「`release.yml` を外すのは、記録の印を初めて push する変更と同じ change」と書く。C2・C3 に「公開リリースは下書きと別に作り、置くのは正式な鍵で署名した APK と Windows・Linux の配布物だけ」と書く。`check-artifacts.sh` の正式版・ベータ版の `SOURCE.txt` の規則は FR-127 ★ 2026-11-21 に合わせる
- 処置: fixed premises.md C1（release.yml を外すのは記録のタグを初めて push する change と同じ）・C2（公開リリースは下書きと別に作り、debug の鍵の APK を置かない・SOURCE.txt の規則を FR-127 に合わせる）

## R9. 抜け: 札を付ける時点の脆弱性の検査の範囲と、例外の表をどの木から読むか。今は main の全体の検査が落ちていて、このままではどの番号にも札を付けられない
- 成果物: openspec/changes/st62-promote-labels/premises.md（C6）・deep-questions.json（問いが無い）
- 根拠: 2026-12-03 に `tools/check-vulns.sh` を走らせると rc=1 だった。cross-spawn 7.0.6（GHSA-ghv9-86vm-4v8m）と minimatch 10.2.6（GHSA-c859-jr93-m5j4）が落とした。どちらも web の開発用の依存（eslint）で、配布物には入らない（`openspec/changes/ch27-cross-spawn-upgrade/proposal.md:30-41`）。例外は木の中の `osv-scanner.toml` に 90 日以内の期限付きで置く（`tools/check-vulns.sh:16`）。番号の木の表を読むと、例外の期限が切れた古い番号には札を付けられない。main の HEAD の表を読むと、機械が merge した PR で足した例外がそのまま通る。FR-135 ★ の「脆弱性の関門（組み立ての前の依存の検査）」は範囲を決めていない
- kind: daily
- 提案: 推奨付きの B を足す。聞くことは「検査の範囲は配る物に入る依存だけか、全部か」と「例外の表は番号の木か HEAD か」。あわせて C5 に「承認を待つ画面（run の名前・要約）に、札・番号・効いている例外の一覧を出す」を足す（どれも失わない側）
- 処置: fixed D5 仮 —— deep-questions.json Q8（B。推奨は配る物に入る依存だけ・例外は main の表）を足した。premises.md P12・C5（承認の画面に効いている例外を出す）。spec の段で design の D5（仮）に Q8 の答えと反転条件を書く

## R10. 分類違い: Q2 は失わない側（全部残す）が安く、範囲も要件も変えない。人間に問う A でなく、仮で進める型。得の書き方と、乗っている前提の確かさにも問題がある
- 成果物: openspec/changes/st62-promote-labels/deep-questions.json（Q2）
- 根拠: CLAUDE.md の進め方の要点（失わない側が高くつかず・範囲を越えず・要件を変えないなら AI が仮で進む）。Q2 の推奨の代償は月に約 1.7 GB（P7）で、配布元は全体の量に上限を書いていない（P6）。消し方は要件の本文に無く、docs/handoff/ST62.md の R3 の申し送りだけ。ST61 D1（仮）も同じ「全部残す」を、反転条件「置き場の上限に当たる」付きで既に採っている。得の「どれだけ古い番号にも後から札を付けられる」は、R1（凍結と契約がそろわない）と R9（例外の期限）で成り立たない場合がある。「比べるために古い組み立てを入れ直せる」は、正式版の系統の PC の上では FR-136 が止める。harm.who の「下書きは書ける人にしか見えない」は ST61 P5（確かさ 2。ST61 tasks 12.1 は未完）に乗り、ST62 の premises に無い。P6 も確かさ 2（「上限が書かれていない」は上限が無いことと同じではない）
- kind: irreversible
- loss: discarded
- 提案: Q2 を問いから外し、design の D（仮）「全部残す。反転条件: 置き場の上限・一覧の遅さに当たったら、消し方をそのとき聞く」に移す。残す場合は、得から「どれだけ古い番号にも」を外し、R1・R9 の断られる場合を書く。ST61 P5 を premises に写す
- 処置: escalated Q2 —— story-upstream の規則（要件本文・ブリーフが保存期限または期限切れ削除を求める場合は C にしない）に当たり、ブリーフの宛てられたもの docs/handoff/ST62.md:5「消し方（何日・何個を残すか、札を付けた番号を残すか）は決めていない…この Story で決める」が求めているので、A のまま本人に聞く。指摘の後半は直した: 得から「どれだけ古い番号にも」「入れ直せる」を外し、断られる場合を context に書いた。ST61 P5 は premises.md P13 に写し、loss を載せていない

## R11. 前提が誤り・族の抜け: Q4 は ST63 の更新の確認（追う札を見る）を前提にしている。ST62 の間に配る組み立ては札を見ないので、札を戻しても悪い版は届き続ける。兄弟の「公開を取り下げる」が一覧に無い
- 成果物: openspec/changes/st62-promote-labels/deep-questions.json（Q4 の context・options[0].gain、Q5 の points[0]）
- 根拠: Q4 の context は「更新の確認は札の番号が今の版より新しいかを見る（FR-112）」とする。FR-112 の札を読む形は ST63 の範囲（docs/stories/ST63.md）。今の確認（`crates/update-check/src/lib.rs:211-245`）は、公開されたリリースの配布物の版の最大を取る（R4）。C1・C2 は札を付けた番号の公開リリースを消さないので、正式版の札を 0.5.3 へ戻しても、0.1.x と ST62 で配った組み立てには 0.5.5 が「更新あり」で出続ける。同じ族の兄弟のうち、次の 3 つが一覧にも premises にも無い。「公開した版を取り下げる（公開リリースを消すか下書きへ戻す。記録の印は残す）」「札を外す（どの番号も指さない）」「ベータ版を経ずに正式版の札を付けてよいか」
- kind: premise
- 提案: Q4 の得に「ST63 の組み立てに入れ替わるまでは効かない」と書く。取り下げを推奨付きの B として足す（記録の印を残せば失うものは無い）。ベータ版を経ない正式版は B か C（FR-135 は「できる」で、必ずとは言っていない）
- 処置: fixed deep-questions.json Q4（ST63 の組み立てからしか効かないを points・gain・context に書いた）・Q9（B。取り下げ）・premises.md C8（ラベルを外す・ベータ版を経ない正式版）

## R12. Q3 の「どちらを選んでも後で別の出し方を足せる」に、足すときに守りが外れる箇所が書かれていない
- 成果物: openspec/changes/st62-promote-labels/deep-questions.json（Q3 の why・options[1].cost）
- 根拠: 凍結と契約の検査は `git tag --merged HEAD` で数える（`tools/check-released-migrations.sh:34`・`tools/check-contract-version.sh:118`）。main から分かれた枝の commit に付けた記録は、main の CI で数えられない（族「配った印の数え方が、木の見え方で変わる」）。携帯の versionCode は `左×10,000,000 + 真ん中×10,000 + 右` で、番号の間に空きが無い（ST61 design D3）。最初に配った後は値を減らす式にできない（FR-134 ★ 2026-11-23）
- kind: technical
- 提案: Q3 の B の cost に「枝の記録は今の検査に数えられないので、検査の数え方も枝へ広げる」と「配った後の versionCode は空きを作る式へしか変えられない」を足す。分類（open・推奨は main で直す）は今のままでよい
- 処置: fixed deep-questions.json Q3（why に手当てが要ると書き、B の cost に凍結の検査の広げ方と versionCode の空きを足した）

## R13. 抜け（ST64 との波及）: C3「同じファイルを使う」で、FR-136 の「札を付けるときに配布物へ記しを足す」案が、ST62 で札を付けた番号には使えなくなる
- 成果物: openspec/changes/st62-promote-labels/premises.md（C2・C3）
- 根拠: FR-136 の未決（docs/requirements.md:1210-1212）は「配布元に問い合わせるか、札を付けるときに配布物へ記しを足すか。期限: この改訂を受ける Story の design」とし、記しの案は「FR-135 の組み直さずにと指紋に当たる」とする。ST62 は記しを足さずに公開する。公開した配布物は後から書き換えられない。ST64 が記しの案を採ると、ST62 で札を付けた番号を入れる側が断るか、別の扱いが要る
- kind: conflict
- loss: exported
- 提案: C3 に「ST62 は記しを足さない。ST64 は記録（C1）か配布元への問い合わせで札の有無を知る形を受ける」と書き、docs/handoff/ST64.md へ申し送る。ST64 の選択肢を今ここで狭めてよいかを人間に聞くなら、B として足す
- 処置: escalated Q10 —— 2026-12-03 の merge gate で別の席が仮の D3 を否とした（provisional-review.md D3）ので、第 2 回 Q10 で本人に返した。本人の答え（2026-12-04）は「足さない（最初の公開は ST64 の後なので外に出ない）」で、design D3 に写した。もとの処置: fixed D3 仮 —— premises.md C3（ST62 は記しを足さない。ST64 は記録 C1 か配布元への問い合わせでラベルの有無を知る形を受ける）。記しを足さない側は配布物を変えないので失わない（記しの案は ST64 の design がまだ選べる。ST62 でラベルを付けた番号だけ記録で判定する）。provisional.jsonl に D3 を載せた。spec の段で docs/handoff/ST64.md へ申し送る

## R14. Q1 の要点に、要件が挙げている FR-136 との結び付きが無い
- 成果物: openspec/changes/st62-promote-labels/deep-questions.json（Q1 の points・options[1].harm.link）
- 根拠: FR-136（docs/requirements.md:1209）「C-01 は Android が入れるので、こちらからは止められない（署名の鍵が違えば Android が止める —— FR-135 の未決とつながる）」。B（main で署名する）を選ぶと、札の無い番号の APK も下書きの中で正式な鍵の署名を持つ。そうなると、正式版の携帯の上に札の無い APK が入る（2026-11-19 の事故と同じ形の携帯版）
- kind: conflict
- 提案: Q1 の B の harm.link に「札の無い組み立てが正式版の携帯の上に入るのを、Android の署名の照合で止められなくなる（FR-136）」を足す
- 処置: escalated Q1 —— Q1 の B の harm.link に FR-136（ラベルの無い APK も正式な鍵を持ち、Android の署名の照合で止められない）を足した

## R15. 抜け（日常）: 「本人の操作 1 つ」が、C5 では手動実行と承認の 2 つになる。だれが起こし、承認の画面で何が見えるかが決まっていない
- 成果物: openspec/changes/st62-promote-labels/premises.md（C5）
- 根拠: FR-135「札を動かすのは本人の操作 1 つ」。C5 は、手動実行（札と番号を選ぶ）の後に、`release` Environment の承認を押すまで止まる形。承認は、承認の要る job まで run が進んでから押せる（release.yml では `vulns`・組み立ての後の `publish`）。手動実行はエージェントの token（Actions の書き込み）でも起こせる
- kind: daily
- 提案: 推奨付きの B を足す。「本人の 1 つの操作を承認に置き、起こすのはエージェントか操作盤でもよいとするか」。承認の要る job を run の先頭に置き、run の名前に札と番号を出す（承認の画面で、何を承認するかが見える）
- 処置: fixed D4 仮 —— premises.md C5（本人の操作 1 つは承認。起こすのはだれでもよい・承認の job を先頭に置き run の名前にラベルと番号を出す。反転条件: 本人が起こすのも本人だけを求める）。spec の段で design の D4（仮）に書く

## R16. 前提の確かさ: 取り消せない問いが、確かさ 4 未満の前提に乗っている。外の設定の前提も premises に無い
- 成果物: openspec/changes/st62-promote-labels/premises.md
- 根拠: P8（確かさ 2）は誤り（R4）で、C2 が乗る。P6（確かさ 2。公式文書に書かれていないことの読み）に、loss を持つ Q2 が乗る。Q2 の harm.who は ST61 P5（確かさ 2。ST61 tasks 12.1 は未完）に乗り、ST62 の premises に無い。P5（確かさ 3）に、loss を持つ Q1 が乗る（悪用は試せないので 3 のままでよいが、R5 の A 側にも同じ経路がある）。P2・P10 は repo の台本を読んだだけで、GitHub の実物（Environment・ルールセット・token の権限）は確かめていない。実物は R6 のとおり、どれも無いか想定と違う
- kind: premise
- 提案: premises に P11「GitHub の Environment・ルールセット・token の権限の実物」（`gh api` で確かめる。確かさ 5）を足す。P8 を試験で 4 にする。ST61 P5 を写し、Q2 を仮に移す（R10）なら、それに乗る決定が無いことを書く
- 処置: fixed premises.md P8（中身を直した。試験は回していないので確かさ 2 のまま。P8 に乗るのは C2 と B の問いだけで loss は無い）・P11（実物で 5）・P13（ST61 P5 を写した）。P6 に乗る Q2 の loss は「消す側」にあり、P6 の確かさは推奨（残す側）の代償にしか効かない

## R17. 開発の文になっていない: 問いの本文がハーネスの内部の呼び名（札・印・扉）と、説明の無い番号（FR-112・ST52 IMP-01）を使っている
- 成果物: openspec/changes/st62-promote-labels/deep-questions.json（Q1〜Q5 の decide・points・options の label・gain・cost・harm、図の文字）
- 根拠: `.claude/skills/story-upstream/SKILL.md:27-31`（席・札・印・扉などは資料に持ち込まない。要件に独自の語があっても、新しく書く文はふつうの語で書く）。Q1 の points[0]・options[0].gain は「印 v*」（Git タグ `v*`）、Q1 の why・harm.link は「扉 34」、Q1 の harm.unknown は「ST52 IMP-01」、Q5 の points[0] は「FR-112」をその場で言い換えていない。Q2〜Q5 の decide・label は「札」（チャンネルのラベル。どの版番号を指すか）を説明なしに使う。`scripts/wording.py` はどれも拾わない（網の外）
- kind: technical
- 提案: 「印」は「Git タグ」に直す。「札」は初出で「チャンネルのラベル（正式版・ベータ版がどの版番号を指すか）」と書き、以降は「ラベル」にする。「扉 34」は「アプリ識別子と署名鍵の決定」にする。FR-112 と ST52 IMP-01 は、points・harm の中で中身を 1 文で書く
- 処置: fixed deep-questions.json 全体（「札」→ チャンネルのラベル（初出で説明）、「印」→ Git タグ、「扉 34」→ アプリ識別子と署名鍵の決定、FR-112・ST52 IMP-01 は中身を文で書いた）

---

手順のうち該当なしのもの: 無い（1〜8 のどれにも指摘がある）。
問い自体に「不要」は無い。Q3・Q5 は要件の未決（Q3）と ST63 への受け渡し（Q5）で、推奨付きの B のままでよい。Q1 は要件の未決を閉じる（要件の本文が変わる）ので A でよい。ただし R5 の記述の直しが要る。
