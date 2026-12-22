<!-- 処置の判定: re-review -->
# CH46 code-verify（独立検証。2026-12-22、HEAD 707568efa）

## 申告と実測

申告: 21/24（1.1〜13.1 が全部 `[x]`。残りの 3 件は確認バッチの 14.1〜14.3）。

| 確かめたもの（検証コマンド） | 実測 | 申告と |
|---|---|---|
| `guard` `report` `xfail` `check-workflow` `check-reverted` `check-scope` `evidence-run` `sandbox-prs` `sandbox-install` `volume-android` `volume-pc` `crash-restart` の `--self-test` | 全部 rc=0 | 一致 |
| `install-check.sh --self-test`・`soak-install.sh --self-test`・4.1 と 13.1 の grep と python・7.1 の 3 つの bash・10.2 の枝の確かめ・11.1 の範囲の bash・12.1 の grep・`xfail.sh --check`・`check-workflow.sh <workflow>`・`check-reverted.sh <証跡>`・`check-scope.sh`・`stats.sh --check-volumes` | 全部 rc=0 | 一致 |
| `sandbox-install.sh --path both`（今の HEAD を `build-pc.sh` で組んだ zip） | `fresh: 通った`・`upgrade: 落ちた（更新する段）`・rc=1 | **4.3 が不一致（R1）** |
| `volume-android.sh`（今の量 290,000 件。エミュレータ） | 試験の rc=1。印で rc=0 になる | **不一致（R2）** |
| `stats.sh --self-test`（1.1・12.1・10.3 と CI の `chain`） | 同じコードで通ったり落ちたりする | **不一致（R3）** |
| `check_scenarios.py . ch46-production-like-runtime-tests` | FAIL（担保なし 2 件） | **不一致（R4）** |
| `volumes.env` の値を、統計の JSON から Python で計算し直す（D8・D19 の式） | 件数 2 つ・本文の大きさ 3 つ・1 日の本文の全部が一致 | 一致 |
| 更新係の SID を Python で計算し直す | インストーラの `service_sid` と台本の `updater_sid` は同じ式 | 一致 |
| 統計の丸める前の数（33 個）が、差分・commit の本文・`evidence.jsonl` に出ていないか | 漏れは 0 件（機械の一致は 1 件で、木のハッシュの中の偶然の並び） | 一致 |
| CI の run: 50915438119・50923321244（今の版）、50909110615（CH35）、50909109689（CH37） | success 2 件・failure 2 件。failure で落ちた job はどちらも `crash-restart` | 一致 |

## R1. 前の版から更新する経路が今の HEAD では必ず落ちる（main の取り込みで ST64 のラベルの守りが入った）
- 成果物: tools/runtime-tests/sandbox-install.sh / tools/tsukau/pc/install-server.ps1 / openspec/changes/ch46-production-like-runtime-tests/evidence/reverted.md
- 根拠: tasks 4.3 の検証と同じ形で `build-pc.sh`（rc=0）→ `sandbox-install.sh --no-report --path both --zips … --commit HEAD` を本物の Sandbox で走らせた。`fresh: 通った`、`upgrade: 落ちた（更新する段）`、rc=1。前の版は build-0.12.0。中のインストーラの答えは「正式版 0.0.1 は入りませんでした。ラベルを一度も付けていない組み立ては、正式版の上に入れません。理由: 署名ファイルが無い（ashiato-label-0.0.1-build.sig）…」 / 出所は `crates/installer/src/install_guard.rs` の `should_check`（正式版の系統が入った PC では署名を求める） / `[x]` の根拠の PASS は 2026-12-19（a7f8b3fb9）、CH44 の証跡の「今の版」は 2026-12-21〜22 で、どちらも ST64 が入る前。取り込みは 34d402695（2026-12-22 08:44）で、その後は走らせていない / `reverted.md` の冒頭は「測った commit から製品のコードは変えていない」と書く。測った木（161e3d90c）までは差分 0 で正しいが、今の HEAD とは製品のコードが 48 ファイル違う（サーバ 31・インストーラ 7・PC の収集アプリ 5 ほか。携帯は 0）。「今の版で通った」は、携帯の CH33 のほかは取り込み前の木の結果になっている / 配る形の zip に署名ファイルは入らず、`tools/release/label-keys/` に公開鍵も無い。このままだと、配る物を変えた PR は確認バッチのたびに「落ちた」になる
- kind: conflict
- 処置: fixed D22 仮
- 提案: 更新経路だけ、試験の組み立ての zip と試験の署名（`package.sh windows … --test-build` と `test-label-env.sh` の部品。CI の `update-apply-install.sh` が使う形）で通す。spec の「CI が組んだ配る zip で更新する」はそれに合わせて直す。直した後に、更新経路と CH44 の証跡（戻した版・今の版）を今の木で取り直し、ほかの節の「今の版」には測った commit を書く
- 判定: ADDRESSED（re-review 1 @5a2e041a0c0499a145474b7123285d5182f07048）
- 判定: ADDRESSED（re-review 2 @5278a4b387360307ad6c9a9d63525115202e118b）
- 判定: ADDRESSED（re-review 4 @73c285e6d0edc4a8b00b3dd49db24bbb1ce80491）

## R2. 携帯の本物の量の試験は、今の量では判定まで届かず既知の失敗になり、CH33 の型を夜間に見つけられない
- 成果物: tools/runtime-tests/volumes.env / tools/runtime-tests/xfail.txt / tools/runtime-tests/xfail.sh / collector-android/app/src/androidTest/kotlin/dev/ashiato/collector/Ch46VolumeInstrumentedTest.kt / .github/workflows/runtime-nightly.yml
- 根拠: 13.1 で量を 20,000 件から 290,000 件に替えた後、この試験は一度も走っていなかった（CI の証跡 50915438119・50923321244 はどちらも `件数=20000`） / HEAD で 1 回走らせると `件数=290000` → `Input dispatching timed out` → `試験の rc=1` → `既知の失敗 #553: volume-android` → rc=0。件数と捨てた数の判定まで届かない / #553 が直っても時間が足りない計算になる。CI の 20,000 件は 340〜377 秒（4 回）で、同じ速さなら 290,000 件は約 82〜91 分。試験の待ちは 40 分、job の上限は 60 分（290,000 件の速さは測っていない） / `xfail.sh apply volume-android 1` は落ちた理由を見ずに rc=0。証跡の CH33 の節も「戻した版では台本の終了コードが 0 になった」と書いている
- kind: conflict
- 処置: fixed D20 仮
- 提案: 印が受けるのは `Input dispatching timed out` で落ちたときだけにし、件数の違いと捨てた件数は印があっても rc=1 にする（spec の xfail の Requirement を直す）。あわせて、判定まで届く件数の試験を夜間に別に 1 本置き、待ちと job の上限を実測の速さから決め直す
- 判定: ADDRESSED（re-review 1 @5a2e041a0c0499a145474b7123285d5182f07048）
- 判定: ADDRESSED（re-review 4 @73c285e6d0edc4a8b00b3dd49db24bbb1ce80491）
- 判定: ADDRESSED（re-review 6 @30c1ca6e62ecc0f69c61e51ce103af86bbd22568）
- 判定: ADDRESSED（re-review 7 @34ec4307f43b6121491dedd546fa60777b28bc28）

## R3. 統計の自己試験が揺れ、CI の `chain` が呼ぶ一括の自己試験もときどき落ちる
- 成果物: tools/runtime-tests/stats.sh（`wait_for_db`）/ .github/workflows/ci.yml
- 根拠: 変更していない `stats.sh --self-test` は、エミュレータと Windows の組み立てが同時に走っている間は 8 回のうち 4 回、空いた状態でも 8 回のうち 2 回が rc=1（`偽データ: XX000` 5 回、`自己試験: SQLSTATE が無い` 1 回） / CI の `chain` と同じ `RUNTIME_TESTS_CI_CHAIN=1 tools/runtime-tests/self-test-all.sh` は、空いた状態で 4 回のうち 1 回が rc=1（`戻し: rc=1`）。CI の runner では測っていない / `postgres:17` のコンテナは、初期化用の一時サーバを起こしてから止める。`docker logs` で `ready to accept connections` → `received fast shutdown request` → `init process complete` の順を確かめた。`pg_isready` は一時サーバにも「準備ができた」と答える / 複製で待ちを `pg_isready -h 127.0.0.1` に替えると（一時サーバは TCP を受けない）6 回とも rc=0 / 本番の写しを戻す実行も同じ `wait_for_db` を使うので、同じ所で落ちうる
- kind: technical
- 処置: fixed 1.1
- 提案: `wait_for_db` を `-h 127.0.0.1` で待つ形に替え、続けて 10 回ほど走らせて確かめる
- 判定: ADDRESSED（re-review 1 @5a2e041a0c0499a145474b7123285d5182f07048）

