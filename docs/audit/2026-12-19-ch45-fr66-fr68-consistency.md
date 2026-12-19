# 整合の確認 — FR-66・FR-67・FR-68 を CH45 の深掘り（Q2・Q4・Q8）で正典 data-durability に置き換えた（2026-12-19）

- 基準: `e84b21fa9fa79b1504c7b172978273f7290ed00e`..`9b61ecfbd3eeaf75b3957ada5b06081316e85a99`

## 機械の入力（写し）

`python3 scripts/req_impact.py . --base e84b21fa9fa79b1504c7b172978273f7290ed00e`（改訂した要件 3 件・扉 0 項）:

- FR-66（改訂）: `docs/changes/CH39.md:33,61`・`docs/collector-contract.md:535`・`docs/handoff/ST23.md:142`・`docs/handoff/ST33.md:8`・`docs/production-prep.md:74`・`docs/stories/INDEX.md:54,118`・`docs/stories/stories.json:712`・`openspec/changes/ch45-backup-controls-web/`（`base/data-durability.md:14,15,106,198`・`base/distribution.md:14`・`deep.md:79`・`proposal.md:58`・`review/spec.md:134`・`specs/data-durability/spec.md:15,73,214,401,763,809,810,923,1046`・`specs/distribution/spec.md:80`）・`openspec/changes/st31-offsite-encrypted-copy/specs/distribution/spec.md:271`・`openspec/specs/data-durability/spec.md:1031,1032,1116,1149,1229,1455,1476,1517,1590,2188`・`openspec/specs/desktop-collection/spec.md:167`・`openspec/specs/distribution/spec.md:3404,3405,4398,4400,4477`
- FR-67（改訂）: `docs/changes/CH39.md:33,61`・`docs/handoff/ST31.md:9`・`docs/stories/INDEX.md:54`・`docs/stories/stories.json:713`・ch45 の同じ箇所（`deep.md:80`）・`openspec/changes/st31-offsite-encrypted-copy/specs/distribution/spec.md:271`・`openspec/specs/data-durability/spec.md`（FR-66 と同じ行）・`openspec/specs/distribution/spec.md:4400,4477`
- FR-68（改訂）: `docs/collector-contract.md:535`・`docs/handoff/ST31.md:17,25`・`docs/handoff/ST60.md:15`・`docs/production-prep.md:74`・`docs/stories/INDEX.md:55`・`docs/stories/stories.json:753`・ch45（`deep.md:81`・`proposal.md:58`・`review/spec.md:134`・`specs/data-durability/spec.md:73,261,315,763`）・`openspec/changes/st31-offsite-encrypted-copy/`（`deep-questions.json`・`deep.md`・`defaults.md`・`design.md`・`premises.md`・`proposal.md`・`review/deep.md`・`review/spec.md`・`specs/data-durability/spec.md:19,131,182,251,511`・`specs/data-sensitivity/spec.md:14`・`specs/distribution/spec.md:14,74,134,207,232`）・`openspec/specs/desktop-collection/spec.md:167`

`python3 scripts/check_chain.py .`（chain: OK 0 件 / 未回収 0 件 / warn 1 件）:

- [warn] SHALL が 2 つ以上ある FR 1 件: FR-109（この改訂と関係しない。base でも同じ）
- 整合の確認（検査 11）は **FAIL を出さなかった**。この監査が無いのに OK になった理由は K1
- 検査 10（判断の日より新しい訂正）は何も出していない。FR-66・FR-67 を satisfies に持つ ST30 は archive 済み、FR-68 の ST31 は change を持つので検査の外

依存の読み方: CH45 は ST31（`st31-offsite-encrypted-copy`）に積む。この枝の作業木の `openspec/changes/st31-offsite-encrypted-copy/` は main の時点のもので、CH45 が読んだ gate 済みの `d26fbf9`（PR #529。`feat/st31-offsite-encrypted-copy`）とは 27 ファイル違う。下の ST31 の引用は、両方で同じ文であることを `git show d26fbf9:…` で確かめた。

