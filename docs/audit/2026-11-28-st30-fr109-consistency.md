# 整合の確認 — FR-109 を ST30 の深掘り第 1 回 Q8 の答え（推奨と違う: 別のドライブ・外付けを選べる）で改訂した（2026-11-28）

- 基準: `b8ac088ccf5928f89cddd81e256e35c4e9643164`..`ef5b0087c36cfbd19d2bc4071cd2e29a17149f7c`

## 機械の入力（写し）

`python3 scripts/req_impact.py . --base b8ac088ccf5928f89cddd81e256e35c4e9643164`（改訂した要件 1 件・扉 0 項）:

- FR-109（改訂）: `docs/handoff/ST55.md:5,10,12,15`・`docs/stories/INDEX.md:79,534,544`・`docs/stories/stories.json:1328,1424`・
  `openspec/changes/st30-daily-weekly-backup/`（`base/distribution.md:12`・`deep-questions.json:299,315`・`deep.md:52,76`・`design.md:120,202`・`premises.md:18`・`proposal.md:23,31`・`review/deep.md:10,57,59,61,62,111`・`review/spec.md:178`・`specs/data-durability/spec.md:450`・`specs/distribution/spec.md:14,86`）・
  `openspec/changes/st59-change-password-from-web/`（`deep-questions.json:58`・`proposal.md:5`・`review/deep.md:9`）・
  `openspec/specs/data-durability/spec.md:36`・`openspec/specs/device-collection/spec.md:1877`・`openspec/specs/distribution/spec.md:1459,1528,1614,1665,1697,1896,1977,2013,2015,2048`

`python3 scripts/check_chain.py .`（chain: FAIL 1 件 / 未回収 0 件 / warn 0 件）:

- [FAIL] 整合の確認: 整合の確認の後に要件が変わった（この監査を名指ししない改訂）: FR-109（この監査がそれに当たる）
- 検査 10（判断の日より新しい訂正）は何も出していない。FR-109 を satisfies に持つのは ST55 だけで、ST55 は change を持つ（archive 済み）ので検査の外（`scripts/check_chain.py:217` の `has_change`）。下の C4 はその穴に当たる

`req_impact.py` は FR-109 を名指ししない箇所（正典 distribution の `:1446`・`:1607`・`:2046` の「状態のすべてを `C:\ProgramData\ashiato` に」、`docs/install.md`、`docs/handoff/ST30.md`、ST30 の satisfies）を出さない。下の C1〜C3・C5・C6 はそこから拾った。

走っている change（`openspec/changes/` の archive 以外）は `ch21-trial-use-before-verify`・`ch26-nightly-vulns-cleanup`・`st30-daily-weekly-backup`・`st59-change-password-from-web`・`st61-auto-version-bump`。
この監査の改訂を受けるのは `st30-daily-weekly-backup` だけで、その中の食い違いは末尾の「走っている change が受けるもの（印だけ）」に置き、差し戻しを書かない。
本人の答え（`deep-answers-1.txt`）は記録済みで、合意（`agreement.json`）は推奨で書いた仕様に対するもの。Q8 を仕様へ写すのはグラフの次の段（`spec --answers Q8`）で、答えは `deep.md` Q8 と FR-109 の ★ に残っている（失われるもの: なし）。

## 1. 改訂後の要件と、ほかの文書

