# CH44 design — インストーラが更新係に状態の置き場の update フォルダの読みを付けている違反を直す

## Context

- 更新の置き場（`<状態の置き場>\update`。正式版は `C:\ProgramData\ashiato\update`、開発版は `C:\ProgramData\ashiato-dev\update`）の権限は
  `commands::update_directory_acl_command` の 1 つの `icacls <置き場> /inheritance:r /grant:r …` で付けている（`commands.rs:1312-1332`）。
  Administrators と SYSTEM に `(OI)(CI)M`、サーバと DB のサービスのアカウントに `(OI)(CI)RX`、更新係が登録済みなら更新係にも `(OI)(CI)RX`
- この命令を呼ぶのは 2 か所: 初めてのインストール（`main.rs:2798-2802`。`if fresh` の中）と、更新（`update_install_attempt`。`main.rs:1793-1796`）。
  同じ版の走らせ直し（`VersionAction::Rerun`）と消した後の入れ直しは `if !fresh` の分岐（`main.rs:2908-2947`）を通り、更新の置き場の権限に触れない
- `/grant:r` は名指した主体の明示の項目を置き換えるだけで、名指さない主体の明示の項目は残す（premises の 3 行目）。一覧から更新係を抜くだけでは、既に入っている PC の項目は消えない
- 登録されていないサービスの SID は、`*S-1-5-80-…` の形で渡しても icacls が名前を引けず 1332 で落ちる（ST58 の `ba0970130`。そのため更新係の項目は登録済みのときだけ付けていた）
- 更新係のプログラム（`crates/updater`・`crates/update-check`）は更新係の置き場（`C:\ProgramData\ashiato-updater`）だけを開き、更新の置き場を開かない（premises の 1 行目）
- 単体の試験 `st58_update_directory_acl_names_updater_only_when_registered`（`lib.rs:616-631`）は、更新係の項目が「付くこと」を固めている
- Windows の CI の更新の試験（`tools/release/update-apply-install.sh`）は、場面ごとに前の版を入れてから新しい版（か同じ版）のインストーラを走らせる。
  前の版の zip は同じコミットから版の数字だけ替えて組む（`ci.yml:695-704`）ので、直した後の CI では前の版も項目を付けない
- `tools/release/update-check-install.sh:249` の否定の判定は、main では pipefail と `grep -q` の競合で違反を見逃す。CH43 のブランチは同じ行を `grep -Fi … >/dev/null` に直している
- 深掘り第 1 回の Q1・Q2 は答え待ち。この design は推奨（Q1: 更新と同じ版の走らせ直しの両方で消す／Q2: 判定の 1 行を CH43 と同じ字面で入れる）で書いた

## Goals / Non-Goals

- Goals: インストーラが更新係の項目を付けない／既に入っている PC（本番の 1 台を含む）の項目を、次のインストーラの実行で消す／
  直ったことを CH44 の PR の Windows の CI で、判定が当てになる形で確かめる
- Non-Goals:
  - 更新の置き場の権限と、状態の置き場の正典（本人が読める・2 つのサービスのアカウントのほかに書きが無い）とのずれ（Administrators と SYSTEM の書き・本人の読みが無いこと）。
    範囲の外に置く（review/deep.md R5。深掘りの note で本人に見せた）。状態の置き場の判定（`tools/release/install-check.sh`）を更新の置き場まで広げない
  - 正典に例外を足すこと（更新係は更新の置き場を要らないので、例外の理由が無い）
  - CH43 のほかの行（`update-check-install.sh` の 249 行のほかの直し・自己試験）
  - `repair` と `rollback` が更新の置き場の権限に触れるようにすること
  - 直す前の版のインストーラが項目を付け直すのを防ぐこと（古いコードは変えられない。D6（仮））

## 答えに依る部分

| 答え | 依る Requirement・Scenario | 依る D | 依る Task |
|---|---|---|---|
| Q1（推奨: 同じ版の走らせ直しでも消す） | distribution の Requirement の WHEN の「か同じ版の走らせ直し」・IF の「走らせ直しで登録し直した回は登録の後に消す」・★ CH44 の行の「と同じ版の走らせ直し」と Scenario「前の版が付けた更新係の読みは、同じ版の走らせ直しで消える」 | D2（仮）の走らせ直しの呼び出し | 1.2 の走らせ直しの呼び出し・3.1 の走らせ直しの場面 |
| Q2（推奨: 判定の 1 行を CH43 と同じ字面で入れる） | なし（正典の Scenario「更新係のアカウントは状態の置き場を読めない」の文は変えない。判定が当てになるかだけ） | D4 | 2.1 |