## R4. 担保の無い Scenario が 2 件あり、Scenario の検査が落ちる
- 成果物: openspec/changes/ch46-production-like-runtime-tests/tasks.md（2.1・7.1）/ tools/runtime-tests/check-scope.sh / tools/runtime-tests/volume-android.sh
- 根拠: `python3 scripts/check_scenarios.py . ch46-production-like-runtime-tests` → `scenarios: FAIL (担保なし 2 件 / 名無しの確認待ち 0 件)`。落ちたのは「携帯の量の試験は、利用者と同じ起動の画面を開いて起こし、送信のサービスを直に起こさない」と「既にある試験のスクリプトは、本番の守りを読み込む行のほかに差分が無い」 / 2 件の印は tasks.md の検証の bash の `echo` にしか無く、台本と試験を `grep -rn` しても出ない。同じ形だった 11.1 の Scenario だけは `check-scope.sh` に移してある
- kind: technical
- 処置: fixed 7.1
- 提案: 11.1 と同じく台本に移す。携帯の方は `volume-android.sh --self-test`、差分の方は `check-scope.sh` に検査と印を置く
- 判定: ADDRESSED（re-review 1 @5a2e041a0c0499a145474b7123285d5182f07048）
- 判定: ADDRESSED（re-review 2 @5278a4b387360307ad6c9a9d63525115202e118b）
- 判定: ADDRESSED（re-review 4 @73c285e6d0edc4a8b00b3dd49db24bbb1ce80491）

## R5. 確認バッチの準備で試験が落ちても走らなくても、受け皿に issue が開かない
- 成果物: tools/runtime-tests/sandbox-prs.sh / tools/verify-prep.sh / docs/testing.md
- 根拠: 偽の `sandbox-install.sh` に `fresh: 落ちた（DB の初期化）` と rc=1 を返させて `sandbox-prs.sh tag 7` を走らせると、渡す引数は `--no-report --path both …`、issue を開く呼び出しは 0 回、rc=0 / `sandbox-prs.sh` と `verify-prep.sh` に `report.sh` は無い / spec の「試験が落ちたとき・走らなかったときは、受け皿に置く」は確認バッチの準備の中の試験を名指しし、`--no-report` は手で呼ぶときの口としている。Q9 の本人の答え・design D11・tasks 14.3 も issue を前提にする。`docs/testing.md` §5.5 だけが「確認バッチの準備では送らず」と逆を書いている
- kind: technical
- 処置: fixed 5.1
- 提案: `sandbox-prs.sh` から `--no-report` を外し、落ちた・走らなかったときに `report.sh` が呼ばれることを自己試験で確かめ、`docs/testing.md` の文を直す。CI の zip を取れずに `sandbox-install.sh` まで進まない道でも置く
- 判定: ADDRESSED（re-review 1 @5a2e041a0c0499a145474b7123285d5182f07048）
- 判定: ADDRESSED（re-review 2 @5278a4b387360307ad6c9a9d63525115202e118b）
- 判定: ADDRESSED（re-review 4 @73c285e6d0edc4a8b00b3dd49db24bbb1ce80491）

## R6. issue に載る段の名前が固定の語で、Sandbox のログの行き先は消えた後のパスになる
- 成果物: tools/runtime-tests/sandbox-install.sh / .github/workflows/runtime-nightly.yml
- 根拠: 偽の hook で収集アプリの起動の段を落とすと、出力は `fresh: 落ちた（収集アプリの起動）` なのに、`report.sh` への引数は `sandbox-install` `failed` `Windows Sandbox` `<一時の置き場>/fresh/up.log`。台本が終わった後、そのパスは無かった（EXIT の trap が消す） / 夜間の `issues` の job は 3 つの試験とも段の名前に `nightly` を渡す / spec は issue の本文に「落ちた（走らなかった）段の名前」と「ログへのリンク」を求める
- kind: technical
- 処置: fixed 4.2
- 提案: Sandbox は結果の行の段の名前を渡し、落ちた回のログを消えない置き場に写してそのパスを渡す。夜間は各台本が落ちた段を artifact に 1 行書き、`issues` の job がそれを読む
- 判定: ADDRESSED（re-review 1 @5a2e041a0c0499a145474b7123285d5182f07048）
- 判定: ADDRESSED（re-review 2 @5278a4b387360307ad6c9a9d63525115202e118b）
- 判定: ADDRESSED（re-review 4 @73c285e6d0edc4a8b00b3dd49db24bbb1ce80491）

## R7. 同じ試験でも「落ちた」と「走らなかった」で別の issue が開く
- 成果物: tools/runtime-tests/report.sh
- 根拠: 偽の `gh` に「実行時試験: volume-pc が落ちた」（#42）が開いていると答えさせ、`report.sh volume-pc not-run …` を呼ぶと、追記せずに `issue create --title 実行時試験: volume-pc が走らなかった` になる / spec は「同じ試験の名前の開いた issue があれば、新しく開かずに追記する」。design D11 と tasks 3.1 は「同じ表題」と書いていて、spec と食い違う
- kind: technical
- 処置: fixed 3.1
- 提案: 照合を試験の名前（表題の `実行時試験: <名前> が` まで）にして spec に合わせ、design と `docs/testing.md` の「同じ表題」を直す
- 判定: ADDRESSED（re-review 1 @5a2e041a0c0499a145474b7123285d5182f07048）
- 判定: ADDRESSED（re-review 2 @5278a4b387360307ad6c9a9d63525115202e118b）
- 判定: ADDRESSED（re-review 4 @73c285e6d0edc4a8b00b3dd49db24bbb1ce80491）

## R8. PR の配布物を取る run を workflow で絞らず、別の workflow の run を選ぶことがある
- 成果物: tools/runtime-tests/sandbox-prs.sh（`download_zips`）/ tools/runtime-tests/sandbox-install.sh（`download_commit_zips`）
- 根拠: `runtime-nightly` が走った commit 553241a90 に台本と同じ引き方（成功した run の先頭 1 つ）を当てると、runtime-nightly の run 50923321244 が選ばれる。成果物は `runtime-crash-restart,runtime-volume-pc,runtime-volume-android` だけで、`package-windows-release` が無い / `tools/runtime-tests/**` を変えた PR では ci と runtime-nightly の 2 つの run が並ぶので、並び順しだいで「CI の package-windows-release を取れない」になる。ci の run だけの PR #528・#522・#547 では正しい run が選ばれた
- kind: technical
- 処置: fixed 5.1
- 提案: ci の workflow の run だけに絞る
- 判定: ADDRESSED（re-review 1 @5a2e041a0c0499a145474b7123285d5182f07048）
- 判定: ADDRESSED（re-review 2 @5278a4b387360307ad6c9a9d63525115202e118b）
- 判定: ADDRESSED（re-review 4 @73c285e6d0edc4a8b00b3dd49db24bbb1ce80491）

## R9. 確認バッチに入る PR の番号を読めなくても「配る物を変える PR が無い」と書かれる
- 成果物: tools/verify-prep.sh / tools/runtime-tests/sandbox-prs.sh
- 根拠: `sandbox-prs.sh tag`（PR の番号なし）→ `まっさらな Windows の試験: 走らせない（配る物を変える PR が無い）` rc=0 / `verify-prep.sh` は統合の commit の件名 `verify: #<番号> …` から番号を拾う。いまの件名では拾えた（確認バッチ 20261220-0849 の履歴で 522・523・528）。harness2 が件名を変えると番号が 0 件になり、試験が毎回黙って飛ぶ / `verify-prep.sh` に足した行（番号の受け取り・冒頭への書き込み・rc を変えないこと）を通す試験は見つからなかった（`sandbox-prs.sh --self-test` は `verify-prep.sh` を呼ばない）
- kind: technical
- 処置: fixed 5.1
- 提案: 番号が 0 件なら「走らなかった（確認バッチの PR の番号を読めない）」と分けて書き、受け皿にも置く。`verify-prep.sh` の冒頭の書き込みを通す自己試験を足す
- 判定: ADDRESSED（re-review 1 @5a2e041a0c0499a145474b7123285d5182f07048）

