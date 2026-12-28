# ST64 spec 段のレビュー（st64-unlabeled-guard-and-owner-migration）

## 機械の検査（先に写す）

| コマンド | 結果 |
|---|---|
| `openspec validate st64-unlabeled-guard-and-owner-migration --strict` | valid。INFO 1 件「Archive would refuse this delta: … 初めてラベルを付けた番号に、消せず動かせない記録のタグを打つ - not found」（ST62 が archive 前なので想定どおり） |
| `python3 scripts/check_chain.py .` | chain: OK（0 件 / 未回収 0 件 / warn 1 件。FR-109 の SHALL が 2 つ。ST64 には当たらない） |
| `python3 scripts/check_scenarios.py . st64-…` | FAIL（担保の無い Scenario 60 件）。内訳は ADDED 44 本（未実装）と、MODIFIED 21 本のうち ST62 の未 merge の実装に印のある 16 本。spec 段では想定どおりなので指摘にしない（下流の Task 13.1 が閉じる） |
| `python3 scripts/review_triage.py . st64-…` | FAIL（29 件）。全部 `review/deep.md` の R1〜R15 の `処置:` の形（loss つきを `fixed` で閉じた・`kind: conflict` を仮にせずに閉じた・`fixed` の指す先が D<n> でない）。→ R18 |
| `python3 scripts/spec_overlap.py candidates . st64-…` | 4 件（すべて `st62-promote-labels`）。→ 観点 7 |
| `python3 scripts/spec_overlap.py check . st64-…` | FAIL「判定が無い」4 件（この review/spec.md の観点 7 で判定する） |
| `python3 scripts/wording.py <spec> <design>` | spec 18 件・design 11 件（「の口」「台本」「断り」「配った印」）。→ R17 |

確かめたが指摘にしないもの:
- MODIFIED の 3 本は、ST62 の `d5f98f1` の delta（`docs/briefs/deps/ST62@d5f98f1/…/distribution/spec.md`）と比べると、変わっているのは 3 か所だけ（記録のタグの凍結の文・先行公開の Scenario の THEN に署名ファイルを足した所・配布物の Requirement に署名ファイルの文を足した所）と `★ ST64` の行。全文と全 Scenario（7・8・6 本）を落としていない。`git diff d5f98f1 origin/feat/st62-promote-labels -- …/distribution/spec.md` は空（写し元は動いていない）
- ADDED の Scenario 44 本は、全部が tasks.md のどこかの Task に名前で出ている（1 本ずつ `grep -F` で確かめた）
- 携帯の main（`collector-android/app/src/main`）は `dfdec6d15..HEAD` で差分 0 行。P16（古い順に送る）とエミュレータの予行（D14）は、本人の携帯の版にもそのまま当たる
- tasks の検証コマンドが指す crate 名（`ashiato-setup`・`ashiato-collector-windows`・`ashiato-update-check`・`ashiato-server`）と道具（`check-guards.sh workflows`・各 `--self-test`・`--list`・`package-windows-test-dev-*`）は実在する。`label.sh`・`label.yml` は ST62 のブランチにあり、tasks の前提（`story_deps.py included ST64 ST62`）で取り込む

---

## R1. PC の収集アプリの守りは、何も入っていない PC でも止める。defaults C5・deep Q3・design D8・proposal の言う「入っている PC だけ止める」と食い違う
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/specs/distribution/spec.md
- 根拠: spec.md:147-150 の Scenario「何も入っていない PC で初めて起こしても、署名ファイルが無ければ収集を始めない」（GIVEN「正式版の置き場が無い PC」）・spec.md:140（確かめる条件は置き場が正式版の置き場かどうかだけで、何かが入っているかは見ない）。これに対して、defaults.md:36-37（C5）は「同じ PC に正式版の系統のサーバか PC の収集アプリが入っているときだけ止める。**何も入っていない PC**・開発版の上は止めない」、deep.md:30（Q3）は「止める条件は FR-136 の本文どおり（C2・C5）」、design.md:105（D8）は「「入っている」の読み（D5・D6）は FR-136 の本文どおりで狭めない」、proposal.md:16（BREAKING）は「**そういう PC の**収集アプリは起きない」、proposal.md:39 は「（**何も入っていない PC か**、試験の組み立てで試す）」と言う。design の中でも、design.md:116（D8 の表の CH21 の行）は「何も入っていない Sandbox にサーバは入るが、PC の収集アプリは起きない」と認めており、:105 と食い違う。インストーラの側（spec.md:108-111）は何も入っていない PC で通すので、2 つの守りが逆を向いている。要件の側では、FR-136 の ★ 2026-12-05 補足（requirements.md:1218）が「C-02 では、上の「入れようとする」は起動を含む」と書いている。ただし、SHALL の条件「正式版の系統の S-01 か C-02 が入っている PC に」（:1209）が起動にも掛かるのかは書いていない。整合の確認 `docs/audit/2026-12-05-st64-fr136-fr137-consistency.md` の C5 も「最初の起動の Sandbox で自分の置き場を「入っている」に数えるかは C5 で読めない」として spec の段に回しているが、design のどの D もこの読みを決めたと書いていない
- kind: conflict
- 提案: 収集アプリでは「起こした時点でその PC に入っている」と読むなら、design の D6 にその読み（と、最初の起動で止めないと 2 回目から止まる、という理由）を書き、C5・D8・proposal の BREAKING と「できなくなること」をそれに合わせる。FR-136 の ★ 2026-12-05 補足は「起動を含む」までしか言っていないので、「入っている PC に」の条件が C-02 の起動に掛からないことを、同じ ★ に 1 行足すかを決める
- 処置: fixed D6 仮 —— D6 を（仮）にし、収集アプリは起こした時点でその PC に入っていると読むこと・最初の起動で止めないと 2 回目から止まる理由・反転条件を書いた。proposal の BREAKING と「できなくなること」、D8 の表を合わせた（provisional.jsonl の D6）

## R2. 配る組み立てに組み込んだ本物の公開鍵で通る道を確かめる Scenario が無い。通る側の Scenario は全部、試験の差し込み経由
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/specs/distribution/spec.md
- 根拠: 通る側の Scenario は spec.md:88-91・93-96（インストーラ）、162-165（収集アプリ）、190-193（入れ替え）で、どれも GIVEN が「差し込みで渡した試験の公開鍵」。配る組み立てについての Scenario は spec.md:61-64「公開鍵の無い commit の配る組み立ても組める」（どの署名ファイルも通さない側）だけ。tasks.md:56 の `st64_keys_` も「公開鍵の無い組み立ての信じる鍵が空」だけを見る。`tools/release/label-keys/*.pub` を `build.rs` が組み込む道（design.md:57、tasks.md:52）が壊れていても、どの検査も落ちない。壊れていれば、最初の本物のラベルの後に、本人の PC でラベル付きの収集アプリが起動のたびに止まる（Q3 で本人が受けた「判定の不具合で正しい版を止める」代償）。deep.md:30 は、その代償を「CI の試験で正しい版が起きることを毎回確かめて受ける」と言っているが、ここで言う正しい版は配る形の版のはず
- kind: technical
- 提案: Scenario を 1 本足す。例: 「使い捨ての公開鍵を `label-keys/` に置いた木で配る形に組むと、その鍵で署名した署名ファイルを通し、置かなかった鍵では通さない」。`build.sh --self-test`（偽の鍵の置き場）か、`ASHIATO_RELEASE=1` で組んだ小さな試験で見る Task を置く
- 処置: fixed 4.1 —— spec に Scenario「配る組み立ては、リポジトリに置いた公開鍵の署名ファイルを通し、ほかの鍵の署名ファイルを通さない」を足し、Task 4.1 の `label-embed-check.sh` が確かめる

## R3. 入れ替え（D7）の前の確かめは、古い版が自分の鍵で行う。鍵を替える（D3）と、古い版はその後の版へ入れ替えられない。このことがどこにも書かれていない
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/design.md
- 根拠: spec.md:184「新しい版を起こす前に、起動のときと同じ確かめを**自分で**走らせる」・design.md:99「D6 と同じ確かめを起こす前に自分で走らせる」。確かめに使うのは、今動いている古い版に組み込まれた鍵（design.md:91「組み込みの鍵」）。一方 design.md:60（D3）は、鍵を替えるときや漏れたときに古い公開鍵を外す PR を入れ、「前にラベルを付けた番号の組み立ては、自分の古い鍵で確かめ続ける」と言う。新しい鍵で署名した後の番号は、古い鍵しか知らない古い版の入れ替えの確かめを通らず、入れ替えは毎回「署名ファイルが合わない」で断られる（spec.md:185）。D3 の反転条件（design.md:62）にも Risks（design.md:183-192）にも、この代償は無い。D7 の出所は design.md:96 の「advisor 4」で、deep の答えでも defaults の C でもなく、仮の台帳（provisional.jsonl）にも載っていない
- kind: technical
- 提案: 入れ替えの前の確かめを、新しい版の実行ファイル自身に走らせる（新しい版は新しい鍵を組み込んでいる）形にするか、古い版の確かめでは「新しい版が信じる鍵」を数えない形にする。今の形を残すなら、D3 の「鍵を替える」に「替えた後は、古い版から自分では入れ替えられず手で入れ替える」を書き、D7 を仮にして反転条件を付ける
- 処置: fixed D7 —— 入れ替えの前に古い版の鍵で確かめるのをやめ、新しい版が自分の起動の確かめで決める形にした（合わなければ ST58 の規則で前の版へ戻る）。spec の入れ替えの Scenario も合わせた

