# CH46 深掘りの問いの独立検査（deep-review）

対象: `openspec/changes/ch46-production-like-runtime-tests/deep-questions.json`（Q1〜Q10）
材料: `docs/changes/CH46.md`・`lane-verdict.json`・`premises.md`・CH28/29/33/34/35/37/44 の依頼・`docs/brief.md`・既存の道具とコード。
手順 1〜8 は、問いの一覧を読む前に行い、その後で突き合わせた。

## 手順ごとの記録

- 手順 1（要件どうしの衝突）: `satisfies: []`。依頼の本文どうしで 1 件ある —— 「Windows が要るものは Windows で走らせる物（作業箱の host_only）」（CH46.md:49）と、
  host_only がホスト＝本番が動いている本人の PC で走ること（`.harness2/README.md:640-657`）と、既存の Windows の台本が本番の置き場を壊すこと（R1）。
  もう 1 件は「実際に動かす試験」と「数分を超えるものは夜間」の間（PC の送信の間隔が実時間を決める。R2・R3）
- 手順 2（扉の幅）: Story の扉は無い。ブリーフの戻せない扉のうち「外への公開」が Q4・Q5 に当たる（Q4・Q5 で扱われている）。ほかは該当なし
- 手順 3（新たに立つ一方通行）: (a) 統計を公開の repo に出す（Q4 にある）、(b) 本番の記録を AI が読む経路（Q5 にあるが記述が足りない。R14）、
  (c) 本番の写しを開発の環境へ戻す（Q5 にある）、(d) **ホストで走る Windows の試験が本番の置き場・本物の収集アプリに触る**（一覧に無い。R1）。
  列の型・保存形式・鍵の計算に当たるものは無い（この change は DB の形も送る形も変えない）
- 手順 4（日常）: Sandbox の窓が本人の画面に出る（Q2 にある）、受け皿の issue の数（Q9 にある）。Sandbox の取り合いは Q2 にあるが、推奨の時機と重なる（R5）
- 手順 5（既存のコード）: `sandbox-probe.sh` は Sandbox を起こせないとき rc=0 で終わる（R10）。`nightly.yml` は試験を 1 本も走らせず、予定の実行が組まない日がある（R9）。
  PC の送信は 5 分に 1 束（R2）。6 時間の知らせに差し込みが無い（R4）。携帯の経過の時計は壁時計を進めても進まない（R3）。既存の試験が 7 件のうち 5 件を持つ（R6）
- 手順 6（過去の取りこぼし）: 当てはまったのは #96「判定を台本に預けたときの、入力が空のときの結果」（R10）、#88「CI 前には実地結果を完了証跡にできない」（R16）、
  #57「止めたことを本人がどう知るか」（R9）、#127「配った前の版が関わる道」（R12）、#40「写しに本物の記録が入るか」（Q5 にある）、#132「外へ出ないを言うとき全区間の網の状態」（R11）、
  #3/#20/#52（時計の族。R3）、#22（ふだんと最大の量。Q6 にある）。ほかの観点は、この change が DB の形・画面・仮の台帳に触れないので当てはまらない
- 手順 7（族の網羅）: Q7（6 時間を待つ）は「試験の中で時間を進める」族の 1 件（R3）。Q9（夜間が落ちた）は「試験の結果が本人に届かない」族の 1 件（R9）。
  Q1 の CH37（すぐ起こし直す）は「どこで殺すか・いつ起こすか」族の 1 件（R13）。Q2 の網を切る前提は「まっさらな Windows の違い」族の 1 件（R11・R12）
- 手順 8（前提の確かさ）: Q5（`exported`）が確かさ 2 の前提に乗る（R15）。Q7・Q6 の費用が `premises.md` に無い外の形式（GitHub Actions の上限・課金）に乗る（R4）

---