## 1. 改訂後の要件と、ほかの文書

## C1. FR-68 の受け手の Requirement（ST31「確かめの通った毎週の完全を、暗号化して拠点外の本人の機器へ送る」）を CH45 は書き換えず、archive の後の正典に「切っていても送る」と読める SHALL が残る
- 重大度: 中
- 文書: openspec/changes/st31-offsite-encrypted-copy/specs/data-durability/spec.md:5
- 要件: FR-68
- 根拠: ST31（この枝と `d26fbf9` で同じ）:5「WHEN 毎週の完全の組が取れ、その組の DB の写しの確かめが通る THE SYSTEM SHALL その組の DB の写し・原本の写し・書庫の写しを、設定した拠点外の保管庫へ暗号化して送る。日曜以外に取れた完全（鎖の元が無いなどで取った完全）も同じに送る。」。CH45 の ADDED `specs/data-durability/spec.md:66`「WHILE 拠点外を切っている THE SYSTEM SHALL 拠点外へ送らず（毎週の完全の後の送りも、止まった送りの続きも）」・:69「WHEN 拠点外を入れ直す THE SYSTEM SHALL … 最も新しい 1 つがあれば、それを送る」・:254「WHEN 今すぐ送るの求めを受ける … その組を拠点外へ送る（「確かめの通った毎週の完全を…」と同じ送り方…）」。requirements.md:1055「→ CH45（2026-12-17）で FR-68 の「完全バックアップが完成する」ときに送ることを、本人が画面で拠点外を切っている間は送らないこと・…を含めて openspec/specs/data-durability に置き換え。以後は spec を正とする」。拠点内の側は CH45 が同じ形の正典の Requirement を MODIFIED にして切っている間の WHILE を足した（`specs/data-durability/spec.md:801`「WHILE 本人が画面で拠点内のバックアップを切っている THE SYSTEM SHALL 予定の組を取らない」）が、拠点外の側の ST31 の Requirement は ADDED のまま触っていない。CH45 の `## MODIFIED Requirements`（:795〜）は ST30・CH39 の 6 本だけ。`review/spec.md:14,154` は `spec_overlap.py` でこの重なりを拾い、「CH45 の requires に ST31 があるので R は立てない」とした。両方を archive すると、正典には条件の無い「完全が取れたら送る」と、別の Requirement の「切っている間は送らない」「入れ直したら送る」が並び、FR-68 の印が「spec を正とする」と言う先が 1 つに決まらない。ST31 の表題・本文の「毎週の完全」は、CH45 で足した「今すぐ送る」の完全（予定の外）も入れ直しの送りも名指さない
- 直すところ: その文書（CH45 の spec に ST31 の「確かめの通った毎週の完全を…送る」の MODIFIED を足し、拠点外を切っている間は送らないこと・入れ直しと今すぐ送るの送りを本文に書く。CH45 の archive は ST31 の archive の後と完了の判定 5 で決めてあるので、distribution と同じく ST31 の差分の Requirement を書き換えられる見込み）か、leave（後から足した WHILE が前の WHEN を狭めると読む規約があるなら、その理由を design に書く）
- 機械: 捕まえられた（`spec_overlap.py candidates` が名指しの重なりとして出した）。同じ振る舞いに条件の違う SHALL が 2 本並ぶことはできない
- 行き先: leave: CH45 の ADDED（specs/data-durability/spec.md:66）の WHILE が「毎週の完全の後の送りも、止まった送りの続きも」と ST31 の送りを名指しで止め、入れ直し（:69）と今すぐ送る（:254）は別の WHEN の Requirement なので、正典を読む人が送るか送らないかを取り違えない。spec-review も spec_overlap の候補を見て R を立てなかった（review/spec.md:154）。MODIFIED を足すと、振る舞いは変わらないのに合意（agreement.json の digest）が古くなり、本人に読み直してもらうことになる。ST31 の Requirement の本文を CH45 の条件で書き直すのは、ST31 と CH45 の archive の後にこの 2 本を同じ節で読み直すとき（正典の手入れ）に回す