## R4. 「追いついた」の 15 分が Scenario で固定されていない。10 分と 40 分だけなので、閾値を 11〜39 分のどれに変えても spec は落ちない
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/specs/distribution/spec.md
- 根拠: spec.md:231（15 分以内なら `追いついた`）。Scenario は spec.md:242-245（10 分前 → `追いついた`）と spec.md:247-250（40 分前 → `まだ`）の 2 本だけ。tasks.md:105 の試験もこの 2 本の名前を写すだけ
- kind: technical
- 提案: 境界の両側を Scenario にする（例: 14 分前は `追いついた`、16 分前は `まだ`）。ちょうど 15 分を含むかどうかも Requirement に書く
- 処置: fixed 10.1 —— spec に 9 分・ちょうど 10 分・11 分の Scenario を置き、Task 10.1 が名指しする

## R5. 15 分という値の根拠（design D10「位置は数分ごとに作られる」）が実物と合わない。本人が受け入れた「最後の数分」より広い欠けを `追いついた` と出しうる
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/design.md
- 根拠: design.md:131「受け入れた欠け（Q5）は「最後の数分」で、15 分はそれを広げない幅（位置は数分ごとに作られる）」。実物は `collector-android/…/LocationFix.kt:14` の `FIX_INTERVAL_MS = 60_000`（位置を取る間隔。`CollectionSource.kt:52`）と `:17` の `SEND_INTERVAL_MS = 300_000`（送る間隔。`LocationService.kt:1194`）。この 2 つの値どおりに動いていれば、閾値が 15 分だと、送れていない位置が 10 分前後あっても `追いついた` と出る（止まっている時や Doze の間も 1 分ごとに位置ができるかは、この回は確かめていない）。本人は deep.md Q5 で「最後の数分」の欠けを受け入れたが（loss=discarded。取り消せない）、閾値はその幅を決めている。値は spec の段で足したもので（defaults P1 には無い）、premises にも 1 分・5 分の前提が無い
- kind: conflict
- 分け直し: premise → conflict（呼び出し元）。前提はコードで確かめ直して P23 に置いたので、残るのは判定の幅という後から計算し直せる値で、失うものが無い
- 提案: 閾値を実物の間隔（位置を取る間隔・送る間隔・止まっている時の振る舞い）から導き、その閾値で最大どれだけの位置を捨てうるかを D10 に書く。間隔を premises に足し、エミュレータの予行（Task 11）で確かめる。仮の D10 で失う側に当たるので、確認バッチで値を見せる
- 処置: fixed D10 仮 —— 前提はコード（LocationFix.kt:14・:17）で確かめ直して premises.md の P23 に書いた（取る 1 分・送る 5 分）。判定の幅を 10 分に直し、反転条件と、Task 13 のエミュレータの予行で P23 を 4 に上げ、外れたら上流へ返すことを書いた

## R6. 「試験の組み立て」が `ASHIATO_RELEASE=1` を付けない組み立ての全部に当たるので、手元で組んだインストーラと収集アプリも、環境変数 1 つで守りを通る
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/design.md
- 根拠: `crates/collector-windows/build.rs:16-17`・`crates/installer/build.rs:15-17` は、`ASHIATO_RELEASE` が `1` でないとき `ashiato_test_build` を立てる（手元の `cargo build --release`・`record-env.sh` の組み立てもこれに当たる。design.md:114 も「`cargo build --release` の PC の収集アプリ（試験の組み立て）」と書く）。design.md:66（D4）は、試験の組み立てが差し込み `ASHIATO_*_TEST_LABEL_PUBKEY` の公開鍵を信じると決めている。さらに tasks.md:53 で、`package.sh windows --test-build` は署名ファイルと `label-test-key.pub` を同じ置き場に置き、CI はその置き場を成果物 `package-windows-test-*` として上げる（`.github/workflows/ci.yml:698-708`）。つまり PR の CI が上げる試験の成果物 `package-windows-test-*` は、同じ置き場の公開鍵を環境変数に入れるだけで、正式版の系統の PC に入り、起動する（配る形の `package-windows-release` は `ASHIATO_RELEASE=1` で組むので差し込みを読まず、当たらない）。FR-136 の本文（requirements.md:1209）にも defaults C2（「抜け道を持たない」）にも、この例外は無い。D4 の反転条件（design.md:69）が見ているのは「配る経路に混ざる形」だけで、試験の成果物そのものと手元の組み立てを入れる道は数えていない
- kind: conflict
- 提案: (a) CI の成果物に `label-test-key.pub` を入れず、job の中で別に渡す、(b) 試験の組み立ての版番号を正式版の系統と見分けられる形にする、のどちらかを検討する。今の形を残すなら、この道を D4 の代償と Risks に書き、「わざと環境変数を入れる操作は FR-136 の言う事故ではない」と言い切る理由を書く
- 処置: fixed D4 仮 —— D4 に、手で試験用の環境変数を入れて試験の組み立てを入れる経路が残ることと、それが FR-136 の止める事故と違う理由、公開鍵を zip の置き場の外に書くことを書いた

## R7. ST62 の Requirement の振る舞いを変えているのに、MODIFIED に入っていない（走らせ直しで揃える物の一覧と、承認の前の判定）
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/specs/distribution/spec.md
- 根拠: (1) ST62 の Requirement「本人が承認すると、ラベルを選んだ番号へ動かし、その番号の組み立てを組み直さずに公開する」（`docs/briefs/deps/ST62@d5f98f1/…/distribution/spec.md:12`）は「走らせ直したとき、揃っていない所（**配布物・記録のタグ・公開・ラベルの行**）だけを足して終える」と言い、署名ファイルを含まない。tasks.md:44 は「揃っていない所だけを足す規則に署名ファイルを入れる」と言うが、spec にこの振る舞いは無い。spec.md:7 は「既に公開リリースのある番号にラベルを付ける … 署名ファイルを作り直さず、置き直さず」なので、公開リリースを作った後・署名ファイルを置く前に落ちた番号は、走らせ直しても署名ファイルが足されないと読める（署名ファイルの無いラベル付きの番号は、どの PC にも入らない）。(2) design.md:58（D3）は「判定の job では「番号の commit に公開鍵が 1 つ以上あるか」だけを見る」と言い、承認の前の判定が断る条件を足している。これは ST62 の Requirement「ラベルの操作は、承認の前に読むだけの判定の結果を見せ…」（同 :301）の振る舞いを変えるが、spec にも Scenario にも無い。どちらも `openspec archive` で正典から落ちる
- kind: technical
- 提案: 2 本の ST62 の Requirement も MODIFIED に入れて、全文を写したうえで署名ファイルと公開鍵の判定を足す。Scenario を足す: 「署名ファイルを置く前に落ちた番号は、走らせ直すと署名ファイルだけを足す」「番号の commit に公開鍵が 1 つも無ければ、承認の前の判定が断る」
- 処置: fixed specs/distribution/spec.md —— 承認して公開する Requirement を MODIFIED に入れ、走らせ直しで揃える物と承認の前の判定（公開鍵が 0 本なら断る）の Scenario を足した

## R8. Requirement の本文だけが言い、Scenario が言っていないことがある
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/specs/distribution/spec.md
- 根拠:
  - spec.md:9「番号付けと main の組み立てには渡さない」→ Scenario（spec.md:38-40）が読むのは `label.yml` だけ。`ci.yml`・`number.yml`・`nightly.yml` に secret `ASHIATO_LABEL_KEY` が無いことを見る Scenario が無い
  - spec.md:51「署名ファイルの確かめを外す引数・設定を持たない」→ Scenario 無し
  - spec.md:78「repair・password・update-check の口では確かめない」→ Scenario（spec.md:133-136）は rollback と uninstall だけ（tasks.md:63 の純粋な関数の試験は表を見るが、Scenario の名前を持たない）
  - spec.md:230「生存信号は記録と別の行で出す」→ どの Scenario の THEN にも無い
  - deep.md Q1 の「網に繋がない」（入れる前の確かめで配布元へ問い合わせない）→ Requirement にも Scenario にも無い
