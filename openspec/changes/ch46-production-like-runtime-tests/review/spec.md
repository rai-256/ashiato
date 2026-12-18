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