## C2. FR-72（ST10。週次の突き合わせ）は FR-67 と同じ「毎週の実行時刻」を契機にしていて、FR-67 だけが置き換わった。ST10 はまだ上流の前で、どちらの時刻か・切っている間に走るかを知らないまま作られうる
- 重大度: 中
- 文書: docs/requirements.md:1071
- 要件: FR-72, FR-67
- 根拠: requirements.md:1050「**FR-67**: WHEN 毎週の実行時刻に達する THE SYSTEM SHALL D-01 と D-02 の完全バックアップを取得する。」・:1051「→ CH45（2026-12-17）で FR-67 の「毎週の実行時刻」（本人が画面で選ぶ曜日と時刻）と、本人が画面でバックアップを切っている間は取得しないことを … に置き換え」。:1071「**FR-72**: WHEN 毎週の実行時刻に達する THE SYSTEM SHALL D-01 が持つ写真の内容ハッシュと D-02 のファイルを突き合わせ、不一致を報告する。」（印なし）。`docs/stories/ST10.md:20` も同じ文を逐語で持つ。ST10 は change が無い（`openspec/changes/` に無く archive にも無い）。`docs/handoff/ST10.md` の節は 2 つ（:5 の ST09 C9・:19 の CH39 D13）で、CH45 の予定・入切に触れない。CH45 の deep.md「要件へ戻すもの」は FR-69・FR-70・FR-109 を印を置かない理由つきで挙げるが、FR-72 は挙げない。旧要件では「毎週の実行時刻」は 1 つ（日曜 2:00）だったので FR-67 と FR-72 は同じ時刻を指していた。置き換えの後、FR-72 は「印の無い項目は有効な約束」として旧い固定の時刻とも、本人が選んだ完全の曜日とも読め、本人が拠点内を切っている間に突き合わせを走らせるかも決まっていない
- 直すところ: 凍結した Story への申し送り（`docs/handoff/ST10.md` に「FR-72 の『毎週の実行時刻』は、CH45 で FR-67 の時刻が本人の選ぶ完全の曜日と始まりの時刻になった。ST10 の上流で、突き合わせをそれに合わせるか別に持つか、拠点内を切っている間も走らせるかを決める」を足す）か、leave（FR-72 の時刻は ST10 の上流が自分で決めると読むなら、その理由を CH45 の deep.md の「要件へ戻すもの」に書く）
- 機械: 安く捕まえられる（`req_impact.py` が置き換えた項目の句（「」で名指した語）を、印の無いほかの FR の本文から探して出す）
- 行き先: handoff ST10

## C3. CH45 の画面の置き場の選び方（ドライブの文字・Windows の権限）と予定・入切の置き場は Windows だけの形で、Linux の入れ方を決める ST60 への申し送りが ST31 までのまま
- 重大度: 低
- 文書: docs/handoff/ST60.md:15
- 要件: FR-66, FR-67, FR-68, FR-131
- 根拠: docs/handoff/ST60.md:15「**C12 Linux のバックアップの拠点外と鍵の置き場**: … Linux のサーバで FR-68・FR-69・FR-70 を満たす形（送る口・鍵の置き場）は、Linux の入れ方を持つこの Story の上流で決める」。CH45 `specs/data-durability/spec.md:393`「THE SYSTEM SHALL 置き場の値として、既定の置き場（`default`）か、ドライブの文字 1 つとコロン（`X:` の形）だけを受け、ほかの値は 400 … で断る」・:392「受け継ぎを切り、書けるのはサーバのサービスのアカウントだけ…の権限を付けて作り」・`design.md:83`「一覧: `GetLogicalDrives` と `GetVolumeInformationW`…・`GetDriveTypeW`」。予定と入切の置き場は `backups\controls.json`（`proposal.md` Impact）。CH45 の spec・design は Linux に触れない（`grep Linux` は tasks.md の試験の走らせ方の 2 行だけ）。ST60（`stories.json`「Linux にもサーバを入れて使える」）は上流の前
- 直すところ: 凍結した Story への申し送り（`docs/handoff/ST60.md` の C12 に、CH45 の画面の置き場の選び方・予定と入切の置き場・`repair` の後も残ることを Linux でどう持つかを足す）か、leave（C12 の「FR-68・FR-69・FR-70 を満たす形」に含まれると読むなら、その旨）
- 機械: できない
- 行き先: handoff ST60