## R1. host_only の Windows の試験が、本番の入った本人の PC の置き場と本物の収集アプリに触る経路を、問いにも仮の決定にもしていない
- 成果物: openspec/changes/ch46-production-like-runtime-tests/deep-questions.json
- 根拠: docs/changes/CH46.md:49（Windows が要るものは host_only）/ .harness2/README.md:640-657（host_only はホストで直に走る。11-07 に試験の `pgrep -f "/"` が利用者の全プロセスに当たった）/ tools/workbox.json:25-34（`install-check.sh`・`sandbox-probe.sh`・`powershell.exe`・`cmd.exe` が host_only）/ tools/release/install-check.sh:362（`STATE='C:/ProgramData/ashiato'`。zip を渡すと守りなしで本番と同じ置き場にインストールし、repair で合言葉を作り直す。2024-2030 行に「本番が入っていれば断る」守りが無い）/ tools/release/soak-install.sh:50,586（`taskkill.exe /F /IM ashiato-collector-windows.exe` と名前で殺す）/ docs/release.md:226-240（AI が同じ PC から本番のサービスを読み取りで確かめている）/ deep-questions.json:241（Q7 の context に「本人の PC の上の収集アプリやサーバには触れない」が 1 行あるだけ）
- 重さ: 高
- kind: conflict
- loss: discarded
- 提案: 「Windows の試験は Sandbox か CI の runner の中だけで走り、本番のサービス（`ashiato-server`・`ashiato-db`）が入った PC では断る（rc≠0）」を問いか仮の決定として立てる。依頼の「Windows で走らせる物」を CI の `windows-latest` まで含むと読むのか、本人の PC だけと読むのかもここで決める。Q7 の context の 1 行は、この項目へ移す。
- 処置: escalated —— A の問い Q11 として本人に返した。A の問い Q11（loss: discarded）を足した。Q7 の context の 1 行は Q11 へ移した。本番がこの PC にあることは premises に確かさ 5 で足した（`/mnt/c/ProgramData/ashiato` がある）。

## R2. Q6 の費用「数分から十数分」は誤り。本物の PC の収集アプリは 5 分に 1 束（200 件）しか送らないので、推奨の量だと約 6 時間かかる
- 成果物: openspec/changes/ch46-production-like-runtime-tests/deep-questions.json
- 根拠: crates/collector-windows/src/runtime.rs:58（`SEND_INTERVAL_SEC = 300`、差し替える差し込みは無い）/ runtime.rs:1103-1115（1 回の契機で 1 回送る）/ crates/collector-windows/src/sender.rs:17（`MAX_BATCH = 200`）/ docs/changes/CH34.md:32,36（200 件・5 分。1 回の契機で要求は 1 つまで）/ deep-questions.json:214（Q6 A の cost）/ tools/smoke.d/202612051300_ch34-send-byte-limit.sh:5-6（既存の CH34 の縦串は本物の収集アプリでなく、送信を直に回す example で流している）
- 重さ: 高
- kind: technical
- 提案: Q6 A（7,013 行 × 2 ≒ 14,000 行 → 70 回 × 5 分 ≒ 5.8 時間）の cost を直す。あわせて「PC の溜まりを、本物の収集アプリで流すか（実時間）／送信を直に回す道具で流すか（数分。本物の起動の経路は通らない）／試験の組み立てに間隔の差し込みを足すか（製品のコードに触る）」を Q6 の兄弟の問いにする。Q6 の point「本番の今の DB の大きさの上に積んで通す」も、その大きさが CI の runner（ディスク）や作業箱（`tools/workbox.json` の `tmp_size: 4g`・`memory: 6g`）に収まるかを `premises.md` に置いてから書く。
- 処置: fixed deep-questions.json —— Q6 の要点と A の代償を直し、5 分に 1 束で数時間かかることを書いた。流しきり方は Q7 で問う。

