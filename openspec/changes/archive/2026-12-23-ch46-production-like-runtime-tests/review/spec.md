# CH46 spec レビュー（spec --draft。Q1〜Q13 は答え待ち、推奨 A で書いた版を読む）

対象: `openspec/changes/ch46-production-like-runtime-tests/`（proposal・specs/runtime-tests/spec.md・design.md・tasks.md・deep.md・deep-questions.json・premises.md・review/deep.md）と `docs/changes/CH46.md`。
このレビューで確かめた現在の木: ブランチ `docs/ch46-upstream`（2026-12-18）、`origin/main`、`origin/feat/ch21-trial-use-before-verify`。

## 機械の検査

| コマンド | 結果 |
|---|---|
| `openspec validate ch46-production-like-runtime-tests --strict` | valid |
| `python3 scripts/check_chain.py .` | chain: OK（warn 1 件: FR-109。この change とは関係しない） |
| `python3 scripts/check_scenarios.py . ch46-production-like-runtime-tests` | FAIL: 担保なし 35 件（この change の Scenario 全部。実装の前なので想定どおり。ただし R12 の 6 件は実装の後も担保なしのまま残る） |
| `python3 scripts/review_triage.py . ch46-production-like-runtime-tests` | FAIL 19 件: review/deep.md の処置がすべて `accepted`（決まった語に無い）。R1 と R14 は loss 付きなのに `accepted` で閉じている（→ R22） |
| `python3 scripts/spec_overlap.py candidates . ch46-production-like-runtime-tests` | `[]`（0 件） |
| `python3 scripts/wording.py …/spec.md …/design.md` | 出力なし（引っかかった語は無い。読んで拾ったものは R21） |

---

## R1. D6（仮）は Q2 の推奨 A が約束した 2 点（窓が出る時機・CH21 の席と録画との順番）を満たしていない。仮の決定の範囲を越えているので、正しい事実で Q2 を問い直す
- 成果物: openspec/changes/ch46-production-like-runtime-tests/design.md
- 根拠: deep-questions.json の Q2 の A の gain「窓が出るのは確認バッチの準備のときだけ」と context「確認バッチの準備で走らせる場合は、CH21 の試用の席・録画と順に並べ、同時には起こさない」/ design.md:74-76（窓は「確認バッチの準備から 1 時間前後の後」。D6 は自分で「Q2 の推奨の…より遅い」と書いている）/ openspec/changes/ch21-trial-use-before-verify/premises.md:44（確認バッチの候補は 1 日に 1〜5 回作り直される。確かさ 4）→ 作り直しのたびに待つ処理が 1 つずつ起き、窓が 1 日に最大 5 回、時刻の読めないときに出る / premises.md:34（CH21）（録画は別の Sandbox が動いていれば撮らずに止まり、片付けのときに動いている Sandbox を全部止める）/ `git show origin/feat/ch21-trial-use-before-verify:tools/verify-prep.sh` 177-178 行（CH21 の席は準備の中で最大 9,960 秒走り、Sandbox を使う）/ spec.md:32-53・tasks.md:89-97 に、席・録画・ほかの待つ処理と同時に Sandbox を起こさないための順番の決め方が無い
- kind: conflict
- 提案: Q2 の推奨そのものは「準備のときに 1 回だけ窓が出て、席と録画とは順番に並ぶ」と人間に見せている。D6 では窓の時機・回数・取り合いが Q2 の比べる軸（本人の画面に窓が出ることと、捕まえる早さの釣り合い）の上で変わるので、仮の決定では引き継げない。Q2 の A の gain と cost を「窓は準備から 1〜4 時間ほど後に出る。作り直しのたびに出うる。録画と席の後に順番に並べる」に直してから答えを待つ。D6 と spec には、Sandbox を同時に 1 つだけ起こす順番の決め方（席・録画・前の候補の待つ処理）を書く。
- 処置: fixed D6 仮 —— D6 を作り直した: 確認バッチに入る PR のうち配る物を変えるものについて、その PR の head の CI が既に組んだ zip で、準備の中で CH21 の試用より前に 1 つずつ走らせて畳む。窓は準備の間だけ出て、録画・試用の席と同時に Sandbox を起こさない。Q2 の推奨が本人に見せた約束（準備のときだけ窓・順に並べる・CI が組んだ zip）を満たすので、問いの文面は事実と合ったまま（kind を premise → conflict に直した。統合した木と PR の head の違いを反転条件つきの仮として残すため）

## R2. 待つ処理は準備の時点の commit で CI の run を探すが、確認バッチは準備の後で commit を足して push するので、この探し方では毎回見つからず「走らなかった」で終わる
- 成果物: openspec/changes/ch46-production-like-runtime-tests/design.md（D6）・specs/runtime-tests/spec.md・tasks.md（5.1）
- 根拠: `.harness2/scripts/verify_batch.sh:187-221`（手順 2 で `tools/verify-prep.sh` を呼んだ後、録画（200-203）・前後の比較・`git add docs/verify && git commit`（217）を経てから `git push`（221）する）→ CI の pull_request の run の head はこの後の commit で、準備のときの HEAD ではない / design.md:75「`gh run list --commit` で探し」/ tasks.md:89「`sandbox-wait.sh <tag> <commit>` … その commit の CI の run」/ spec.md:36「確認バッチの PR の CI がその木の commit で配る zip を組み終えるのを最大 3 時間待ち」。あわせて、3 時間は準備の中から数え始めるが、CI が始まるのは CH21 の席（最大 9,960 秒。R1 の根拠）と録画の後の push からなので、席が長いと zip が組まれる前に 3 時間が過ぎる
- kind: technical
- 提案: 探す鍵を commit でなく確認バッチのブランチ（`verify/<tag>` の最新の head。`gh run list --branch`）にする。待つ時間は push の後から数える（例: 準備の中では起こさず、`verify/<tag>` の PR ができるのを待ってから CI を待つ）。spec の「その木の commit」をこの形に合わせ、作り直しで置き換えられた候補の待つ処理は止める、を書く。
- 処置: fixed D6 —— 統合した木の CI を待つ形をやめ、確認バッチに入る PR の head の CI の zip を使う（準備の時点で揃っている）

## R3. 「配る物のパス」の列が足りない。`web/src/` だけの差分を「配る物を変えない」とする Scenario は事実と違う
- 成果物: openspec/changes/ch46-production-like-runtime-tests/specs/runtime-tests/spec.md
- 根拠: spec.md:34（`tools/release/`・`crates/installer/`・`crates/server/`・`crates/collector-windows/` だけ）/ spec.md:47-49（`web/src/` だけの差分なら走らせない）/ tools/release/build.sh:89（サーバは `ASHIATO_WEB_DIST` で画面を埋め込んで組む。画面を変えるとサーバの zip の中身が変わる）/ `ls crates/`（`updater`・`update-check`・`winsvc`・`build-stamp` も配る物に入る）/ CLAUDE.md の構成表（`MIGRATIONS` は `build.rs` が `migrations/ORDER` から組む。移行だけの差分でもサーバの exe が変わる）/ CI の `package-windows` は `tools/release/changes.sh code` の判定で走る（.github/workflows/ci.yml:590-592）。比べる相手 `origin/verify/<前の tag>`（design.md:77）も、作り直された候補（`verify/…-record` を含めて 42 本ある）のどれを指すかが決まっていない
- kind: technical
- 提案: 判定を CI と同じ `tools/release/changes.sh code` にし、比べる相手を `origin/main` との分かれ目にする（確認バッチの木は origin/main に PR を重ねたものなので、差分 = まだ main に無い変更）。そうすれば、待つ処理を起こすのは CI が zip を組む回とちょうど同じになる。Scenario の「`web/src/` だけ」は、実際に zip が変わらない例（`docs/` だけなど）に替える。
- 処置: fixed D6 —— 判定を CI と同じ `tools/release/changes.sh code`（PR の base と head の差分）にした。Scenario の例を `docs/` と `openspec/` だけの PR に替えた

## R4. requires に CH44 を入れても CH44 の直しが main に入るとは限らない。「latest-main で通る」（Task 4.2）と「CH44 の merge の 1 つ前」（D2）は、merge 済みであることを前提にしている
- 成果物: openspec/changes/ch46-production-like-runtime-tests/design.md（D2・D3）・tasks.md（4.2・10.2）
- 根拠: `git log origin/main` に CH44 の実装の merge が無い（main にあるのは `docs/ch44-upstream` の PR #525 だけ。`feat/ch44-updater-no-state-read` は別にある）→ D3 の「CH44 の直しはまだ main に無い」は正しい / `.harness2/scripts/story_deps.py` の冒頭「後続が実装を使える: 依存 Story の下流が終わっている … 人間の確認・main への merge・archive は待たない」→ requires で待てるのは CH44 の下流の完了で、merge ではない / tasks.md:84（`sandbox-install.sh --no-report latest-main` rc=0。main の CI の zip に CH44 の直しが無ければ、更新係の段で rc=1）/ design.md:45（「直しの前の main（CH44 の merge の 1 つ前）」。merge が無ければその commit も無い）/ tasks.md:8（着手の前提に `story_deps.py included` を使う。今は CH21・CH44 とも rc=1 で記録なし）。Q3 の推奨「CH21 の merge を待つ」も同じく、merge ではなく取り込みで満たされる
- kind: technical
- 提案: D3 の理由はそのままでよい。ただし「今の版」はこの change のブランチ（CH44 を取り込んだ木）の PR の CI の zip（`sandbox-install.sh <この枝の head>`）で示し、`latest-main` は使わない。CH44 を戻した版は「CH44 の直しの commit の親」で組む、に直す。Q3 の「merge を待つ」も「下流が取り込める（requires）まで待つ」と書き分ける。
- 処置: fixed D3 —— 「今の版」はこの change のブランチ（CH21・CH44 を取り込んだ木）で示し、CH44 を戻した版は CH44 の直しの commit を戻して組む。`latest-main` を外した（tasks 4.2・10.2）。Q3 の表の行も「取り込めるまで待つ」に直した