## C4. ui-direction の S-7 に CH45 を足したが、触れる要件に FR-66〜FR-69・FR-109 が無い
- 重大度: 低
- 文書: docs/ui-direction.md:23
- 要件: FR-66, FR-67, FR-68, FR-69, FR-109
- 根拠: ui-direction.md:23（S-7 設定）「…・バックアップの節（今すぐ・間隔・オンオフ・暗号化・置き場。★ 2026-12-16。CH45 の依頼） | ST15, ST29, ST33, ST38, ST57, ST58, CH45 | FR-53, FR-113, FR-114, FR-120, ~~PERM-2〜9~~ PERM-9, PERM-11, PERM-12, PERM-14, FR-62〜65, FR-90, FR-97, NFR-16 |」。この改訂で画面から変えるのは FR-66・FR-67（予定・入切）・FR-68（拠点外の入切・今すぐ送る）・FR-69（暗号化）・FR-109（置き場）。:26 の「面を持たない Story」に ST30・ST31 が残るのは、画面を持つのが CH45 なので正しい
- 直すところ: その文書（S-7 の触れる要件に FR-66〜FR-69・FR-109 を足す）
- 機械: 安く捕まえられる（ui-direction の行の出所の Story / CH の satisfies と、CH の依頼・deep.md が名指す FR を、触れる要件の列と突き合わせる。CH45 の satisfies は空なので、change では deep.md の「要件へ戻すもの」を読む）
- 行き先: docs

## C5. CH45 の spec の導出元は「★ CH45 2026-12-17」と書くが、凍結した要件に ★ は無く、置き換えの印（→）がある
- 重大度: 低
- 文書: openspec/changes/ch45-backup-controls-web/specs/data-durability/spec.md:15
- 要件: FR-66, FR-67, FR-68
- 根拠: spec.md:15「導出元: FR-66・FR-67（★ CH45 2026-12-17。旧要件には置き換えの印）」。同じ書き方が :73・:261・:315・:809・:923・:1046・:1211・:1395・:1499、`specs/distribution/spec.md:81` にある。requirements.md:14「この文書に新しい FR・NFR・★ の追記をしない」、deep.md「要件へ戻すもの」「置き換える旧要件の項目には置き換えの印を 1 行置いた（本文は書き換えない・★ は足さない）」。requirements.md の FR-66〜FR-68 に「★ CH45」は無く、:1048・:1051・:1055 は「→ CH45（2026-12-17）」。:15 は括弧の中で印と言い直しているが、:261「FR-68（★ CH45 2026-12-17: …）」・:315「FR-68（★ CH45）」は言い直さない。導出元を辿る人が要件で ★ を探すと見つからない
- 直すところ: その文書（導出元の「★ CH45 2026-12-17」を「→ CH45 2026-12-17」か「CH45 の置き換えの印」にそろえる）か、leave（★ を改訂の印の総称として使う決まりがあるなら）
- 機械: 安く捕まえられる（spec の導出元の `★ CH<NN>` を、requirements.md のその FR に同じ ★ があるかで見る）
- 行き先: leave: spec.md:15 は「★ CH45 2026-12-17。旧要件には置き換えの印」と括弧の中で印と言い直していて、要件の FR-66〜FR-68 には同じ日付の「→ CH45（2026-12-17）」があるので、日付と CH 番号から辿れる。直すと合意（digest）が古くなり、振る舞いの変わらない語の差のために本人に読み直してもらうことになる