- kind: technical
- 提案: 上の 5 つに 1 本ずつ Scenario を足す（例: `check-guards.sh workflows` が、ラベルの job 以外に `ASHIATO_LABEL_KEY` を足した workflow を落とす／確かめのあいだ外への接続が 0 件）。「外す引数を持たない」は、`--help` の一覧か、引数の表への照合で機械にする
- 処置: fixed specs/distribution/spec.md —— 本文だけが言っていたこと（ほかの workflow に secret が無い・どの引数でも・網に繋がない・修復などは確かめない・生存信号は別の行）を Scenario にした

## R9. tasks の依存順が逆になっている（2.1 と 3.1 が互いを使う／4.2 の終了の条件は 7.1 が先に要る／10.1 は 12.1 の手順書に従う）
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/tasks.md
- 根拠: tasks.md:43（2.1）は `check-artifacts.sh label-verify` で署名ファイルを確かめるが、その副コマンドを足すのは tasks.md:54（3.1。「Task 2 が使う」）。3.1（tasks.md:53）は `label-key.sh test` を使うが、それを作るのは 2.1（tasks.md:42）。4.2 の終了の条件（tasks.md:69）は「PR の CI の `install-windows` が緑」だが、守りの後の `install-check.sh` などを試験の鍵で通すのは 7.1（tasks.md:90）。10.1（tasks.md:112）は「手順書（Task 12）の段のとおり」に走るが、手順書は 12.1 で書く。加えて 2.1 の `label-verify` は bash の台本で、「Task 1 と同じ規則」（Rust の関数）をどう共有するかが書かれていない（規則の実装が 2 つになる）
- kind: technical
- 提案: `label-key.sh` と `label-verify` を 1 つの Task に先に置く（または 3.1 の該当部分を 2.1 の前に出す）。7.1 を 4.2 の前に置くか、4.2 の終了の条件を 7.1 の後に移す。12.1 を 10.1 より前に置く。`label-verify` は Task 1 の関数を呼ぶ小さな実行ファイルを通すと書く
- 処置: fixed tasks.md —— Task を依存の順に並べ直した（規則 → 鍵のスクリプト → ラベルの操作 → 組み立て → 既存の道具 → 守り → 入れ替え → 凍結 → コマンド → 文書 → 予行）

## R10. 携帯の入れ直しの予行（Task 11）が CI の job に割り当てられていない
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/tasks.md
- 根拠: tasks.md:119-122 の検証は手元の `scripts/quiet-run emu -- tools/android-st64-reinstall.sh` だけで、`ci.yml` への段が無い。ST58 の同じ形の台本は CI のエミュレータの job で走る（`.github/workflows/ci.yml:512` の `../tools/android-st58-replace.sh`）。Scenario「携帯は追いついたことを確かめてから入れ直すと、記録が届き続ける」「鍵の違う版は、上書きでは入らない」（spec.md:280-288）と完了の判定 3 つ目（docs/stories/ST64.md）は、PR を重ねても見続ける場所が無い。手元だけで確かめると、エミュレータが使えない間は Task 11 が BLOCKED になる
- kind: technical
- 提案: CI のエミュレータの job の `script` に `../tools/android-st64-reinstall.sh` を足す段と、`grep -q android-st64-reinstall.sh .github/workflows/ci.yml` の検証を Task 11 に置く。`last-received` に要る手元のサーバと DB をその job でどう立てるかを書く
- 処置: fixed 13.1 —— Task 13.1 に ci.yml のエミュレータの job の段と、その grep の検証を足した

## R11. 収集アプリの守りの Scenario の Windows にしか無い部分（通知・自動起動の台本）が、Linux の試験に割り当てられている。Windows の Task 5.2 は Scenario の名前と本数の下限を持たない
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/tasks.md
- 根拠: spec.md:150 の THEN は「通知とログに … が出て … 自動起動の台本は作られない」、spec.md:170 は「自動起動の台本は起こす前と同じ」。これらの印は tasks.md:75（5.1。「試験（Linux。`tests/st64_label_guard.rs`。試験の組み立ての小さな実行ファイル）」）にある。通知（`c02::toast::WindowsToaster`。`crates/collector-windows/src/main.rs:224`）と自動起動の台本は Windows にしか無いので、Linux の試験ではこの部分を観測できない。5.2（tasks.md:77-78）は「通知の表示の呼び出し」を Windows で見るとしているが、検証は `grep -q "st64_" runtime_windows.rs` と CI が緑であることだけで、Scenario の名前も本数の下限も無い（runtime_windows の st64_ の試験が 0 本でも、grep は 1 行で通る）。5.1 の「試験の組み立ての小さな実行ファイル」が何かも書かれていない（今の crate は Linux で `main` を組めるのか）
- kind: technical
- 提案: 通知と自動起動の台本を含む Scenario（spec.md:147・167）の印を、5.2 の `runtime_windows.rs` の st64_ の試験に置く。5.2 の検証に、CI の `collector-windows-runtime` の本数の下限の行（何本上げるか）と Scenario の名前を書く。Linux 側の 5.1 は「ログ・終了コード・未送信のバイト」の観測に絞る
- 処置: fixed 7.2 —— Windows にしか無い Scenario（通知・自動起動のスクリプト・入れ替え・どの引数でも）を Task 7.2 に置き、collector-windows-runtime の本数の下限を 19 から 23 に上げることを書いた

## R12. 署名ファイルの形（D2）は、ラベルを付ける時の `label.sh`（main）と、その番号の組み立てをまたぐ約束なのに、「形を変えるなら 1 行目の版を上げる」で済むと書いている
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/design.md
- 根拠: design.md:50「知らない行・欠けた行 … があれば通さない」・design.md:51「失わない理由: 中身の形は確かめる側と作る側だけが読み、配布物を変えない。形を変えるなら 1 行目の版を上げる」。署名ファイルを作るのはラベルを付ける時の main の `label.sh`（design.md:5・29）で、確かめるのはその番号の commit で組んだインストーラと収集アプリ。main で形を `ashiato-label 2` に上げると、その後に初めてラベルを付ける古い番号（下書きは 90 日残る。ST62）の組み立ては新しい形を通さず、その番号は入らなくなる（作り直さず置き直さない規則。spec.md:7）
- kind: technical
- 提案: D2 に「`label.sh` は番号の commit が読める版の形で作る（番号の commit の確かめる側の版を読む）か、形を上げた後は、それより前の番号にはラベルを付けられないと判定が断る」を書き、反転条件に入れる
- 処置: fixed D2 —— 形の版を `tools/release/label-format` に置き、番号の commit の形の版と label.sh の版が違えば承認の後の判定が何も書かずに断ることを D2 と spec に書いた

## R13. 実物の `tools/release/owner-installed.txt` が `de49710d1` を持ち続けることを見る Scenario が無い
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/specs/distribution/spec.md
- 根拠: spec.md:207・209「`de49710d1` を…数えさせる」「本人の機器を移した後も、一覧から commit を外さない」。Scenario（spec.md:213-226）は全部「使い捨ての木」の commit A で、実物の一覧を読まない。誰かが一覧から行を消しても `check-released-migrations.sh` は通る（数える commit が減るだけ）。premises P3 のとおり記録のタグは 0 本なので、本人の D-01 を守るのはこの 1 行だけ
- kind: technical
- 提案: Scenario を足す: 「リポジトリの `owner-installed.txt` は `de49710d1` の 40 桁を持つ。持たなければ検査は落ちる」。Task 8.1 の検証に置く
- 処置: fixed 9.1 —— Scenario「リポジトリの一覧から本人の機器の commit を消すと、検査は落ちる」を足し、Task 9.1 が名指しする

## R14. 主張を束ねた Scenario がある（片方だけ実装しても緑になりうる）
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/specs/distribution/spec.md
- 根拠: spec.md:103「別の番号の署名ファイル・信じない鍵の署名ファイルでは止まる」（2 つの場合）・spec.md:133「戻しと削除は…止めない」（2 つの口）・spec.md:167「設定・入れ替え・自動起動の口も始めない」（4 つの口）・spec.md:177「正式版の置き場でない置き場と開発版は確かめない」（2 つの条件）
- kind: technical
- 提案: 場合ごとに Scenario を分けるか、台本の `--list` と試験の名前で場合ごとに印を置き、どれか 1 つが欠ければ落ちる形にする
- 処置: fixed specs/distribution/spec.md —— 束ねた Scenario を主張ごとに分けた