## R5. 統計のスクリプトを、レビューの席が読む前に本番の写しへ当てている。Q5 の推奨が書いた「決まったスクリプトは repo に置き、レビューを通す」が守られない
- 成果物: openspec/changes/ch46-production-like-runtime-tests/tasks.md
- 根拠: deep-questions.json の Q5 の context「決まったスクリプトは repo に置き、レビューを通す。出すのは…だけ」/ tasks.md:32-43（1.1 で `stats.sh` を書き、すぐ 1.2 で本番の写しに走らせる。下流のコードレビューは全 Task の後）/ design.md:92（統計を取るまでの仮の値（PC 14,000 行・29 MB など）が既にある）/ Q5 の loss は `exported`（AI の提供元へ出たら取り消せない）
- kind: conflict
- 提案: 下流の Task では D8 の仮の値で `volumes.env` を書き、試験を全部その値で通す。本番の写しに `stats.sh` を当てるのは、コードレビューで `stats.sh` が通った後の段（merge の後の確認バッチの項目、または別の follow-up）に移し、そこで `volumes.env` を統計の値に置き換える。順番を変えられないなら、「レビューの前に本番の写しへ当てる」ことを Q5 の A の代償として人間に見せる。
- 処置: fixed D7 仮 —— 本番の写しに当てるのを最後の Task 12 に移し、Task 1 のレビューが通った後だけにした。それまでは公開済みの CH34 の実測から決めた D8 の仮の値で通す（kind を irreversible → conflict に直した。この指摘に loss は無く、失う側（本番の記録が外へ出る）は Q5 として本人に問うている）

## R6. tasks は、統計のスクリプトが落ちたら AI が直して本番の写しに当て直すことを許している。Q5 の推奨と D7 は「落ちたら直さずに本人に返す」
- 成果物: openspec/changes/ch46-production-like-runtime-tests/tasks.md
- 根拠: tasks.md:20「スクリプトが落ちたら、直すために表を覗かず、落ちた段と SQLSTATE だけを見て直す。それでも直せなければ A として本人に返す」/ design.md:84「AI の席は戻した DB に直接つながない（落ちたら直さずに本人へ返す。Q5 の context）」/ Q5 の context「AI は戻した DB に psql などで直接つながない（落ちたら直さずに本人に返す）」
- kind: technical
- 提案: tasks の Global Constraints を D7 と Q5 に合わせ、「本番の写しで落ちたら直さず止め、A として返す（偽の写しの自己試験で直すのはよい）」にする。
- 処置: fixed D7 —— Global Constraints と Task 12 に「本番の写しで落ちたら直さずに止め、A として返す。直してよいのは偽の写しの自己試験だけ」を書いた

## R7. `VERBOSITY=terse` のうえで標準エラーを捨てると SQLSTATE が取れない。標準エラーを拾えば、terse でも本文に行の値が載るエラーがある。自己試験の「一意性の違反」は、値が DETAIL にしか出ないので漏れを捕まえない
- 成果物: openspec/changes/ch46-production-like-runtime-tests/design.md（D7）・tasks.md（1.1）・specs/runtime-tests/spec.md
- 根拠: design.md:84・tasks.md:34（`-v VERBOSITY=terse`、「標準エラーは捨てて SQLSTATE と終了コードだけを拾う」。SQLSTATE は標準エラーの文にしか出ないので、捨てると拾えない）/ PostgreSQL のエラーの本文は、terse でも値を含むことがある（例: `invalid input syntax for type uuid: "<値>"`（22P02）・`value too long for type …`）。DETAIL・CONTEXT を落とすだけでは足りない / spec.md:88-90・tasks.md:35(b)（自己試験に使う壊し方は「一意性の違反」。その値は DETAIL にしか出ないので、terse で本文を出す作りでも試験が通ってしまう）
- kind: technical
- 提案: psql は `-v VERBOSITY=sqlstate` で走らせ、標準エラーは一時ファイルに受けて `^[0-9A-Z]{5}$` の形だけを拾う、を D7 と tasks に書く。Scenario の壊し方は「本文に値が載るエラー（型の変換の失敗など）」にし、その値の文字列が出力に無いことを見る。
- 処置: fixed D7 —— `VERBOSITY=sqlstate`、標準エラーは一時のファイルに受けて 5 文字の SQLSTATE だけを拾う。Scenario の壊し方を型の変換の失敗（本文に値が載るエラー）にした

## R8. 統計の JSON に出る「日付」が、写しの日付だけなのか、件数が最も多かった日付なども含むのかが決まっていない
- 成果物: openspec/changes/ch46-production-like-runtime-tests/specs/runtime-tests/spec.md
- 根拠: spec.md:78「1 日の件数の最大と、それぞれの統計の日付だけ」/ spec.md:86「出力の JSON の値は数と日付だけ」→ 最も多かった日の日付や、記録の最初と最後の日付を出しても Scenario は通る / Q5 の context は出してよいものを「ソースごとの件数・1 件の大きさの分布・日ごとの件数の最大だけ」と挙げ、時刻の並びは出さないとしている
- kind: technical
- 提案: 出してよい日付を「写し（統計）を取った日 1 つ」に限る、と Requirement と Scenario に書く（「最も多かった日の日付・記録の最初と最後の日付を出さない」）。
- 処置: fixed D7 —— 出してよい日付を統計を取った日 1 つに限り、spec の Requirement と Scenario に書いた

## R9. D7 の反転条件が `volumes.env` に理由の行を足すとしているが、spec と `--check-volumes` はその行を許していない
- 成果物: openspec/changes/ch46-production-like-runtime-tests/design.md
- 根拠: design.md:87（「量を runner に収まる上限で切って `volumes.env` に理由を 1 行書く」）/ spec.md:96-98（各行は量の名前と整数か統計の日付だけ）/ tasks.md:36（`--check-volumes` は `<名前>=<整数>` か `STATS_DATE=` だけを通す）。理由の文に統計の数を書けば、Q4 の「repo には丸めた量と日付だけ」も越える
- kind: technical
- 提案: 理由は `volumes.env` でなく `docs/testing.md` の節か commit の本文に、数を書かずに置く、と D7 を直す。
- 処置: fixed D7 —— 反転条件の書き先を `docs/testing.md` の CH46 の節（数を書かない）にした

## R10. 新しい workflow は既定のブランチ（main）に入るまで `workflow_dispatch` で起こせない。作業箱の中の `gh` には資格情報も無い。Task 9.1 の検証と、Task 10.2 の CH35・CH37 の証跡は merge の前に取れない
- 成果物: openspec/changes/ch46-production-like-runtime-tests/tasks.md（前書き・9.1・10.2）・docs/changes/CH46.md（完了の判定 4）
- 根拠: GitHub Actions の仕様（`workflow_dispatch` が起こせるのは、その workflow のファイルが既定のブランチにあるときだけ）。`runtime-nightly.yml` は main に無い（`ls .github/workflows/`）/ tasks.md:12・144（`gh workflow run runtime-nightly.yml --ref <枝>`）/ tasks.md:155（CH35・CH37 は PR の枝で `crash-restart` を手動で起こす）/ `~/.config/systemd/user/hx-dev.service.d/workbox-tests.conf:4`（`HARNESS_WORKBOX=tests`。検証は作業箱で走る）/ `.harness2/scripts/workbox.py:90`（`GH_TOKEN` を箱に渡さない）と README の作業箱の節（`.config/gh` を渡さない）/ CH46.md:147（完了の判定 4「Windows の CI で通す（tasks 8.1・9.1）」）
- kind: technical
- 提案: merge の前の実地の証跡は、PR の `pull_request` で走る形にする（例: `runtime-nightly.yml` に `pull_request`（`paths: tools/runtime-tests/**` など）を足し、PR の CI の run を証跡にする。または既存の ci.yml に、`tools/runtime-tests/**` が変わったときだけ走る job を置く）。`gh` を使う検証は host_only に入れる（R14）。
- 処置: fixed D11 —— workflow に `pull_request`（実行時試験のパス）と `push`（`runtime-check/**`）の起動を足し、下流の Windows の証跡は一時の枝で取る。PR の CI の確かめは 13.1（deploy）に置いた。`gh` を使う証跡は host_only の `evidence-run.sh` に寄せた

## R11. Task 10.2 は戻した版を Windows の runner で組むと書くが、そのためには戻した木を公開の repo へ push する必要があり、「戻した差分は repo に置かない」と矛盾する。手動の run の `issues` の job は、わざと落とした版で受け皿に issue を開く
- 成果物: openspec/changes/ch46-production-like-runtime-tests/tasks.md（10.2）
- 根拠: tasks.md:154-155（「戻した木で `tools/release/build.sh` を Windows の runner で組む」「入力の `zip_ref` で戻した版の枝を指す」）/ tasks.md:22・spec.md:204・design.md:51（戻した差分は commit しない・repo に置かない）/ tasks.md:138-139（`issues` の job は rc=1 で `report.sh … failed` を呼ぶ）→ 戻した版の run で受け皿に「実行時試験: crash-restart が落ちた」が開く
- kind: technical
- 提案: CH35・CH37 は「同じ型を作り出す」側で示す（例: 試験の組み立ての zip に、戻した版の収集アプリの exe だけを手元の Windows の cargo で組んで差し替える）か、戻した版の枝を push すると決めるなら spec の「repo に置かない」を「main に置かない・終わったら枝を消す」に直す。どちらでも、戻した版の run は `report.sh` を呼ばない（`--no-report` に当たる入力を workflow に足す）と書く。
- 処置: fixed D12 —— spec を「main に置かない（一時の枝に push したら証跡の後に消す）」に直し、`issues` の job は `schedule` のときだけ走らせる

