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