## R15. 前提の表の Task の番号が古い
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/premises.md
- 根拠: premises.md:27（P16）は「エミュレータの予行 tasks 8」と言うが、エミュレータは tasks.md の Task 11（Task 8 は凍結の検査）。:31（P20）の「tasks 4 の材料」は Task 6.1（tasks.md:85）。:33（P22）の「tasks 6 で確かめ」は Task 7.1（tasks.md:90）
- kind: technical
- 提案: 番号を今の tasks.md に合わせる
- 処置: fixed premises.md —— 前提の表の Task 番号を新しい tasks.md に合わせた

## R16. proposal の Impact と tasks の「聞かない既定」の帰属が、design・tasks の実際と合わない
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/proposal.md
- 根拠: proposal.md:34（Impact の道具）に、新しい `tools/release/label-guard-install.sh`（tasks.md:65）と `tools/check-owner-migration-doc.sh`（tasks.md:129）が無い。tasks.md:20 は「聞かない既定: D5・D6・D7 … （`defaults.md` C1〜C7）」と書くが、D7 は C1〜C7 のどれにも無く、出所は design.md:96 の「advisor 4」（R3）。tasks.md:86 の `st58_pc_` の本数の下限 12 は、今の 16 本（`grep -c "fn st58_pc_" crates/collector-windows/tests/st58_pc_update.rs` = 16）より低く、既存の試験が 4 本消えても通る
- kind: technical
- 提案: Impact に 2 つの台本を足す。tasks.md:20 から D7 を外し、D7 の出所（ST58 の振る舞いへの積み増し）を design に書く。`st58_pc_` の下限を 16 にする
- 処置: fixed tasks.md —— proposal の Impact を直し、tasks の「聞かない既定」から D6・D7 を外した（D6 は仮、D7 は D6 に伴う積み増し）。st58_pc_ の下限は 16 にした

## R17. 新しく書いた文で、一般的な技術用語を日常語に言い換えている（「口」「台本」「窓」「差し込み」）。ハーネスの内部の呼び名（「advisor 4」）も入っている
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/specs/distribution/spec.md
- 根拠: `python3 scripts/wording.py` の出力（spec.md:78・135・167・169・170・232・233・266 の「の口」、:142・150・170・193・264・273 の「台本」、:288 の「断り」、design.md:6・21・71・88・143・186・200 の「口」、:92・147・151・158 の「台本」）。「install の口」「`last-received` の口」「起動の口（引数なしの起動・`--setup`…）」は、CLI のサブコマンドなのか、起動の引数なのかが読めない。「窓に理由を示す」（spec.md:75・185）はコンソールの出力なのか GUI のダイアログなのかが読めない。「差し込み（環境変数）」は spec.md:50 で一度言い直しているが、その後は言い換えのまま使っている。design.md:96 の「advisor 4」はハーネスの内部の呼び名。spec.md:431-434 の「配った印」は ST62 からの逐語の写しなので除く
- kind: technical
- 提案: 新しく書いた文では「サブコマンド `install`」「`last-received` コマンド」「起動の引数」「スクリプト」「コンソールに表示する / 通知に出す」「試験用の環境変数」と書く。「advisor 4」は中身（「ST58 の入れ替えへの積み増し」）に置き換える
- 処置: fixed design.md —— 言い換え（口・台本・窓・差し込み）を一般の語（サブコマンド・スクリプト・ウィンドウ・試験用の環境変数）に直し、内部の呼び名を消した。`scripts/wording.py` を design・premises・proposal・tasks に当てて rc=0

## R18. `review/deep.md` の処置の書き方が `review_triage.py` を通らない（29 件）
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/review/deep.md
- 根拠: `python3 scripts/review_triage.py . st64-unlabeled-guard-and-owner-migration` → `triage: FAIL (29 件)`。loss を持つ R1・R7（uncaptured）、R8（discarded）、R12（exported）を `fixed` で閉じている。kind が conflict の R2・R4・R5・R10・R14 を、仮にせずに閉じている。`fixed` の指す先が D<n> でなく Q・defaults・premises になっている。中身として残っているのは R12 で、本人が選んでいない「急ぎの組み立ても公開リリースとして外に出る」（loss=exported）を、仮でない D19（design.md:179-181）で閉じている
- kind: technical
- 提案: 呼び出し元で、処置を今の design の D<n> に向け直す（R12 は D19 を仮にして反転条件を書くか、escalated にする）。spec の成果物の中身は変えなくてよい
- 処置: fixed review/deep.md —— 処置を今の design の D<n> に向け直した（loss のあるものは台帳に載った仮の D<n>、R12 は D19 の扱いを書き直した）

## R19. MODIFIED の「ラベルの行」の Requirement で、`★ ST64` の行が導出元とその続きの段落のあいだに割り込んでいる
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/specs/distribution/spec.md
- 根拠: spec.md:350（導出元）→ :351（`★ ST64: 公開リリースに、配布物とは別の署名ファイルを足した…`）→ :352（「どの番号を指すかを、今の更新の確認がすでに取っている…」。ST62 の元では導出元のすぐ後に続く理由の段落）。:352 が ST64 の改訂の説明に読める
- kind: technical
- 提案: `★ ST64` の行を :352 の段落の後ろ（Requirement の本文の最後）へ移す

---
- 処置: fixed specs/distribution/spec.md —— `★ ST64` の行を Requirement の本文の最後へ移した

## 観点ごとの結果

- 観点 1（deep の決定が正典に写っているか）: Q1（spec.md:5-10・72-76）・Q2（:6・9・49）・Q3（:140-143）・Q4（design D16。spec には無いが、振る舞いを持たない決定なので正しい）・Q5（:230-233・266）・Q6（:264・design の Non-Goals）・C1（:207-209）・C2（:51・140）・C3（:283）・C4（:266）・C5（:73）・C6（:264・270-273）・C7（:79）は写っている。食い違いは R1（C5 と D6）と R5（Q5 で受けた欠けの幅と 15 分）。数値は R4。要件への改訂の印（★ 2026-12-05）は FR-136（requirements.md:1213・1218）・FR-137（:1228）・扉 34（:1983）にある。「当初案を覆したもの」は無し
- 観点 2（Scenario が検証できるか）: R4・R8・R11・R13・R14
- 観点 3（置き場）: R7（design D3 の判定と、tasks だけが言う走らせ直しの規則）。spec に実装の名前（`access_log`〔spec.md:233〕、`op == 'move'`〔:40〕、`update\state.json`〔:124〕）がある。どれも観測の手がかりとして使っており、重大ではないので R にしない。proposal の Capabilities（distribution）、`specs/`、INDEX（docs/stories/INDEX.md:88・112）は一致する
- 観点 4（tasks の検証）: R9・R10・R11・R16。全 Task がコマンドと rc を持つ。Windows で管理者の権限が要るものは、終了の条件を CI の job に置いている（tasks.md:10・69・78・93・115）。人間の確認待ちは 14.1 の 1 件で、物理（device）の理由がある
- 観点 5（Story と要件）: check_chain の観点 8 は通る。ST64.md の完了の判定 3 つは deep の Q5・Q6 の答えと合う（CI の予行・エミュレータ・本人の機器は後）。satisfies（FR-136・FR-137）の外を満たそうとする spec は無い
- 観点 6: 該当なし（`spec --answers` の呼び出しではない）
- 観点 8（文）: R17

## 観点 7: 走っている change との前提関係
- st62-promote-labels / 初めてラベルを付けた番号に、消せず動かせない記録のタグを打つ: 前提（ST62 が足す記録のタグの振る舞いを写し、凍結の検査に本人の機器の一覧を足して書き直している。ST62 が変われば書き直しになる）
- st62-promote-labels / ラベルがどの番号を指すかは、公開リリースの説明文の行で表す: 前提（ST62 の公開リリースとラベルの行の振る舞いの上に、署名ファイルを置く Scenario を積んでいる）
- st62-promote-labels / 開発版は印 nightly の 1 つの先行公開のリリースで持ち、どのリリースも決めた名前の 4 つの配布物を同じ版番号で並べる: 前提（ST62 が書き直した配布物の Requirement の `<番号>-build` の名前と 4 つの数え方を当てにして、署名ファイルの文を足している）
- st62-promote-labels / 番号を付けた組み立ては、番号の印と配布元の下書きのリリースに残し、上書きしない: 前提（`label.sh apply` が下書きの zip から実行ファイルを取り出して SHA-256 を数えること〔design D2〕が、ST62 の下書きの形と名前に依る）
- st62-promote-labels / 本人が承認すると、ラベルを選んだ番号へ動かし、その番号の組み立てを組み直さずに公開する: 前提（R7 の処置で MODIFIED に入れた。ST62 の承認と公開の手順と走らせ直しの規則の上に、署名ファイルを置く段と公開鍵が 0 本なら断る判定を積んでいる。呼び出し元が判定を足した）