## R3. Q7 は「試験の中で時間を進める」族の 1 件（CH35 の 6 時間）しか問わず、同じ族の兄弟（CH33 の 90 日・PC の 5 分の間隔・CH34 の 24 時間ごとの送り直し）が無い
- 成果物: openspec/changes/ch46-production-like-runtime-tests/deep-questions.json
- 根拠: collector-android/app/src/main/kotlin/dev/ashiato/collector/AgeClock.kt:71-95（同じ起動の間は単調時計の差で進み、壁時計を進めても経過は増えない。起動をまたぐ 30 日を超える空白は数えない）/ deep-questions.json:23（Q1 の CH33「90 日より古い未送信を本番の量で積み」の作り方が無い）/ docs/changes/CH34.md:45（1 件の束の 413 は 24 時間ごとに送り直す）/ runtime.rs:58 / CH37.md:21（前の版は 150 秒の窓）
- 重さ: 高
- kind: technical
- 提案: Q7 を族の問いに広げる:「時間で動く振る舞い（6 時間の知らせ・90 日の保持・5 分の間隔・24 時間の送り直し）を、実時間で待つ／積んだ時刻の控えを古くした状態を置いてから配る組み立てを起こす／試験の組み立ての差し込みで縮める、のどれで試すか」。CH33 はエミュレータの時計を動かしても 90 日にならないことを context に書き、「当たらない（時間の型で、3 種のどれでもない）」も Q1 の選択肢に入れる。
- 処置: fixed deep-questions.json —— Q7 を「時間のかかる場面の起こし方」に作り直し、family に 6 時間・90 日・5 分の間隔・24 時間の送り直しを並べた。CH33 は年齢の控えを古くする作り方に直した（Q1 の context）。

## R4. Q7 の前提が誤り。A は製品のコードに新しい差し込みが要り、B は GitHub の job の上限を越え、「無料の枠」はどこにも根拠が無い
- 成果物: openspec/changes/ch46-production-like-runtime-tests/deep-questions.json
- 根拠: crates/collector-windows/src/unsent_notice.rs:24（`UNSENT_NOTICE_AFTER = 6 時間` は定数。`grep -rn ASHIATO_COLLECTOR_TEST_ crates/collector-windows/src` の 10 個の差し込みに、この閾値を縮めるものは無い）/ deep-questions.json:237（「既に試験だけの差し込みがある」）/ lane-verdict.json の declared.paths（`crates/**/src` を含まない）/ deep-questions.json:252（「6 時間以上」「無料の枠」）/ premises.md（GitHub Actions の job の上限・公開の repo の課金の行が無い）/ crates/collector-windows/src/outbox.rs:119-140（最も古い未送信は積んだ時刻の控えから取る）
- 重さ: 中
- kind: premise
- 提案: A の cost に「製品のコード（`unsent_notice.rs`）に試験の組み立てだけの差し込みを足す。宣言した触る範囲の外」を書く。B は「GitHub が持つ runner の 1 つの job は 6 時間までなので、1 つの job では走らない」と直し、「無料の枠」は `premises.md` で確かめるまで外す。C として「積んだ時刻の控えを 7 時間前にした未送信を置いてから、配る組み立てを起こす（製品のコードに触らず、待たない）」を足す。
- 処置: fixed deep-questions.json —— Q7 の A を「状態の控えを古くして置く（製品のコードを変えない）」にし、B（差し込みを足す）は製品のコードに触れると書いた。C に job の上限を書き、「無料の枠」を消した。

## R5. Q2 の context「確認バッチの準備は配る形の zip を組む」と、A の gain「本人が入れる前の zip そのもの」は、どちらも今のコードと合わない
- 成果物: openspec/changes/ch46-production-like-runtime-tests/deep-questions.json
- 根拠: deep-questions.json:54,58 / tools/verify-prep.sh:39-58（組むのはサーバのバイナリ・画面・debug の APK だけ。zip は組まない）/ openspec/changes/ch21-trial-use-before-verify/premises.md:35（zip は CI の `package-windows` が組み、確認バッチの準備はその CI より前に走る。手元で zip 全体を組めるかは確かめていない）/ `git show feat/ch21-trial-use-before-verify:tools/tsukau/build-pc.sh`（手元で組むのは CH21 が足す部品で、上限は `BUILD_LIMIT_S=2400`）/ docs/release.md:277-279（本人が入れるのは CI が組んだ配布物）/ CH21 premises.md:39（録画は動いている Sandbox を止める）
- 重さ: 中
- kind: premise
- 提案: A の前提を「CH21 の `build-pc.sh` で手元で組む（最大 40 分。CI が組む配布物とは別に組んだもの）か、CI の成果物を落として入れる」と書き直す。gain から「そのもの」を外す。A の cost に「同じ確認バッチの準備で、CH21 の試用の席と録画が同じ 1 つの Sandbox を使うので、順番を決める必要がある」を足す。
- 処置: fixed deep-questions.json —— Q2 の要点と context を直した（zip は CI がその commit で組んだものを取る。verify-prep は組まない。CH21 の席と録画と順に並べる）。