## R10. 本人が決めた値・本番の守り・夜間の workflow の形を壊しても、検査が全部通る
- 成果物: tools/runtime-tests/crash-restart.sh / tools/runtime-tests/check-workflow.sh / tools/runtime-tests/guard.sh / tools/runtime-tests/stats.sh / crates/collector-windows/examples/volume_backlog.rs
- 根拠: 複製の上で 1 つずつ壊し、どれも rc=0 のままだった。自己試験: (a) `crash-restart.sh` の 25 秒・5 分・7 時間前を 1 秒・1 秒・1 時間前にする、(b) 本体に `taskkill.exe /F /IM` を書く、(c) `crash-restart.sh` の入口の `runtime_guard` を消す、(d) `guard.sh` が `ashiato-db`・`ashiato-db-dev` を見ない。`check-workflow.sh`: (e) `volume-pc` に `if: false`、(f) 全体の権限に `issues: write`、(g) `needs:` を複数行で `plan` にする、(h) `rc=$?` を `rc=0` にする / `--check-volumes` は、空のファイル・日付なし・`PC_BACKLOG_ROWS=10` を通す / Q6 の「11 日 × 2」は、`BACKLOG_DAYS` を自分自身と比べる試験しか無い / 効いていた検査: `install-check.sh` から守りを消す・開発版のサービスを見ない・`--no-acl` を外す、は自己試験が落とした。`soak-install.sh` は `--` で始まる引数で守りを飛ばすが、`--self-test-run` は偽の命令が PATH の先頭に無ければ先に止まる（コードを読んだだけで、走らせていない）
- kind: technical
- 処置: fixed 8.1
- 提案: 自己試験で 25 秒・5 分・7 時間の値、本体に `/IM` が無いこと、入口で守りを呼ぶことを確かめ、守りは 4 つのサービスを 1 つずつ試す。workflow は YAML として読んで権限・`if`・`needs` を見る。`--check-volumes` は 6 つの名前と日付が揃うことを求める
- 判定: ADDRESSED（re-review 1 @5a2e041a0c0499a145474b7123285d5182f07048）
- 判定: ADDRESSED（re-review 4 @73c285e6d0edc4a8b00b3dd49db24bbb1ce80491）
- 判定: ADDRESSED（re-review 6 @30c1ca6e62ecc0f69c61e51ce103af86bbd22568）
- 判定: ADDRESSED（re-review 7 @34ec4307f43b6121491dedd546fa60777b28bc28）

## R11. 場面 1 と 5 分後の場面は、「送信の最中」に止めたことを確かめていない
- 成果物: tools/runtime-tests/crash-restart.sh / .github/workflows/runtime-nightly.yml
- 根拠: `grep` で見ると、止めた時点で DB に無い控えが残るかの確かめ（`ids_remaining`）は場面 2 の 480 行目だけにある。基準の行数も、場面 2 は起こす前に数え、場面 1 と 5 分後の場面は起こした後に数える（424・446 行目） / 89e16d5db が場面 2 だけを直した（400 件を積むことも含む）。場面 1 が積むのは雛形の 12 行（workflow の 145 行目）で、収集アプリの 1 束（200 件まで）に収まる。1 束なら、止めた時点で全部入り終わっていても区別できない。先に束が入ると「送り始めない」で落ちうる / 止まっていた期間は spec の「1 件」に対し、判定の式を走らせると 2 件でも通る（0→0、1→1、2→1）
- kind: technical
- 処置: fixed 8.1
- 提案: 場面 2 と同じ 3 つの直しを場面 1 と 5 分後の場面に入れ、期間の記録はちょうど 1 件を求める
- 判定: ADDRESSED（re-review 1 @5a2e041a0c0499a145474b7123285d5182f07048）
- 判定: ADDRESSED（re-review 4 @73c285e6d0edc4a8b00b3dd49db24bbb1ce80491）
- 判定: ADDRESSED（re-review 6 @30c1ca6e62ecc0f69c61e51ce103af86bbd22568）
- 判定: ADDRESSED（re-review 7 @34ec4307f43b6121491dedd546fa60777b28bc28）

## R12. 「記録が届いていない」の行を見る Scenario は、字面のとおりには確かめられていない
- 成果物: openspec/changes/ch46-production-like-runtime-tests/specs/runtime-tests/spec.md / openspec/changes/ch46-production-like-runtime-tests/tasks.md（8.1）/ tools/runtime-tests/crash-restart.sh
- 根拠: spec と tasks 8.1 は「通知の書き出しに『記録が届いていない』の行が 1 つある」。台本が見るのは `unsent-notice.json` の `notified_at` が空でないことだけで、`ASHIATO_COLLECTOR_TEST_TOAST_LOG` は台本のコメントにしか無い / 製品の通知の題は `記録を送れていません`（`unsent_notice.rs:28`）で、spec の字面の通知は製品に無い / design D18 はこの差を認めたうえで spec の字面を残している。このまま archive すると、どこにも書かれない行を求める文が正典に残る
- kind: technical
- 処置: fixed D18
- 提案: spec の Requirement (3) と Scenario の THEN、tasks 8.1 を「送れない通知を出した時刻が控えに残る」に直す
- 判定: ADDRESSED（re-review 1 @5a2e041a0c0499a145474b7123285d5182f07048）
- 判定: ADDRESSED（re-review 2 @5278a4b387360307ad6c9a9d63525115202e118b）
- 判定: ADDRESSED（re-review 4 @73c285e6d0edc4a8b00b3dd49db24bbb1ce80491）
- 判定: ADDRESSED（re-review 6 @30c1ca6e62ecc0f69c61e51ce103af86bbd22568）
- 判定: ADDRESSED（re-review 7 @34ec4307f43b6121491dedd546fa60777b28bc28）

## R13. 携帯の量の試験は、置く記録の半分以上が未来の時刻になる
- 成果物: collector-android/app/src/androidTest/kotlin/dev/ashiato/collector/Ch46VolumeInstrumentedTest.kt / collector-android/app/src/androidTest/kotlin/dev/ashiato/collector/OutboxTestSupport.kt（`placeBacklogRecords`）
- 根拠: 91 日前から 1 分おきに置くので、290,000 件では 158,960 件（55%）が今より先の時刻になり、最後は約 110 日後（計算） / 1 件の本文は全部同じ形の位置の記録で、design D8 の「携帯の 1 件は PC と同じ混ぜ方」になっていない（本文の大きさの値を使うのは PC の `volume_backlog.rs` だけ）
- kind: technical
- 処置: fixed D21
- 提案: 91 日前から今までに収まる間隔で置く。大きさは D8 の混ぜ方に合わせるか、合わせない理由を D8 に書く
- 判定: ADDRESSED（re-review 1 @5a2e041a0c0499a145474b7123285d5182f07048）
- 判定: ADDRESSED（re-review 7 @34ec4307f43b6121491dedd546fa60777b28bc28）

## 手ごとの結果

- 手 1: 量の値と SID を別に計算し、一致した（統計の数はここに写していない）
- 手 2: R10。効いていた検査も同じ節に書いた
- 手 3: R4・R11・R12
- 手 4: R10（25 秒・5 分・6 時間・11 日 × 2・守る 4 つのサービス）。Q15 の `--no-acl` は自己試験が落とす
- 手 5: 不一致は 4.3（R1）・1.1 と 12.1 と 10.3（R3）。7.2 は rc=0 だが、中身は R2
- 手 6: 黙って見逃す経路は R2・R5・R9
- 手 7: 該当なし（確かめた範囲: `plan_fix.py pending` が `[]`）