## C6. 「毎日の増分」の呼び名が、12 時間・6 時間ごとの増分を含むようになった後も Requirement の表題と本文に残る
- 重大度: 低
- 文書: openspec/changes/ch45-backup-controls-web/specs/data-durability/spec.md:797
- 要件: FR-66
- 根拠: spec.md:797（MODIFIED）「### Requirement: サーバは毎日の増分と毎週の完全のバックアップを自動で取る」の本文 :799「WHEN 増分の予定の時刻（本人が画面で選んだ頻度と時刻。…）に達する」。ST31 :6「THE SYSTEM SHALL 毎日の増分の組を拠点外へ送らない。」・:12「…毎日の増分・夜の書き直し・記録と原本の受け取りを止めない」。正典 distribution :4386「### Requirement: インストールと更新は、毎日の増分に要る DB の設定と写しを取る役割を整える」・:3405「毎日の拠点内のバックアップ（FR-66。30 日残す）」。FR-68 の ★ 2026-11-30（requirements.md:1057）「毎日の増分は送らない」。CH45 の後、増分は 1 日に 2 回・4 回にもなり、「毎日の増分」は「増分（頻度は予定による）」を指す語になった。読み違えても振る舞いは変わらない（増分は送らない・止めない、はどの頻度でも同じ）
- 直すところ: leave（表題を変えると Scenario の印と正典の名指しを張り替えることになる。語が「増分の組」を指すことを、CH45 の MODIFIED の本文か design に 1 行書くなら足りる）
- 機械: できない
- 行き先: leave: 監査の推奨どおり。「毎日の増分」は増分の組を指す呼び名で、頻度が 12 時間・6 時間になっても、送らない・止めないという振る舞いは変わらない。表題を変えると Scenario の印と正典の名指しを張り替えることになる

## 2. 文書とコード

## K1. 「確認の後に要件が変わったら FAIL」の検査が、この改訂（FR-66・FR-67・FR-68 の置き換えの印）を監査なしで通した
- 重大度: 中
- 文書: scripts/consistency_triage.py:10
- 要件: FR-66, FR-67, FR-68
- 根拠: consistency_triage.py:10-12「鮮度: …より後に変わった要件の項目は、**最も新しい ★ の行がこの監査のファイル名を書いている**こと…そうでない改訂がある = 確認の後に要件が変わった → /requirements の Step 5 をやり直す」。requirements.md:15「機械（`review_triage.py`）は ★ と同じく改訂の印として数える」。実測: `check_chain.py .` は「chain: OK」。最新の監査は `2026-12-10-st64-fr137-consistency.md`（基準の head `d10d4647…`）で、その要件と比べて FR-66・FR-67・FR-68 は変わっている（`items()` の比較で 3 つとも不一致）。それでも落ちないのは、`newest_marks`（:100-115）が最後の ★ の日付以後の `→` の行から**項目の終わりまで**を返し、印が古い ★ の行の前に置かれているので（requirements.md:1048 の後に :1049 の ★ 2026-12-02、:1055 の後に :1056 の ★ 2026-11-30）、古い ★ が名指す監査の名前（FR-66・FR-67 は `2026-12-02-st30-fr66-q15-consistency.md`、FR-68 は `2026-11-30-st31-fr69-consistency.md`）が範囲に入るため。その 2 本は `parallel_audits`（:80-92）が「並走した枝の監査」に数える（基準の head が最新の監査の head の祖先でない。いまは 33 本がそう数えられている）ので、名指しありとして通る。印の置き場は requirements.md:15「項目の行の直前か、項目の中の字下げした行」に合っていて、置いた側の誤りではない
- 直すところ: harness（`newest_marks` が `→` の行を選んだときは、その印の行（と折り返した続き）だけを返し、後ろの古い ★ を含めない。または `parallel_audits` を、基準の head が監査を書いた commit より後に main へ入った監査に絞る）
- 機械: 捕まえられた（この監査で `consistency_triage.check` を手で走らせて見つけた）。直した後は、ここの FR-66〜68 の形を試験の入力にできる
- 行き先: harness