## R6. Q1 の points は、既存の試験が持つ過去の不具合を 2 件（CH44・CH37）としているが、実際は 5 件ある
- 成果物: openspec/changes/ch46-production-like-runtime-tests/deep-questions.json
- 根拠: deep-questions.json:16 / tools/release/install-check.sh:102（CH29 の「設定が無ければ状態の置き場の media に置く」。CI の `install-windows` で実地に走る。.github/workflows/ci.yml:794）/ tools/smoke.d/202612051300_ch34-send-byte-limit.sh:3（CH34 の 2.5 MB）/ crates/collector-windows/tests/runtime_windows.rs:1743（CH35 の途切れの通知）/ runtime_windows.rs:2806 と tools/release/soak-install.sh:15（CH37 の強制終了と 5 秒後の起動）
- 重さ: 中
- kind: premise
- 提案: points を「CH29・CH34・CH35・CH37・CH44 は直した change が置いた試験がある。それが本番相当の環境で通っているかは別（例: CH29 は CI の Windows、CH34 は送信を直に回す道具）」に直す。B の cost も 5 件で書き直す。
- 処置: fixed deep-questions.json —— Q1 の context に既にある試験の 5 件を正しく並べた。

## R7. Q1 の軸（既存の試験がある件を「当たらない」としてよいか）は依頼から一意に決まり、人間に問う幅が無い
- 成果物: openspec/changes/ch46-production-like-runtime-tests/deep-questions.json
- 根拠: docs/changes/CH46.md:20（「どの試験も」戻した版で落ちることを証拠にする）/ CH46.md:46-48（その種に当たるものは戻した版で落ちることを示し、当たらないものは理由を書く。「当たらない」は型が合わないことで、既に試験があることではない）/ CH37 は第 3 種の名前どおりの型、CH44 はインストールの型
- 重さ: 中
- kind: defer
- 提案: Q1 の A/B を外し、振り分けは AI が仮で決める（出所: CH46.md の「どこまで」）。本当に幅が残る CH33（時間の型。R3）だけを「第 2 種に当てる／当たらないとして理由を書く」の問いにする。
- 処置: fixed deep-questions.json —— Q1 を CH33 の当て先だけの問いにし、ほかの 6 件は「決めたこと（依頼から）」として context と図に出した。

## R8. Q9 は依頼と価値観から一意に決まる。B は依頼の「受け皿に置く」と、CH35 で直した型に食い違う
- 成果物: openspec/changes/ch46-production-like-runtime-tests/deep-questions.json
- 根拠: docs/changes/CH46.md:28（試験が新しい不具合を見つけたら受け皿に置く）/ docs/brief.md の価値観 1（止まったら本人に届く形で知らせる。2026-12-05）/ .github/workflows/vulns-nightly.yml:47-66（夜の検査が落ちたら issue を開く、前からある形）/ deep-questions.json:307（B の cost が自分で「CH35 と同じ型」と書いている）
- 重さ: 低
- kind: defer
- 提案: Q9 は問いから外し、A を仮の決定にする（出所: CH46.md:28 と brief の価値観 1）。空いた枠は R9 の兄弟（走らなかった・Sandbox の側で落ちた）に使う。
- 処置: fixed deep-questions.json —— 落ちたときの受け皿は依頼から決まるので問いから外し、Q9 の family の兄弟に「決めたこと」として出した。