## R12. 戻した版で落ちることを言う Scenario 6 本は、印を `evidence/reverted.md` に置くので、check_scenarios が数えない。archive の後は、試験の無い Scenario として正典に残る
- 成果物: openspec/changes/ch46-production-like-runtime-tests/specs/runtime-tests/spec.md・tasks.md（10.2）
- 根拠: tasks.md:157-159（印は `evidence/reverted.md` の各節に `Scenario: <名前>` の行として置く）/ `.harness2/scripts/check_scenarios.py:62-63`（`.md` は印として読まない。`TEST_EXT` に無い）→ spec.md:24-30・112-114・126-128・156-162 の 6 本は実装の後も担保なしで、merge の関門と以後の check_scenarios を落とす / Q8 の推奨は「一度だけ示す」なので、正典に残る Scenario を毎回確かめる試験は作られない / CH28 の Scenario（spec.md:20-22）の印は、zip の目録を静的に見る自己試験（tasks.md:81）に置かれ、Scenario が言う「まっさらな Windows の試験を走らせると DB の初期化の段で落ちる」を観測していない
- kind: technical
- 提案: 一度だけ示すことは、Requirement「戻した版で落ちることを一度示して証跡に残し…」と、`check-reverted.sh` が確かめる Scenario 1 本にまとめ、個々の「戻した版では落ちる」の 6 本は Scenario から外して `evidence/reverted.md` の節の中身にする。毎回確かめられるもの（DLL を抜いた入力・413 を返す受け口・古い控え）は、自己試験が実際に観測できる言い方の Scenario にする。
- 処置: fixed D12 —— 戻した版で落ちる 6 本の Scenario を外し、証跡の中身にした。CH28 の Scenario は自己試験が観測できる言い方（DLL の欠けた目録で判定が落ちる）にした

## R13. 携帯の量の計測試験は、印を付けないと毎回の PR の CI と手元の全体の実行で走る。`ONLY` の経路は計測の引数を渡せない
- 成果物: openspec/changes/ch46-production-like-runtime-tests/tasks.md（7.1）
- 根拠: .github/workflows/ci.yml:511（`android-instrumented` は androidTest の全クラスを走らせ、外すのは `notClass` の 3 つだけ）/ tools/android-emulator.sh:155（手元の全体の実行も同じ）/ `UsageVolumeInstrumentedTest` は外したうえで専用の台本で走らせる前例（ci.yml:508 の注記）/ tasks.md:113-116（`Ch46VolumeInstrumentedTest` を androidTest に足し、`ONLY=` で走らせる。外す手順が無い）/ tools/android-emulator.sh:142-143（`ONLY` の経路は `class` しか渡さず、`ashiatoVolumeRows` は届かない）/ spec.md:119（「数分を超えるので、夜間の試験として走る」）/ tasks.md:25-26（触ってよいパスに `ci.yml`・`tools/android-emulator.sh` が無い）
- kind: technical
- 提案: `UsageVolumeInstrumentedTest` と同じく、`ci.yml` と `tools/android-emulator.sh` の `notClass` に足して毎回の実行から外し、`volume-android.sh` は `am instrument -e ashiatoVolumeRows …` で直に呼ぶ、を Task 7.1 に書く。触ってよいパスと Task 11.1 の範囲の検査にも 2 つのファイルを足す。
- 処置: fixed 7.1 —— `ci.yml` と `tools/android-emulator.sh` の `notClass` に足し、`volume-android.sh` は `am instrument -e` で直に呼ぶ。引数が無ければ試験は失敗する

## R14. Task 4.2 の検証は host_only でないと走らないが、host_only に足すのは後の Task 11.1。`volume-android.sh` はどこでも足していない
- 成果物: openspec/changes/ch46-production-like-runtime-tests/tasks.md
- 根拠: tasks.md:84（`sandbox-install.sh --no-report latest-main`。Windows の `wsb` と `gh` が要る）/ tasks.md:167（host_only への追加は 11.1）/ tools/workbox.json の host_only（今は `tools/release/sandbox-probe\.sh` などだけで、`tools/runtime-tests/` に当たる行が無い）/ `.harness2/scripts/workbox.py:142-143`（検証のコマンドの文字列で決める）/ `HARNESS_WORKBOX=tests`（R10 の根拠）→ 4.2 の検証は作業箱の中で走り、Windows にも `gh` の資格情報にも届かない / tasks.md:118（`volume-android.sh` は `tools/android-emulator\.sh` の正規表現に当たらないので、エミュレータを起こせない箱に入る）
- kind: technical
- 提案: host_only への追加（`tools/runtime-tests/(sandbox-install|sandbox-wait|volume-android)\.sh`）を Task 4.2 の最初に移し、R10 で `gh` を使うことにした検証も同じ行に入れる。
- 処置: fixed 4.1 —— host_only の追加（`sandbox-install`・`volume-android`・`evidence-run`）を Task 4.1 の最初に移した

## R15. 異常終了の試験の量と時間が、送る間隔の 5 分と合わない。2,000 件を流しきるのに 1 つの場面あたり 45 分ほどかかり、3 つの場面は 60 分の job の上限に収まらない
- 成果物: openspec/changes/ch46-production-like-runtime-tests/design.md（D10・D11）・tasks.md（8.1）
- 根拠: crates/collector-windows/src/runtime.rs:58（`SEND_INTERVAL_SEC = 300`）・1104-1114（最初は起きてすぐ送り、その後は 5 分ごとに 1 束）/ sender.rs:17（1 束 200 件）/ `grep ASHIATO_COLLECTOR_TEST_ crates/collector-windows/src`（間隔を縮める差し込みは無い）/ design.md:107（2,000 件を積む）/ spec.md:136・142・146・150（止める前に積んだ分が全部 DB に入ることを確かめる）→ 2,000 件 = 10 束 ≒ 45〜50 分を 3 回 / design.md:114・tasks.md:139（`timeout-minutes: 60`）/ D10 の反転条件（design.md:109）は待つ時間を縮めるだけで、流しきる時間は縮まらない。あわせて「送信の最中」は 1 つの要求の間の短い時間で、「行数が増え始めたのを見てから殺す」（design.md:107）では束を受け付け終えた後になり、Scenario の WHEN（spec.md:141・145）を観測できない
- kind: technical
- 提案: 異常終了の場面では量を見る必要が無いので、積むのは 1〜2 束（200〜400 件）にする。WHEN を観測できる言い方にする（例: 「サーバが束を受け付けた後で、収集アプリが未送信から取り除く前に殺す」。DB の行数の増加と outbox の行数が減っていないことの両方を見て殺す）。場面ごとの所要時間の見積もりを D10 に書き、job の上限をそれに合わせる。
- 処置: fixed D10 —— 各場面で積むのを 400 件までにし、所要時間の見積もり（約 50 分）を書いて job の上限を 90 分にした。WHEN を「DB の行数が増え始めたのを見て」にした

## R16. 「記録が届いていない」の通知を書き出す差し込みは、試験の組み立てにしか無い。design の Context の「release の組み立てにもある」は誤りで、配る zip では場面 (3) を確かめられない
- 成果物: openspec/changes/ch46-production-like-runtime-tests/design.md（Context・D10・D11）・specs/runtime-tests/spec.md
- 根拠: crates/collector-windows/src/start_notice.rs:117-121（`TestLogToaster::from_env` は `#[cfg(ashiato_test_build)]`）/ crates/collector-windows/build.rs:15-17（`ASHIATO_RELEASE=1` でなければ試験の組み立て）/ tools/release/package.sh:24-25（配る zip は `ASHIATO_RELEASE=1` で組む）/ design.md:15「release の組み立てにもある」/ spec.md:132「Windows の CI の runner に配る zip を入れ」・spec.md:154「Windows の通知を出す」（測るのは書き出したログの行で、Windows の通知そのものではない）/ design.md:113 は `build.sh` を直に呼ぶので、実際には試験の組み立てになる（spec の「配る zip」と食い違う）
- kind: technical
- 提案: 異常終了の試験は試験の組み立ての zip（`package.sh windows … --test-build` と同じもの）を入れる、と spec と D10・D11 に書き、Context の 1 行を直す。Scenario の THEN は「試験の組み立ての通知の書き出しに『記録が届いていない』の行が 1 つある」と、観測するものの名前で書く。
- 処置: fixed D10 —— 異常終了の試験は試験の組み立ての zip（`--test-build`）を入れる、と spec・D10・D11 に書き、Context の誤りを直した。THEN は通知の書き出しの行で書いた

## R17. D8 の本文の大きさの混ぜ方（中央値・95 パーセンタイル・最大を同じ比で混ぜる）では、実運用より何十倍も大きい量になる。CH34 を戻した版が落ちるかも、混ぜ方で変わる
- 成果物: openspec/changes/ch46-production-like-runtime-tests/design.md（D8）・specs/runtime-tests/spec.md
- 根拠: design.md:91（3 段を「同じ比で混ぜる」= 3 分の 1 ずつ）/ docs/changes/CH34.md:22（実測: 7,013 行で 14.5 MB。413 は約 340 KB の「消えた」記録の行が並んだときに出た）/ CH34 の直しで「消えた」記録の 1 行は 256 KiB 以下（CH34.md:46）→ 最大が 256 KiB なら 14,000 行 × 1/3 × 256 KiB ≒ 1.2 GB（実測の 80 倍ほど）。依頼の「実運用と同じくらいの量」から外れ、作業箱（`tmp_size: 4g`・`memory: 6g`）と runner の時間を圧迫する / 逆に、最大が小さい統計なら 200 件の束が 2 MiB を超えず、CH34 を戻した版でも 413 が出ない
- kind: technical
- 提案: 混ぜ方は統計の分布の割合に従う（例: 大部分を中央値、5% を 95 パーセンタイル、1 日に実際に出た数だけを最大）、か、1 日の合計のバイト数を統計に足して合計を合わせる。CH34 を戻した版で落ちることは、統計の最大の行が束の上限を超えるだけ並ぶかで決まるので、その条件を D8 に書き、満たさないときは「同じ型を作り出す」（大きい行を並べる）側に替える、と D2 の表に書く。
- 処置: fixed D8 —— 混ぜ方を 1 日の本文の合計の大きさに合わせる形（大部分を中央値・5% を 95 パーセンタイル・1 日 1 件を最大）にした。CH34 を戻した版で落ちる条件と、満たさないときに型を作り出す側に替えることを D2 の表に書いた