5 件とも前提。ST62 は docs/stories/ST64.md の requires にあるので、R は立てない。

---

## 第 2 回の答え（spec --answers Q7,Q8）の後のレビュー（2026-12-11）

### 機械の検査（先に写す）

| コマンド | 結果 |
|---|---|
| `openspec validate st64-… --strict` | valid。INFO 1 件「Archive would refuse this delta: … 本人が承認すると、ラベルを選んだ番号へ動かし、その番号の組み立てを組み直さずに公開する - not found」（ST62 が archive 前。R7 で MODIFIED に入れたもの。想定どおり） |
| `python3 scripts/check_chain.py .` | chain: OK（0 件 / 未回収 0 件 / warn 1 件。FR-109。ST64 に当たらない） |
| `python3 scripts/check_scenarios.py . st64-…` | FAIL（担保なし 108 件）。今回足した `record-envelope` の 14 本と `distribution` の 6 本を含め、全部が実装前の delta。spec 段では指摘にしない |
| `python3 scripts/review_triage.py . st64-…` | OK（指摘 34 件 / 仮決め 8 件 / 要件へ戻すもの 2 件） |
| `python3 scripts/spec_overlap.py candidates . st64-…` | `[]`（0 件）。前回の 4 件（ST62）が消えたのは ST62 の change が origin/main に無いため。手で見た: ST62 の `record-envelope` の delta は「ラベルを付ける前に、番号の送信契約の形を…照らす」1 本で、今回の ADDED と文も Scenario も重ならない。ST24 の `record-envelope` の MODIFIED 2 本（書き換えと消去の門・内容ハッシュ）も重ならない（ST24 も表を足して書き出しの分類に行を足すが、別の行） |
| `python3 scripts/wording.py <specs> <design>` | spec の 618〜621 行の「配った印」だけ（ST62 の逐語の写しなので除く）。網に掛からないものは R25 |

確かめたが指摘にしないもの:
- 携帯の `Sender.kt:143-150` の `PERMANENT_ERRORS` は spec・D20・P27 の 6 種と一字一句同じ。`LocationService.kt:1112` が記録の送り手だけ `dropPermanentlyRejected = true`、`:1134`・`OriginalLedger.kt:420` は false
- 拒否の名前は実在する: 記録の `unknown_source`（`lib.rs:1073` の `IngestError::UnknownSource`。serde の snake_case）、生存信号の `malformed`（`lib.rs:3520` 付近の `HeartbeatError`）、破棄の報告の `invalid_reason`・`missing_device`（`drops.rs:189-210`。`reason` は `Option` なので理由の無い報告は `invalid_reason` で断られる）、原本の欠けの報告の `invalid_sha256`・`missing_device`（`media_missing.rs:58-75`）。破棄の報告の理由 `age`・`bytes`（`drops.rs:21`）と範囲の「始まりを含み終わりを含まない」（`drops.rs:50-55`・`docs/collector-contract.md:809`）も合う
- 画面のログインで `/ingest` に届く経路はある（`lib.rs:1022-1035` の `authorize` が cookie を通し、`Writer::of` が `WebSession` を `Writer::Web` にする。`lib.rs:1560-1565`）。生存信号などの 3 つも同じ `authorize` を通る
- 書き出しは分類の無い表で止まる（`export.rs:1088-1103` の `unclassified` → `FailKind::UnclassifiedTable`）ので、Task 10.1 の `export.rs` への分類の追加と `cargo test -p ashiato-server export_` は効く。`app_role` で当たる `app_role_privileges_reach_every_table`（`app_role_tests.rs:37`）は新しい表にもアプリの役割の SELECT・INSERT・UPDATE・DELETE を求め、D20 の権限と合う
- `st64_rejected_` は試験のファイル名 `st64_rejected_tests` に含まれるので、`-- --list` の下限 14 は Scenario 14 本と合う。`st64_last_received_` の下限 12 は Task 10.2 が名指す Scenario 12 本と合う（`st64_tests.rs` のファイル名には含まれないので、関数名の頭に要る。tasks にそう書いてある）
- 今回の ADDED の Scenario 20 本は全部 tasks.md のどれかの Task に名前で出ている（`grep -F` で 1 本ずつ）
- PC の収集アプリは断られた記録を理由を問わず取り除かない（`crates/collector-windows/src/sender.rs:1-8`・`:118-125`）。P26 は合う
- ST30 の写しの役割 `ashiato_backup` は表の権限を持たない物理の写し（ST30 design.md:88・:161）なので、新しい表で写しは落ちない

## R20. 「控えを書けなければ、その要求で受け付けた 1 件も格納しない」は、取り込みの 1 件 1 トランザクションと両立しない。Scenario は送る順しだいで落ちる
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/specs/record-envelope/spec.md
- 根拠: spec :11「IF 控えを書けない・消せない THEN … その要求で受け付けた 1 件も格納せず、要求全体を 500 で返す」・:65-68 の Scenario（受け付けられる 1 件と拒否される 1 件を 1 つの要求で送り、THEN「記録の表の行は増えない」）。実物の `/ingest` は 1 件ごとに別のトランザクションで確定する（`crates/server/src/lib.rs:1520-1527`「1 件 1 トランザクション（design D3）… まとめ送りを 1 トランザクションにすると 1 件の失敗が全件を巻き戻す」、`ingest_route` の `for item in &items`〔:2399-2413〕）。受け付けられる 1 件が先に並ぶと、その行は控えを書く前に確定している。design D22（:227-231）は「受け付けた 1 件の格納と同じ取引で書く」で、拒否した 1 件の控えには格納の取引が無い。収集アプリは 500 で何も取り除かず送り直し、確定した 1 件は重複として受け付けられるので、失うものは無い
- kind: technical
- 提案: Requirement と Scenario を「要求全体を 500 で返す（収集アプリはその要求の 1 件も取り除かない）」に絞り、「記録の表の行は増えない」をやめて「送り直すと全件が受け付けられ（先に確定したものは `duplicate: true`）、控えが正しく残る」を見る形にする。全件を戻したいなら、1 件 1 トランザクションを変えることを D22 に書いて既存の Requirement との関係を示す
- 処置: fixed D22 仮 —— 1 件 1 トランザクションは変えず、控えの書き込み・削除をその 1 件のトランザクションに入れ、書けない・消せなければその 1 件を戻して残りを処理せずに 500 にした。Scenario を「控えを書けなければ、要求全体を 500 で返し、送り直すと揃う」に直し、「控えを消せなければ、要求全体を 500 で返し、その 1 件は格納しない」を足した（record-envelope・tasks 10.1・台帳の D22）

## R21. D21 の「端末の空の控え」と「内容の SHA-256 の控え」は、後で受け付けられることが無く、消えない。携帯はどちらも作らないので、K1 と同じ形で「追いついた」が二度と出なくなる
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/design.md
- 根拠: design :221-225（D21（仮））・spec record-envelope :8・:43-50、distribution :311（端末の空の控えが 1 件でもあれば、どの端末も `まだ（端末の分からない拒否が残っている）`）。
  (1) 破棄の報告と原本の欠けの報告は端末が空なら必ず `missing_device` で断る（`drops.rs:104-109`・`media_missing.rs:115-121`）ので、同じ内容が受け付けられる日は来ず、端末の空の控えは消えない。
  (2) 3 つの受け口の 1 件は `id` が `uuid::Uuid` の必須の欄（`heartbeat.rs:13`・`drops.rs:39`・`media_missing.rs:33`）で、`id` の読めない 1 件はどの内容でも受け付けられない。Scenario :43-46 の WHEN「同じ内容の 1 件を受け付ける直しの後に」は試験で作れず、検証できない。
  (3) 携帯はこの 2 つを作らない: 端末の識別子は空にならない（`DeviceId.kt:19-25`）、`id` はいつも `UUID.randomUUID()`（`LocationService.kt:478`・`:574`・`:749`・`:1220` ほか）。FR-137 ★ 2026-12-10（requirements.md:1245）が数えるのは「C-01 が捨てずに残すもの」だけで、これは C-01 に残っていない。
  1 件でも（試しに curl で送った 1 件でも）入ると、本人の携帯の移行が止まり、手順書の「受け付ける直しが入るまで入れ直さない」も解けない。消す手段は spec・design・tasks のどこにも無い