## R9. 「試験の結果が本人に届かない」族のうち、Q9（夜間に落ちた）しか無い。夜間が走らない日と、本人の PC の Sandbox の試験が落ちた・走らなかった場合が無い
- 成果物: openspec/changes/ch46-production-like-runtime-tests/deep-questions.json
- 根拠: .github/workflows/nightly.yml:8-95（組み立てと公開だけで、試験の job が 1 つも無い）/ tools/release/version.sh:151-162（新しい番号が無いか、`ASHIATO_NIGHTLY_PUBLISH` が on でない予定の実行は `build=no`。その下に試験を下げると走らない）/ deep-questions.json:58（Q2 A は確認バッチの準備で走るが、落ちたときに準備を止めるか・どこに出すかが無い）
- 重さ: 中
- kind: daily
- 提案: Q9 を族の問いにする: (1) 夜間に落ちた、(2) 夜間が走らなかった（組まない日・予定の実行が止まった）、(3) 本人の PC の Sandbox の試験が落ちた、(4) Sandbox を起こせず走らなかった。それぞれ本人に何が届くかを決める。「夜間」を `nightly.yml` の組み立てに下げるのか別の workflow にするのかも、ここか Q6 の context に書く。
- 処置: fixed D11 仮 —— Q9 を「走らなかったとき」の問いにし、夜間に落ちた・Sandbox の試験が落ちた・走らなかったの 3 つを family にした。夜間は組む条件に関わらず走らせると context に書いた。

## R10. 土台の `sandbox-probe.sh` は Sandbox を起こせないとき rc=0 で終わる。「走らなかったのに通った」の扱いを決める項目が無い
- 成果物: openspec/changes/ch46-production-like-runtime-tests/deep-questions.json
- 根拠: tools/release/sandbox-probe.sh:8-11（`powershell.exe` が無い → `UNAVAILABLE` で exit 0）/ sandbox-probe.sh:44-46（同梱の PostgreSQL が無い → exit 0）/ sandbox-probe.sh:51-57（結果を回収できない → exit 0）/ deep-questions.json:92（Q3 B がこれを土台にする）/ `python3 scripts/upstream_misses.py report` の「判定を台本に預ける決めでは、入力が空のときの結果を Scenario に書く」
- 重さ: 中
- kind: technical
- 提案: 「Sandbox を起こせない・結果を回収できないときは、通った（rc=0）と別の終了コードで落とす（`tools/usage-volume.sh` の rc=2 と同じ分け方）」を仮の決定にし、Q3 の context に書く。CH28 の型は、これが黙って通ると今と同じく本番まで抜ける。
- 処置: fixed deep-questions.json —— Q9 に含めた（sandbox-probe.sh が rc=0 で終わることを要点に書いた）。

## R11. 「Sandbox は網を切って起こす」が、問いにならずに Q2 の points で決まっている。網を切ると外への接続で初めて出る型が試験から外れ、切った Sandbox で中のサーバに届くかも確かめていない
- 成果物: openspec/changes/ch46-production-like-runtime-tests/deep-questions.json
- 根拠: deep-questions.json:47（「どの案でも網を切って起こす」）/ deep-questions.json:86（Q3 の context は「網を切って起こす（Q2）」と、決めた先を Q2 としているが、Q2 に選択肢が無い）/ openspec/changes/ch21-trial-use-before-verify/premises.md:43（更新係の panic #329 は外への HTTPS の握手で初めて起き、外を塞いだ CI を素通りした）/ 同 :31（網をつないだ Sandbox は私設網と本人の Windows に届く。確かさ 5）/ 同 :37（外を塞いだ Sandbox で中のサーバと収集アプリが loopback で通じるかは確かさ 1）/ CH46 の premises.md に網の行が無い
- 重さ: 中
- kind: conflict
- 提案: 網を独立の項目にする:「切る（外と私設網に出ない。外への接続で出る型は捕まえない）／外だけつなぎ私設網と手元の網を塞ぐ（CH21 の `block.ps1`。塞げるかは確かさ 1）」。どちらでも、網を切った Sandbox の中で PC の収集アプリからサーバに届くことを premises の行にして、下流の最初に確かめる。
- 処置: fixed D5 仮 —— 問いにはしない。網を切るのは既定を厳しい側にする選び方で、外への接続の型は網につなぐ CH21 の試用の席が見る。Q2 の context に理由と、網を切って中で通じるかは下流の最初に確かめることを書いた。spec の段で design の D に残す。