## R18. Requirement の本文と「壊してはいけないもの」が言っているのに、Scenario が無い約束がある
- 成果物: openspec/changes/ch46-production-like-runtime-tests/specs/runtime-tests/spec.md
- 根拠: spec.md:39（「試験が落ちても走らなくても、確認バッチの準備と確認バッチは止めない」）と CH46.md:136（壊してはいけないもの）→ 待つ処理を起こせない・試験が落ちたときに準備が rc=0 で続くことを言う Scenario が無い / spec.md:238（既にある試験の判定を減らさず変えない）と CH46.md:135 → Scenario は製品のコードの差分だけ（spec.md:241-243）/ CH46.md:132（配る zip の中身を変えない）→ Scenario が無い / spec.md:59（Sandbox の中では断らない）→ Scenario は CI の中だけ（spec.md:67-69）/ design.md:60（開発版のサービス `ashiato-server-dev`・`ashiato-db-dev` でも断る）は観測できる振る舞いなのに spec に無い
- kind: technical
- 提案: 「待つ処理を起こせなくても、準備は rc=0 で終わり、確認手順書に理由の 1 行がある」「既にある試験の台本は、入口に守りを読み込む行のほかに差分が無い」（`git diff` で見る）「Sandbox の中の利用者名なら断らない」「開発版のサービスが登録されていても断る」の Scenario を足す。D4 の開発版のサービスの扱いは Requirement の本文に移す。
- 処置: fixed 2.1 —— 開発版のサービス・Sandbox の利用者名・既にあるスクリプトの差分・準備を起こせなくても続く、の Scenario を足し、開発版のサービスを Requirement の本文に移した

## R19. 「強制終了は、試験が起こしたプロセスにだけ向く」を確かめる試験が無い
- 成果物: openspec/changes/ch46-production-like-runtime-tests/tasks.md（8.1）
- 根拠: spec.md:71-73（同じ名前の別のプロセスが動いている状態で、試験が起こしたものだけが終わる）/ tasks.md:128-130（この Scenario の印を 8.1 に置くが、8.1 の検証は Linux で偽の観測を与える自己試験だけで、同じ名前の別のプロセスを起こす手順が無い）
- kind: technical
- 提案: `crash-restart.sh` の Windows の場面の前に、同じ名前の別のプロセス（収集アプリの exe を別の置き場に写して起こす）を立て、強制終了の後もその番号が生きていることを見る段を足す。または `taskkill` を呼ぶ部品を偽の `taskkill.exe` で確かめ、`/IM` を 1 度も渡さないことを見る自己試験に印を置く。
- 処置: fixed D10 —— 同じ名前の別のプロセスを立てて生きていることを見る段と、偽の `taskkill.exe` に `/IM` が渡らないことを見る自己試験を足した（tasks 8.1）

## R20. 依頼と推奨の答えの外の仕組みを、仮の決定と反転条件で足している
- 成果物: openspec/changes/ch46-production-like-runtime-tests/design.md・specs/runtime-tests/spec.md
- 根拠: design.md:93（統計の日付から 90 日たったら、夜間の workflow が `volumes.env` の日付を見て受け皿で本人に返す。tasks に無い）/ design.md:127（xfail の印が 90 日を超えたら受け皿に追記する。印の表 `<試験の名前><TAB>#<番号>`（design.md:126）に日付が無く、測れない）/ spec.md:219（印の一覧を「確認手順書の冒頭にも出す」。Q10 の推奨の context は「CI の job summary に出す」だけ）。どれも本人の画面（受け皿・確認手順書）に出るものを増やす。依頼（CH46.md:28）は「足すのは試験と、その走らせ方だけ」
- kind: technical
- 提案: 2 つの 90 日の知らせは、仕組みを作らない反転条件（人が見て決める条件）として書き直すか、要るなら受け皿へ AI の提案として置く。確認手順書に印の一覧を出すのは、Q10 の答えのときに一緒に見せるか、外して job summary だけにする。
- 処置: fixed D8 —— 2 つの 90 日の知らせは仕組みを作らず、人が見て決める反転条件に書き直した（D8・D13）。xfail の一覧は job summary だけに出す（spec から確認手順書を外した）。提案の 1 つ目の解き方どおりで、本人に見せるものは増えない（kind を premise → technical に直した）

## R21. 「待ち受け」を「CI の zip を待つ背後の処理」の意味で使っている。正典では「待ち受け」は接続を受ける口（listen）の意味で 88 回使われている
- 成果物: openspec/changes/ch46-production-like-runtime-tests/specs/runtime-tests/spec.md・design.md
- 根拠: spec.md:35-37・43-53（8 回）・design.md:72-79 / `grep -rho 待ち受け openspec/specs | wc -l` = 88（例: openspec/specs/distribution/spec.md:160「版の検査を、待ち受けを開く前に行う」）
- kind: technical
- 提案: 「CI の zip を待つ処理」「背後で待つ処理（`sandbox-wait.sh`）」のように、何を待つかが読める言い方にする。
- 処置: fixed D6 —— 背後で待つ処理そのものを無くし、「待ち受け」の語を spec・design・tasks・CH46.md から消した

## R22. review/deep.md の処置の語が `accepted` で、triage が 19 件落とす。loss 付きの R1・R14 は `accepted` では閉じられない
- 成果物: openspec/changes/ch46-production-like-runtime-tests/review/deep.md
- 根拠: `python3 scripts/review_triage.py . ch46-production-like-runtime-tests` → FAIL 19 件（「処置が fixed / rejected / escalated / deferred / followup のどれでもない（accepted）」、R1「loss=discarded は人間に返すもの」、R14「loss=exported は人間に返すもの」）
- kind: technical
- 提案: 問いを直したものは `fixed`、A の問いとして人間に返したもの（R1 → Q11、R14 → Q5）は `escalated` に書き換える。R11（「問いにはしない」）は D5（仮）に移したので `fixed`（仮の台帳に載せるなら `provisional.py add`）。
- 処置: fixed deep.md —— review/deep.md の処置を `fixed` / `escalated`（R1 → Q11、R14 → Q5。deep.md の該当の問いに R 番号を書いた）/ `fixed D5 仮`（R11）に書き換えた

## R23. 触ってよいパスの一覧と、範囲の検査と proposal の Impact が揃っていない
- 成果物: openspec/changes/ch46-production-like-runtime-tests/tasks.md・proposal.md
- 根拠: tasks.md:161（10.3 は CI の既存の job から `self-test-all.sh` を呼ぶ = `ci.yml` を変える）/ tasks.md:25-26（触ってよいパスに `ci.yml` が無い）/ tasks.md:172（範囲の検査は `ci.yml` を許す）/ proposal.md:53-56（Impact に `ci.yml` が無い）/ R13 で `tools/android-emulator.sh` も要る
- kind: technical
- 提案: 3 か所を同じ一覧（`ci.yml`・`tools/android-emulator.sh` を足したもの）にする。
- 処置: fixed 11.1 —— Global Constraints・Task 11.1 の範囲の検査・proposal の Impact を同じ一覧（`ci.yml`・`tools/android-emulator.sh` を足したもの）にした

---

## 観点ごとのまとめ

- 観点 1（deep の決定が写っているか）: Q11・Q4・Q5・Q1・Q3・Q6・Q7・Q12・Q13・Q8・Q9・Q10 の推奨は Scenario か design に写っている。数値（25 秒・5 分・6 時間 → 7 時間前・91 日・11 日 × 2・rc の 0/1/2/3）も Scenario にある。Q2 は R1・R2・R3、Q5 は R5・R6、Q3 は R4 を参照。要件定義書には触れていない（`git status` の変更は `docs/changes/CH46.md` だけ）
- 観点 2: R7・R8・R12・R15・R16・R18・R19
- 観点 3: R3・R18（D4 の開発版のサービス）。specs にあるスクリプトのパスと workflow の名前は、開発の道具の約束で人が叩く入口なので、実装の名前としては指摘しない
- 観点 4: R10・R11・R13・R14・R15・R23。人間の確認待ち（12.1・12.2）には物理の理由が付いている
- 観点 5（change）: 完了の判定はある。「壊してはいけないもの」の Scenario 漏れは R18。依頼の範囲の外の足し分は R20。依頼の 7 件は全部どれかの試験に当てられている
- 観点 6: 該当なし（`spec --draft`。答えはまだ無い）
- 観点 7: 該当なし（spec_overlap.py candidates が 0 件）
- 観点 8: R21。wording.py は 0 件
- 観点 9: 該当なし（`explain.md` が無い）

---

# 第 2 段: `spec --answers Q13`（2026-12-19）

対象: 直前の commit `d70949bdd` からの作業木の差分（`git diff`。specs/runtime-tests/spec.md・design.md・tasks.md・proposal.md・`docs/changes/CH46.md`）。
答えの写りの判定は `review/answers.md`。ここには、今回の差分の範囲で見つけた指摘だけを足す（R24 から）。

## 機械の検査（第 2 段）

| コマンド | 結果 |
|---|---|
| `openspec validate ch46-production-like-runtime-tests --strict` | valid |
| `python3 scripts/check_chain.py .` | chain: OK（warn 1 件: FR-109。この change とは関係しない） |
| `python3 scripts/check_scenarios.py . ch46-production-like-runtime-tests` | FAIL: 担保なし 35 件（実装の前なので想定どおり） |
| `python3 scripts/review_triage.py . ch46-production-like-runtime-tests` | triage: OK（指摘 40 件 / 仮決め 5 件） |
| `python3 scripts/spec_overlap.py candidates . ch46-production-like-runtime-tests` | `[]`（0 件） |
| `python3 scripts/wording.py …/spec.md …/design.md` | 5 件（spec.md:12・14・51、design.md:27 の「の道」、design.md:73 の「る口」。→ R31） |