## C1. FR-109 の本文（SHALL の文）が改訂前のまま「状態のすべて（拠点内のバックアップを含む）を ProgramData の下に置く」と言い、★ 2026-11-28 とぶつかる
- 重大度: 中
- 文書: docs/requirements.md:1024
- 要件: FR-109
- 根拠: requirements.md:1024「**FR-109**: THE SYSTEM SHALL S-01 が持ち続ける状態のすべて（D-01・D-02・移行の前の退避・**拠点内のバックアップ**・書き出し・DB の合言葉・設定）を、… PC 全体の置き場（Windows では `ProgramData` の下）に置く。」。同じ項の :1033「★ 2026-11-28 訂正。… **拠点内のバックアップだけは、既定の PC 全体の置き場のほか、本人が別のドライブ・外付けを置き場に選べる。**」。同じ項の ★ 2026-11-03 訂正（:1025-1027）は本文を書き換え、「旧い本文（2026-10-25）: …」を ★ に残す形で、ほかの FR も同じ形（訂正で本文を書き換え旧い本文を ★ に置く）。2026-11-28 の訂正だけは本文を書き換えていない。`make_story.py` が Story の md に写すのも本文と ★ の両方で、本文だけを読むと C: に固定のまま
- 直すところ: requirements（本文を「… 拠点内のバックアップは既定の置き場か本人が選んだ置き場に、それ以外は PC 全体の置き場に置く」の形にし、改訂前の本文を ★ 2026-11-28 に「旧い本文」として残す）
- 機械: 安く捕まえられる（★ の行が「訂正」で、その直前の本文の行が base と同じなら warn を出す。`req_impact.py` が ID の差分を取っているので、本文の行の差分の有無を足すだけ）
- 行き先: requirements（FR-109 の本文の SHALL に「ただし拠点内のバックアップは…別のドライブ・外付けに置く」を足し、★ でこの監査を名指しした）

## C2. 正典 distribution の「状態の置き場」の Requirement が、バックアップを含む状態のすべてを `C:\ProgramData\ashiato` の下に固定し、ST30 の change はそれを MODIFIED にしていない
- 重大度: 中
- 文書: openspec/specs/distribution/spec.md:1607
- 要件: FR-109
- 根拠: distribution/spec.md:1607「THE SYSTEM SHALL サーバが持ち続ける状態のすべて（DB・写真の原本・移行の前の退避・**バックアップ**・書き出し・書庫の写し・ログ・設定と秘密）を状態の置き場（`C:\ProgramData\ashiato`）の下に置く。」（導出元: FR-109 —— :1614）。同じく :1446「状態をすべて状態の置き場（`C:\ProgramData\ashiato`）に置く」・:2046「状態の置き場を `C:\ProgramData\ashiato` に固定し、インストールのときに別の場所を選ばせない」。改訂後の FR-109（requirements.md:1033）は拠点内のバックアップだけ別のドライブ・外付けを許す。ST30 の change の `specs/distribution/spec.md` は ADDED 1 本と MODIFIED 4 本（:3・:77・:116・:165・:214 の見出し）で、正典の :1605・:1443（:1446 を持つ）・:2042 の Requirement は MODIFIED に無い。`spec --answers Q8` が change の中の D19・`specs/data-durability/spec.md:446` だけを直すと、archive の後も正典のこの 3 か所が改訂前の FR-109 のまま残る
- 直すところ: その文書（ST30 の change の `spec --answers Q8` で、distribution の :1605・:1443・:2042 の Requirement を MODIFIED に加え、「バックアップ」を既定の置き場か本人が選んだ置き場に、と書き分ける）
- 機械: できない（正典の Requirement が導出元に持つ FR の本文が変わったことを、change の MODIFIED の有無と結ぶ検査は無い）。安く捕まえられる: `req_impact.py` が出した正典の `path:line` のうち、走っている change の MODIFIED / REMOVED の見出しに無い Requirement を warn で出す
- 行き先: leave: 次の spec --answers Q8 が distribution の状態の置き場の Requirement を MODIFIED で写す（deep.md の「当初案を覆したもの」に名指しした）

