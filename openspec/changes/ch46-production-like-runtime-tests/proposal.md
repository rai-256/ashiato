# CH46 — 本番相当の実行時試験（まっさらな Windows・本物の量・異常終了と再起動）

> 先読み（`spec --draft`）で推奨の答え（全問 A）で書き、2026-12-19 の深掘り第 1 回の答えを写した。推奨と違ったのは Q13 だけ（B: 前の版を入れてから今の版に更新する経路も通す）。

## Why

本番で見つかった不具合 7 件（CH28・CH29・CH33・CH34・CH35・CH37・CH44）は、どれも差分を読むレビューと偽データの確認バッチを通っていた。
どれも、まっさらな Windows・実運用の量・異常終了の後、という実際の環境で初めて出る型だった（依頼の「なぜ」）。
この change は、その 3 つの環境を実際に作って製品を動かす試験を足し、同じ型が本番より前に落ちるようにする。
利用者から見た振る舞いは変えない（依頼の「利用者から見て」）。

## What Changes

**答えに依らないもの**
- 新しい capability `runtime-tests` を作り、3 種の実行時試験の約束を書く（どこで・いつ走り・何を確かめ・落ちたら誰に届くか）
- 過去の 7 件の当て先（依頼の「その種に当たるもの」から。design D2）:
  まっさらな Windows ← CH28・CH29・CH44 ／ 本物の量 ← CH34 ／ 異常終了と再起動 ← CH35・CH37
- 各試験について、直しを戻した版（戻せないものは同じ型を作り出した版）で落ち、今の版で通ることを一度示し、証跡を change に残す
- 製品のコード（`crates/*/src` の本体・`collector-android/app/src/main`・`web/src`・`migrations`）は変えない。足すのは試験・スクリプト・workflow・文書だけ
- 本番の写しから統計を取るのは、統計のスクリプトがレビューを通った後（下流の最後の Task）。それまでは公開済みの CH34 の実測から決めた仮の量で試験を通す

**Q に依るもの（本人の答え。Q13 のほかは推奨のまま。design の「答えに依る部分」）**
- 【Q11】入れる・止める試験は Windows Sandbox と CI の runner の中でだけ走り、本番のサービスが登録された PC で直に走らせると何もせずに断る。強制終了は試験が起こしたプロセスの番号にだけ向ける
- 【Q4・Q5】量は本番の DB の写しから取った統計で決める。写しは使い捨ての DB に戻して決まったスクリプトで集計し、AI は出力の数だけを見て、終わったら DB を消す。統計は repo の外に置き、repo には試験に使う丸めた量と統計の日付だけを書く
- 【Q6】流す量は、本番で起きた最大の途切れ（11 日）の溜まりの 2 倍
- 【Q7】6 時間・90 日・24 時間のように時間のかかる場面は、起こす前に状態の控え（積んだ時刻・年齢など）を古くして置く。PC の溜まりを流しきるのは送信の部品を直に回す形で行う
- 【Q1】CH33（携帯の未送信を期限で捨てる）は本物の量の試験に当てる（携帯のエミュレータ）
- 【Q2】まっさらな Windows の試験は、確認バッチの準備で、配る物を変えた PR が入った回だけ、その PR の CI が組んだ zip で走り、手で呼ぶ口も置く
- 【Q3】Sandbox を立てる部品は CH21 のものを使う（下流は CH21 を取り込めるまで待つ）
- 【Q12】異常終了は 3 つの場面（収集アプリを送信の最中に殺してすぐ／数分おいて起こす・サーバを取り込みの最中に殺して起こす・サーバが止まったまま収集アプリだけが動く）を通す
- 【Q13】まっさらな Windows では、新しく入れる経路に加えて、前の版（今の版の commit の祖先で組んだ番号の配布物のうち最も大きい番号）を入れてから今の版に更新する経路も、別の Sandbox で通す。更新する前の記録が欠けずに残り、更新の後の記録も届くことを見る（design D15）
- 【Q8】戻した版で落ちることは一度だけ示して証跡に残し、作り出した型は自己試験として常に確かめる
- 【Q9】試験が落ちたときも、走らなかったときも、受け皿（ラベル `依頼` の issue）に置く
- 【Q10】新しい不具合を見つけた試験は、受け皿の issue の番号を書いた xfail の印を付けて main に入れる

変えないもの: 製品のコード・送信の契約・画面・移行・配る zip の中身。既にある試験（`install-check.sh`・`soak-install.sh` の場面・`runtime_windows.rs`・smoke の縦串・携帯の計測試験）の判定は変えない。

## Capabilities

### New Capabilities

- `runtime-tests`: 本番に近い環境（まっさらな Windows・実運用の量・異常終了と再起動）で製品を実際に動かす試験の約束。どこで走らせ、本番をどう守り、
  過去の不具合を戻した版で落ちることをどう示し、落ちた・走らなかったときに本人へどう届くかを持つ

### Modified Capabilities

なし（`install-check-diagnostics`・`test-timing`・`test-hygiene`・`verify-environment` の約束は変えない。確認バッチの準備が新しい試験を呼ぶことは `runtime-tests` に書く）

capability の前倒しは無い（`docs/stories/INDEX.md` の表に、開発の道具の約束の行は無い。CH 由来の `test-hygiene`・`test-timing`・`install-check-diagnostics` と同じく change が作る）。

## Impact

- **触れるパス**: `tools/runtime-tests/**`（新しいスクリプト）・`tools/release/install-check.sh` と `tools/release/soak-install.sh`（入口の本番の守りの数行だけ）・
  `tools/verify-prep.sh`（まっさらな Windows の試験を呼ぶ数行）・`tools/workbox.json`（host_only に新しいスクリプト）・`.github/workflows/runtime-nightly.yml`（新しい workflow）・
  `.github/workflows/ci.yml` と `tools/android-emulator.sh`（携帯の量の計測試験を毎回の実行から外す `notClass` の 1 つと、`chain` の自己試験の 1 段）・
  `crates/collector-windows/examples/`（送信の部品を直に回す例。CH34 の `send_byte_limit_smoke` と同じ形）・`collector-android/app/src/androidTest/`（量の計測試験）・
  `docs/testing.md`・`docs/changes/CH46.md`・この change。`crates/collector-windows/examples/` は `lane.json` の予定に無い（通常の路なので昇格の判定は無い）
- **依存**: 足さない
- **本人の PC**: 確認バッチの準備の間に、配る物を変えた PR が入った回だけ Windows Sandbox の窓が数分出る。本番のサービス・置き場・収集アプリには触れない（Q11）
- **本番の記録**: 本番の DB の手動の写し（D:）を使い捨ての DB に戻して数を数える。中身は repo にも AI の出力にも出さない（Q4・Q5）
- **requires**: CH21（Sandbox の部品。Q3）と CH44（CH44 の直しが main に入らないと「今の版で通る」が示せない。design D3）
- **走っている change との重なり**: `ch21-trial-use-before-verify` は `tools/verify-prep.sh`・`tools/release/install-check.sh`・`tools/release/soak-install.sh` にも触れている（作業ブランチの差分。2026-12-18）。
  この change は CH21 の merge の後に下流を始めるので、CH21 の形の上に足す。
  `ch44-updater-no-state-read` は `tools/release/update-*.sh` に触れ、この change は `install-check.sh`・`soak-install.sh` の入口だけに触れる（別のファイル）