## R24. 「前の版を入れる」の段が通らないとき、spec の本文は rc=1（落ちた）と rc=2（走らなかった）の両方を言っている
- 成果物: openspec/changes/ch46-production-like-runtime-tests/specs/runtime-tests/spec.md
- 根拠: spec.md:15（rc=1 になる段の列に「上げる道の前の版を入れる」がある）/ spec.md:16（「前の版そのものが何も入っていない Windows に入らないときは、上げる道を『走らなかった』」→ rc=2）/ tasks.md:98（「前の版を入れる段が通らないときは、上げる道を『走らなかった』」）/ design.md:160（前の版が入らないのは今の版の不具合でないので「落ちた」にしない）
- kind: technical
- 提案: spec.md:15 の段の列から「上げる道の前の版を入れる」を外し（rc=1 になるのは「今の版に上げる」から後の段だけ）、「前の版を入れる」の段で止まったら走らなかった（rc=2）と 1 か所にまとめる。tasks・design とそろえる。
- 処置: fixed D15 仮 —— rc=1 になる段の列を「今の版を入れてから後の段」に限り、前の版を入れる段で止まったら走らなかった（rc=2）と 1 か所にまとめた（spec の Requirement の本文・tasks 4.3・D15）

## R25. 「上げる前の記録が残る」を全体の行数で比べると、古い行が消えた分を新しい行が埋めれば通る。Scenario の「同じ数だけ残り」と tasks の「控えた数以上」も食い違う
- 成果物: openspec/changes/ch46-production-like-runtime-tests/specs/runtime-tests/spec.md・tasks.md（4.3）・design.md（D15）
- 根拠: spec.md:13・25（「上げる前に DB に入った記録の行が上げた後も同じ数だけ残り」）/ tasks.md:96-97（「上げる前の記録の行を数えて控える」「上げる前の記録が残る（控えた数以上）」「上げた後の記録が DB に入る（控えた数より増える）」）/ design.md:159（「上げた後に同じ数以上あること」）。全体の行数で見ると、上げる途中で k 行を失い k+1 行が足されても、2 つの段はどちらも通る。spec.md:27-29 の自己試験も「全体の行が少ない」観測だけを与える
- kind: technical
- 提案: 上げる前の行を、上げる直前に控えた境目（例: 取り込んだ時刻か行の通し番号の最大）で区切り、上げた後に「境目以前の行が控えた数と等しい」と「境目より後の行が 1 件以上」を別の段として数える、と D15・4.3 に書く。Scenario の「同じ数だけ」はその数え方で真偽が決まる。自己試験に「全体は増えたが境目以前が減った」観測を足す。
- 処置: fixed D15 仮 —— 更新する直前に記録の行の識別子を控え、「更新する前の記録が残る」（控えた識別子が全部ある）と「更新の後の記録が入る」（控えに無い行が 1 件以上）を別の段にした。Scenario を「全部残り」に直し、両方の段の自己試験の Scenario を足した（tasks 4.3 の `--self-test` に「全体は増えたが控えた行が欠けた」観測を足した）

## R26. 「前の版」を選ぶ基準の commit が、`--zips` で渡したときに決まらない。spec の「今の版より前で最も新しい番号」は、祖先でない番号も指しうる
- 成果物: openspec/changes/ch46-production-like-runtime-tests/specs/runtime-tests/spec.md・design.md（D15）・tasks.md（4.3・5.1）
- 根拠: design.md:155（前の版は「今の版の commit … その祖先にある commit の最も新しい番号」）/ tasks.md:104（4.3 の検証は `--path upgrade --zips "$z"` で commit を渡さない）/ tasks.md:110（5.1 も `sandbox-install.sh --zips` で、PR の head の commit を渡さない）/ spec.md:12（「今の版より前で最も新しい番号の配布物」— 祖先と書いていない）。実測（2026-12-19）: `gh release list` の最新は `build-0.10.0`（commit 03c80cd）だが、`git merge-base --is-ancestor 03c80cd HEAD` は rc=1（このブランチの祖先でない）。祖先でない番号を前の版にすると、前の版の DB に今の版の知らない移行が入っていることがあり、上げる段が今の版の不具合でないのに落ちる（`tools/release/update-apply-install.sh` の Scenario「DB に新しい版の知らない版があると、戻さずに前の版のまま起きる」）
- kind: technical
- 提案: `sandbox-install.sh` に今の版の commit を渡す引数（例: `--zips <置き場> --commit <sha>`。`<commit>` で呼んだときはその commit）を足し、5.1 は PR の head を、4.3 の検証は手元の HEAD を渡す、と 4.3・5.1 に書く。spec.md:12 と CH46.md の完了の判定の項目 2 の「今の版より前で最も新しい番号」を「今の版の commit の祖先で組んだ最も新しい番号」に直す。commit が分からないときは上げる道を走らなかった（rc=2）にする。
- 処置: fixed D15 仮 —— `--commit <sha>` を足し（4.2 の引数・4.3 の検証は `git rev-parse HEAD`・5.1 は PR の head）、前の版を「今の版の commit の祖先で組んだ番号のうち最も大きいもの」とした（spec・proposal・CH46.md の完了の判定 2 も同じ字面）。commit が分からなければ走らなかった

## R27. 受け皿の Requirement の「走らなかった」の定義の列に、上げる道の 2 つの理由が無い
- 成果物: openspec/changes/ch46-production-like-runtime-tests/specs/runtime-tests/spec.md
- 根拠: spec.md:179（「『走らなかった』とは、Windows Sandbox を起こせない・結果を回収できない・配る zip を取れない・エミュレータが起きない・試験の前提の組み立てが落ちた、のどれか」— 閉じた列）/ spec.md:16（前の版の配布物を取れない・前の版が入らないときも走らなかった）/ design.md:160（受け皿には「走らなかった」として届く）。「前の版が入らない」は列のどれにも当たらない
- kind: technical
- 提案: spec.md:179 の列に「上げる道の前の版の配布物を取れない・前の版が何も入っていない Windows に入らない」を足す（または列で閉じず、各試験の Requirement の rc=2 の条件を引く形にする）。
- 処置: fixed 4.3 —— 受け皿の Requirement の「走らなかった」の列に、今の版の commit が分からない・前の版の配布物を取れない・前の版が入らないを足した

## R28. 新しく入れる道の Scenario の「rc=0」は、既定の `both` では上げる道の結果に左右される。上げる道の Scenario は主張を 3 つ束ねている
- 成果物: openspec/changes/ch46-production-like-runtime-tests/specs/runtime-tests/spec.md
- 根拠: spec.md:19-21（WHEN は道を指定せず、THEN は「試験は rc=0 で終わる」）/ spec.md:14・16（2 つの道がどちらも通ったときだけ rc=0。上げる道が走らなかったら rc=2）/ tasks.md:84（既定は `both`）。上げる道の前の版を取れないだけで、新しく入れる道の Scenario が赤になる。spec.md:25 の THEN は「上げる前の行が残る」「上げた後の行が 1 件以上」「上げる道は通る」の 3 つを AND で束ね、「上げた後の行が入らない」で落ちることを確かめる Scenario が無い
- kind: technical
- 提案: spec.md:20 の WHEN を「新しく入れる道だけを通す」と書くか、THEN を「新しく入れる道は通る」にする。spec.md:25 は「残る」と「上げた後の行が入る」を別の Scenario にし、後者にも自己試験（上げた後の行が増えない観測で落ちる）を 4.3 に足す。
- 処置: fixed 4.3 —— 新しく入れる経路の Scenario と前の版から更新する経路の Scenario の WHEN に、選ぶ経路を書いた。「残る」と「更新の後の記録が入る」の落ちる側を別々の Scenario にし、4.3 の自己試験に両方を置いた

## R29. 道ごとの結果（通った）の出し方が決まっていないので、5.1 が「2 つの道の結果を 1 行に並べる」を作れない。5.1 の自己試験も 2 つの道の行を確かめない
- 成果物: openspec/changes/ch46-production-like-runtime-tests/tasks.md（4.3・5.1）
- 根拠: tasks.md:98（4.3 が決める出力は、落ちた段の `upgrade: <段>`／`fresh: <段>` と走らなかった理由の 1 行だけ。通った道の行は無い）/ tasks.md:99（rc は 2 つの道をまとめた 1 つ）/ tasks.md:110（5.1 は「PR ごとに 2 つの道それぞれの結果…を 1 行に並べて」出す）/ tasks.md:114（5.1 の `--self-test` は「走らせる・走らせない・順に 2 回・rc=1/2 でも自分は 0」だけ）/ spec.md:51（THEN「その PR の 2 つの道の結果の 1 行がある」）
- kind: technical
- 提案: 4.3 に、道ごとに必ず 1 行（例: `fresh: 通った`・`upgrade: 走らなかった（<理由>）`・`upgrade: 落ちた（<段>）`）を出す、を足し、自己試験で確かめる。5.1 はその行を読んで並べ、`--self-test` に「偽の `sandbox-install.sh` が fresh 通った・upgrade 走らなかったを出すと、出力の行に 2 つの結果が並ぶ」を足す。
- 処置: fixed D15 仮 —— 経路ごとに `fresh:` / `upgrade:` の結果の行を必ず 1 行出すと spec・D15・4.2・4.3 に書き、5.1 はその行を読んで並べ、5.1 の `--self-test` に 2 つの結果が 1 行に並ぶこと・`--commit` に head が渡ることを足した