## code-verify の結論
- 結論: 不一致（13 件。R1〜R13）。重いのは R1（更新経路が今の HEAD で落ちる）・R2（携帯の量の試験が判定まで届かない）・R3（CI の `chain` が揺れる）・R4（Scenario の検査が落ちる）・R5（確認バッチの失敗が受け皿に届かない）
- 確かめた範囲: `tools/runtime-tests/` の自己試験と tasks の検証コマンド（下の「見ていない範囲」を除く）、今の HEAD の zip での本物の Windows Sandbox（2 つの経路）、290,000 件での本物のエミュレータ、CI の run 5 件の結論と artifact、量と SID の再計算、複製の上で壊した確認、偽の `gh` と偽の hook での受け皿の経路
- 見ていない範囲: 160,000 件の `volume-pc.sh`（証跡の PASS 1,685 秒を読んだだけ。CI の runner で 60 分に収まるかも未確認）、main の取り込みの後の木での `crash-restart.sh`（Windows の runner が要る。最後の緑は取り込み前の 553241a90）、戻した版 7 件の取り直し、6.1 と 7.1 の「絞った検証」、予定の起動の夜間 run と本物の受け皿への起票、`verify-prep.sh` の通し

## security review（2273dfd..ca44639）

見た経路: 配る物（サーバ・画面・インストーラ・収集アプリの本体・移行・依存）→ 差分 0 ファイル。新しい API・画面・待ち受け・依存は無い（4）
- 本番の写し → `stats.sh` → 使い捨ての DB → 画面と JSON。出るのは源の名前・数・日付だけ（3）。DB の口と後始末は R14・R15（4）
- 統計の丸める前の数 → repo の履歴。1,000 以上の 33 個を取り込みの commit を除く全 commit の差分と照合し、0 件（4）
- 試験の結果 → `report.sh` → 公開の issue。本文は試験名・段・種類・リンクの 4 行だけ（自己試験 rc=0。4）
- `crash-restart` → 公開の Actions のログ。run 50923321244 のログで、DB の URL の合言葉と API の合言葉は `***`。落ちたときに出る記録は時刻と種別だけで題は出ない（後の文は 3）
- `runtime-nightly.yml` の権限 → 全体は `contents: read`、`issues: write` は予定の起動の job だけ。secrets の参照は無い（2）
- PR の CI の zip → `sandbox-prs.sh` → 網を切った Sandbox → 結果の行。確認手順書へは決まった形の行だけを写す（3）
- `env-hook.sh` の網の分岐 → `Disable` のときだけ塞ぐ段を飛ばす。設定するのは `sandbox-install.sh` だけ。既定の経路の自己試験は rc=0（4）
- 本番のサービスがある PC → `install-check.sh`・`soak-install.sh` → rc=3 で何も入れない（偽の `sc.exe` での自己試験。4）
安全の決め手: 配る物のソース・移行・依存・組み立ての台本に差分が無いので、利用者に届く版の認可と待ち受けは変わらない —— 確かさ 4。`git diff --name-only 2273dfdd7..HEAD -- 'crates/*/src' 'crates/*/Cargo.toml' 'crates/*/build.rs' Cargo.toml Cargo.lock web migrations collector-android/app/src/main 'collector-android/**/*.kts' '*.lockfile' docker-compose.yml compose.yaml tools/release/package.sh tools/release/build.sh` → 0 行。`check-private.sh`・`check-secrets.sh`・`check-log-private.sh`・`check-db-secret.sh` は rc=0。残る危険は、この PC の上で本番の写しを開く `stats.sh` に集まる
見ていない範囲: 本物の Windows Sandbox で網が切れているか（設定の行と自己試験だけ）、基底の写し（`db/` のある形）を戻した DB に外から届くか、過去の夜間以外の run のログ、Android のエミュレータの artifact の中身

## R14. 統計の間、本番の写しを戻した DB に、同じ PC の別のコンテナやプロセスから推測できる合言葉で入れる
- 成果物: tools/runtime-tests/stats.sh（`start_database`）
- 根拠: 合言葉は `stats-password-$$`（70 行目）、コンテナの名前も同じ番号（71 行目）で、74 行目の `docker run` は網を指定しないので既定の bridge に載る / 偽の写しで `stats.sh` を走らせ、その間に別のコンテナから `PGPASSWORD=stats-password-<番号> psql -h <コンテナの IP> -U postgres` で `select raw from core.event` を打つと、記録の本文 `{"body": "FAKE-RECORD-BODY"}` が読めた。同じ起こし方の空の DB には、ホストからも TCP の 5432 がつながった / 名前を見られなくても、番号は最大 4,194,304 通り（`pid_max`）しか無い / 届くのは同じ PC の中だけで、外の網への公開は無い（`-p` が無い）。`stats.sh` は「数と日付だけを出す」約束だが、この口からは記録の全部が読める（確かさ 4）
- kind: technical
- loss: exported
- 処置: fixed D23 仮
- 提案: `docker run` の 3 か所に `--network none` を付ける（台本は `docker exec` と `docker cp` しか使わない。`--network none` の `postgres:17` で `docker exec … psql` が通ることは確かめた）。合言葉は `openssl rand -hex 24` にする。自己試験で、コンテナの網が `none` であることを見る
- 判定: ADDRESSED（re-review 1 @5a2e041a0c0499a145474b7123285d5182f07048）

## R15. 統計を強制終了すると、本番の写しを戻した DB が動いたまま残り、次の実行も片付けず知らせない
- 成果物: tools/runtime-tests/stats.sh（`cleanup`・`run_stats`）
- 根拠: 後始末は EXIT の trap だけ（16〜23 行目）。偽の写しで走らせて `kill -KILL` すると、コンテナ `ashiato-runtime-stats-<番号>` が動いたまま、同じ名前の volume と一緒に残り、`docker exec … select raw` で記録の本文が読めた。続けて `stats.sh` をもう 1 回走らせると rc=0 で終わり、前の分は残ったままだった / `kill -TERM` では rc=143 で両方消えた / 消す命令は `|| true` で、失敗しても何も出ない（17・18 行目）/ 残った写しには、後で本番から削除した記録も入ったままになる。R14 の口も開いたままになる / いまこの PC に残りは無い（`docker ps -a` と `docker volume ls` で 0 件。確かさ 4）
- kind: technical
- loss: exported
- 処置: fixed D24 仮
- 提案: `run_stats` の最初に、前の実行の残り（同じ接頭辞で、番号のプロセスが生きていないもの）を消す。終わりに消えたことを確かめ、残れば名前を出して rc を 0 以外にする。自己試験に `kill -KILL` の後の実行を足す

範囲外: なし
- 判定: ADDRESSED（re-review 1 @5a2e041a0c0499a145474b7123285d5182f07048）

## /code-review（2273dfd..64df81e）

見た: Claude Code の組み込みの `/code-review`（3 件）。写しは scripts/code_review_record.py

## R16. Scenarios (1) and (1') can fail with "送り始めない" even when the collector works. `wait_for_rows_to_grow "$(db_row_count)"` takes its baseline only after `start_collector` has returned, so the first batch (12 template rows, one batch) can already be in the DB; the next send is 5 minutes away, so the 60 s wait times out. Line 446 has the same race. Scenario (2) already fixes it at lines 469-471. Fix: read `rows_before=$(db_row_count)` before `start_collector` in scenarios (1) and (1') too, and pass that value in.
- 成果物: tools/runtime-tests/crash-restart.sh:424
- 根拠: On a fast Windows runner the collector POSTs its 12 seeded rows at startup before the PowerShell `Start-Process` wrapper returns. The baseline already includes them, no further rows arrive within 60 s, `fail_scenario` sets rc=1, and the nightly job opens a false "crash-restart が落ちた" issue.（確かさ 2）
- kind: technical
- 処置: fixed 8.1
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @5a2e041a0c0499a145474b7123285d5182f07048）
- 判定: ADDRESSED（re-review 4 @73c285e6d0edc4a8b00b3dd49db24bbb1ce80491）
- 判定: ADDRESSED（re-review 6 @30c1ca6e62ecc0f69c61e51ce103af86bbd22568）
- 判定: ADDRESSED（re-review 7 @34ec4307f43b6121491dedd546fa60777b28bc28）

