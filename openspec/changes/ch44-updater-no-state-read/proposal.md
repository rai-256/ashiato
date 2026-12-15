# CH44 — インストーラが更新係に状態の置き場の update フォルダの読みを付けている違反を直す

> 先読み（`spec --draft`）。深掘り第 1 回の Q1・Q2 は答え待ちで、推奨の答え（Q1: 版を上げる更新と同じ版の走らせ直しの両方で消す／
> Q2: 判定の 1 行を CH43 と同じ字面で CH44 にも入れ、CH44 の CI で緑を見る。直す前の赤は CH43 の CI で出ている）で書いた。答えが推奨と違えば、design の「答えに依る部分」の表の部分だけを差し替える。

## Why

インストーラが、サーバの状態の置き場の下の更新の置き場（`C:\ProgramData\ashiato\update`）に、更新係のアカウント（`NT SERVICE\ashiato-updater`）の読み
（`(OI)(CI)(RX)`）を付けている（`crates/installer/src/commands.rs` の `update_directory_acl_command`。ST58 で入った）。
正典 distribution の「更新係のアカウントに、状態の置き場の読み書きを付けない」と Scenario「更新係のアカウントは状態の置き場を読めない」に反する。
更新係は外の配布元に問い合わせるプログラムなので、記録と秘密を持つ状態の置き場から切り離しておくのがこの Requirement の目的である。

CH43（CI の台本の pipefail と `grep -q` の競合の直し）で `tools/release/update-check-install.sh` の否定の判定が正しく働くようになり、
PR #522 の CI run 49616288008 の `install-windows` で見つかった。これまでは判定の競合で見逃して緑だった。本番の PC にも同じ項目が付いている（依頼の観測）。
本人は CH43 の深掘り Q5（2026-12-16）で「別の change で直し、CH43 は待つ」を選んだ。

調べた結果（`premises.md`）、更新係のプログラム（`crates/updater`・`crates/update-check`）は更新の置き場を一度も開かない。更新の置き場を読むのはインストーラとサーバだけで、
項目を付けた理由はどこにも記録が無い。正典に例外を足さず、項目を外す側で直す。

## What Changes

**答えに依らないもの**
- インストーラが更新の置き場に付ける権限から、更新係のアカウントを外す（正式版・開発版とも。design D1）
- 既に付いている更新係の項目を消す命令を足す。更新係のサービスが登録され、更新の置き場があるときだけかける（design D2（仮））。版を上げる更新の手順と初めてのインストールの手順で、権限を付けた直後にかける
- 単体の試験で、付ける命令に更新係の SID が無く、消す命令が更新の置き場だけを対象に更新係の SID だけを名指すことを固定する（今の試験は違反を「付くこと」として持っている）
- Windows の CI（`tools/release/update-apply-install.sh`）に、前の版の状態を作るために更新の置き場へ先に更新係の読みを付けてから更新・走らせ直しをし、
  状態の置き場とその下の全部で項目が消えたことを見る場面を 2 つ足す（design D3（仮））
- 直した版より前の版のインストーラで更新すると項目がまた付くことを、`docs/install.md` に 1 行書く

**Q1 に依るもの（推奨: 同じ版の走らせ直しでも消す）**
- 同じ版の走らせ直しの手順（消した後の入れ直しを含む）でも、同じ消す命令をかける。正典の Scenario「…同じ版の走らせ直しで消える」と CI の場面 1 つがこれに依る

**Q2 に依るもの（推奨: 判定の 1 行を CH43 と同じ字面で入れる）**
- `tools/release/update-check-install.sh` の「更新係のアカウントは状態の置き場を読めない」の判定の 1 行を、CH43 のブランチと同じ字面
  （`grep -Fi … >/dev/null`）に直す。ほかの行は触らない（design D4（仮））

変えないもの: サーバと DB のサービスのアカウントの読み・Administrators と SYSTEM の書き（更新の置き場）／更新係の置き場（`C:\ProgramData\ashiato-updater`）の権限／
状態の置き場のほかの権限／`repair` と `rollback` の手順／更新係のプログラム／サーバ。

## Capabilities

### New Capabilities

なし

### Modified Capabilities

- `distribution`: 「サーバの更新係は、DB にも状態の置き場にも触れない別のプログラム・別のサービスとして動く」に、更新と走らせ直しで既に付いた更新係の項目を消す 1 文と、
  更新の置き場が無い・更新係が未登録のときは消さずに続ける 1 文と、Scenario を 4 つ足す（MODIFIED 1。既存の Scenario 5 つは変えない）

capability の前倒しは無い（`docs/stories/INDEX.md` の表で、インストーラと配布は `distribution`）。

## Impact

- **触れるパス**: `crates/installer/src/commands.rs`・`crates/installer/src/main.rs`・`crates/installer/src/lib.rs`（単体の試験）・
  `tools/release/update-apply-install.sh`・`tools/release/update-check-install.sh`（判定の 1 行だけ）・`docs/install.md`・`docs/changes/CH44.md`・この change。
  `docs/install.md` は `lane.json` の予定に無い（通常の路なので昇格の判定は無い）
- **依存**: 足さない
- **本番の PC**: 次に配る版のインストーラで更新する（Q1 が推奨なら、同じ版の走らせ直しでも）と、更新の置き場から更新係の項目が消える。記録・設定・秘密は書き換えない
- **送信の契約・サーバ・画面・移行・収集アプリ**: 変えない
- **走っている change との重なり**: `ch43-fix-pipefail-grep-q-race` が `tools/release/update-check-install.sh` の同じ 1 行を同じ字面に直す（Q2 の A。後から入る方の merge でぶつからない）。
  CH43 は CH44 が main に入るのを待つ（本人の決定）。CH43 は `tools/release/update-apply-install.sh` も書き換える（`grep -q` の行）が、この change が足すのは場面の名前と前準備の分岐で、同じ行には触れない見込み。
  ぶつかれば後から入る方が merge gate の rebase で直す。
  `st64-unlabeled-guard-and-owner-migration` は `update-apply-install.sh`・`update-check-install.sh`（続けて入れる段の zip の選び方）と `docs/install.md`（署名ファイル）に触れ、
  `st31-offsite-encrypted-copy` は `docs/install.md`（拠点外の写し）に触れる。どちらもこの change が触る位置（場面の名前と前準備・更新係の判定の 1 行・更新の注意の 1 行）とは別（各 tasks.md で確かめた）。
  `ch21-trial-use-before-verify` はこの change の触るファイルに触れない