## R30. 前の版の「最も新しい番号」の比べ方が決まっていない。今の版（PR の CI の zip）の版番号は出所の版で、前の版の番号より小さい
- 成果物: openspec/changes/ch46-production-like-runtime-tests/design.md（D15）・tasks.md（4.3）
- 根拠: `gh release list` に `build-0.9.0` と `build-0.10.0` が並ぶ（文字列で比べると 0.9.0 が新しくなる）/ tasks.md:100-101（選び方の自己試験は「同じ commit の番号を飛ばして祖先の最も新しい番号」だけで、比べ方を見ない）/ tools/release/draft.sh:41（PR の package は `ASHIATO_BUILD_VERSION` を渡さず出所の版で組む）・Cargo.toml:6（出所の版は 0.0.1）→ 確認バッチの上げる道は 0.9.0 などから 0.0.1 へ「上げる」。`crates/installer/src/update_plan.rs:13-26` の `version_action` は同じ系統で違う版なら更新に入るので通る見込みだが、design には書かれていない（確かめていない）
- kind: technical
- 提案: D15 に「番号は 3 つの数字を数として比べる」と「今の版は出所の版（番号を持たない）で、インストーラは系統と版の違いだけで更新に入る（`version_action`）。番号の大小は見ない」を前提として書き、4.3 の自己試験に 0.9.0 と 0.10.0 の組を足す。
- 処置: fixed D15 仮 —— 番号は 3 つの数字を数で比べると書き、今の版は出所の版で、インストーラは版の大小を見ない見込み（`version_action`。確かめていない）と前提に書いた。反転条件（更新に入らなければ今の版に後の番号を付けて組む）を足し、4.3 の自己試験に 0.9.0 と 0.10.0 の組を足した

## R31. 「道」「口」を、経路・引数の意味の比喩で使っている
- 成果物: openspec/changes/ch46-production-like-runtime-tests/specs/runtime-tests/spec.md・design.md
- 根拠: `python3 scripts/wording.py` の 5 件（spec.md:12・14・51、design.md:27 の「の道」、design.md:73 の「走らせる口」）。「上げる道」は深掘りの Q13 の問いの言葉だが、spec の本文では「新しく入れる経路／前の版から更新する経路」の意味、design.md:73 の「口」はスクリプトの引数の意味
- kind: technical
- 提案: 重大度は低。spec と design では「新しく入れる経路」「前の版から更新する経路」、design.md:73 は「引数」と書く（Scenario の名前を変えるなら tasks の Scenario の行も同じ字面に直す）。
- 処置: fixed design.md —— 今回足した文の「道」を「経路」、「口」を「引数」に直した（Scenario の名前と tasks の Scenario の行も同じ字面）。`wording.py` は 0 件。design D5 の「試験に要る口」は先読みのときからの文で、今回の差分の外なので触れない

## R32. 「本人の PC が使う更新の窓の道は試験しない」は Non-Goals にだけあり、D15 の「選ばなかった側」に無い
- 成果物: openspec/changes/ch46-production-like-runtime-tests/design.md
- 根拠: design.md:27（Non-Goals: 更新係が配布元から取ってきて上げる道そのものの試験はしない。網を切った Sandbox では配布元に届かないため）/ design.md:158・161（D15 は上げ方を「今の版の `ashiato-setup.exe` を走らせる」とし、選ばなかった側は (a) 本人の PC と同じ版 (b) 公開リリース の 2 つだけ）。Q13 の B の gain は「本人の PC と同じ道を、まっさらな Windows でも見られる」（deep-questions.json）で、更新の窓を通さないのはその gain に関わる選択
- kind: technical
- 提案: D15 の選ばなかった側に「(c) 更新の窓（更新係が配布元から取る）で上げる —— 網を切った Sandbox では配布元に届かない。取ってきた後はインストーラで上げるので、上げる中身は同じ」を足す（反転条件があれば添える）。仮の決定として確認バッチで人間が見る中身を D15 の節に揃える。
- 処置: fixed D15 仮 —— D15 の選ばなかった側に (c) 更新の窓で更新する（網を切った Sandbox では配布元に届かない）を足し、Non-Goals の行は D15 (c) を指す形にした

## 第 2 段の観点ごとのまとめ

- 観点 1: Q13 の答え B は spec の Requirement と 3 つの Scenario、D5・D6・D12・D15、tasks 4.2・4.3・5.1・10.2・13.3、CH46.md の完了の判定 2・7 に写っている（`review/answers.md`）。中身の欠けは R24〜R30
- 観点 2: R24・R25・R27・R28
- 観点 3: R32
- 観点 4: R26・R29・R30。順の誤りは無い（4.2 の検証は `--path fresh` で 4.3 を前提にしない。5.1・10.2 は 4.3 より後）
- 観点 5（change）: 完了の判定の 2・7 は答えに合っている。項目 2 の「今の版より前で最も新しい番号」は R26
- 観点 6: `review/answers.md`
- 観点 7: 該当なし（spec_overlap.py candidates が 0 件）
- 観点 8: R31
- 観点 9: 該当なし（`explain.md` が無い）

---

# 第 3 段: R24〜R32 の処置の確かめ（2026-12-19）

対象: R24〜R32 の処置の後の作業木（`git diff` は d70949bdd から）。答えの写りの判定は `review/answers.md`（書き直した）。

## 機械の検査（第 3 段）

| コマンド | 結果 |
|---|---|
| `openspec validate ch46-production-like-runtime-tests --strict` | valid |
| `python3 scripts/check_chain.py .` | chain: OK（warn 1 件: FR-109） |
| `python3 scripts/check_scenarios.py . ch46-production-like-runtime-tests` | FAIL: 担保なし 36 件（実装の前なので想定どおり。Scenario が 1 つ増えた） |
| `python3 scripts/review_triage.py . ch46-production-like-runtime-tests` | triage: OK（指摘 49 件 / 仮決め 11 件） |
| `python3 scripts/spec_overlap.py candidates . ch46-production-like-runtime-tests` | `[]`（0 件） |
| `python3 scripts/wording.py …/spec.md …/design.md` | 0 件 |
| spec の新しい Scenario 4 つと tasks 4.3 の Scenario の行の字面 | 一致（`comm` で差分なし） |

処置の確かめ: R24〜R32 は 9 件とも、指摘した箇所が直っている。
- R24: spec の rc=1 の列は「今の版を入れてから後の段」に限られた。前の版を入れる段は走らなかった（rc=2）だけになった
- R25: 識別子を控えて突き合わせる形になった。2 つの段が別の Scenario になった
- R26: `--commit` が足され、4.3 は HEAD、5.1 は head を渡す。前の版は祖先に限られた
- R27・R28・R29・R30・R32: 処置の書いたとおり
- R31: wording.py が 0 件になった

処置で足した文の中に、新しく 2 件ある。

## R33. 4.3 の段の順は「識別子を控える → 収集アプリを止める」なので、控えた後から止めるまでの間に前の版の収集アプリが送った行が「更新の後の記録が入る」を通してしまう
- 成果物: openspec/changes/ch46-production-like-runtime-tests/tasks.md（4.3）・design.md（D15）
- 根拠: tasks.md の 4.3 の段の列「更新する直前に DB の記録の行の識別子を Sandbox の中の一時のファイルに控える・収集アプリを止める・今の版に更新する」（控えるのが止めるより前）/ spec.md の 1 つ目の Requirement「更新の後に今の版の収集アプリが積んだ記録の行（控えに無い行）が DB に 1 件以上入る」/ design.md D15「更新する直前に … 識別子を … 控え、更新の後に … 控えに無い行が 1 件以上あること」。控えた後、止めるまでに前の版の収集アプリが送った行も「控えに無い行」になる。今の版の収集アプリが 1 件も送らなくても、この段は通りうる
- kind: technical
- 提案: 段の順を「収集アプリを止める → 送りかけの分がサーバに入り終わるのを待つ（例: 行の数が一定の時間変わらない）→ 識別子を控える → 更新する」に直す（4.3・D15）。4.3 の自己試験に「控えに無い行が、前の版の収集アプリを止める前の時刻のものだけ」の観測で落ちる組を足すか、控えに無い行を、今の版の収集アプリを起こした後に受け付けた行に限る。
- 処置: fixed D15 仮 —— 順を「収集アプリを止める → 送りかけの分が入り終わるのを待つ（行数が 2 回続けて変わらない）→ 識別子を控える → 更新する」に直した（tasks 4.3・D15）

## R34. design の「答えに依る部分」の Q13 の行が「3 つの Scenario」のまま。いまは 4 つ
- 成果物: openspec/changes/ch46-production-like-runtime-tests/design.md
- 根拠: design.md:183（「spec の『まっさらな Windows に…』の Requirement と 3 つの Scenario」）/ spec.md の 1 つ目の Requirement に足した Scenario は 4 つ（「前の版を入れてから…」「更新する前の記録の行が 1 つでも欠けると…」「更新の後に新しい記録の行が入らないと…」「前の版の配布物を取れないときは…」）。あわせて、行は D15 を書いているが、受け皿の Requirement の「走らなかった」の列（R27）と tasks 4.2・4.3・5.1 にも写したことを書いていない
- kind: technical
- 提案: 重大度は低。「4 つの Scenario と受け皿の Requirement の『走らなかった』の列、D5・D6・D12・D15」に直す。
- 処置: fixed D15 —— 「答えに依る部分」の Q13 の行を 4 つの Scenario・確認バッチと受け皿の Requirement・tasks の写し先まで書き直した

## 第 3 段の観点ごとのまとめ

- 観点 1: Q13 は写ったまま（`review/answers.md`）。表の数え違いは R34
- 観点 2: R33
- 観点 3: 該当なし（確かめた範囲: 書き直した D15 と spec の 1 つ目の Requirement。観測できる振る舞いは spec にある）
- 観点 4: R33。順の誤りは無い（4.2 の検証は `--path fresh` で、`--commit` は 4.3 で使う。5.1 は 4.3 の結果の行を前提にしていて、4.3 より後にある）
- 観点 5（change）: CH46.md の完了の判定 2・7 は spec と同じ字面（祖先で組んだ番号のうち最も大きいもの・欠けずに残る）
- 観点 7: 該当なし（spec_overlap.py candidates が 0 件）
- 観点 8: 該当なし（wording.py は 0 件。読んだ範囲で比喩の言い換えは見つからなかった）
- 観点 9: 該当なし（`explain.md` が無い）