## R12. 「まっさらな Windows」の範囲で、新しく入れる場合しか扱っていない。本人の PC と同じ前の版から上げる場合が問いに無い
- 成果物: openspec/changes/ch46-production-like-runtime-tests/deep-questions.json
- 根拠: docs/changes/CH44.md:16,32（違反は既に入っている本番の PC にも付いていて、次の配布で直る道を作った）/ docs/changes/CH37.md:16,49（前の版の更新の窓から上がる場合）/ .github/workflows/ci.yml:814-824（上げる道は CI の `windows-latest` の `update-apply-install.sh` だけで、まっさらな Windows では通していない）/ `upstream_misses.py report` の「配った前の版のコードが関わる移行の道は、前の版の手順を時系列で辿る」
- 重さ: 中
- kind: defer
- 提案: Q2 か Q1 の兄弟として「Sandbox の中で、本人が今使っている正式版を入れてから新しい版へ上げる通し方も含めるか」を足す（失うものは無いので、推奨つきで仮の問いにする）。
- 処置: fixed deep-questions.json —— Q13（前の版から上げる道）を足した。

## R13. 「異常終了と再起動」で、どこで殺すか・いつ起こすか・「記録が続く」が何を指すかが問いに無い。Q1 の CH37（殺して、すぐ起こす）の 1 件だけ
- 成果物: openspec/changes/ch46-production-like-runtime-tests/deep-questions.json
- 根拠: docs/changes/CH46.md:24（サーバと PC の収集アプリを強制終了し、再起動しても記録が続く）/ deep-questions.json:23（CH37 の「すぐ起こし直す」だけ）/ tools/release/soak-install.sh:15（既存の試験も、置き始めの 60 秒で殺して 5 秒後に起こす 1 つの場合だけ）/ docs/changes/CH37.md:33,45（止まっていた期間の記録と、正しく止めた期間の区別も守るものに入っている）
- 重さ: 中
- kind: defer
- 提案: 族を並べて範囲を決める問いを足す: 殺す時点（何もしていない／未送信を書いている最中／送信の途中／サーバが取り込みの途中／DB のプロセス）× 起こす時（すぐ・150 秒の内と外・OS の再起動の後）。「記録が続く」は、(a) 収集が再開する、(b) 殺す前に積んだ未送信が失われず二重にもならない、(c) 止まっていた期間が 1 件残る、のどこまでを見るかを決める。
- 処置: fixed deep-questions.json —— Q12（異常終了の場面と「記録が続く」の意味）を足した。

## R14. Q5 の A・B の「不可逆」の記述が足りない。漏れる道はスクリプトの出力の誤りだけではない
- 成果物: openspec/changes/ch46-production-like-runtime-tests/deep-questions.json
- 根拠: deep-questions.json:167,179（「スクリプトが出力を誤れば」だけ）/ deep-questions.json:152-155（points は「決まったスクリプトの出力だけを見る」）/ PostgreSQL は戻しや集計が落ちたとき、誤りの文に行の値を載せる（COPY の失敗の `CONTEXT: COPY <表>, line N: …`、一意性の違反の `DETAIL: Key (…)=(…)`）/ A では、戻した写しに AI の席が `psql` で繋げる。スクリプトが落ちたときに席が表を覗いて直す道を、仕組みとして塞いでいない
- 重さ: 高
- kind: irreversible
- loss: exported
- 提案: A と B の irreversible と harm.when に「戻し・接続・集計が落ちたときの誤りの文に値が載る」「落ちたスクリプトを直すために席が表を覗く」を足す。C の gain との差（本人が出力を見てから渡す）がそこで初めて比べられる。A を残すなら、出力と誤りをファイルに落とし、AI に返すのは形を確かめた数の JSON だけ、という形を context に書く。
- 処置: escalated —— A の問い Q5 として本人に返した。Q5 の要点・context・A と B の irreversible と harm に、エラーの文に行の値が載る道と、AI が戻した DB に直接つながない決まりを足した。