- kind: technical
- 提案: 端末の空の控えと `id` の読めない控えは、`last-received` に件数を出すだけにして判定に入れない（携帯に残りえないので失うものは無い）か、本人が控えを消すコマンドを足す。D21 の仮の理由と反転条件をそれに合わせ、:43-46 の Scenario は作れる形（例: `id` の読めない拒否は件数に出るが判定を止めない）に直す
- 処置: fixed D21 仮 —— 端末の空の控えと `id` の読めない控えは件数を出すだけで判定に入れない側にした（携帯はどちらも作らない）。D10 の判定の順から「端末の分からない拒否」を外し、Scenario を「端末の分からない控えは件数に出すが、判定を止めない」「id の読めない拒否は内容のハッシュで控え、同じ内容をまた拒否しても 1 行のまま」に直した（distribution・record-envelope・tasks 10.1・10.2・台帳の D21）

## R22. 「前の版へ戻すときは、インストーラの rollback が移行の前の退避から D-01 を戻す」「退避の後に届いた記録は未送信から送り直される」は、どちらも実物と合わない
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/design.md
- 根拠: design :264（Migration Plan の戻し）・proposal.md:36（Impact の `migrations/`）。正典では、退避から DB を戻すのは更新の途中で移行が落ちたときだけ（openspec/specs/distribution/spec.md:3448-3455）で、新しい版が待ち受けを開いた後は戻さない（:3521 の Requirement・:3545）。サブコマンド rollback は「更新の途中」の印が無ければ「戻すものはありません」で何もしない（:3548、`crates/installer/src/main.rs:1672-1675`）。更新が通った後に手で前の版へ戻す道は無い。仮に残った退避（:3700「その回の 1 つだけを残す」）を手で戻しても、収集アプリは受け付けられた分を未送信から取り除いている（`Sender.kt:438`・`crates/collector-windows/src/sender.rs:1-8`）ので、退避の後に届いた記録は送り直されず消える。Q7 で移行が 1 つ増えたことで、本人のサーバの 0.1.x からの移行は、更新が通った後は前の版へ戻せない片道になる（Q7 の問いはこれを挙げていない）
- kind: technical
- 提案: design の戻しと proposal の Impact を「更新が通った後は前の版へ戻さない（前の版のサーバは新しい D-01 で起きない。FR-117・FR-129）。更新の途中で落ちたときだけ ST58 の戻しが退避から戻す」に直す。手順書（D11（仮））の移す前の確かめに、サーバの更新は通ったら戻せないことを書く。片道になることを本人に知らせるかは呼び出し元が判断する（要件は変わらない）
- 処置: fixed design.md —— Migration Plan の戻しと proposal の Impact を「更新が通った後は前の版へ戻せない（退避から戻すのは更新の途中で移行が落ちたときだけ）」に直し、Risks に 1 行、D11（仮）と tasks 11.1 の移す前の確かめに「サーバの更新は通ったら前の版へ戻せない」を足した。片道になることは FR-117・FR-129 の帰結で要件は変わらない。PR 本文と GO 資料で本人に見せる

## R23. D23 の「破棄の報告の範囲で控えを消す」は、携帯が捨てた順（積んだ順）と範囲（出来事の時刻）が違うので、捨てずに残っている記録の控えも消しうる。反転条件が既に成り立つ形
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/design.md
- 根拠: design :233-237（D23（仮）。反転条件「破棄の報告の範囲に、捨てずに残っている控えが入る例が見つかる」）。携帯は未送信の先頭（積んだ順）から、積んでからの経過で捨てる（`Outbox.kt:181-190` の `dropHead`、積んだ時刻は `Outbox.kt:58` の `age()`）が、報告の範囲は捨てた記録の出来事の時刻の最小〜最大（`DropReport.kt:210-215`・`:314-315`）。後から積んだ出来事の古い記録（読み直した写真・アプリの利用など）は、捨てられずに範囲の内側に入りうる。その控えが消えると、断られて携帯に残っている記録があるのに `追いついた` が出る（Q7 が塞ぎたかった形）。spec の Scenario（record-envelope :52-55）は範囲の外の控えが残ることしか見ない
- kind: technical
- 提案: D23 に、積んだ順と出来事の時刻のずれを書いたうえで、範囲で消すのを位置の論理ソース（積んだ順と出来事の順がほぼ同じ）に絞るか、範囲で消さず控えの古さ（携帯の上限の 90 日を越えたもの）で消す形へ倒す（反転条件の側）。どちらでも、範囲の内側で捨てていない記録の控えを消さない Scenario を 1 本置く
- 処置: fixed D23 仮 —— 破棄の報告の範囲でも、サーバの時計の古さでも消さない側に倒した（携帯の 90 日は端末の経過の時計 `AgeClock` で数えるので、サーバの時計で 90 日を過ぎた控えを消すのも確かでない）。Scenario を「破棄の報告を受け付けても、記録の控えは消さない」に替えた。反転条件は本人が控えを消すサブコマンド（record-envelope・tasks 10.1・台帳の D23）

## R24. Requirement の本文だけが言い、Scenario が言っていないことがある。design にだけある観測できる振る舞いもある
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/specs/distribution/spec.md・specs/record-envelope/spec.md・design.md
- 根拠:
  - distribution :310「端末が作った時刻の最も古いもの」「エンドポイントと理由の内訳つき」: Scenario :342-345 と :352-355 は端末ごとに控え 1 件だけなので、最も新しいものを出す実装も、内訳を足さず 1 行だけ出す実装も緑になる
  - distribution :381「起動し直した時刻より後に届いた位置で `追いついた` を見る」: 手順書の Scenario :408-411 は「起動し直す手順が `last-received` より前」しか見ない
  - record-envelope :11「消せない」: 控えを消せないときの 500 の Scenario が無い（書けないときの :65-68 だけ）
  - record-envelope :10 の 413・5xx・本文が配列でない要求: Scenario :57-59 は 426 と 401 だけ
  - design :241（D24（仮））の「衛星の読み出しにも出さない」「記録を消す操作は控えに触れない」は観測できる振る舞いだが spec に無い（archive で正典から落ちる）。後者は端末の識別子と出来事の時刻が消す操作の後も残ることを意味する
- kind: technical
- 提案: 控え 2 件（作られた時刻が違う・受け口か理由が違う）の Scenario で最も古い時刻と内訳を見る。手順書の Scenario の THEN に「起動し直した時刻より後に届いた位置で見る」旨の行を足す。消せないときの 500 を 1 本足す。D24 の 2 つを record-envelope の Requirement の本文と Scenario に移す
- 処置: fixed 10.1 —— 控え 3 件の Scenario「控えが 2 件以上あれば、最も古い作られた時刻と、エンドポイントと理由ごとの件数を出す」、手順書の Scenario の THEN に「起動し直した時刻を控える」「起動し直した時刻より後に届いた位置で見る」、「控えを消せなければ、要求全体を 500 で返し、その 1 件は格納しない」、要求全体の拒否の Scenario に 413 と本文が配列でない要求（5xx はサーバ自身の失敗で拒否ではないので本文から外した）、記録を消す操作の Scenario「記録を消しても、控えは残る」を足した。D24 の「衛星にも出さない」は「控えを返す API を足さない」（足さないことで、新しい振る舞いが無い）に直した（tasks 10.1・10.2・11.1 の印と `-- --list` の下限 16・13）

## R25. 新しく書いた文に、言い換えと古い印が残っている
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/specs/distribution/spec.md・specs/record-envelope/spec.md・premises.md
- 根拠: distribution :348「取り込み口が受け付けた後」（R17 で直した「口」が新しい文で戻った。同じ文書の :310 は「エンドポイント」）。tasks.md の 10.1・10.2・11.1 と design D10・D20 の地の文は「受け口」と「エンドポイント」が混ざる。record-envelope :3 の Requirement の名前「収集アプリが捨てずに残す 1 件ごとの拒否」は、PC の収集アプリが 6 つの理由の拒否も捨てずに残す（P26）のに控えないので、本文 :6（携帯の収集アプリが捨てる 6 つの理由）と合わない。premises.md:34（P23）の「design D10（仮）」は D10 が仮でなくなった後も残っている
- kind: technical
- 提案: :348 を「取り込みのエンドポイントが受け付けた後」に、tasks・design の「受け口」を「エンドポイント」にそろえる。Requirement の名前を「携帯の収集アプリが捨てずに残す…」にする（または PC の分も含めると書く）。P23 の「（仮）」を外す
- 処置: fixed tasks.md —— 「取り込み口」を「取り込みのエンドポイント」に、tasks・design・proposal の「受け口」を「エンドポイント」にそろえ、record-envelope の Requirement の名前を「携帯の収集アプリが捨てずに残す…」にし、P23 の「D10（仮）」の（仮）を外した

### 観点ごとの結果（第 2 回の分）