## R17. Downloading the PR's zips can fail even though CI built them. `gh run list --commit` lists successful runs from every workflow and the script takes the first one. That can be runtime-nightly (newly triggered on pull_request), vulns, or label, and none of them upload `package-windows-release`. `sandbox-install.sh` `download_commit_zips` (line 103) has the same bug. Fix: add `--workflow ci.yml`, or filter by `workflowName == "ci"` in the jq.
- 成果物: tools/runtime-tests/sandbox-prs.sh:34
- 根拠: A PR touching tools/runtime-tests/** gets a ci run and a runtime-nightly run on the same head. If runtime-nightly is listed first, `gh run download --name package-windows-release` fails and the batch note says "#N: fresh: 走らなかった（CI の package-windows-release を取れない）". The Sandbox test silently never runs for that PR.（確かさ 2）
- kind: technical
- 処置: fixed 5.1
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @5a2e041a0c0499a145474b7123285d5182f07048）

## R18. A failed aggregation never reports the real error class; it always prints `集計: XX000`. `sqlstate()` greps for a bare `^[0-9A-Z]{5}$` line, but psql with `VERBOSITY=sqlstate` writes `ERROR: 42883`, or `psql:<stdin>:N: ERROR: 42883` for stdin input. The fallback then always fires. The self-test accepts this because XX000 also matches `[0-9A-Z]{5}`. Fix: extract the code with something like `grep -oE 'ERROR: +[0-9A-Z]{5}' | grep -oE '[0-9A-Z]{5}$'`, and make the self-test reject XX000 for the broken-aggregate case.
- 成果物: tools/runtime-tests/stats.sh:32
- 根拠: Running the self-test's `broken.sql` case (event_time as text, so `AT TIME ZONE` raises 42883) prints `集計: XX000` instead of `集計: 42883`. Design D7's promise of the stage plus the SQLSTATE is never met.（確かさ 2）
- kind: technical
- 処置: fixed 1.1
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 判定: ADDRESSED（re-review 1 @5a2e041a0c0499a145474b7123285d5182f07048）

## settle_review（re-review 1 @5a2e041）: 処置の直しが新しく壊したもの

## R19. tasks 4.3 の検証コマンドが --upgrade-zips を渡さないままで、直しの後は upgrade: 走らなかった（更新に使う試験の組み立てが無い）rc=2 になる（sandbox-install.sh:551,568）。[x] の Task の検証は rc=0 と書いてあり、再実行すると通らない。
- 成果物: openspec/changes/ch46-production-like-runtime-tests/tasks.md
- 根拠: openspec/changes/ch46-production-like-runtime-tests/tasks.md:112（re-review 1 の New Breakage。Important）
- kind: technical
- 処置: fixed 4.3
- 判定: ADDRESSED（re-review 2 @5278a4b387360307ad6c9a9d63525115202e118b）

## R20. 結果の控えに「落ちた／走らなかった」の行が無いと（通ったのに xfail の印が残っていて final_rc=1 のとき）、grep の rc=1 が pipefail と set -e で台本を止め、report.sh が呼ばれない。今は sandbox-install の印が無いので起きない。
- 成果物: tools/runtime-tests/sandbox-install.sh
- 根拠: tools/runtime-tests/sandbox-install.sh:578（re-review 1 の New Breakage。Minor）
- kind: technical
- 処置: fixed 4.2
- 判定: ADDRESSED（re-review 2 @5278a4b387360307ad6c9a9d63525115202e118b）
- 判定: ADDRESSED（re-review 4 @73c285e6d0edc4a8b00b3dd49db24bbb1ce80491）

## R21. cut -c1-200 は GNU coreutils（ubuntu の runner、Git Bash）ではバイトで数えるので、日本語の長い段の名前が UTF-8 の途中で切れる（gnucut で再現）。
- 成果物: tools/runtime-tests/report.sh
- 根拠: tools/runtime-tests/report.sh:25（re-review 1 の New Breakage。Minor）
- kind: technical
- 処置: fixed 3.1
- 判定: ADDRESSED（re-review 2 @5278a4b387360307ad6c9a9d63525115202e118b）
- 判定: ADDRESSED（re-review 4 @73c285e6d0edc4a8b00b3dd49db24bbb1ce80491）

## R22. 段の行は最後の 1 行を取るので、crash-restart で先の場面が落ち後の場面が「走らなかった」になると、「落ちた」の issue の段に飛ばした場面が載る。
- 成果物: tools/runtime-tests/report.sh
- 根拠: tools/runtime-tests/report.sh:19（re-review 1 の New Breakage。Minor）
- kind: technical
- 処置: fixed 3.1
- 判定: ADDRESSED（re-review 2 @5278a4b387360307ad6c9a9d63525115202e118b）
- 判定: ADDRESSED（re-review 4 @73c285e6d0edc4a8b00b3dd49db24bbb1ce80491）

## R23. $work を丸ごと状態の置き場へ写すので、落ちるたびに取ってきた配布物の zip（current・current-test・previous）も溜まり、消す仕組みが無い。
- 成果物: tools/runtime-tests/sandbox-install.sh
- 根拠: tools/runtime-tests/sandbox-install.sh:583（re-review 1 の New Breakage。Minor）
- kind: technical
- 処置: fixed 4.2
- 判定: ADDRESSED（re-review 2 @5278a4b387360307ad6c9a9d63525115202e118b）
- 判定: ADDRESSED（re-review 4 @73c285e6d0edc4a8b00b3dd49db24bbb1ce80491）

## settle_review（re-review 2 @5278a4b）: 処置の直しが新しく壊したもの

## R24. 引数なしで走らせると mktemp -d で作った置き場を消さず、配る zip と試験の組み立てが実行のたびに $TMPDIR に残る（4.3 の検証はこの形。evidence.jsonl の tmp_left にも出ている）。自分で作った置き場だけを EXIT の trap で消す。
- 成果物: tools/runtime-tests/sandbox-upgrade-local.sh
- 根拠: tools/runtime-tests/sandbox-upgrade-local.sh:76（re-review 2 の New Breakage。Minor）
- kind: technical
- 処置: fixed 4.3 —— tools/runtime-tests/sandbox-upgrade-local.sh: 置き場を省いたときだけ、mktemp -d で作った置き場を EXIT の trap で消す（渡された置き場は消さない）。自己試験に「置き場を省くと、自分で作った置き場を終わりに消す」場面を足した（TMPDIR を自己試験の下に向け、走った後に空であること・渡した置き場が残ることを見る。trap を外すと「NG: 置き場が残った」で落ちることを確かめた）
- 判定: ADDRESSED（re-review 3 @c53ade563681f058cab7dd645204fc3c3c29247f）

## R25. spec に無い名前の `== Scenario:` の印を 3 つ（:50,:57,:61）足したため、check_scenarios.py の「spec に無い Scenario を指す印」の warn が 3 件増える（判定は OK）。
- 成果物: tools/runtime-tests/sandbox-upgrade-local.sh
- 根拠: tools/runtime-tests/sandbox-upgrade-local.sh:50（re-review 2 の New Breakage。Minor）
- kind: technical
- 処置: fixed 4.3 —— tools/runtime-tests/sandbox-upgrade-local.sh: 自己試験の見出しの echo を `== Scenario:` から `== 場面:` に変えた（spec の Scenario を担保する印ではないため）。check_scenarios.py の出力で sandbox-upgrade-local.sh を指す warn が 0 件になった
- 判定: ADDRESSED（re-review 3 @c53ade563681f058cab7dd645204fc3c3c29247f）

## final review（2273dfd..d16c4d8）

見た: `superpowers:requesting-code-review` の `code-reviewer.md`（whole-branch。R1〜R25 と各 Task の Minor・⚠️・Ruling を渡した）。R1〜R25 の直しは読んだ範囲で効いており、直しが新しく壊したものは無い。Ruling（Task 11・Task 13）はブランチ全体で成り立つ。自己試験は全部 rc=0、`check_scenarios.py` は OK。判定は With fixes。

## R26. PC の本物の量の試験は、1 件の大きさを統計と違う物差しで作り、本番の約半分の大きさの本文しか流していない
- 成果物: crates/collector-windows/examples/volume_backlog.rs / tools/runtime-tests/volume-pc.sh
- 根拠: `tools/runtime-tests/stats.sh:180-186` が測るのは `octet_length(raw::text)`（記録の本文だけ）。`crates/collector-windows/examples/volume_backlog.rs:83-99` は `IngestRequest::of(...)` を丸ごと直列化した長さが目標に届くまで埋める。`IngestRequest` は同じ payload を `raw`（文字列）と `payload`（object）の 2 回持ち、約 300 バイトの封筒（id・user_id・device_id・時刻など）が付く（`contract.rs:357-374`） / P50 の 450 では埋める前の直列化（約 540 バイト）が目標を超え、行の 95% は埋められず raw は約 100 バイト。P95 の 980 では raw は約 300 バイト、MAX の 170,000 では約 85 KB で、どれも統計の値の半分以下 / spec の「統計の 1 件の大きさの分布に合わせた本文」を満たさず、CH34 の型（束の大きさで 413）を半分の大きさで判定している。`PC_DAY_BYTES` を読むコードが無い（Task 13 F2）ので、ずれに気づく仕組みも無い
- kind: technical
- 提案: 目標を raw の長さ（`serde_json::to_string(&payload)` の長さ）に当てて埋めるか、`volumes.env` の側を直列化の長さに換算するかのどちらかに決め、design D8 か D19 に「本文」が何を指すかを 1 行書く。作った raw の合計が `PC_DAY_BYTES × 22` の近くにあることを example か台本で確かめる
- 処置: fixed 6.1 —— crates/collector-windows/examples/volume_backlog.rs: 本文の大きさを送る 1 件の直列化の長さではなく `raw`（`serde_json::to_string(&payload)`。`core.event.raw` は text なので統計の `octet_length(raw::text)` と同じ長さ）に当てて埋める（`fill_title`）。単体試験で 450・980・15,000・170,000 バイトの raw がちょうどその長さになることを固定した。tools/runtime-tests/volume-pc.sh: DB の本文の合計（`sum(octet_length(raw::text))`）を出し、`PC_DAY_BYTES × 22` の 0.8〜1.25 倍から外れたら「走らなかった」（rc=2）にする（PC_DAY_BYTES の無い量のファイルは見ない）。design D19 に「1 件の本文」が raw の長さを指すことを 1 行書いた。CI（run 50983065783）の本物の量で `sent=160000 db_rows=160000 … body=79969040`（81,400,000 の 0.98 倍）
- 判定: ADDRESSED（re-review 4 @73c285e6d0edc4a8b00b3dd49db24bbb1ce80491）
- 判定: ADDRESSED（re-review 5 @c4b12b7b63833d49fe768ea2bfed5f54d933108c）
- 判定: ADDRESSED（re-review 6 @30c1ca6e62ecc0f69c61e51ce103af86bbd22568）

## R27. 仕上がった夜間の workflow（本物の量・reach の job・180 分）が CI で一度も走っていない
- 成果物: .github/workflows/runtime-nightly.yml / openspec/changes/ch46-production-like-runtime-tests/evidence.jsonl
- 根拠: `runtime-nightly.yml` の run の一覧の最後は 50923321244（2026-12-21T23:16Z、553241a90）。その後の `volumes.env` の本物の量（cbd9a6bb5。PC 160,000 件・携帯 290,000 件）、`volume-android-reach` の job と 180 分への引き上げ（de812469b）、settle の直しは CI で走っていない。このブランチの `ci.yml` の chain に足した `self-test-all.sh` の段も今の HEAD では未確認 / `runtime-nightly.yml:18` の `volume-pc` の上限は 60 分で、手元で試験だけで 1,861 秒かかった。runner では Rust のキャッシュが無いままサーバと release の example を組むので、毎晩時間切れで「走らなかった」になるおそれがある（Task 13 の ⚠ が解けていない）
- kind: technical
- 提案: `runtime-check/*` の push か PR の `runtime-nightly` の run を今の HEAD で 1 回通し、4 つの job の時間を証跡に残す。`volume-pc` が 60 分を超えるなら上限か組み立て（rust-cache など）を直す
- 処置: fixed 9.1 —— 60c7a99 を `tools/runtime-tests/evidence-run.sh ch46-settle-r27` で `runtime-check/` の枝に push し、runtime-nightly の run 50983065783 を 1 回通した（一時の枝は消えた）。job の時間: volume-pc 23 分 27 秒（上限 60 分に収まるので上限と組み立ては変えない）・volume-android（290,000 件）19 分 13 秒・volume-android-reach 8 分 43 秒・crash-restart 36 分 21 秒。結果は volume-pc・volume-android・volume-android-reach が通り、**crash-restart は落ちた**（「送信の最中に PC の収集アプリを強制終了し、すぐ起こしても記録が続く」で、控え 617 件のうち `visit` と `profiles` の 2 件が DB にも置き場にも無い）。同じ場面は 553241a90・161e3d90c の run では通っており、この settle は crash-restart.sh に注記しか足していない。製品の不具合か揺れかはログが成果物に無く決められないので、ここでは直さず report に書いた（夜間なら受け皿へ issue になる落ち方）。ci.yml の chain の段（`RUNTIME_TESTS_CI_CHAIN=1 tools/runtime-tests/self-test-all.sh`）は ci.yml が PR と main でしか起きないので手元で rc=0 を確かめた。本文の検証を verify-run で走らせ直し evidence.jsonl に記録した
- 判定: ADDRESSED（re-review 4 @73c285e6d0edc4a8b00b3dd49db24bbb1ce80491）

## R28. 更新の経路は「今の版に替わったか」を直接見ておらず、その判定を通す自己試験も無い（Task 10 F6）
- 成果物: tools/runtime-tests/sandbox-install.sh
- 根拠: `tools/runtime-tests/sandbox-install.sh:309-384`（`run_upgrade`）の判定は `server=ok` と `wrap-error:` の有無・更新の前後の記録の行・原本の受け口・ACL だけで、入った版の番号（またはサーバの exe の版）を更新の前後で比べない。同じファイルの 323-325 行の注記が、前の版を入れ直したまま「通った」になった実例を書いている。今回は CH44 の戻した版が落ちたことで間接に示されているだけで、インストーラが更新に入らない形になったときは偽の PASS になりうる / 自己試験は `upgrade_observation_ok` とラベルの入力を見るだけで、偽の hook や pc で `run_upgrade` を通して `wrap-error:` で落ちることを確かめる場面が無い
- kind: technical
- 提案: 更新の後に入った版（`C:\Program Files\ashiato` の exe の版か組み立ての印）を読み、前の版と違うことを段として見る。偽の pc で `wrap-error:` を返す自己試験を足す
- 処置: fixed 4.3 —— tools/runtime-tests/sandbox-install.sh: 更新の前と後に Sandbox の中で `ashiato-server.exe --version` を読み（`installed_version`）、後の版が今の版（配る zip の名前の版）と同じで前と違うことを段として見る（`upgrade_version_ok`。違えば `落ちた（入った版（…。期待は …））`、前の版が今の版と同じなら走らなかった）。自己試験に、偽の Sandbox で `run_upgrade` を通して「今の版に替われば通る」「前の版のままなら落ちる」「install-server が `wrap-error:` を返せば落ちる」の 3 場面を足し、版の検査と wrap-error の検査をそれぞれ外すと自己試験が落ちることを確かめた。本物の Windows Sandbox で `--path both` が `fresh: 通った`・`upgrade: 通った`（版 0.12.0 → 0.0.3）
- 判定: ADDRESSED（re-review 4 @73c285e6d0edc4a8b00b3dd49db24bbb1ce80491）

## R29. 夜間の job summary と §5.5 の書き方が実物とずれている（Minor。Task 9 F6・Task 11 F3・F5）
- 成果物: .github/workflows/runtime-nightly.yml / docs/testing.md
- 根拠: `runtime-nightly.yml:44,90,143,240` の job summary の `| <名前> | rc |` に見出しの行が無く、表として描かれない。`xfail.sh list` の表は「受ける落ち方」の欄を出さない / `docs/testing.md` §5.5 の「夜間 workflow は rc とログを成果物に保存し」は crash-restart に当てはまらない（rc と段の 1 行だけ）。`volume-android-reach` の job が書かれていない。「PR と runtime-check/** の push でも起動」が異常終了の行にだけある
- kind: technical
- 提案: summary の表に見出しと区切りの行を足す。§5.5 を今の workflow（4 つの job・成果物の中身・起動の条件）に合わせる
- 処置: fixed 9.1 —— .github/workflows/runtime-nightly.yml: 4 つの job の summary に `| 試験 | rc |` の見出しと区切りの行を足した。tools/runtime-tests/xfail.sh: `list` の表に「受ける落ち方」の欄を足し、自己試験で欄を確かめる。docs/testing.md §5.5: 4 つの job（volume-android-reach を含む）と `issues` の job、起動の条件（定時・PR・`runtime-check/**` の push）を全体に書き、成果物の中身（`rc`・`stage`、`volume-*` は `log`、crash-restart はログを入れない理由）を実物に合わせた。summary の書き出しは、携帯の job の 1 行の bash -c を手元で走らせて 3 行の表が出ることを確かめた
- 判定: ADDRESSED（re-review 4 @73c285e6d0edc4a8b00b3dd49db24bbb1ce80491）

## R30. 台本の端の扱いの残り（Minor。Task 2 F1・F3、Task 4 F11・F12、Task 5 F3、Task 6 F6、Task 7 F2・F4、Task 10 F7）
- 成果物: tools/runtime-tests/guard.sh / tools/runtime-tests/volume-android.sh / tools/runtime-tests/sandbox-install.sh / tools/runtime-tests/verify-prep-note.sh / tools/runtime-tests/evidence-run.sh / tools/runtime-tests/report.sh / tools/runtime-tests/volume-pc.sh
- 根拠: `guard.sh:34` の偽の `sc.exe` の pattern に末尾の `*` が無く、`:23` の `trap RETURN` は `set -e` で落ちたとき一時の置き場を残す / `volume-android.sh:48` の `grep -q ashiatoVolumeRows` は `self_test || rc=$?` の下で `set -e` が効かず、落ちても止まらない / `sandbox-install.sh:92` の共通の祖先を求める git の呼び出しに `-C "$root"` が無く、repo の外から呼ぶと前の版を選べず「走らなかった」になる。`:253` の `INFO_NET=網を切った` は自分で書いた環境変数を読み返すだけで、`env-hook.sh:477` 付近の「網は切らず」の注記も古い / `verify-prep-note.sh:31` の `2>&1` で gh などの標準エラーが手順書の冒頭に混ざる / `evidence-run.sh:34` は trap を push の前に張るので、同じ名前の枝が先にあって push が断られるとその枝を消す / `report.sh:64` の issue の一覧は既定の 30 件までしか引かない。issue の job で 1 つの試験の `report.sh` が落ちると `set -e` で残りの試験を報告しない / `volume-pc.sh:183` は example の build の失敗を「落ちた」（rc=1）にする。試験の組み立ての失敗なので「走らなかった」が終了コードの意味に合う / `volume-pc.sh:197` と `crash-restart.sh` の `db_duplicates` は一意の索引 `event_dedup_hash` があるので構造上 0 にしかならない（判定は行数と識別子が担うので害は小さい）
- kind: technical
- 提案: 各箇所をそれぞれ直す（`-C "$root"`・`--limit` を足す・issue の job は試験ごとに `|| rc=…` で続ける・build の失敗は rc=2 など）。重複の検査は外すか、索引で 0 になることを注記する
- 処置: fixed 4.2 —— guard.sh: 偽の sc.exe の pattern に `*` を足し、複数の登録の場面を足した（外すと落ちる）。片付けを subshell の EXIT に移し、落ちても一時の置き場を残さない。volume-android.sh: 計測テストの grep に失敗の返しを足した。sandbox-install.sh: merge-base を `git -C "${RUNTIME_TESTS_REPO:-$root}"` にし、自己試験は repo の外（`/`）から前の版を選ぶ。網を切った Sandbox は ready の写しに加えて、中で `GetIsNetworkAvailable()` が False であることを見る（自己試験に網の残る場面。本物の Sandbox で `net=False`）。env-hook.sh の「網は切らず」の注記を直した。verify-prep-note.sh: sandbox-prs.sh の標準エラーを手順書に混ぜない（自己試験の偽物が標準エラーに書く）。evidence-run.sh: 消す印を push が通った後に置き、push が断られたら rc=2 で枝を消さない（自己試験に場面）。report.sh: `issue list` に `--limit 1000`。runtime-nightly の issues の job は試験ごとに報告の失敗を受けて続け、最後に落とす。volume-pc.sh: build の失敗は「走らなかった」（rc=2）、重複は記録ごとの題名で数える。crash-restart.sh の重複の数は索引で構造上 0 になることを注記した
- 判定: ADDRESSED（re-review 4 @73c285e6d0edc4a8b00b3dd49db24bbb1ce80491）
- 判定: ADDRESSED（re-review 5 @c4b12b7b63833d49fe768ea2bfed5f54d933108c）
- 判定: ADDRESSED（re-review 6 @30c1ca6e62ecc0f69c61e51ce103af86bbd22568）

## settle_review（re-review 4 @73c285e）: 処置の直しが新しく壊したもの

## R31. 本文の合計の検査が、送信が落ちた回（rc=1）にも「走らなかった（作った本文の合計 …）」の行を出す。観測の失敗は「落ちた（」の行を出さないので、report.sh stage がこの行を段に選び、「落ちた」の issue の段の名前が本文の量の話になる。終了コードと判定は変わらない。
- 成果物: tools/runtime-tests/volume-pc.sh
- 根拠: tools/runtime-tests/volume-pc.sh:224（re-review 4 の New Breakage。Minor）
- kind: technical
- 処置: fixed 6.1 —— tools/runtime-tests/volume-pc.sh: 判定の行を `verdict` に分け、観測が外れた回は「落ちた（送信の観測）」を段の行に出し、本文の合計の外れは「外れ:」の行に留める（rc=1）。観測が通って本文だけが外れた回だけ「走らなかった（作った本文の合計 …）」（rc=2）。self-test が 3 つの場合を `report.sh stage` に通して段の名前を確かめる
- 判定: ADDRESSED（re-review 5 @c4b12b7b63833d49fe768ea2bfed5f54d933108c）
- 判定: ADDRESSED（re-review 6 @30c1ca6e62ecc0f69c61e51ce103af86bbd22568）

## final review（2273dfd..b76d06b）

見た: `superpowers:requesting-code-review` の `code-reviewer.md`（whole-branch、2 回目。R1〜R31 の処置と判定、各 Task の Minor・⚠️・Ruling、settle の report を渡した）。settle の差分（d16c4d8..HEAD）は全部読み、R26〜R31 の直しは効いていて、新しく壊したものは見つからない。手元の自己試験（xfail・report・guard・evidence-run・verify-prep-note・volume-android・sandbox-install・sandbox-prs・crash-restart・check-workflow・check-scope・check-reverted・sandbox-upgrade-local）は rc=0、`check_scenarios.py` は OK（`volume-pc.sh --self-test` と `self-test-all.sh` は repo の `target` に build するので走らせていない）。判定は With fixes。

## R32. crash-restart の内容の照合は、Windows の runner では CR が残って必ず外れ、強制終了の後に畳まれた記録も欠けに数える（最後の本物の実走が落ちた原因の候補）
- 成果物: tools/runtime-tests/crash-restart.sh
- 根拠: `tools/runtime-tests/crash-restart.sh:310`（`IFS=$'\t' read -r t m < <(content_key "$id")`）と `:319-334`（`content_key` は Windows の Python の `print` で行を出すので末尾が CRLF）。`m` に `\r` が残り、`:312` の `md5(raw) = '$m'` は Windows では一致しない。同じ台本の `db_query`（`:178`）と `outbox_ids`（`:375`）は `tr -d '\r'` で落としているのに、ここだけ落としていない。偽の試験は Linux で走るので捕まえない / R27 の処置に書いた run 50983065783 の crash-restart の落ち方（控え 617 件のうち `visit` と `profiles` の 2 件が DB に無い）は、本当の欠けか、内容の鍵で除くはずの記録（外部識別子を持つ記録が強制終了の後に別の識別子・新しい版で畳まれる場合を含む）の数え違いかを、今の HEAD の試験では見分けられない。tasks 14.1 の「PR の runtime-nightly の crash-restart が緑」を満たせない / これに当たる直しがブランチの外の commit 82774825b（`runtime-check/ch46-loss`。HEAD の祖先ではない）にあり、その run 50997532329 はレビューの時点で走っていた
- kind: technical
- 提案: `content_key` の出力の CR を落とす（`| tr -d '\r'` か read の後で `m=${m%$'\r'}`）。偽の試験に CRLF の行を返す場面を足す。外部識別子を持つ記録は同じか新しい版で照合する（82774825b の直しを取り込むか、同じことをする）。その HEAD で `tools/runtime-tests/evidence-run.sh` を 1 回走らせ、crash-restart が緑の run を evidence.jsonl に残す。直しの後も 2 件が欠けとして残るなら製品の不具合として受け皿へ送る
- 影響: crash-restart の夜間の issue が台本の誤検知で開き、本当の欠けと見分けられない（settle で `loss:` から書き換えた。loss の語（uncaptured / discarded / exported / rewrite-all）に当たらない、夜間の誤検知の説明なので）
- 処置: fixed 8.1 —— 再現: `content_key` の `print` は Windows の Python で CRLF になり、`:312` の `md5(raw) = '$m'` の `m` に CR が残る（同じ台本の `db_query` と `outbox_ids` だけが `tr -d '\r'` で落としていた）。ブランチの外の直し 82774825b を取り込み（0c79a8594。`content_key` と `external_key` が `\n` で書く。外部識別子を持つ記録は、同じ外部識別子の同じか新しい版が DB にあれば欠けに数えない）、その上で be05c44bc で、読んだ後にも `m` と版の末尾の CR を落とし、CRLF の鍵を返す偽の場面を自己試験に足した（CR を落とす行を消すと `NG: CRLF の鍵で照合が外れる` で落ちる）。`crash-restart.sh --self-test`・`self-test-all.sh` は rc=0。実走: 82774825b の run 50997532329 は crash-restart を含む 4 つの job が緑（場面 1〜5 がすべて通り、「新しい版に置き換わった」の行は出なかった）。be05c44bc を `evidence-run.sh ch46-settle-r32` で走らせた run 51000111771（https://github.com/rai-256/ashiato/actions/runs/51000111771。一時の枝は消えた）は volume-pc・volume-android・volume-android-reach が緑で、**crash-restart は落ちた**。落ち方はこの指摘の形と違う: 場面 1 で `控え=814 識別子で DB に無い=14 内容でも無い=14 重複=0 置き場に残る=21`（無いのは強制終了の前後 07:42:24〜52 に収集アプリ自身が作った前景の記録と、07:25 の idle の 1 件）、場面 2 で `downtime=0`。場面 1 は 82774825b の run の 6 分に対して 9 分かかった。欠けた記録が置き場に残る 21 件に入っているか（待ちの 420 秒のうちに送り切っていないだけか、失われたのか）は、ログに出していないので今の試験では決められない。台本の数え違いではないので、この指摘の直しはここまでとする。14.1（PR の CI の crash-restart が緑）は満たしていない。2 回の run で結果が分かれたことは report に書いた
- 判定: ADDRESSED（re-review 6 @30c1ca6e62ecc0f69c61e51ce103af86bbd22568）
- 判定: ADDRESSED（re-review 7 @34ec4307f43b6121491dedd546fa60777b28bc28）

## R33. volume-pc の重複の数え直しも、構造上 0 にしかならない（Minor）
- 成果物: tools/runtime-tests/volume-pc.sh
- 根拠: `tools/runtime-tests/volume-pc.sh:254-256`。R30 の処置は「題名で数える」としたが、`content_hash` は `logical_source`・`event_time`・`raw` から作り（`crates/server/src/ingest.rs:258-266`）、題名は raw の中にあって記録ごとに違う（`row-<n>`）。再送された同じ記録は同じ hash で畳まれるので、題名で数えても 0 にしかならない
- kind: technical
- 提案: crash-restart と同じく「索引が外れたときの見張り。構造上 0」と注記を正すか、検査を外す
- 処置: fixed 6.1 —— 再現: `ingest.rs:258-266` の content_hash は logical_source・event_time・raw から作り、題名（`row-<n>`）は raw の中にあるので、同じ記録の再送は event_dedup_hash に畳まれ、題名で数えても 0 にしかならないことを確かめた。`volume-pc.sh` の注記を「索引が外れたときの見張り。構造上 0。欠けと二重は行数が担う」に正した（検査は索引の見張りとして残す）。`volume-pc.sh --self-test` と `self-test-all.sh` は rc=0
- 判定: ADDRESSED（re-review 6 @30c1ca6e62ecc0f69c61e51ce103af86bbd22568）

## R34. 本文の合計の帯域は統計どうしの整合も見ており、統計を取り直すと送信に不具合が無くても夜間が「走らなかった」になり続けうる（Minor）
- 成果物: tools/runtime-tests/volume-pc.sh / openspec/changes/ch46-production-like-runtime-tests/design.md
- 根拠: `tools/runtime-tests/volume-pc.sh:41-47`。example は `PC_DAY_BYTES` を読まず P50・P95・MAX と件数から本文を作り、帯域の検査はそれが `PC_DAY_BYTES × 22` の 0.8〜1.25 倍かを見る。統計を取り直して分布と 1 日の合計の関係が変わると rc=2 が続く（今の値では 0.98 倍）
- kind: technical
- 提案: design D19 の反転条件か `docs/testing.md` §5.5 に「統計を取り直したら、まず帯域の外れを疑う」と 1 行書く
- 処置: fixed D19 —— `volume-pc.sh:41-47` の帯域が `PC_DAY_BYTES × 22` と分布から作った本文の比を見ることを確かめ、design D19 に「統計を取り直したときの注意」（夜間の volume-pc が『走らなかった（作った本文の合計 …）』を続けたら、送信より先に分布と 1 日の合計の関係の変化を疑い、埋め方か帯域を見直す）を 1 行足した。判定は変えない
- 判定: ADDRESSED（re-review 6 @30c1ca6e62ecc0f69c61e51ce103af86bbd22568）

## R35. evidence-run.sh は、同じ名前の枝が先にあっても push が早送りで通ればその枝を消す（Minor）
- 成果物: tools/runtime-tests/evidence-run.sh
- 根拠: `tools/runtime-tests/evidence-run.sh:34-40`。R30 の直しで push が断られた場合は守るが、先にある枝の子孫の commit なら push は通り、終わりにその枝を消す。並走するセッション（例: `runtime-check/ch46-loss`）と名前が重なると、相手の枝を消す
- kind: technical
- 提案: push の前に `git ls-remote --exit-code origin "refs/heads/$branch"` で枝があるかを見て、あれば rc=2 で止める。自己試験に場面を足す
- 処置: fixed 10.1 —— push の前に `git ls-remote --exit-code origin refs/heads/<枝>` を見て、あれば（rc=0）「同じ名前の枝が先にある」、確かめられなければ（2 以外）その旨で rc=2 にし、push も削除もしない。自己試験に「先に枝があれば、push が早送りで通る場合でも push せず消さない」場面を足した（偽の git は push を通す）。判定の行を外すと自己試験が `NG: 先に枝があるときの rc が 1（2 のはず）` で落ちることを確かめた
- 判定: ADDRESSED（re-review 6 @30c1ca6e62ecc0f69c61e51ce103af86bbd22568）

## R36. xfail の「受ける落ち方」の欄に `|` が入ると job summary の表が崩れる（Minor）
- 成果物: tools/runtime-tests/xfail.sh
- 根拠: `tools/runtime-tests/xfail.sh:69`。今の印（`Input dispatching timed out`）では起きない
- kind: technical
- 提案: 欄に書く前に `|` を `\|` に置き換える
- 処置: fixed 3.3 —— `xfail.sh list` が試験の名前と受ける落ち方の欄の `|` を `\|` に置き換える。自己試験に `a|b` を受ける印の行が `| 縦棒の試験 | #322 | 揺れる | a\|b |` になる場面を足し、置き換えを外すと自己試験が落ちる（rc=1）ことを確かめた
- 判定: ADDRESSED（re-review 6 @30c1ca6e62ecc0f69c61e51ce103af86bbd22568）

## code-verify 手 7（訂正 4.3。HEAD ce2eac849）

`plan_fix.py pending` は 4.3 の 1 件。新しいコマンド `tools/runtime-tests/sandbox-upgrade-local.sh` は、守るべき振る舞いを壊すと落ちた。指摘なし。

- 壊したもの: サーバの `migrate` が、移行の後に既存の記録を 1 件消すようにした（`crates/server/src/lib.rs:581`。一時的）
- 結果: rc=1、`upgrade: 落ちた（更新する前後の記録）`。控え 8 行のうち消した 1 行だけが欠け、新しい行は 6 行入っていた。インストーラと版の判定（0.12.0 → 0.0.3）は通っており、記録の突き合わせの段で落ちた
- 戻した後の `git status --porcelain` と `git diff` は壊す前と同じ。詳しくは `correction-review.md`
- 確かめていないこと: 壊したのは 1 通りだけ（「更新の後の記録が入る」・原本の受け口・更新係の ACL の段は、本物の Sandbox では壊していない）。壊さない今の HEAD でこのコマンドが通ることは走らせ直しておらず、証跡（2026-12-22T04:17:01+00:00 の PASS）に拠る