Q1 が B（更新だけで消す）なら、Requirement の WHEN を「更新を行い」に、★ CH44 の行を「更新で消す」に直し、走らせ直しの Scenario と Task 1.2 の走らせ直しの呼び出し・3.1 の走らせ直しの場面を外す。
このとき、更新係を手で消して走らせ直しで足し直した PC では、次に版を上げるまで項目が効く（review/spec.md R10）ので、走らせ直しで更新係を新しく登録した回だけは消す命令をかける。
Q2 が B（CH43 の CI の回し直しで確かめる）なら Task 2 を外し、D4 を「CH43 の CI で確かめる」に替える。

## Decisions

### D1. 更新の置き場に付ける権限から、更新係を外す

`update_directory_acl_command` の一覧から更新係の項目を消し、引数 `updater_registered` を外す（使う所が無くなる）。正式版と開発版は `Layout` で分かれるので、同じ直しが両方に当たる。
単体の試験 `st58_update_directory_acl_names_updater_only_when_registered` は、更新係の SID が「無い」ことを正式版と開発版で見る試験に置き換える（名前も替える。下の Task 1.1）。
出所: 正典の「更新係のアカウントに、状態の置き場の読み書きを付けない」と premises の 1・2 行目（更新係は更新の置き場を開かず、付けた理由の記録も無い）。

### D2（仮）. 既に付いた更新係の項目は、更新の置き場だけに `/remove:g` をかけて消す。更新係が登録され、更新の置き場があるときだけかける

新しい関数 `commands::updater_cleanup_commands(layout, update_dir_is_real, updater_registered)` は、2 つとも真のときだけ `icacls <状態の置き場>\update /remove:g *<更新係の SID> /L` の 1 本（`/T` を付けない）を返し、それ以外は空を返す（条件を引数で受けるので単体で試せる）。
`main.rs` の `remove_updater_from_update_directory(layout, trace)` が、更新の置き場が本物のフォルダか（`ensure_real_directory` と同じ見方）と `service_exists(layout.updater_service)` を読んでこの命令を走らせる。次の 3 か所で呼ぶ:

1. 初めてのインストール: `update_directory_acl_command` の直後（設定が無いだけで、前のインストールの更新の置き場が残っていた PC を拾う）
2. 更新（`update_install_attempt`）: `update_directory_acl_command` の直後
3. 同じ版の走らせ直しと消した後の入れ直し（【Q1】）: `if !fresh` の分岐の、更新係の登録と権限の後

命令が落ちたら、ほかの権限の命令と同じくインストーラはその場で止まる（`run(..)?`）。

- 更新係が登録されていなければかけない: 未登録のサービスの SID は 1332 で落ちる（Context）。登録されていない間は、その SID で動くプロセスが無いので項目は効かない。
  更新係を登録し直すのは初めてのインストールと走らせ直しだけ（`main.rs:2781,2923`。更新の手順は登録しない）で、3. は登録の後に置くので、手で消した更新係を走らせ直しで足し直した回（`docs/install.md:40-46`）も、
  更新係の無い前のインストールに走らせ直しで更新係を足した回（正典「更新係の無い前のインストールの上で走らせ直す…」）も、項目が効き始める前に消える（review/spec.md R10）。
  未登録の SID の項目は icacls が名前でなく SID の文字列で出すので、名前の判定（`grep -Fi 'NT SERVICE\ashiato-updater'`）は拾わない。これは登録し直した後に消すことで補う
- 更新の置き場が無ければかけない: ST58 より前の版の状態の上で入れ直すと、更新の置き場が無いまま走らせ直しの分岐に入る（review/deep.md R1）。作らない（作るのは今どおり初回と更新だけ）
- `/T` を付けない: 置き場の項目を消すと、受け継いでいた下のファイルの項目は OS が付け直しで消す見込み（premises の 4 行目。確かさ 1）。下のファイルにだけ明示で付いた項目は、どの版のコードも付けていない
- **反転条件**: CI の場面（Task 3.1）で `icacls … /T` に下のファイルの更新係の項目が残る → `/T` を付ける。項目が無い置き場で `/remove:g` が 0 以外で終わる → その終わり方を許す形に替える。
  更新係が未登録のまま項目が残った PC が見つかる → 名前を引かない消し方（PowerShell の `Get-Acl`/`Set-Acl` で SID の文字列を比べる）に替える

### D3（仮）. 既に入っている PC が直ることは、CI の更新の試験で、前の版の状態を試験の側で作って確かめる

`tools/release/update-apply-install.sh` に場面を 2 つ足す: 「前の版が付けた更新係の読みは、版を上げる更新で消える」（0.0.2 → 0.0.3）と、【Q1】「…同じ版の走らせ直しで消える」（0.0.2 → 0.0.2）。
どちらも、前の版を入れた後・2 回目のインストーラの前に、`icacls C:\ProgramData\ashiato\update /grant "NT SERVICE\ashiato-updater:(OI)(CI)(RX)" /L` で項目を付け、
付いたこと（`icacls … /T` に更新係の行がある）を確かめてから走らせる（付かなければ場面は落ちる。空振りの緑にしない）。走らせた後は、
`icacls C:\ProgramData\ashiato /T` の出力に `NT SERVICE\ashiato-updater` の行が無いこと（`grep -Fi … >/dev/null` の否定の形）と、`assert_update_acl` が通ることを見る。
前の版の zip を本当に直す前のコードから組む案は取らない（CI で古いコミットを組むのは重く、組み方が CI の外の状態に依る）。
- **反転条件**: `install-windows` の時間の上限（125 分）を超える → 2 つの場面を、既存の「新しい版のインストーラで走らせると…」と「同じ版で走らせ直すと…」の場面の前準備と判定に畳む