---

# 第 4 段: R33・R34 の処置の確かめ（2026-12-19）

機械の検査: `openspec validate --strict` valid / `check_chain.py` OK（warn 1 件: FR-109） / `check_scenarios.py` FAIL 担保なし 36 件（実装の前なので想定どおり） / `review_triage.py` OK / `spec_overlap.py candidates` `[]` / `wording.py` 0 件。

- R33: 直っている。tasks.md:97 と design.md:161 の順が「収集アプリを止める → 送りかけの分が DB に入り終わるのを待つ（行数が 2 回続けて変わらない）→ 識別子を控える → 今の版に更新する」になり、控えた後に前の版の収集アプリが送る行は無くなった
- R34: 直っている。design.md:183 の Q13 の行が、4 つの Scenario・確認バッチの Requirement・受け皿の Requirement の「走らなかった」の列・D5・D6・D12・tasks 4.2・4.3・5.1・10.2・13.3 を挙げている

新しい指摘: なし。答えの写りの判定は `review/answers.md`（digest を取り直した）。

---

# 第 5 段: `spec --answers Q13,Q14,Q15`（下流から戻った Q14・Q15 の写し。2026-12-20）

機械の検査: `openspec validate --strict` valid / `check_chain.py` OK（warn 1 件: FR-109） / `check_scenarios.py` FAIL 担保なし 3 件（新しい Scenario「使い捨ての DB に無いロールへの権限の設定を含む写しでも、統計を取る」は Task 12 の前なので想定どおり。残り 2 件は Task 11 の前） / `review_triage.py` OK / `spec_overlap.py candidates` `[]` / `wording.py` 0 件。

答えの写りの判定は `review/answers.md`（Q13・Q14・Q15 とも写った。答え以外の変更は D17（仮）だけ）。

## R35. Task 7.2 で `volume-android` に xfail の印を足すと、`volume-android.sh --self-test` が rc=1 になり、CI の `chain` の自己試験が落ちる
- 成果物: openspec/changes/ch46-production-like-runtime-tests/tasks.md
- 根拠: tools/runtime-tests/volume-android.sh:98-105（`--self-test` の rc も最後の `"$xfail" apply "$test_name" "$rc"` を通る）/ tools/runtime-tests/xfail.sh:34-36（印があって rc=0 なら「印が残っている」で rc=1）/ tools/runtime-tests/self-test-all.sh:10-16 が各スクリプトの `--self-test` を走らせ、.github/workflows/ci.yml:955 がそれを `chain` で走らせる。7.2（tasks.md:145-150）が `xfail.txt` に `volume-android<TAB>#<番号>` を足した時点で、7.1 の検証 `volume-android.sh --self-test` rc=0（tasks.md:141）も落ちる。7.2 の検証は `volume-android.sh`（本物の量）と `xfail.sh --check` だけで、自己試験を走らせ直さないので Task の中では気付かない。volume-pc.sh:179-184・crash-restart.sh:350-356 も同じ末尾で、印が付けば同じく落ちる
- kind: technical
- 提案: 7.1 に「`--self-test` の rc は xfail の印を当てずに返す」を足す（volume-pc.sh・crash-restart.sh も同じ形に揃えるかは範囲の内で決める）。7.2 の検証に `tools/runtime-tests/self-test-all.sh` rc=0（印を足した後）を足す
- 処置: fixed 7.1 —— 7.1 に「`--self-test` の rc は印を当てずに返す」を足し、`volume-pc.sh`・`crash-restart.sh` も同じ形に揃える。7.2 の検証に 3 つの自己試験（印を足した後）を足した（`self-test-all.sh` は 10.3 の項目なので、7.2 では個々の自己試験を走らせる）

## R36. Task 10.2 が求める「xfail を通す前の試験の rc」を出す手段を、7.1 が作らない
- 成果物: openspec/changes/ch46-production-like-runtime-tests/tasks.md / design.md（D17）
- 根拠: tasks.md:187 以下の 10.2 が「証跡の rc は `xfail.sh apply` を通す前の試験の rc を書く」と言うが、volume-android.sh:105 は常に印を当てた rc で終わり、通す前の rc は出さない（7.1 の書き直し tasks.md:138-140 も `--rows` を足すだけ）。7.2 の後は印があるので、今の版が `--rows` で通ると script は rc=1（「印が残っている」）で終わり、check-reverted.sh が求める `- 今の版: … rc=0` は script の rc と食い違う手書きになる（標準エラーの文から読み取るしかない）
- kind: technical
- 提案: D17 と 7.1 に、どちらかを書く —— (a) `--rows` を渡した実行は夜間の試験でないので印を当てない、(b) 印を当てる前に `試験の rc=<n>` を 1 行出す。7.1 の `--self-test` にその形を足し、10.2 はその rc を写す
- 処置: fixed D17 仮 —— (b) を採り、7.1 に「印を当てる前に `試験の rc=<n>` を 1 行出す」を足し、10.2 と D17 はその行の rc を写す、と書いた

## R37. 携帯の量の Requirement の「送信のサービスを直に起こさない」「起動が応えなければ落ちる」が、Scenario に無い
- 成果物: openspec/changes/ch46-production-like-runtime-tests/specs/runtime-tests/spec.md
- 根拠: spec.md:140-142（Requirement の本文だけが言う）/ Scenario は spec.md:145-147 の通る場合 1 つだけ。tasks 7.1 の grep の検証（tasks.md:142。`launchMainSkippingSetup` があり `start(Foreground)?Service(` が無い）は在るが、Scenario の印を持たないので `check_scenarios.py` の担保に数えられない
- kind: technical
- 提案: 重大度は低。Scenario を 1 つ足す（例: WHEN 携帯の量の計測試験の起こし方を読む / THEN 利用者と同じ起動の画面を開いて起こし、送信のサービスを直に起こす呼び出しが無い）。7.1 の grep の検証にその Scenario の印を付ける
- 処置: fixed 7.1 —— spec の携帯の量の Requirement に Scenario「携帯の量の試験は、利用者と同じ起動の画面を開いて起こし、送信のサービスを直に起こさない」を足し、7.1 の grep の検証に `echo` で印を置いた

## R38. design D7 の「戻しの段が `XX000` で落ちた」は、`stats.sh` が SQLSTATE を拾えなかったときの代わりの値で、原因を示していない
- 成果物: openspec/changes/ch46-production-like-runtime-tests/design.md
- 根拠: tools/runtime-tests/stats.sh:30-39（SQLSTATE の形の行が無ければ `XX000` を出す）/ stats.sh:108-109 の `pg_restore` の標準エラーには SQLSTATE の形の行が出ないので、戻しの段の失敗はどれも `XX000` になる。spec.md の統計の Requirement は「エラーの種類（SQLSTATE か終了コード）」、design D7（design.md:90）は「戻しの道具の出力は…終了コードだけを使う」と言い、いまの実装はどちらとも違う。design.md:95 はこれを観測として書き、Task 12 の自己試験（無いロールへの GRANT）は `--no-acl` が効くことは示すが、2026-12-20 の失敗がそれだったことは示さない。13.1 で `--no-acl` でも落ちれば、本人に返す A の問いにはまた `戻し: XX000` だけが載る
- kind: technical
- 提案: 重大度は低。D7 の 2026-12-20 の行に「`XX000` は SQLSTATE を拾えなかった印で、権限の設定が原因とは確かめていない（`--no-acl` は本人の見立て）」と書く。戻しの段の出力を spec と D7 のとおり道具の終了コードにするかは、Task 12 の範囲で決める
- 処置: fixed D7 —— D7 に「`XX000` は代わりの値で、権限の設定が原因とは確かめていない」を書き、12.1 に SQLSTATE が無いときは戻しの道具の終了コードを出す（spec の既存の文のとおり）直しを足した。写しの扱い・`--no-acl`・同じ写しで取り直す本人の答えは変えない

## R39. D17 は仮の決定なのに、完了の判定 1 と「答えに依る部分」の表で【Q14】の写しとして書かれている
- 成果物: docs/changes/CH46.md / openspec/changes/ch46-production-like-runtime-tests/design.md
- 根拠: docs/changes/CH46.md:144（「【Q14】CH33 は、今の版で `MainActivity` 経由の起動が通る件数で…（design D17）」）/ design.md:204（Q14 の行が D16・D17 と tasks 10.2 を Q14 の写し先に数える）/ deep.md の Q14 の「これで決まること」は件数を減らす証跡に触れていない。D17 の見出しは「（仮）」で provisional.jsonl にも載っている
- kind: technical
- 提案: 重大度は低。完了の判定 1 の行の印を「（仮。D17）」にし、表の Q14 の行から D17・10.2 を外して「D17（仮）は Q14 に伴う AI の判断」と書き分ける（確認バッチで本人が本人の答えと AI の仮を見分けられるように）
- 処置: fixed D17 仮 —— docs/changes/CH46.md の完了の判定 1 の印を「（仮。design D17。Q14 に伴う AI の判断）」にし、design の表の Q14 の行から D17・10.2 を外して AI の判断と書き分けた

## R40. spec に実装の名前（`pg_restore --no-acl`・`MainActivity`）が入った
- 成果物: openspec/changes/ch46-production-like-runtime-tests/specs/runtime-tests/spec.md
- 根拠: spec.md:102（「`pg_restore --no-acl`」）/ spec.md:140・146（「`MainActivity` を開く」）。観測できる振る舞いは「権限の設定（GRANT / REVOKE）を戻さない」「利用者と同じ起動（アプリの最初の画面を開く）」で言えている
- kind: technical
- 提案: 重大度は低。spec からは道具の引数・クラスの名前を外し、design D7・D16 と tasks に残す
- 処置: rejected: 正典のこの capability は既に道具とスクリプトの名前（`tools/runtime-tests/stats.sh`・`volumes.env` など）で振る舞いを書いており、本人の答え（Q14 の「MainActivity」、Q15 の「--no-acl」）の字面がそのまま判定の対象になる。言い換えると、どの起動・どの引数かが曖昧になり、検証の grep と Scenario の突き合わせが弱くなる