- 観点 1（決定が正典に写っているか）: Q7 は record-envelope の ADDED 1 本（:3-12）と distribution の `last-received` の Requirement（:307-315）・Scenario 5 本（:342-365）・手順書の Requirement（:381）と Scenario（:408-411）、design D10・D11・D20、tasks 10.1・10.2・11.1 に写っている。K1 の詰め（携帯が捨てる 6 つの理由を数えない）は record-envelope :6・:20-22・:70-72。Q8 は distribution :310・:362-365・:381・:411、tasks 10.2・11.1。数値（10 分・控えの件数）は Scenario にある。「当初案を覆したもの」は無し。要件の改訂の印（★ 2026-12-10）は FR-137（requirements.md:1243-1246）と扉 34（:1998）にあり、要件定義書は凍結されていない。食い違いは R21（D21 が FR-137 の「C-01 が捨てずに残すもの」を越えて数える）
- 観点 2（Scenario が検証できるか）: R20・R21（:43-46 が作れない）・R24
- 観点 3（置き場）: R24（D24 の 2 つ）。spec の `core.rejected_item` は出てこない（design と tasks だけ）。`Sender.PERMANENT_ERRORS`（record-envelope :71）は突き合わせの相手の名指しで、観測の手がかりとして使っているので R にしない。proposal の Capabilities（distribution・record-envelope）と `specs/` は一致し、INDEX は訂正の注記（docs/stories/INDEX.md:114）で record-envelope を名指す
- 観点 4（tasks の検証）: 10.1・10.2 はコマンドと rc と `-- --list` の下限を持ち、下限は Scenario の本数と合う。10.1 → 10.2 の順は控えの表が先で正しい。14.1 に `tools/check-migrations.sh` が足された。新しい人間の確認待ちは無い
- 観点 5（Story と要件）: check_chain の観点 8 は通る。ST64 の完了の判定 3 つ目（断った記録が残っていれば追いついたと出ない）は distribution :342-345 と Task 10.2 に当たる。satisfies（FR-136・FR-137）の外を満たそうとする spec は無い
- 観点 6: `review/answers.md` に書いた（Q7・Q8 とも写った。答え以外の変更はあり。Migration Plan の戻しの文がどの D<n> にも当たらず、仮でない D12 も変わったので、決定の行は書かない）
- 観点 7: spec_overlap.py candidates が 0 件（上の機械の検査の表に、手で見た ST62・ST24 の record-envelope を書いた）
- 観点 8（文）: R25
- 観点 9: 該当なし（explain.md は無い）

---

## R20〜R25 の処置の確かめ（2026-12-11）

機械の検査（処置の後）: `openspec validate --strict` valid（INFO は ST62 の MODIFIED の 1 件だけ。前と同じ）/ `check_chain.py` OK / `review_triage.py` OK / `spec_overlap.py candidates` `[]` / `wording.py` は spec の「配った印」（ST62 の逐語）だけ。新しい Scenario（record-envelope 16 本・distribution の last-received 13 本と手順書の 2 本）は全部 tasks.md のどれかの Task に名前で出ており、`-- --list` の下限 16・13 は Task 10.1・10.2 が名指す本数と合う。proposal・tasks の本数（distribution 68・record-envelope 16）も spec と合う。

- R20: 閉じた。record-envelope :11 は 1 件 1 トランザクションのまま、控えの書き込み・削除をその 1 件に入れ、それより前の 1 件は確定したまま残ると書いた。:64-67 は送り直しで揃うことを見て、送る順に依らない（1 件目が先に確定していれば `duplicate: true`）。消せないときの :69-72 も足された
- R21: 閉じた。端末の空の控えと `id` の読めない控えは判定に入らない（distribution :310・D10 の判定の順・D21（仮））。:43-45 は試験で作れる形（同じ内容を 2 回拒否して 1 行・回数 2）になった。端末の空の側は :357-360 の Scenario「端末の分からない控えは件数に出すが、判定を止めない」で固定された（`id` の読めない側は R27）
- R22: 閉じた。design の Migration Plan :264・Risks・proposal :36 は「更新が通った後は前の版へ戻せない」に直り、正典（distribution :3448-3455・:3548）と合う。手順書（D11（仮）・tasks 11.1）にも書く
- R23: 閉じた。D23（仮）は範囲でも古さでも消さない側に倒し、費用（上限で捨てた記録の控えが残ると、その端末の判定が `まだ（断った記録が残っている）` のまま戻らない）と反転条件（本人が控えを消すサブコマンド）を台帳に書いた。Scenario :51-54 は範囲の内側の控えが残ることを見る
- R24: 閉じた（`id` の読めない控えを除く。R27）。控え 3 件の Scenario、手順書の THEN の 2 つの行、消せないときの 500、413 と本文の形の要求、記録を消す操作の Scenario が入り、D24 の「衛星にも出さない」は API を足さないことに直った（ただし「本文が配列でない」は R26）
- R25: 閉じた。「取り込み口」「受け口」は spec・design・proposal・tasks から消えた（`grep` で 0 件）。Requirement の名前は「携帯の収集アプリが…」になり、P23 の「（仮）」も外れた

## R26. 「本文が配列でない要求」は要求全体の拒否ではない。4 つのエンドポイントは JSON のオブジェクト 1 つを 1 件として扱う
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/specs/record-envelope/spec.md
- 根拠: record-envelope :10「要求全体の拒否（401・413・426・本文が配列でない要求）…を控えない」・:57-58（本文が配列でない要求を送る → 400 で拒否され、控えの行は増えない）・design :215。実物は 4 つとも `obj @ serde_json::Value::Object(_) => vec![obj]` で、オブジェクトの本文を 1 件の要求として 1 件ごとに処理し、1 件ごとの結果を返す（`crates/server/src/lib.rs:2386-2390` の `/ingest`、`:3714-3718` の `/heartbeat`、`drops.rs:397-401`、`media_missing.rs:225-229`）。要求全体で断るのは配列でもオブジェクトでもない本文と空の配列だけ（400 と空の結果）。今の文のままだと、オブジェクトの本文で 1 件を拒否したときに :5（1 件の拒否を控える）と :10（控えない）のどちらに従うかが決まらない。Scenario の「本文が配列でない要求」も、オブジェクトを送る試験なら 400 にならないことがある（受け付けられる 1 件なら 200）
- kind: technical
- 提案: :10・:57-58・design :215 を「本文が配列でもオブジェクトでもない要求と、空の配列」に直す。オブジェクト 1 つの本文で拒否した 1 件は配列の 1 件と同じく控えることを Requirement に書く（要るなら Scenario を 1 本足す）
- 処置: fixed design.md —— 要求全体の拒否を「本文が配列でも JSON のオブジェクトでもない要求・空の配列」に直し（オブジェクト 1 つの本文は 1 件として扱うので控える）、record-envelope の Requirement と Scenario「要求全体を拒否したときは控えない」の WHEN（JSON の文字列の本文・空の配列）を合わせた

## R27. 「`id` の読めない控えは、どの端末の判定にも入れない」を見る Scenario が無い
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/specs/distribution/spec.md
- 根拠: distribution :310「端末の分からない控えと `id` の読めない控えがあれば、その件数を別の行で出し、どの端末の判定にも入れない」。判定を止めないことを見るのは「端末の分からない控えは件数に出すが、判定を止めない」（端末が空の破棄の報告）だけ。端末の識別子は読めて `id` だけが読めない控え（例: `phone-a` の、`id` が UUID でない生存信号）は、端末ごとの控えの件数に入れて `まだ（断った記録が残っている）` にする実装でも、今の Scenario は全部緑になる。D21（仮）の目的（携帯が作らない 1 件で本人の携帯の移行を止めない）がこちらの側では固定されていない。design :222 は件数を「端末の分からない控え」の 1 行に出すと言い、spec :310 は「その件数を別の行で」と言うので、`id` の読めない控えをどの行に出すかも読み分けられない
- kind: technical
- 提案: 「`id` の読めない控えは件数に出すが、その端末の判定を止めない」の Scenario を 1 本足し（GIVEN 位置が 3 分前の `phone-a` と、`phone-a` の `id` の読めない生存信号の控え → THEN 件数の行に 1、`phone-a` は `追いついた`）、Task 10.2 に印と下限 14 を足す。件数を出す行の名前を design と spec でそろえる
- 処置: fixed 10.2 —— Scenario「id の読めない控えは、その端末の判定も止めない」を足し、件数は両方を合わせて「判定に入れない控え」の 1 行に出すと distribution の本文・design D10・tasks 10.2 で揃えた（`-- --list` の下限 14）


---

## R26・R27 の処置の確かめ（2026-12-11）

機械の検査（処置の後）: `openspec validate --strict` valid（INFO は ST62 の MODIFIED の 1 件だけ）/ `check_chain.py` OK / `review_triage.py` OK / `spec_overlap.py candidates` `[]` / `wording.py` は spec の「配った印」（ST62 の逐語）だけ。distribution の ADDED は 69 本で、proposal・tasks の本数と合う。新しい Scenario「id の読めない控えは、その端末の判定も止めない」は Task 10.2 に印があり、`-- --list` の下限は 14 で、10.2 が名指す本数と合う。