## R15. Q5（`exported`）が確かさ 2 の前提（D: の写し）に乗っている。戻せるかも確かめていない
- 成果物: openspec/changes/ch46-production-like-runtime-tests/premises.md
- 根拠: premises.md:4,17（「いま D: にどの写しがあるか・戻すのに何が要るかは確かめていない」、確かさ 2）/ docs/backup-restore.md:3,11（組は `pg_combinebackup` で組み直す形で、同じ大きい版（17）が要る。Windows の権限の付け外しを含む通しの手順は、本物の Windows でまだ確かめていない）/ tools/release/install-check.sh:21（「状態の置き場はほかのアカウントから読めない」。写しの権限が WSL の利用者から読めるかは不明）
- 重さ: 中
- kind: premise
- 提案: 問う前に、D: にある写しの形（組か `pg_dump` か）・権限・戻すのに要るものを、読み取りだけで `ls`／`icacls` で確かめて確かさ 4 にする。確かめられないなら、Q5 の A は「写しが戻せる形なら」の条件つきだと選択肢に書く。
- 処置: fixed deep-questions.json —— Q5 の要点と A の unknown に「D: の写しを戻せるかは確かめていない」を書き、戻せなければ C に倒すと context に書いた。loss の判断そのもの（中身が AI の提供元に出るか）は D: の写しの有無に依らない。

## R16. 夜間と本人の PC だけで走る試験について、「今の版で通る・戻した版で落ちる」の証跡を merge の前にどこで取るかが無い
- 成果物: openspec/changes/ch46-production-like-runtime-tests/deep-questions.json
- 根拠: deep-questions.json:274（Q8 A は「一度だけ示し、証跡に残す」）/ .github/workflows/nightly.yml:3-5（予定と手動の起動だけ。PR では走らない）/ premises.md:14（Sandbox は CI で起こせない見込み）/ `upstream_misses.py report` の「CI 前には実地結果を完了証跡にできないことを deep-review で確認する」
- 重さ: 中
- kind: technical
- 提案: Q8 の context に、夜間の試験は PR の枝で手動の起動（`workflow_dispatch`）を走らせて証跡にする、Sandbox の試験は host_only の `verify-run` の記録を証跡にする、と置き場を書く。それができない試験は「merge の後の最初の夜に確かめる」と完了の判定に書く、を仮の決定にする。
- 処置: fixed deep-questions.json —— Q2 の context に、下流で各試験を本人の PC で一度走らせ、通ったことと戻した版で落ちたことを Task の証跡に残すと書いた（どの案でも同じ）。

## R17. 内輪の言葉と日常語の言い換えが残っている
- 成果物: openspec/changes/ch46-production-like-runtime-tests/deep-questions.json
- 根拠: `python3 scripts/wording.py …/deep-questions.json` → 172 行「合言葉」→ API キー／パスワード / deep-questions.json:89（選択肢の見出しに frontmatter の鍵 `requires: CH21`）/ deep-questions.json:318-333（Q10 の「既知の失敗の印」。開発者どうしでは xfail（既知の失敗として登録）と言う）
- 重さ: 低
- kind: technical
- 提案: 「合言葉」→「パスワード」、`requires: CH21` →「CH21 の merge を待つ」、「既知の失敗の印」→「既知の失敗（xfail）として登録」。

---
- 処置: fixed deep-questions.json —— 合言葉→パスワード、requires: CH21→「CH21 の merge を待つ」、既知の失敗の印→xfail に直した。

## 突き合わせで問題が無かったもの

- Q3・Q8・Q10 は `open` で推奨があり、失うものも無い（分類は合っている）
- Q4 は `exported` で失うものを名指していて、前提（公開の repo）は確かさ 4
- `recommended` の無い仮の問いは無い