## C3. 正典の「消す」の Scenario と `docs/install.md` の「消す」が、状態の置き場の外に置いた拠点内のバックアップを示さず、手で消す手順も届かない。ST30 の paths に `docs/install.md` が無い
- 重大度: 中
- 文書: docs/install.md:63
- 要件: FR-109, FR-70
- 根拠: install.md:63「通常の削除は管理者の端末で `ashiato-setup.exe uninstall` を実行します。記録を消す前に `C:\ProgramData\ashiato\backups` の退避を確認してください。記録を手で消す場合は、管理者として所有権を取り…」・:66-67 の `takeown /r /f "C:\ProgramData\ashiato"`・`icacls "C:\ProgramData\ashiato" …`。正典 distribution/spec.md:2030「出力に**状態の置き場と更新係の置き場の場所**と手で消す手順の場所がある」・:2015「状態の置き場は本人も書けない（FR-109）ので、消すには管理者として所有権を取ってから消す」。改訂後の FR-109（:1034）は選んだ置き場にも同じ権限（本人は書けない）を付けるので、外付けの組も消すには所有権を取る要があるが、消す口の出力にも手順書にもその場所が出ない。ST30 の `paths`（stories.json:730-744）は `crates/installer/**`・`docs/backup-restore.md` を持ち、`docs/install.md` を持たない
- 直すところ: その文書（ST30 の change の `spec --answers Q8` で distribution の :2027 の Scenario を MODIFIED にし、選んだ置き場の場所も示す。ST30 の paths に `docs/install.md` を足し、「消す」に選んだ置き場の手順を書く）
- 機械: できない
- 行き先: leave: 次の spec --answers Q8 が消す口の Scenario と docs/install.md の手順を写す（paths に docs/install.md を足す。deep.md に名指しした）

## C4. ST30 は FR-109 の改訂の中身（置き場を選べる）を作るのに、satisfies に FR-109 が無い。FR-109 を持つ ST55 は凍結のまま完了の判定が「バックアップもすべて PC 全体の置き場」と言う
- 重大度: 中
- 文書: docs/stories/stories.json:711
- 要件: FR-109
- 根拠: stories.json:711-716 の ST30「"satisfies": ["FR-66", "FR-67", "FR-70", "NFR-5"]」。FR-109 の ★ 2026-11-28（requirements.md:1035）「外付けを外したまま・挿していないときの振る舞いは **ST30 の spec が決める**」、design.md:120「置き場の設定（`server.json` の鍵）と権限を整える Task を足し、FR-109 を直す」。stories.json:1347 の ST55 の完了の判定「DB・写真の原本・退避・**バックアップ**・書き出し・合言葉・設定が**すべて PC 全体の置き場**にあり」・`"judged": "2026-11-03"`。`check_chain.py` の検査 10 は ST55 を change のある Story として見ない（:217）ので、ST55 の判断の日が FR-109 の訂正より古いことも、新しい義務を誰が持つかも出ない
- 直すところ: requirements でなく stories（ST30 の satisfies に FR-109 を足して make_story.py で ST30.md を貼り直す）。ST55 は凍結した Story への申し送り か leave（archive 済み。ST55 の時点では C: 固定が正しく、選べる置き場は ST30 が足す）
- 機械: 安く捕まえられる（★ の本文が「<ST の番号> の spec が決める」と Story を名指しするのに、その Story の satisfies にその FR が無ければ warn。または検査 10 を change のある Story にも warn で広げる —— 2026-11-23 の C2 と同じ穴）
- 行き先: stories（ST30 の satisfies に FR-109 を足し、judged を 2026-11-28 にした。凍結した ST55 の完了の判定は当時の判断として残す）