- R26: 閉じた。record-envelope :10 と design :215 は、要求全体の拒否を「本文が配列でも JSON のオブジェクトでもない要求・空の配列」に直した（実物の `lib.rs:2388`・`:3716`、`drops.rs:399`、`media_missing.rs:227` と合う）。オブジェクト 1 つの本文は :5 の 1 件の拒否として控える、と design :215 に書かれ、:10 と :5 のどちらに従うかも決まった。:57-58 の WHEN は JSON の文字列の本文と空の配列で、どちらも実物では 400 になる
- R27: Scenario については閉じた。distribution の「id の読めない控えは、その端末の判定も止めない」が、`phone-a` の控えの件数 0 と判定 `追いついた` を固定する。行の名前は distribution :310・design D10 :144・tasks 10.2 で「判定に入れない控え」にそろった。ただし D21 の本文に古い名前が残る（R28）

## R28. design D21 の本文だけが、件数を出す行を古い名前「端末の分からない控え」の 1 行と書いている
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/design.md
- 根拠: design.md:222（D21（仮））「`last-received` は件数を「端末の分からない控え」の 1 行に出すだけで、どの端末の判定にも入れない（D10）」。R27 の処置の後は、distribution :310、design D10 :144、tasks 10.2 が「判定に入れない控え」の 1 行（端末が読めて `id` だけが読めない控えも入る）に統一された。D21 の文のままでは、`id` だけが読めない控えが「端末の分からない」行に入るのかが読み分けられない（R27 が挙げた読み分けの残り）
- kind: technical
- 提案: design.md:222 の「「端末の分からない控え」の 1 行」を「「判定に入れない控え」の 1 行」に直す
- 処置: fixed D21 仮 —— design D21 の文を「両方を合わせた件数を「判定に入れない控え」の 1 行に出すだけ」に直した


---

## R28 の処置の確かめ（2026-12-11）

- R28: 閉じた。design.md:222（D21（仮））は「`last-received` は両方を合わせた件数を「判定に入れない控え」の 1 行に出すだけ」になり、distribution :310・:360・:365、design D10 :144、tasks 10.2 と同じ名前になった。change の中（review/ を除く）に「「端末の分からない控え」」の行の名前は残っていない（`grep` で 0 件）。`openspec validate --strict` valid（INFO は ST62 の 1 件）/ `check_chain.py` OK / `review_triage.py` OK。新しい指摘は無い

---

## 第 3 回 Q9 の写し（`spec --answers Q9`。2026-12-18、feat ブランチ）

## R29. 表に `先` が出る端末では「5 分以内まで待つ」を本人が表で確かめられず、D25 の理由の文が事実と合わない
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/design.md（D25・D10 の「10 分の根拠」）、tasks.md 16.2
- 根拠: 位置の行の作られた時刻と分は `max(event_time)` から出る（crates/server/src/lib.rs:712-724）。時計を直した後も、本物の時計が未来の時刻に追いつくまで位置の行は `先` のまま。D10 は「表の分で 5 分以内まで待てる」を 10 分の閾値の理由にし、手順書（docs/owner-migration.md:29）もそう勧める。D25 の「表と判定の食い違いを読み解かなくて済む」は、Scenario「…時計を直した後に届いた位置で追いついた」の状態と食い違う
- kind: technical
- 提案: 判定の行に判定に使った 1 件の時刻を足すか、手順書と D10 に「`先` の端末では 5 分以内の目安は使えない」と書き、D25 の理由の文を事実に合わせる
- 処置: fixed D25 —— 後者にした（出力の形を足さない。答えの範囲の中で閉じる）。D25 の理由の文を事実に合わせ、D10 の 10 分の根拠に `先` の端末では目安が使えず判定だけで決めると足し、D25 の手順書の項目と tasks 16.2 に同じ説明を書いた

## R30. Requirement の「その記録を端末が作った時刻」が、最大の値を出す実装・D25 と食い違う
- 成果物: openspec/changes/st64-unlabeled-guard-and-owner-migration/specs/distribution/spec.md（last-received の Requirement の 1 文目）
- 根拠: 実装は `max(ingest_time)` と `max(event_time)` を別々に取る（lib.rs:712）。時計を直した後の状態では、最後に届いた記録と作られた時刻の最大の記録が別になる
- kind: technical
- 提案: 「端末が作った時刻の最も新しいもの」に直し、別の記録の値になりうると添える
- 処置: fixed specs/distribution/spec.md —— 提案のとおり直した

## R31. 本人の答えの数値「1 分を越えて」の上の側が Scenario で固定されていない
- 成果物: 同じ spec.md の新しい Scenario
- 根拠: 判定で除く側の Scenario は半年先の 1 本だけで、許しの幅を 1 時間にした実装でも全部通る。1 分は本人が選んだ選択肢の文にある数値
- kind: technical
- 提案: 「しか無ければ判定できない」の GIVEN を 1 分 1 秒先にし、表も 1 分 1 秒先で `先` になることを押さえる
- 処置: fixed specs/distribution/spec.md —— 「しか無ければ判定できない」と「今からの分は、先と出す」の GIVEN を 1 分 1 秒先にした。tasks 16.1 の試験の中身も合わせた

## R32. Scenario「今より 1 分を越えて先に作られた記録の今からの分は、先と出す」の THEN が主張を 3 つ束ねている
- 成果物: 同じ spec.md
- 根拠: THEN が `phone-a` の分が `先`・作られた時刻が半年先・`phone-b` の分が 0 の 3 つ
- kind: technical
- 提案: 1 分先までは 0 に丸めることを別の Scenario に分け、作られた時刻の主張は外すか独立させる
- 処置: fixed specs/distribution/spec.md —— 「作られた時刻が今より 1 分先までの記録の今からの分は、0 と出す」を分けて足し、作られた時刻の主張は外した（Requirement の本文が持つ）。tasks 16.1 に印と試験を足し、本数の下限を 21 にした

## R29〜R32 の処置の確かめ（2026-12-18）

機械の検査（直した後）: `openspec validate --strict` は valid。`check_scenarios.py` は担保なし 6 件で、新しい 6 本（判定 3 本・表 2 本・手順書 1 本）だけ。印は Task 16.1（5 本）と 16.2（1 本）で置かれ、16.3 で突き合わせる。`wording.py` は変えた行に掛からない（出るのは spec.md:684・685・687 の既存の行だけ）。`spec_overlap.py candidates` は 0 件。

- R29: 閉じた。D10 の「10 分の根拠」の末尾（design.md:156）に、位置の行が `先` の端末ではこの目安が使えず判定だけで決めることが入った。D25 の理由の文（design.md:261）は、位置の行が `先` のまま判定（`追いついた`）と並ぶことを事実どおりに書いている。D25 の手順書の項目と tasks 16.2 にも同じ説明がある。出力の形は変えていない（判定の行に時刻を足さない）。5 分の目安はもともと specs に無く design と手順書の勧めなので、`先` の説明も同じ置き場でよい（check-owner-migration-doc.sh の確かめの外になるのは、5 分の勧めと同じ扱い）
- R30: 閉じた。Requirement の 1 文目が「端末が作った時刻の最も新しいもの」になり、届いた時刻と作られた時刻が別の記録の値になりうると添えた。`lib.rs:712` の `max(ingest_time)`・`max(event_time)` と D25 に合う
- R31: 閉じた。「しか無ければ判定できない」の GIVEN は 1 分 1 秒先、「ちょうど 1 分先は判定に使う」と合わせて、判定の境が両側から決まる。表も「1 分 1 秒先 → `先`」と「30 秒先 → 0」で両側から決まる（ちょうど 1 分先の表の値は Scenario に無いが、Requirement の本文の「1 分を越えて」と判定の側の境で読める。指摘にしない）。tasks 16.1 の試験の中身も合っている
- R32: 閉じた。表の Scenario は「`先` と出す」「0 と出す」の 2 本に分かれ、それぞれ THEN の主張は 1 つ。作られた時刻の主張は外れて、Requirement の本文（R30 の直し）が持つ
- Task 16 の検証: 16.1 の本数の下限 21 は、今の 17 本に新しい 4 本（時計を直した後・1 分先まで判定に使う・`先` と出す・0 と出す）を足した数で合う。新しい試験にも `st64_last_received_` の名前を付ければ成り立つ。16.1 と 16.2 は互いに依存しない。Global Constraints の ADDED の本数 80 は、spec.md の `## ADDED` と `## MODIFIED` の間の Scenario の数（80）と合う
- 新しい指摘: なし