## 確かめたもの（指摘なし）

- 既定の予定（CH45 の spec「値を本人が選んでいなければ、毎日・2:00・日曜」「開発版は … 30 分ずらす（既定では 2:30）」）: `crates/server/src/backup/plan.rs:281-287` の `due_at`（正式版 2:00・開発版 2:30）、:346・:705 の `Weekday::Sun` と一致
- 「取れていない」の 50 時間: `crates/server/src/backup/alert.rs:6`「`BACKUP_ALERT_AFTER: TimeDelta = TimeDelta::hours(50)`」。時計の守りの 2 日: `plan.rs:25`「`CLOCK_AHEAD_LIMIT: TimeDelta = TimeDelta::days(2)`」
- 開発用の `ASHIATO_BACKUP=off` は予定を起こさず、異常も返さない（CH45 spec :71・:648）: `backup/mod.rs:105`・`alert.rs:87-88`（`BackupState::Off` は `Judged::Ready(None)`）
- 保持は回の中でだけ走る（deep.md Q7・premises P6）: `backup/run.rs:900` の `retention(` は回の処理の中からだけ呼ばれる
- 設定を書き戻す口（premises P2）: `crates/server/src/service.rs:266` `replace_setting`・:274 `replace_setting_at`、:275 で鍵を `WEB_PASSWORD_VERIFIER`・`API_TOKEN` に絞る。呼び出しは `web_session.rs:929,1383` の 2 つだけ
- ST31 のサブコマンドの名前（`backup-encrypt on|off`・`offsite-dest`・`offsite-dest off`・`offsite-key new|enter`・`offsite-repo new`・`backup-dir`）: `d26fbf9` の ST31 distribution spec と、`feat/st31-offsite-encrypted-copy` の `crates/installer/src/main.rs` にある。この枝の `crates/` には無い（ST31 が main に入る前。CH45 の tasks の前提の確かめ `story_deps.py included CH45 ST31` のとおり）
- CI の job `install-windows`（完了の判定 4）: `.github/workflows/ci.yml:770`。`tools/release/install-check.sh` もある
- 正典の Scenario の印: `python3 scripts/check_scenarios.py .` の担保なし 125 件はすべて `openspec/changes/ch45-backup-controls-web/specs/` の Scenario で、CH45.md の完了の判定 1「CH45 の Scenario 125 本」と数が合う（tasks は 21 件すべて未着手）。正典は担保あり（人間の確認待ち 2）

## 未確認

- C1 の直し方で、正典にまだ無い（ST31 の ADDED の）Requirement を CH45 の spec で MODIFIED にして `openspec validate ch45-backup-controls-web --strict` が通るか（ST31 が archive される前）は走らせていない。distribution で同じことをしているので通る見込みだが、確かめていない
- 完了の判定 4 の「Windows の CI（`install-windows`）の仮想ディスク」で、サービスのアカウントが NTFS の別のドライブに置き場を作れるかは、job の中身（仮想ディスクを作る手順があるか）を読んでいない。P1 は Windows Sandbox での実測（`premise-checks/p1-result-2026-12-19.txt`）
- `premises.md` P4 が引く `plan.rs:338` の `kind_for` の行は確かめていない（:346 に日曜の判定があることだけ見た）
- impact-review（`review/impact.md`）が引く収集アプリの領域の絞り込み（`ServerAlertNotice.kt:77`・`server_alert_notice.rs:412`）と画面のログインの失敗の数え（`web_session.rs:47-48`）は、この監査では読み直していない