### D4. 直す前の赤は CH43 の CI の run で見る。CH44 の PR では緑を見る（【Q2】）

出所: 本人の Q2 の答え A（`deep-answers-1.txt`「判定の 1 行を CH43 と同じ字面で CH44 にも入れ、CH44 の CI で緑を見る（直す前の赤は CH43 の CI で出ている）」、2026-12-16）。
はじめは仮の決定として台帳に載せたが、別の席の確かめ（`provisional-review.md` の D4）が「D3（仮）の前準備に乗るのに `rests_on` が空」で否とした。
中身は本人の答えそのもので仮ではないので、台帳から外して本人の決定として確定した（2026-12-16）。この決定は D3（仮）に乗らない —— 直す前の赤の出所は CH43 の run だけで、
D3（仮）の前準備で判定の形が項目を拾うことは、D3 が残る間の補いの確かめにとどまる（D3 が確認バッチで変わっても D4 は変わらない）。

判定の 1 行（`update-check-install.sh:249`）を CH43 のブランチと同じ字面（`! windows_icacls 'C:\ProgramData\ashiato' /T | grep -Fi 'NT SERVICE\ashiato-updater' >/dev/null || die …`）に直し、
ほかの行は触らない。これで CH44 の PR の `install-windows` の緑は、判定が競合で見逃したのではない緑になる。
直す前の赤は、同じ字面の判定が main のインストーラで赤になった CH43 の PR #522 の run 49616288008（`update-check-install.sh` の段が「状態の ACL に更新係がある」で落ちた）を出所にする。
CH44 の CI の中では、D3（仮）の前準備（項目を付けた直後に、同じ判定の形が `icacls … /T` から項目を拾う）が、判定が空振りしていないことの補いの確かめになる（D4 の根拠ではない）。
深掘りの Q2 の A は、spec の段の前は「CH44 の CI で赤から緑を見る」を挙げていたが、グラフの下流は Task ごとに push せず、PR の CI は後の push で前の run を取り消す（`ci.yml:7-9`）ので、
「判定の 1 行だけのコミット」の `install-windows` を走りきらせる手順が下流に無い（review/deep.md R3）。本人に聞く前に、A の文をこの形に直した（review/spec.md R1）。
- **反転条件**: 本人が CH44 の PR の中での赤を求める → publish の後に、判定の 1 行だけを main に重ねた使い捨てのブランチで PR の CI を 1 回走らせる手順を Task に足す

### D5. 開発版は同じ直しで足り、CI の判定は正式版だけ

開発版のインストーラは `Layout::dev()` で同じ命令を組む（`layout.rs:33-45`）。単体の試験で開発版の命令も見る（Task 1.1）。CI の Windows の判定（`update-check-install.sh`・`update-apply-install.sh`）は今どおり正式版の置き場だけを見る。

### D6（仮）. 直す前の版のインストーラで更新し直すと項目はまた付く。防がず、`docs/install.md` に書く

同じ系統で版が違えば古い版でも更新の手順に入る（`update_plan.rs:13-25`）ので、直す前の版のインストーラは項目を付け直す。古いコードは変えられない。
`docs/install.md` の更新の節に「CH44 を含む版より前の版のインストーラで入れ直すと、更新係の読みがまた付く。次にこの版以降で入れ直せば消える」を 1 行書く。
`rollback` と `repair` は更新の置き場の権限に触れない（`main.rs:2002-`）ので、消した項目を戻さない。
- **反転条件**: 本番で古い版へ戻す運用が出る → 戻した後の走らせ直しを手順に入れる

## Risks / Trade-offs

- 走らせ直しの手順に権限の命令が 1 つ増え、この命令が落ちると走らせ直し全体が止まる（Q1 の A の代償）。かける条件（D2（仮））で、落ちると分かっている場合（未登録・置き場なし）を外した
- 下のファイルの項目が付け直しで消えるかは CI で初めて分かる（D2（仮）の反転条件）
- CH43 と同じ 1 行を 2 つの change が触る。字面が同じなので、後から入る方の merge でぶつからない

## Migration Plan

本番の PC は、この change を含む版のインストーラで更新する（Q1 が推奨なら、同じ版の走らせ直しでも）と直る。記録・設定・秘密は書き換えない。戻すときは古い版のインストーラで更新し直す（項目がまた付く。D6（仮））。