## 第 5 段の観点ごとのまとめ

- 観点 1: Q14 は spec の携帯の量の Requirement と Scenario・D16・tasks 7.1・7.2・完了の判定 3 に、Q15 は spec の統計の Requirement と新しい Scenario・D7・tasks 12.1・13.1・完了の判定 3 に写った（`--no-acl` でも落ちたら問いに返す、同じ写し、レビューの後に当てる、も 13.1 と D7 にある）。Q13 は表の注と 13.3 → 14.3 の番号替えのほか変わっていない。仮の扱いの書き分けは R39
- 観点 2: R37
- 観点 3: R40。D16・D17 に観測できる振る舞いで spec に無いものは無い（D16 の中身は spec の携帯の量の Requirement にある）
- 観点 4: R35・R36。順: 7.2 は Task 3 の `report.sh`・`xfail.sh` を使い、10.2 は 7.1 の `--rows` を使い、13.1 は 12.1 の後にある。番号替えの後の参照（tasks.md:15・24、CH46.md:149・155、design.md:92-96・203）に古い番号は残っていない
- 観点 5（change）: 完了の判定 1・3・9 は spec・design と合う（仮の印は R39）。依頼の範囲を越える足し分は無い（製品の直しは入れない、と D16・7.2 にある）
- 観点 7: 該当なし（spec_overlap.py candidates が 0 件）
- 観点 8: 該当なし（wording.py は 0 件。読んだ範囲で比喩の言い換えは見つからなかった）
- 観点 9: 該当なし（`explain.md` が無い）

---

# 第 6 段: R35〜R40 の処置の確かめ（2026-12-20）

機械の検査: `openspec validate --strict` valid / `check_scenarios.py` FAIL 担保なし 4 件（新しい 2 つの Scenario は Task 7・Task 12 の前、残り 2 件は Task 11 の前なので想定どおり）。

- R35: 直っている。tasks 7.1 に「`--self-test` の rc は印を当てずに返す」とあり、印を当てる末尾を持つスクリプトは `volume-android.sh`・`volume-pc.sh`・`crash-restart.sh` の 3 つで漏れは無い（`sandbox-install.sh` は自己試験を印の前に `exit 0` で抜ける。sandbox-install.sh:376）。ただし処置の置き場は R41、検証の届き方は R42
- R36: 直っている。D17 と 7.1・10.2 が `試験の rc=<n>` の行で揃った。検証は R42
- R37: 直っている。spec に Scenario が足され、7.1 の grep の検証に `echo "== Scenario: …"` の印がある
- R38: 直っている。D7 に代わりの値の注があり、12.1 が spec の「SQLSTATE か終了コード」に合わせる。検証は R42
- R39: 直っている。完了の判定 1 の行は「（仮。design D17。Q14 に伴う AI の判断）」、design の表の Q14 の行は D16 だけを本人の答えに数え、D17 を書き分けた
- R40: rejected の理由（この capability は既に道具とスクリプトの名前で振る舞いを書いている、本人の答えの字面が判定の対象）を受ける。追って指摘しない

答えの写りの判定は `review/answers.md`（digest を取り直した。R35 の処置がどの D<n> の節にも無いので、`答え以外の変更の決定:` の行は書いていない。R41）。

## R41. R35 の処置（自己試験に印を当てない・`volume-pc.sh`・`crash-restart.sh` も揃える）が tasks にだけあり、design のどの D<n> の節にも無い
- 成果物: openspec/changes/ch46-production-like-runtime-tests/design.md
- 根拠: design.md:145-148 の D13（仮）は「各スクリプトの最後で共通の部品（`xfail.sh`）が結果を読み替える」とだけ言い、自己試験を外すことを書いていない / tasks 7.1（tasks.md:140）にだけ「`--self-test` の rc は xfail の印を当てずにそのまま返す…`volume-pc.sh`・`crash-restart.sh` も同じ形に揃える」がある。Q14・Q15 の答えの外の変更で、Q14 の携帯の試験に閉じず PC と異常終了の試験の振る舞いも変えるので、どの決定に依るかを名指せない（review/answers.md の `答え以外の変更の決定:` を書けない）
- kind: technical
- 提案: D13（仮）の節に「印を当てるのは本物の試験の実行だけで、`--self-test` の rc には当てない（印を足しても chain の自己試験が落ちないように）」を 1 行足す。足せば、この変更は D7・D13・D17 の仮の決定だけに依る
- 処置: fixed D13 仮 —— D13 に「印を当てるのは本物の試験の実行だけで、`--self-test` の rc には当てない」「当てる前の rc を `試験の rc=<n>` で出す」を足した

## R42. R35・R36・R38 の処置で足した振る舞いに、それを確かめる検証が無い
- 成果物: openspec/changes/ch46-production-like-runtime-tests/tasks.md
- 根拠:
  - R35: 7.1 は `volume-pc.sh`・`crash-restart.sh` を変えるが、7.1 の検証（tasks.md:142-145）はどちらの自己試験も走らせない。7.2 の検証（tasks.md:152）は「印を足した後」に 3 つの自己試験を走らせるが、7.2 で携帯の試験が通れば印は足されず、印がある状態での確かめにならない。7.2 は host_only の項目で、印に依らない自己試験の確かめがエミュレータの実地に結び付いている。`crash-restart.sh` は Task 8 の物（Task 8 は済み `[x]` なので、いまは在る）
  - R36: 7.1 の「印を当てる前に `試験の rc=<n>` を 1 行出す」を確かめる検証が無い（10.2 の証跡がこの行に依る）
  - R38: 12.1 の「SQLSTATE が無いときは `戻し: rc=<n>`」を確かめる自己試験の場合が無い（12.1 の `--self-test` に足すのは、無いロールへの GRANT で通る場合だけ。tasks.md:211-218）
- kind: technical
- 提案: 重大度は低。
- 処置: fixed 7.1 —— 7.1 に一時の印の表（`RUNTIME_TESTS_XFAIL_FILE`）で 3 つの自己試験を走らせる検証と、`試験の rc=<n>` の行の自己試験を足した。12.1 の自己試験に SQLSTATE の出ない壊れた写しで `戻し: rc=<n>` が出る場合を足した
  - 7.1 の検証に、`RUNTIME_TESTS_XFAIL_FILE`（xfail.sh:5）を 3 つの試験の名前の印を持つ一時のファイルに向けて、`volume-android.sh`・`volume-pc.sh`・`crash-restart.sh` の `--self-test` が rc=0 になることを足す（印の有無に依らず確かめられる）。7.2 の 3 つの自己試験の検証は 7.1 へ移す
  - 7.1 の `--self-test` に、印を当てる前に `試験の rc=<n>` の行が出る場合を足す
  - 12.1 の `--self-test` に、SQLSTATE の出ない壊れたカスタム形式の写しで `戻し: rc=<n>` の形だけが出る場合を足す

---

# 第 7 段: R41・R42 の処置の確かめ（2026-12-20）

- R41: 直っている。D13（仮）の節（design.md:148）に「印を当てるのは本物の試験の実行だけで、`--self-test` の rc には当てない」「当てる前の rc を `試験の rc=<n>` で出す」があり、R35 の処置（7.1・7.2）はこの節の中身になった。`review/answers.md` の `答え以外の変更の決定:` は `D7 D13 D17`（どれも仮）にした
- R42: 直っている。7.1 に一時の印の表（`RUNTIME_TESTS_XFAIL_FILE`。3 つの試験の名前に印）で 3 つの自己試験を走らせる検証があり、印の有無に依らずに確かめられる（3 つのスクリプトの中で xfail の部品を使うのは最後の 1 行だけなので、外から向けた表が自己試験の中の判定に混ざらない）。`試験の rc=<n>` の自己試験の場合（7.1）、壊れた `PGDMP` の写しで `戻し: rc=<n>` が出て `XX000` が出ない場合（12.1）も足された

## R43. D13 は印を当てる前の `試験の rc=<n>` をすべての試験に言うが、tasks は `volume-android.sh` にしか足さない
- 成果物: openspec/changes/ch46-production-like-runtime-tests/design.md / tasks.md
- 根拠: design.md:148（D13 は各スクリプトの最後の読み替えについて「印を当てる前に、当てる前の rc を `試験の rc=<n>` の 1 行で出す」と一般に言う）/ tasks 7.1（tasks.md:139）は `volume-android.sh` にだけ足し、`volume-pc.sh`・`crash-restart.sh` には「`--self-test` に印を当てない」形だけを揃える（tasks.md:140）。`sandbox-install.sh:408` も印を当てるが、どちらにも挙がっていない
- kind: technical
- 提案: 重大度は低。D13 の文を「証跡に要る `volume-android`（D17）だけ」に狭めるか、出すのを共通の部品（`xfail.sh apply`）の側に置いて全部の試験で揃える旨を 7.1 に書く。どちらでも D13（仮）の中で閉じる
- 処置: fixed D13 仮 —— D13 の文を `volume-android.sh` だけに狭め、ほかの試験には印を付けたまま証跡を取る必要が出たときに足す、と書いた

---

# 第 8 段: R43 の処置の確かめ（2026-12-20）

- R43: 直っている。D13（仮）の 2 文目（design.md:148）が「`volume-android.sh` は、印を当てる前に…`試験の rc=<n>` の 1 行で出す」に狭まり、tasks 7.1（tasks.md:139）が足すのも `volume-android.sh` だけで、design と tasks が合う。ほかの試験は「必要が出たときに足す」とあり、いま証跡に要るのは CH33（D17）だけなので足りている

新しい指摘: なし。`review/answers.md` の digest を取り直した（判定の行は変わらない。決定は D7 D13 D17）。