## 触らなくてよいと判断したもの

走っている change（印だけ。差し戻しを書かない）:

- `st31-offsite-encrypted-copy`（CH45 の requires）: この枝の作業木は main の時点の古い版で、CH45 は `d26fbf9` を読んだ。CH45 は ST31 のファイルを変えていないので、ST31 の merge と衝突しない。C1 の直しは CH45 の側に書く。失われるもの: なし
- `ch21-trial-use-before-verify`・`st64-unlabeled-guard-and-owner-migration`・`ch43-fix-pipefail-grep-q-race`: FR-66〜68 の改訂と関係しない（CH45 の `proposal.md` も spec の段で `spec_overlap.py` を見て重なりなしとしている）

改訂が変えないもの:

- `docs/stories/stories.json` の ST30（archive 済み）の done「毎日の増分と毎週の完全バックアップが自動で取れる」と ST31 の done「完全バックアップが暗号化されて、自宅の外の本人の機器へ送られる」: 既定は入れていて予定も CH45 の前と同じなので、切ることを選べるようになっても判定は偽にならない。ST31 は `d26fbf9` で gate を通っている
- `docs/handoff/ST31.md:17`「FR-68 は毎週の完全ができるたびに写しを送る（年 52 回）」: 宛先の ST31 の上流は済んでいる（申し送りの記録）。今すぐ送るで回数が増えても、保管先は本人の機器で費用は掛からない（NFR-9 ★ 2026-11-30）
- `docs/collector-contract.md:535`・`docs/handoff/ST23.md:142`・`docs/handoff/ST33.md:8`・`docs/production-prep.md:74`・`openspec/specs/desktop-collection/spec.md:167`・`openspec/specs/distribution/spec.md:3404,3405,4398,4400,4477`・`docs/changes/CH39.md:33,61`・`docs/stories/INDEX.md:54,55,118`: FR-66〜68 をバックアップがあること・増分の DB の準備・例外の名指しとして引くだけで、時刻・入切に依らない（:3405 の「毎日の」は C6 と同じ語の揺れ）
- FR-67 の印の「本人が画面で選ぶ曜日と時刻」: spec では完全の時刻は独立に選ばず始まりの時刻にそろえる（spec :7・:16、design D2（仮））。本人が選ぶ時刻なので食い違いではない
- 依頼（`docs/changes/CH45.md:22`）の「拠点外は毎週 ○ 曜日」を拠点内の完全の曜日に従わせたこと: `review/deep.md:11`・`review/spec.md:148` のとおり Q4 の文脈で本人に示されている
- `docs/handoff/ST32.md`（戻す道は拠点外の写しから）: 拠点外を切っても最後に送れた写しは消さない（CH45 spec :130 の Requirement・Q7）ので、復元の判定の前提は崩れない
- 製品ブリーフ（`docs/brief.md`）の価値観 1「記録を失わない」・2「外へ出さない」: 切れること（Q2）・送り先のパスワードを画面で打つこと（Q3）は 2026-12-17 の本人の選択で、ブリーフ（2026-12-05〜12-10）より新しく、帯と 7 日の通知・保存後は出さない守りを伴う。制約「外からは私設網の内側でのみ届く」は画面の口もログインと私設網の内側のまま
- FR-69・FR-70・FR-109 に印が無いこと: deep.md「要件へ戻すもの」の理由（約束を変えない）を確かめた。FR-109 の「同じ権限を付けられない置き場は選ばせない」は CH45 spec :391・:395 で守られ、ネットワークのドライブも選ばせない
- `premises.md` の行番号の小さなずれ（P2 の `service.rs:262` は doc コメントの行で、関数は :266）: 指す関数は合っていて、実装者を誤らせない
