# CH37 — 異常終了の後の PC の収集アプリの起動を断らない

> 先読み（`spec --draft`）。深掘り第 1 回の Q1・Q2 は答え待ちで、推奨の答え（Q1: 窓を出さずに裏で動く／Q2: 10 分ごとに起動を試みる）で書いた。
> 答えが推奨と違えば、Q1 に依る部分と Q2 に依る部分だけを差し替える。どの Requirement・Scenario・D・Task が依るかは design の「答えに依る部分」の表にあり、
> tasks では【Q1】【Q2】の印を付けた（置く段の読みの扱い・`stop` の「わざと止めた」印など、ほかの Requirement の中の 1 文も含む。review/spec.md R9）。引数 `--collect` は答えに依らずに使う。

## Why

2026-11-20T03:05Z に PC の収集アプリが止まった印を書かずに終わった。その 25 秒後と 90 秒後に本人が起動したが、どちらも二重起動の検査で黙って終わり、
12-01 にログオンし直すまで 11 日間、前景の窓・入力・アドレスバーの記録が作られなかった（調査: `/home/yosis/research/ops/incident-2026-11-23.md`。【確認】の事実は調べ直していない）。

原因は 3 つ重なっている:

1. 二重起動の検査が、止まっていた期間の印 `last-seen.txt` の時刻（150 秒以内なら断る）で決めている。前のプロセスが死んでいても 150 秒は断られる（`crates/collector-windows/src/main.rs:144-156`。premises P1）。
   正しく止めた直後も同じで（P2）、更新の入れ替え（ST58）で起こす新しい版と戻しの前の版も必ず断られる（P3）
2. 断るときに何も表示しない（ログに `already_running` の 1 行だけ）
3. 収集アプリはコンソールの窓として動き、窓を閉じると数秒で終わる（P5。今回の終わり方は推測）。落ちた後に自分で戻る道が無く、次のログオンまで止まったまま

止まっていた間の記録は後から作れない（NFR-12「他のすべてのソースは手作業を要さない」）。

## What Changes

**答えに依らないもの**
- 二重起動の検査を、置き場の中のファイル `collector.lock` の排他のロック（std の `File::try_lock`）で決める。プロセスが終われば OS がロックを外すので、死んだプロセスで断らない（C1・D1（仮））
- ロックが取れないときは生存印 `update-alive.json` が進むかを数秒見て、動いていれば断り、応答していなければ持ち主が終わるのを待つ。待っても取れなければ起こさずに知らせる（C2・D2（仮））。
  ロックを持たない前の版が動いているときも断る（D9（仮））
- 手で起動して断ったとき・起動できなかったときは通知を 1 回出す。自動起動のスクリプト（引数 `--autostart` を足す）と定期起動（`--scheduled`）からは黙ってログに残す（C3・D3（仮））
- わざと止める命令 `ashiato-collector-windows.exe stop` を足す。正しく止めた印を残し、止めた期間を落ちた期間と分けて記録する（C7・D7（仮））
- 更新の入れ替えと戻し（ST58）で起こす版が断られる道を閉じ、更新の窓の「動いているか」もロックで決める（C6・D6（仮））
- 置く段（`tools/release/soak-install.sh`）の「止めてから 150 秒より長く空けて起こし直す」を「止めた直後に起こし直しても動き続ける」に改める（C5・D5（仮））
- 止まっていた期間の印 `last-seen.txt` と、止まっていた期間の記録は変えない（C4・D4（仮））

**Q1 に依るもの（推奨: 窓を出さずに裏で動く）**
- 起動すると、同じ実行ファイルを窓を持たないプロセス（引数 `--collect`）として起こし、収集はそちらで行う。起動した窓は結果を 1 行出して閉じる（設定が要るときはその窓で設定を受け取る）。
  実行ファイルはコンソールのまま（`setup`・`update` の窓は今どおり）（D8（仮））

**Q2 に依るもの（推奨: 10 分ごとに起動を試みる）**
- 収集を始めるたびに、タスク スケジューラに今の利用者の権限で 10 分ごとの定期起動のタスクを登録し直す。`stop` で止めた後は、次に手で起動するか自動起動のスクリプトから起動するまで定期起動しない（D10〜D13（仮））

## Capabilities

### New Capabilities

なし

### Modified Capabilities

- `desktop-collection`: 二重起動の検査・断るときの知らせ・止める命令・窓を持たない収集・定期起動を足す（ADDED 5）。設定の窓の Requirement（窓で待つのは起動した側）と、資格情報と自動起動の台本の Requirement（起動の行に `--autostart`）を改める（MODIFIED 2）
- `distribution`: 更新の入れ替えと戻しで断られないことを足す（ADDED 1）。置く段の Requirement を、止めた直後の起こし直しを確かめる形に置き換える（REMOVED 1・ADDED 1）

capability の前倒しは無い（`docs/stories/INDEX.md` の表で、PC の収集アプリの振る舞いは `desktop-collection`、配布と更新・置く段は `distribution`）。

## Impact

- **触れるパス**: `crates/collector-windows/src/`（`main.rs`・`marker.rs`・`autostart.rs`・`update_apply.rs`・`toast.rs`・`toast_names.rs`・新しい `launch.rs`（起動の判定とロック）・`schedule.rs`（定期起動のタスク）・`stop.rs`（止める命令））・
  `crates/collector-windows/tests/runtime_windows.rs`・`crates/collector-windows/tests/ch37_*.rs`（Linux の試験）・`crates/collector-windows/README.md`・
  `tools/release/soak-install.sh`・`tools/release/check-artifacts.sh`（試験の差し込みの名前）・`tools/check-no-time-server.sh`（`schtasks` を起こす形を 1 つ許す）・`.github/workflows/ci.yml`（実行時試験の本数の下限）・
  `docs/changes/CH37.md`・この change。
  `lane.json` の予定に無いもの: `tools/check-no-time-server.sh`・`.github/workflows/ci.yml`・`crates/collector-windows/README.md`（どれも通常の路なので昇格の判定は無い）。`crates/installer/**` には触れない（インストーラは収集アプリを置かない。review/deep.md R10）
- **依存**: 足さない（`File::try_lock` は std。Rust 1.89 以上。CI と手元の toolchain は stable）。`unsafe` は書かない
- **送信の契約・サーバ・画面・移行**: 変えない
- **外へ出るもの**: 増えない。定期起動のタスクは本人の PC の中だけ
- **本人の PC に残るもの**: タスク スケジューラのタスク `ashiato-collector`（開発版は `ashiato-collector-dev`）。実行ファイルを消してもタスクは残り、10 分ごとに起動に失敗する（design Risks）
- **走っている change との重なり**: `ch21-trial-use-before-verify`（`tools/tsukau/` の Sandbox で PC の収集アプリの zip を置く。Sandbox の中で定期起動のタスクが登録されるが、Sandbox は使い捨て）・
  `ch32-keep-main-ci-runs`（archive の途中。`.github/workflows/ci.yml` を触るが、この change が触る `collector-windows-runtime` の本数の下限とは別の位置。ch21 の `ci.yml` の位置とも別）・
  `ch29-create-default-dirs`（サーバの `service.rs` だけ）・`st45-satellite-read-gate`（サーバと衛星の契約）は、この change の触るファイルに触れない（各 proposal の Impact で確かめた）。
  依頼が挙げる「CH 案 2」（記録が届かないことを本人に知らせる）はこの木の `docs/changes/`・`openspec/changes/` に無く、requires にしない