## C5. Q8 の答えの理由（C: のドライブの故障で DB と拠点内の写しを一緒に失わない）は、C: を失った後に外付けの組から戻す道を前提にするが、その道を受ける Story も申し送りも無い
- 重大度: 中
- 文書: docs/requirements.md:1034
- 要件: FR-109, FR-71, NFR-10
- 根拠: requirements.md:1034「DB と同じドライブだと、ドライブの故障で DB と拠点内の写しを一緒に失う（拠点外の写し FR-68 ができるまで守るものが無い）」。ST32 の完了の判定（stories.json の ST32）「促しに従って、**拠点外の写し**から別の場所に復元できる」—— 拠点内の組から戻す道は持たない。ST30 の design.md:124（D20）「`settings\server.json` は**消えずに残る**ので、…そのときは `server.json` を退けてからインストーラの `repair` を走らせ」—— 戻す手順は C: が残る前提で書かれている。D19（design.md:120）は置き場の鍵を `server.json`（C: の `settings\`）に置くとし、Q9 の答えは設定を写さない。C: を失うと、選んだ置き場の場所を記した設定も一緒に失い、入れ直した Windows ではインストールした本人の SID も変わる（選んだ置き場の ACL の読みは前の本人の SID に付く —— requirements.md:1034「インストールした本人だけが読める」）。`docs/handoff/` に ST32 の申し送りのファイルは無い（`ls docs/handoff/`）
- 直すところ: 凍結した Story への申し送り でなく、ST32 への申し送り（`docs/handoff/ST32.md` を作る: C: を失った後に、入れ直したインストールで外付けの組を見つけて戻す手順と、前の本人の SID の ACL の扱い）か、ST30 の spec（`docs/backup-restore.md` に C: を失ったときの戻し方を書く）
- 機械: できない
- 行き先: handoff ST32（docs/handoff/ST32.md に C: を失った後の戻し方を申し送った）

## C6. 「選んだ置き場も同じ権限に揃える」は、外付けでよく使われる FAT / exFAT では付けられず、外付けを別の PC に挿すと効かない
- 重大度: 中
- 文書: docs/requirements.md:1034
- 要件: FR-109, NFR-15
- 根拠: requirements.md:1034「選んだ置き場も同じ権限（S-01 と D-01 のサービスのアカウントだけが書け、それとインストールした本人だけが読める）に揃える」。今の権限の付け方は `icacls` の ACL（`crates/installer/src/commands.rs:457-462` の `acl_targets`、:611 の `/setowner`）で、NTFS の ACL に依る。FAT32 / exFAT のボリュームは ACL を持たない（Windows の既知の振る舞い。この repo では試していない）ので、その外付けを選ぶと要件の守りが付かない。NTFS の外付けでも、別の PC に挿せばその PC の管理者が所有権を取って読める（正典 distribution/spec.md:1616「管理者は所有権を取れば読める（ほかの管理者からは守れない）」と同じ形だが、外付けは持ち運べるので「ほかの PC の管理者」に広がる）。拠点内の組は暗号化しない（FR-69 の暗号化は ST31 の拠点外の写しの側 —— ST31 の satisfies）。あわせて ST30 の design D14（design.md:94）のハードリンクも FAT / exFAT では作れず「写す」に倒れ、毎週の完全が原本を全部写す（premises.md:17 の P6 は「Windows の NTFS は同じボリュームの中でハードリンクを作れる」）
- 直すところ: requirements（FR-109 の ★ に「選べる置き場は ACL を付けられるもの（NTFS）に限る。付けられなければ選ばせない」の形を足す）か、ST30 の spec（`spec --answers Q8` で、ACL を付けられない置き場を断る Scenario を持つ）。持ち運びの読みは leave（本人が選んだ代償として GO 資料に書く）でもよい
- 機械: できない（要件の守りが実現できる条件を見る検査は無い）。ST30 の spec が断る Scenario を持てば、その試験が捕まえる
- 行き先: requirements（FR-109 の ★ に、同じ権限を付けられない置き場は選ばせないことと、持ち運びの代償を書いた。断る Scenario は spec --answers Q8 が書く）

## C7. ST30 への申し送り「ST55 D13・D14」が、バックアップの置き場を `C:\ProgramData\ashiato\backups` と言い切ったまま残り、ST30 の spec の導出元がそれを引く
- 重大度: 低
- 文書: docs/handoff/ST30.md:14
- 要件: FR-109
- 根拠: handoff/ST30.md:16「インストールした形では、毎日のバックアップは `C:\ProgramData\ashiato\backups` に置きます」。ST30 の change の `specs/data-durability/spec.md:450`「導出元: FR-109・FR-66・FR-67。deep.md Q8（推奨）。defaults.md C11。**申し送り ST55 D13・D14**」。改訂後の FR-109（requirements.md:1033）は既定がこの置き場で、本人が別の置き場を選べる
- 直すところ: その文書（申し送りの節に「★ 2026-11-28: FR-109 の改訂で既定の置き場になった。本人が別のドライブ・外付けを選べる」を足す）か leave（申し送りは書いた時点の記録で、受け手の ST30 の spec が Q8 を写す）
- 機械: できない
- 行き先: leave: 次の spec --answers Q8 が ST30 の spec の導出元と D19 を直す（申し送りは当時の ST55 の決定の記録として残す）

## 2. 文書とコード

## K1. `docs/install.md` は更新の移行の前の退避を `C:\ProgramData\ashiato\update\backups\pre-migrate\<run_id>\` と書くが、コードと正典は `C:\ProgramData\ashiato\backups\pre-migrate\<run_id>`
- 重大度: 中
- 文書: docs/install.md:40
- 要件: FR-109, FR-119
- 根拠: install.md:39-40「移行に失敗した場合は、インストーラがその回の開始前に作った `C:\ProgramData\ashiato\update\backups\pre-migrate\<run_id>\` から DB と設定を戻し」。コード `crates/installer/src/main.rs:1462-1466`「`let update_root = PathBuf::from(layout.state_dir).join("update"); let backup = PathBuf::from(layout.state_dir).join("backups").join("pre-migrate").join(&run_id);`」—— 退避は `update` の下でなく状態の置き場の `backups\pre-migrate\<run_id>`。`main.rs:2231-2233`（`retain_update_artifacts`）も `backups\pre-migrate` を歩く。正典 distribution/spec.md:1691「移行の前の退避を状態の置き場の `backups\pre-migrate` に…（更新の手順では、その下のこの回のための空の置き場に取る）」・:3954「`<状態の置き場>\backups\pre-migrate`」。FR-109 の ★ 2026-11-28 は「移行の前の退避…の置き場は変えない」とするので、この監査の改訂の後も正しいのはコードの側。手で戻す本人は無い場所を探す
- 直すところ: その文書（install.md:40 を `C:\ProgramData\ashiato\backups\pre-migrate\<run_id>\` に）
- 機械: 安く捕まえられる（手順書の `C:\ProgramData\ashiato\…` のパスを、`crates/installer/src/layout.rs` と `main.rs` の `join` の連なりから組んだ置き場の一覧と照らす。今は無い）
- 行き先: docs（docs/install.md の退避の場所を `C:\ProgramData\ashiato\backups\pre-migrate\<run_id>\` に直した）

## 未確認

- FAT32 / exFAT が ACL とハードリンクを持たないこと（C6）は Windows の一般の振る舞いとして書いた。この repo の Windows の CI・本人の外付けでは試していない
- 外付けを別の PC に挿したとき、`NT SERVICE\ashiato-server` のサービスの SID が同じ名前のサービスで一致するか（入れ直した Windows でもサーバが組を読み書きできるか）は確かめていない（C5）
- `docs/install.md:40` の「DB と**設定**を戻し」（戻しが設定のファイルも戻すか）は、`main.rs:2093` の `restore_database` を読んでいない。退避の場所の食い違い（K1）だけを確かめた
- 選んだ置き場を本人がどこで決めるか（インストーラの引数・画面・設定のファイル）は要件も change も決めていない（D19 は `server.json` の鍵とするが、`server.json` はサービスだけが書ける —— 正典 distribution/spec.md:1896）。ST30 の `spec --answers Q8` が決めるので、ここでは食い違いとして数えない。画面で決めるなら ST30 の paths に `web/src` が要る

## 触らなくてよいと判断したもの

走っている change（`st30-daily-weekly-backup`）が受けるもの（印だけ。行き先は「leave: 次の spec --answers Q8 が写す」の扱い）:

- `design.md:117-120`（D19「置き場は C: の ProgramData（… 推奨。答え待ち）」）・`proposal.md:23`（「置き場（Q8 の推奨・FR-109）: `C:\ProgramData\ashiato\backups\sets`」）・`premises.md:18`（P7「要件がそう定めている」）・`specs/data-durability/spec.md:446-450`（「拠点内の組は状態の置き場の決まった場所に置き」「拠点内の組は DB と同じドライブに乗る」）・`specs/distribution/spec.md:14`（組の置き場を状態の置き場の `backups\sets` に作る）・`tasks.md:20`・`:70`（「Q8 C: の ProgramData に置く」）
- `design.md:94`（D14 のハードリンク）と `design.md:135-137`（D22 の余白は「本人の C: の大きさ」）は、選んだ置き場のドライブで数え直す要がある（C6 の FAT / exFAT と合わせて）
- `design.md:200-203`（D32 の開発版 `sets-dev`）は、正式版と開発版が同じ外付けを選んだときの分け方を決め直す要がある
- 失われるもの: なし（答えは `deep-answers-1.txt`・`deep.md` Q8・FR-109 の ★ にあり、`spec --answers Q8` が写す。uncaptured / discarded / exported / rewrite-all のどれにも当たらない）

ほかの走っている change:

- `st59-change-password-from-web`（`proposal.md:5`・`deep-questions.json:58`・`review/deep.md:9`）は `settings\server.json` がサービスだけが書ける置き場にある（FR-109）ことだけを使う。改訂は設定の置き場を変えない（requirements.md:1035）ので食い違わない
- `ch21-trial-use-before-verify`・`ch26-nightly-vulns-cleanup`・`st61-auto-version-bump` は拠点内のバックアップの置き場を述べない（`ch26` の `migrate_backup.rs` の退避は改訂で変えない側）

正典で、改訂が変えない状態だけを述べるもの:

- `openspec/specs/data-durability/spec.md:30`・`:36`（書き出しの置き場）・`openspec/specs/device-collection/spec.md:1877`（原本の置き場）・`openspec/specs/distribution/spec.md:1459`（更新係）・`:1528`・`:1665`（秘密）・`:1697`（移行の前の退避）・`:1896`（設定）・`:1977`（ログ）・`:2013-2015`（消す口。C3 で拠点内のバックアップの分だけ拾った）
- 正典の Scenario のテストの印: `scripts/check_scenarios.py .` の FAIL 73 件はすべて `openspec/changes/st30-daily-weekly-backup` の側で、正典（`openspec/specs/`）の Scenario には全件印がある

要件の中で FR-109 を名指しする他の項:

- requirements.md:990（FR-106 の ★ 2026-11-03 補足「開発版は…別の状態の置き場（FR-109）」）・:1049（FR-112 の更新係は FR-109 の置き場に書かない）・:1173（FR-111 の設定はサービスだけが書ける置き場）・:1651（§5 の改訂の経緯）は、拠点内のバックアップの置き場を述べないので食い違わない

申し送りと Story の索引:

- `docs/handoff/ST55.md:5-15`（K1 の移行の前の退避の既定・K2 の Windows の ACL・C6 の正典の既定の置き場）は ST55（archive 済み）への記録で、退避と書き出しと原本の置き場は改訂で変わらない
- `docs/stories/INDEX.md:79`（ST55 の行。satisfies に FR-109）・:534・:544（2026-11-03 の改訂の経緯の箇条）は経緯で、置き場を固定しない
- `docs/stories/ST55.md:28` の FR-109 の写しが ★ 2026-11-28 を持たないのは、凍結した Story の md で、C4 で ST55 の扱いとして拾った
- `docs/handoff/ST31.md` の R14（「共有は同じドライブの中でしか効かない」）は、選んだ置き場が外付けでも、拠点外へ効かないことは変わらず成り立つ
- 語の揺れ: 改訂は概念の名前を変えていない（「拠点内のバックアップ」「PC 全体の置き場」は改訂の前後で同じ）
