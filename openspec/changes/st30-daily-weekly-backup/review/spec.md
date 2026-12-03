# ST30 spec review（第 1 回の先読み `spec --draft`。2026-11-27）

## 機械の検査（最初に写す）

| コマンド | 結果 |
|---|---|
| `openspec validate st30-daily-weekly-backup --strict` | `Change 'st30-daily-weekly-backup' is valid`（rc=0） |
| `python3 scripts/check_chain.py .` | `chain: OK (0 件 / 未回収 0 件 / warn 0 件)`。要件 178 件 / Story 64 本 / 拾われた要件 176/178（対象外 NFR-8・NFR-11）（rc=0） |
| `python3 scripts/check_scenarios.py . st30-daily-weekly-backup` | `scenarios: FAIL (担保なし 48 件 / 名無しの確認待ち 0 件)`（rc=1）。48 件はこの change の Scenario の全部（data-durability 43・distribution 5）。実装の前なので印が無い。ほかに既存の `tools/release/*.sh` などの warn（spec に無い Scenario を指す印）が出るが、この change のものではない |
| `python3 scripts/review_triage.py . st30-daily-weekly-backup` | `triage: FAIL (10 件)`（rc=1）。`deep.md R1〜R5・R8〜R12: escalated なのに deep.md に R<n> が無い`（→ R20） |
| `python3 scripts/spec_overlap.py candidates . st30-daily-weekly-backup` | `[]`（rc=0。候補 0 件） |

手で数えたもの: spec の `#### Scenario:` 48 本の名前を `tasks.md` の `Scenario: …` と突き合わせると、48 本すべてがどれかの Task に一字一句で名指しされている（`comm` の差は 0 件）。件数の下限（Task 2 ≥8・3 ≥7・4 ≥9・5 ≥12・6 ≥4）は、どの Task でも名指しの本数以上になっている。

以下、`dd` は `specs/data-durability/spec.md`、`dist` は `specs/distribution/spec.md`（どちらもこの change の delta）、「正典」は `openspec/specs/distribution/spec.md`。

---

## R1. 既にある distribution の Requirement 4 本が、ADDED の振る舞いと字の上で食い違う。proposal は「既にある Requirement は変えない」と言う
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/distribution/spec.md・proposal.md
- 根拠: (a) 正典 `:2070`「同梱の PostgreSQL から、動かすのに要るもの（サーバ・`initdb`・`pg_ctl`・`psql`・`pg_dump` と、その DLL・`lib`・`share`）と許諾の文**だけ**を入れ」と、`dist:8`（`pg_basebackup`・`pg_combinebackup`・`pg_verifybackup` を入れる）。ただし `tools/release/pgsql.lock:11` は既に `pg_restore`・`pg_isready` も入れていて、正典 `:2070` の一覧はもう実物とずれている。ST57 はこの Requirement に ★ ST57 の行を足して直した（正典 `:2075`）。(b) 正典 `:1728`「既にある DB・秘密・設定を上書きせず、足りないもの（サービス・置き場・権限・プログラム）だけを足す」と、`dist:5-7`（同じ版の走らせ直しで `postgresql.conf` に塊を足し、DB に役割を作り、`server.json` に鍵を足す）。ST57 は同じ Requirement に `:1731` を書き足し、`:1738` に ★ を付けた。(c) 正典 `:1688`・`:1690`「DB の 3 つの役割を作り」と、`dist:12`「`ashiato_backup` はこの Requirement が足す 4 つ目である」。題は「3 つ」のまま残る。(d) 正典 `:1609`「ほかの置き場にはサーバのサービスのアカウントだけが書けるようにする」と、`dist:9`「サーバと DB のサービスのアカウントが書け」・`dd:340`「サーバと DB のサービスのアカウントだけが書け」。写しを書くのは `pg_basebackup` を起こすサーバのプロセス（design D13 `design.md:86`）で、DB のサービスのアカウントは書く必要が無い。proposal `:42-43` は「既にある Requirement は変えない」と言う
- kind: technical
- 提案: 4 本を MODIFIED にして ★ ST30 の行を足す（同梱の一覧に 3 つ足し、ついでに `pg_restore`・`pg_isready` も入れて実物に合わせる・走らせ直しで足すものに「DB の設定の塊・写しの役割と合言葉」・役割の数・`backups\sets` の書き手）。ACL は正典に合わせて「サーバのサービスのアカウントだけが書ける」に直す。proposal の Capabilities と INDEX の訂正の節（`docs/stories/INDEX.md:114-116`「既にある Requirement は変えない」）も合わせる
- 処置: fixed specs/distribution/spec.md — 4 本を MODIFIED にして ★ ST30 を足した（同梱の一覧に 3 つの道具と、既に入っていた `pg_restore`・`pg_isready`・走らせ直しで足すもの・3 つの役割の題は変えず 4 つ目を ★ で・`repair`）。組の置き場の書き手は正典に合わせて「サーバのサービスのアカウントだけ」に直した（data-durability の最後の Requirement と distribution の ADDED）。proposal の Capabilities と INDEX の訂正の節も直した

## R2. `repair` の後と、役割を作った直後に落ちた後の「役割はあるが合言葉が無い」状態が、どの Requirement にも無い
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/distribution/spec.md・design.md
- 根拠: 正典 `:1777` の `repair` は「DB の 3 つの役割の合言葉」だけを作り直して `server.json` を書き直すので、その後の `server.json` には `ashiato_backup` の合言葉が無く、役割だけが DB に残る。正典 `:1780` は「設定のファイルがある」なら `repair` を断る。design D20（`design.md:122`）と `defaults.md:20` は「物理の写しを戻した後は `repair` が DB の役割と設定を揃え直す」と書くが、`settings\server.json` は写さないので消えず、戻した後も残っている。このままだと `repair` は rc≠0 で終わる。`dist:6-7` が書くのは「無ければ作る」と「役割と合言葉の両方があれば上書きしない」の 2 つだけ。design D25 は `design.md:152-154` で 2. 役割を作る → 3. 合言葉を書く の順に並べており、`:154` の「秘密を書き終えてから DB を触る順は今の規則のまま」と並びが逆になっている。2 と 3 の間で落ちると、役割だけが残る
- kind: technical
- 提案: (a)「役割があり合言葉が無い」なら新しい合言葉を作って `server.json` に書き、`ALTER ROLE` で替える、を ADDED に足す。(b) `repair` を MODIFIED にして、作り直す秘密に `ashiato_backup` を足す。(c) D25 の並びを「合言葉を書く → 役割を作る」に直す。(d) design D20 と Task 8 の戻す手順で、`repair` の前に `server.json` を退ける段を書く。(a) と (b) には Scenario を 1 本ずつ付ける
- 処置: fixed specs/distribution/spec.md — (a) ADDED に「役割があり合言葉が無ければ、新しい合言葉を設定に書いてから ALTER ROLE」と Scenario「役割はあるのに合言葉が無いと、新しい合言葉で揃え直す」。(b) `repair` を MODIFIED にして作り直す秘密に `ashiato_backup` を足し、Scenario「repair の後に、写しを取る役割の合言葉が設定にあり、それで繋げる」。(c) D25（仮）の並びを「合言葉を書く → 役割を作る」に直した。(d) D20 と Task 7 の戻す手順に「繋げなければ `server.json` を退けて `repair`」を書いた

## R3. 「通し番号の順と時刻の順が食い違う」で消さない規則には終わりが無く、時計が 1 回戻ると保持が止まったままになる。Q7 の図は「次の回から元どおり消す」と言う
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/data-durability/spec.md
- 根拠: `dd:217`（食い違う組があれば消さない）、design D18（`design.md:112`「食い違う組があるときも同じ」）。時計が戻っていた間に取った組は、時刻が前の組より古いまま残る。消すのは保持だけで、保持はこの組があるかぎり走らないので、この組も消えず、規則が解けない。Scenario `dd:228-232` が見るのは「その組が残る」ことだけなので、この状態でも通る。`deep-questions.json:267`（Q7 の図）には「時計が戻れば、次の回から元どおり消す」とある
- kind: technical
- 提案: 食い違いを見る範囲を決める（例: 最新の組とその 1 つ前だけを比べる。食い違った組の時刻は、通し番号で隣の組の時刻とみなして数える）。「時計が直ってから N 回目には古い鎖がまた消える」の Scenario を足し、Q7 の図と合わせる
- 処置: fixed specs/data-durability/spec.md — 食い違いを見るのは最新の組と通し番号で 1 つ前の組だけにし、組の日付を「自分と 1 つ前の組の時刻の遅い方」で数える規則を保持の Requirement に足した。Scenario「時計が直ってから 31 日経てば、時計が戻っていた間の組も消える」を足し、D18・D12 も直した

## R4. 保持は「組が取れたとき」にしか走らず、空き不足の回は取らないので、空きが一度足りなくなると戻らない
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/data-durability/spec.md
- 根拠: `dd:183`（`WHEN 組が取れる` に保持）と `dd:243`（余白が残らなければ取らない）。空きが足りない回は保持も走らないので、規則で消してよい 30 日より古い鎖も残る。次の回も空きは同じなので、取れないままになる。気づく道は状態の口だけ（Q5 の推奨）
- kind: technical
- 提案: 取れなかった回にも、規則の範囲（30 日より前の鎖を消し、最新の 1 組は残す）の保持を走らせるかを決めて Requirement に書く。C4 の「先に消して空けない」が禁じているのは規則より古い組を消すことで、規則どおり消すことは禁じていない。Scenario を 1 本足す（「空きが足りない回の後、30 日より古い鎖は消え、最新の 1 組は残る」など）
- 処置: fixed specs/data-durability/spec.md — 保持を「回が終わる（取れた回も、空きが足りずに取れなかった回も）」に替え、Scenario「空きが足りずに取れなかった回も、30 日より古い鎖を消す」「空きが足りなくても、30 日以内の組は消さない」を足した（「既にある組が消えない」は後者へ分けた。R15）

## R5. 状態の口の形と失敗の種類が design だけにあり、spec の語の一覧は「など」で開いている。design の中でも食い違う
- 成果物: openspec/changes/st30-daily-weekly-backup/design.md（D13・D18・D28（仮）・D31（仮））・specs/data-durability/spec.md
- 根拠: `dd:314`「決まった語（空きが足りない・…・目録が書けない **など**）」は一覧を閉じていないので、Scenario `dd:330-334`「決まった語だけを持つ」を確かめられない。応答の欄と `reason` の 7 つは D28（`design.md:172-173`）にだけある。観測できる応答の形なのに、`openspec archive` は design を正典に写さない。`pg_verifybackup` が通らないとき、D13（`design.md:87`）は失敗「DB の写しが失敗した」、D28 は `verify_failed` と書いていて食い違う。spec の一覧には確かめの失敗が無い。D31（`design.md:190`）は書き換わった・壊れた原本の数を「状態に数を出す」と言うが、その欄は D28 にも `dd:313` にも無い。Risks（`design.md:205`）の「確かめが通らなければ失敗とし、次の回は完全にする」は、spec の完全に落とす 3 つの条件（`dd:9`）に入っていない。`clock_skew`・`updating` を失敗の `reason` に入れているが、spec では時計が狂っても取り（`dd:102`）、更新の途中は待ってから取る（`dd:99`）。そのため失敗の行に何が載るかが決まらない。Scenario `dd:226` は状態に日本語の文「時計が先へ進んだので消さなかった」が出ると言うが、D28 の `retention_skipped.reason` は符号である
- kind: technical
- 提案: 応答の欄と `reason` の閉じた一覧を data-durability の Requirement に写し、「など」を消す。確かめの失敗をどの語にし、次の回を完全にするかを spec の条件に足す。D31 の数は欄を足すか、D31 から消す。時計と更新の途中は「失敗」でなく、それぞれの欄に出すのかを決め、`dd:226` の THEN を符号で書く
- 処置: fixed specs/data-durability/spec.md — 状態の口の欄と、失敗の語 5 つ（`no_space`・`db_copy_failed`・`verify_failed`・`media_copy_failed`・`manifest_unwritable`）と消さなかった理由 3 つ（`clock_behind`・`clock_ahead`・`order_mismatch`）を閉じた一覧で spec に写し、「など」を消した。確かめの失敗は `verify_failed` にそろえ、次の回を完全にする条件を spec に足した。時計と更新の途中は失敗に入れない（D28（仮））。D31（仮）の数は状態に出さないと直した。`clock_ahead` の THEN は符号で書いた

## R6. Story の「完了の判定」は「それより古いものは消えている」と言うが、Q1・C5・Q7 の推奨では 30 日より古い組が残る
- 成果物: docs/stories/ST30.md
- 根拠: `docs/stories/ST30.md:55`「拠点内に 30 日分が残っており、それより古いものは消えている」。一方 spec では、`dd:183` で 30 日前の日を含む鎖は丸ごと残り（Scenario `dd:190-194` では 34 日前の完全が残る）、`dd:184` で最新の 1 組は期間を過ぎても消さず（`dd:202-206` では 50 日前）、`dd:216` で時計が狂った回は消さない。`deep-questions.json:26`（Q1 の context）も「消すのは Story の完了の判定から来る」と書いている
- kind: technical
- 提案: Q1 の答えに合わせて、完了の判定を「30 日前の日の状態に戻せる組が残り、それより前の鎖は（最新の 1 組を除き）消えている」の形に直す（`stories.json` から作り直し、check_chain の観点 8 を通す）。直すまでは、GO 資料に判定の字と推奨の食い違いを出す
- 処置: fixed proposal.md — 完了の判定の字は Q1・Q7（答え待ちの A）の答えで決まるので、この段では `stories.json` を直さず、proposal の「要件の改訂（record の段で）」に、答えごとの直し方（推奨のままなら「30 日前の日の状態に戻せる組が残り、それより前の組は鎖ごと消えている（最新の 1 組と、時計が狂った回は消さない）」）を書いた。record の段が `stories.json` → `make_story.py` で直す

## R7. FR-70 の「拠点外に 12 か月分」を満たす Story が無くなる
- 成果物: docs/stories/INDEX.md・docs/stories/ST31.md・openspec/changes/st30-daily-weekly-backup/specs/data-durability/spec.md
- 根拠: `docs/stories/ST30.md:4` の satisfies は FR-70 を持つが、`dd:188` と design Non-Goals（`design.md:22`）は拠点外の 12 か月を ST31 に回している。その `docs/stories/ST31.md:4` の satisfies は `[FR-68, FR-69, NFR-9]` で、FR-70 が無い。`check_chain.py` は ST30 が FR-70 を拾っているので OK を出し、残った半分を見つけられない。`docs/handoff/ST31.md` は FR-70 の 12 か月を費用の試算の材料に書くだけで、満たす要件としては名指していない
- kind: defer
- 提案: ST31 の satisfies に FR-70 を足す（`stories.json` → 作り直し）。足さないなら、INDEX に「FR-70 の拠点外の半分は ST31」と書き、ST31 の申し送りに満たす要件として書く。FR-68・FR-69 は ST31 の satisfies にあるので、今の書き方でよい
- 処置: deferred ST31 — ST31 に tasks.md はまだ無い。`docs/handoff/ST31.md` に「FR-70 の拠点外の 12 か月を ST31 の satisfies か導出元に入れる」を書いた

## R8. 高リスクの印が付かず、GO に高リスクの問い（QR）が出ない。「PR 本文に書く」では機械の印にならない
- 成果物: docs/stories/ST30.md・docs/stories/stories.json・proposal.md
- 根拠: `docs/stories/ST30.md:8-9`（`risk: normal`・`risk_paths: []`）と `:46`。`docs/stories/stories.json` の ST30 には `paths` が無い（読むと `None`）。`tools/lanes.json` の `risky` は `crates/installer/**` と `tools/release/**` を持ち、tasks の Task 9・10 はどちらも触る。`.harness2/scripts/agreement.py:356-361` は、Story の `risk` が `high` のときだけ QR を出す。proposal `:51` は「PR 本文に書く」と言う（ST55・ST57・ST58 も `paths` が無く、同じ形になっている）
- kind: technical
- 提案: `stories.json` の ST30 に予定のパス（`crates/server/src/backup/**`・`crates/installer/**`・`tools/release/**` など）を足して ST30.md を作り直し、`risk: high` と `risk_paths` を機械に付けさせる。proposal の「PR 本文に書く」は、印が付いた後の補足にする
- 処置: fixed proposal.md — `docs/stories/stories.json` の ST30 に予定のパスを足して作り直し、`risk: high`・`risk_paths: [crates/installer/**, tools/release/**]` が機械で付いた。proposal の Impact も直した

## R9. 「組み直せる」Requirement の SHALL（欠けた組で断る・消えたファイルを戻さない）は、配る物に入らない試験の台本の関数でしか満たされない
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/data-durability/spec.md・design.md D10・tasks.md Task 7
- 根拠: `dd:280-283`（THE SYSTEM SHALL … 組み直しを断り、欠けた組を示す）。design D10（`design.md:70`）は、原本を組み直す関数を試験と手で打つ手順から使い、サーバに戻す口を足さないと言う。Task 7（`tasks.md:85`）は、組み直しを `tools/backup-roundtrip.sh` の台本の関数にする。Windows で本人が `docs/backup-restore.md` を手で打って戻すときは、断ることも消えたファイルを戻さないことも、守るものが無い。Scenario `dd:299-303` は台本の関数を試すだけになる
- kind: technical
- 提案: Requirement を「組が、組み直すのに要るもの（依る組の名・増えた/消えたの一覧・DB の目録）を全部持つ」の形にし、Scenario は組の中身を見る形に直す。断る振る舞いを製品に持たせるなら、配る道具にする（例: `ashiato-server backup restore-check`）。C10「戻す命令は作らない」と ST32 の範囲に触れるので、その判断を design に書く
- 処置: fixed specs/data-durability/spec.md — Requirement を「組は、それとそれが依る組だけで組み直せるものを持つ」にし、目録の中身を見る Scenario「組の目録は、依る組と増えた・消えたファイルを持つ」を足した。断ること・消えたファイルを戻さないことは手で戻す手順（`docs/backup-restore.md` と、それが指す台本 `tools/backup-restore-files.sh`）の振る舞いとして書き、DB の断りは `pg_combinebackup` 自身が持つ（P8 の実測）。配る戻す命令は ST32 の上流で決めると D10 と Task 7 の申し送りに書いた

## R10. 配るサーバの `backup run --now` は別のプロセスで動くので、プロセスの中の錠（D8）では予定の回とも夜の書き直しとも重なりを防げない
- 成果物: openspec/changes/st30-daily-weekly-backup/design.md（D8・D21（仮））・tasks.md Task 2・specs/data-durability/spec.md
- 根拠: D8（`design.md:62`）の錠は `tokio::sync::Mutex` で、サーバのプロセスの中でしか効かない。Task 2（`tasks.md:44`）は `ashiato-server backup run [--now] [--full]` を `main.rs` に足し、この命令は配る組み立てにも入る。Task 7（`tasks.md:81`）は、サーバを起こしたまま別のプロセスで `backup run --now` を走らせる。`dd:98`（前の回が走っている間は次を始めない）と `dd:100`（夜の書き直しと重ねない）は、取る口が 1 つしかない前提でしか成り立たない。しかもこの命令は観測できる口なのに、spec に無く design にだけある
- kind: technical
- 提案: 錠を置き場のファイルの錠（`backups\sets\.lock` など）にして、別のプロセスからの回も同じ規則に入れる。でなければ、命令を試験の組み立て（`cfg(ashiato_test_build)`）に限る。命令を残すなら、その振る舞いを spec に書く
- 処置: fixed design.md D8 — `ashiato-server backup run` を試験の組み立てだけの口にした（配る組み立てに持たせない。`check-artifacts.sh` の一覧に足す。Task 3）。組を取るのは予定の仕事だけになり、プロセスの中の錠で足りる

## R11. DB を写しから戻した後の次の回が増分になると、分かれた歴史の目録に対して増分を取りうる。完全に落とす条件に入っていない
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/data-durability/spec.md
- 根拠: `dd:9` が完全に落とす条件は、前の回が無い・目録が読めない・要約が届いていない、の 3 つだけ。Task 8（`tasks.md:91`）の手で戻す手順で古い組の DB に入れ替えると、DB の位置（LSN）は置き場の最新の組より前に戻る。それでも置き場の最新の組の `backup_manifest` は残り、次の回はそれを元に増分を取る。`pg_basebackup --incremental` がこれを断るかは確かめていない（premises に無い）
- kind: technical
- 提案: 「戻した後の最初の回は完全」を Requirement と `docs/backup-restore.md` に書く（前の組の目録の終わりの位置が今の DB の位置より先なら完全にする、など）。`tools/backup-roundtrip.sh` で、戻した後の 1 回を確かめる Scenario を足す（Docker の 17.6 で確かめられ、人間に聞く必要は無い）
- 処置: fixed specs/data-durability/spec.md — 完全に落とす条件に「手で戻す手順が置いた『戻した』の印がある、または今の DB の位置が前の組の終わりの位置より前」を足し（位置の比べだけでは、戻した DB が前の終わりを書き越えると見分けられないと実測した。premises P14）、Scenario「写しから DB を戻した後の最初の回は完全」を `tools/backup-roundtrip.sh`（Task 8）に置いた。D11 と `docs/backup-restore.md`（Task 7）にも書いた

## R12. 失敗した回（空き不足・DB の写しの失敗）の後、いつ取り直すかが決まっていない。60 秒ごとの見直しで毎分やり直しうる
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/data-durability/spec.md・design.md D24（仮）
- 根拠: `dd:95`（その日の組が無ければ取る）、`dd:315`（失敗するたびにログに 1 行）、D24（`design.md:145`。60 秒ごとに「その日の組があるか・時刻を過ぎたか」を見る）。失敗した回は組を作らないので「その日の組が無い」のまま残り、次の見直しでまた条件に当たる
- kind: technical
- 提案: 失敗の後の取り直しの間（例: 次の日の取る時刻まで、または N 時間後に 1 回）を Requirement に書き、Scenario を 1 本足す（「空きが足りなかった回の後、その日はもう取らない」など）
- 処置: fixed D33 仮 — 失敗の後は 1 時間空けて 1 日 3 回までを Requirement に書き、design に D33（仮）と反転条件を足した。Scenario「失敗した回の後、1 時間は次を始めない」「1 日に 3 回失敗したら、次の日まで取らない」

## R13. Q7 の「2 日を超えて先」と C4 の「10 % と 20 GB」の数が、Scenario に無い
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/data-durability/spec.md
- 根拠: Q7 の推奨の数「2 日」は Requirement `dd:216` にあるが、Scenario は 40 日進む（`dd:222`）・35 日戻る（`dd:228`）・昨日（`dd:234`）だけで、境の 2 日を挟んでいない。そのため実装が「10 日」に変えても spec は落ちない。余白の数（`dd:242`）も、Scenario `dd:247-257` は「余白の和より小さい／大きい」と言うだけで数を持たない（D22（仮）。境を見るのは Task 1 の純粋な関数の試験だけ）
- kind: technical
- 提案: 「前回から 2 日ちょうど先なら消す・2 日と 1 分先なら消さない」の境の Scenario を足す。余白も「ドライブ 100 GB で、見込みを足した後の空きが 19 GB なら取らない（20 GB が効く）・ドライブ 500 GB で 40 GB なら取らない（10 % が効く）」のように数で書く
- 処置: fixed specs/data-durability/spec.md — 境の Scenario「前回から 2 日ちょうど先なら消し、2 日と 1 分先なら消さない」「小さいドライブでは 20 GB の余白が効く」「大きいドライブでは 10 % の余白が効く」を足し、「余白が残る回は取る」も数で書いた

## R14. Requirement の本文だけが言い、Scenario が言っていないこと
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/data-durability/spec.md・specs/distribution/spec.md
- 根拠: 次のものに Scenario が無い。`dist:6` の「合言葉を OS の暗号の乱数で作る」（正典の Scenario「インストールごとに秘密が違う」`:1668` が比べるのは DB の 3 つの合言葉だけ）と「どの役割も継がず」（`dist:17` に無い）。`dist:9`・`dd:340` の置き場の権限（Task 10 `tasks.md:110` は ACL を見ると言うが、spec に無い）。開発版の `sets-dev` をインストーラが作ることも `dist:9` に無い（`crates/installer/src/layout.rs:37` は開発版の状態の置き場を `C:\ProgramData\ashiato-dev` にしている）。`dd:95` の「眠りから覚めた時点」（60 秒ごとの見直しで覚めたことをどう見分けるかは design にも無い）。`dd:10` の「共有できなければ写す」（Task 3 `tasks.md:54` に試験はある）。`dd:262` の取り込み待ちの置き場（Scenario `dd:271` が見るのは、書き出し・退避・`server.json`・`owner.json` だけ）。`dd:313` の大きさの合計と時計の守りの欄、`dd:315` の成功のログ 1 行、`dd:218` の「理由とともにログに残す」。design D25 `design.md:156` の「`ashiato_app` に `REPLICATION` を与えない」は観測できる役割の属性なのに、spec に無い
- kind: technical
- 提案: 上のそれぞれに Scenario を 1 本ずつ足すか、Requirement から外して design に下ろす。特に ACL は、正典の Requirement「状態の置き場は…」と同じ形の Scenario にする（R1 の直しと合わせる）
- 処置: fixed specs/data-durability/spec.md — 乱数（Scenario「写しを取る役割の合言葉は、インストールごとに違う」）・継がない（「写しを取る役割は複製だけを持ち…」）・`ashiato_app` に `REPLICATION` を与えない（ADDED と Scenario）・組の置き場の ACL（「組の置き場はサーバのサービスだけが書け、本人が読める」）・自分の系統の置き場（ADDED の本文）・眠り（Requirement を「動いたまま時計が飛び越えた」にして Scenario を足した）・共有できなければ写す・取り込み待ち（Scenario の名前と中身に足した）・大きさの合計・ログの 1 行（Scenario 2 本）を足した

## R15. 1 つの Scenario が 2 つ以上の主張を束ねているもの
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/distribution/spec.md・specs/data-durability/spec.md
- 根拠: `dist:17` は `summarize_wal`・`REPLICATION`・管理者でない・表の権限なし・`server.json` に合言葉、の 5 つを束ねる。ほかに `dist:23`（設定・役割・記録の件数）、`dd:251`（組ができない・失敗の種類・既にある組が消えない）、`dd:172`（最後の時刻・組の数）、`dd:226`（組が残る・状態の文）
- kind: technical
- 提案: 少なくとも `dist:17` は、役割の属性・設定・合言葉の置き場の 3 本に分ける。`dd:251` の「既にある組が消えない」は、C4 の「先に消して空けない」を見る別の Scenario にする
- 処置: fixed specs/distribution/spec.md — `dist:17` を役割の属性・設定・合言葉の置き場の 3 本に分け、更新の Scenario を設定と役割・記録の 2 本に分けた。`dd:251` の「既にある組が消えない」は別の Scenario（R4）へ。`dd:226` は「状態に理由が出る」を別の Scenario にした。`dd:172` は最後に取れた組だけにした

## R16. 測り方が決まらない WHEN / THEN
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/data-durability/spec.md
- 根拠: `dd:30` と `dd:291` は DB を「記録の表の行の数」だけで比べる。Requirement `dd:280` は「取った時点の中身」と言うので、行の数が同じで中身が違う組み直しが通る（しかも `dd:26` と `dd:287` は同じことを 2 本で見ている）。`dd:110`「8:10 に取り始め」と `dd:353`「2:30 に取り始め」には、60 秒ごとの見直し（D24（仮））の幅（8:10〜8:11）が書かれていない。`dd:323`「最後に取れた組の時刻は月曜の 2:00」は、取り始めの時刻か書き終えた時刻かが決まっていない。`dd:120`「日曜の 2:00 にサーバが止まっていた」は、日曜のうちに起きて取り直した場合（そのとき月曜は増分になる）を除いていない
- kind: technical
- 提案: DB は表ごとの行の指紋（並べた行の SHA-256 など）で比べる。時刻には幅を書く。「最後に取れた時刻」は書き終えた時刻か取り始めの時刻かを決める。`dd:120` の GIVEN は「日曜 2:00 から月曜 2:00 の前まで止まっていた」にする
- 処置: fixed specs/data-durability/spec.md — DB は表ごとの行の指紋（主キーの順に並べた行の SHA-256）で比べ、`dd:287` は原本と書庫の写しだけを見る Scenario にした。時刻に 1 分の幅を書き、組の時刻は取り始めた時刻と Requirement に書いた。`dd:120` の GIVEN を「日曜の 2:00 の前から月曜の 2:00 の前まで止まっていた」にした

## R17. Task 10 の終わりの条件は `--self-test` と印の有無だけで、Windows の本物で通ったかを見ない
- 成果物: openspec/changes/st30-daily-weekly-backup/tasks.md
- 根拠: `tasks.md:111` の検証は `backup-install.sh --self-test`・`check-ng-observations.sh`・`check_scenarios.py` の 3 つで、どれも `install-windows` の job で本物が通ったかを見ない（`check_scenarios` は `echo "== Scenario:"` の印があれば通る）。premises P3・P6・P13 の Windows 側と D30（仮）の DLL（`design.md:186`）を確かめられるのは、この job だけ（`premises.md:8`）
- kind: technical
- 提案: 終わりの条件に「PR の CI の `install-windows` が通り、`backup-install.sh --list` の一覧と job のログの `== Scenario:` が一致する」を足し、CI 待ちであることを明記する
- 処置: fixed tasks.md — Task 10 に「終わりの条件（CI 待ち）: PR の CI の `install-windows` が通り、記録の `== Scenario:` が `--list` と一致する」を書いた

## R18. Task の依存の順と、検証が当てにする名前が抜けている
- 成果物: openspec/changes/st30-daily-weekly-backup/tasks.md
- 根拠: Task 2（`tasks.md:43`）は「原本と書庫の写しの段（Task 3）を呼び」と書き、Scenario「組に書き出しと退避と設定のファイルが無い」も原本の段に依るのに、Task 3 は Task 2 の後にある。Task 2 の Scenario「途中で止まった組は取れた回に数えない」（`tasks.md:46`）の THEN はバックアップの状態を読む（`dd:172`）が、状態の口は Task 6 で作る。Task 2 は試験の名前の接頭辞（`st30_run_`）を本文で決めず、検証（`tasks.md:47`）だけがそれで絞っている。名前の違う試験は 0 本と数えられる（Task 3〜6 は「名前は st30_…」と書いている）。Task 7（`tasks.md:83`）は `ASHIATO_SERVER_TEST_BACKUP_PAUSE` を使うが、Global Constraints（`tasks.md:24`）ではこれを読むのは試験の組み立てだけで、台本がどの組み立てのサーバを使うかが書かれていない
- kind: technical
- 提案: Task 2 と 3 を入れ替えるか、Task 2 の原本の段を空の差し込みにして Task 3 で埋めると書く。`tasks.md:46` の Scenario は Task 6 の後へ移すか、THEN を `status.json` を読む形にする。Task 2 に「名前は `st30_run_`」を足す。Task 7 に、試験の組み立て（`--cfg ashiato_test_build`）で作ったサーバを使うと書く
- 処置: fixed tasks.md — 原本の段を Task 2、組を書く段を Task 3 に入れ替え、Task 3 に「名前は `st30_run_`」を書き、「途中で止まった組は取れた回に数えない」は `status.json` と置き場を読む形にした。Task 8（本物の組み直し）に試験の組み立て（`RUSTFLAGS=--cfg ashiato_test_build`）のサーバを使うと書いた

## R19. 更新と走らせ直しで使う一時の `hba_file`（`sspi`）が残らないことを、どの Scenario も見ていない
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/distribution/spec.md・design.md D25（仮）
- 根拠: D25（`design.md:151`）は、更新と走らせ直しのたびに `repair` と同じ一時の `hba_file`（`sspi map=repair`）で DB を起こし、管理者として繋ぐ。`repair` には正典 `:1802` の Scenario「repair の後に合言葉なしの入口と一時の番号が残らない」があるが、ADDED の Scenario `dist:14-38` は、更新と走らせ直しの後の接続の規則を見ていない
- kind: technical
- 提案: ADDED に「更新・走らせ直しの後、接続の規則に `scram-sha-256` でない行が無く、一時の接続の規則のファイルが無く、DB の待ち受けは `127.0.0.1:55400` だけ」の Scenario を足し、Task 10 で見る
- 処置: fixed specs/distribution/spec.md — ADDED に「一時の接続の規則のファイルを消し、いつもの形で起こし直す」と Scenario「更新と走らせ直しの後に、合言葉なしの入口と一時の番号が残らない」を足し、Task 10 で見る

## R20. deep.md に、escalated の R がどの Q になったかの「出所」が無く、review_triage が落ちる
- 成果物: openspec/changes/st30-daily-weekly-backup/deep.md
- 根拠: `review_triage.py` が `deep.md R1〜R5・R8〜R12: escalated なのに deep.md に R<n> が無い` を出す（10 件・rc=1）。`scripts/review_triage.py:642-644` は deep.md に R の番号があるかを見る。答えを受けた後の change の deep.md は、Q ごとに「出所: review/deep.md R<n>」を持つ（`openspec/changes/archive/2026-11-14-st57-update-notice/deep.md:8`・`openspec/changes/st59-change-password-from-web/deep.md:9`）。第 1 回の deep.md を書く `.harness2/scripts/deep_draft.py:286-295` は、問い・答えの行だけを書き、出所の行を書かない。そのため ST30 の `deep.md:5-48` には出所が 1 つも無い（この FAIL は先読みの形から来ている）
- kind: technical
- 提案: 各 Q に「出所: review/deep.md R<n>」の行を足す。review/deep.md の処置の行から引いた対応は、R1・R9→Q1、R4・R11→Q5、R2→Q7、R3→Q8、R5→Q9、R8・R12→Q4、R10→Q6（fixed の R6・R7 は Q2）。record が書き換えるときに落ちないよう、`deep_draft.py` の方で出すかを harness2 側で決める
- 処置: fixed deep.md — Q ごとに「出所: review/deep.md R<n>」を足した（R1・R9→Q1、R6・R7→Q2、R8・R12→Q4、R4・R11→Q5、R10→Q6、R2→Q7、R3→Q8、R5→Q9）。deep_draft.py が第 1 回に出所を書かないことは harness2 側の課題として残る

## R21. 配布の空きの見積もり（40 GB）が、バックアップの置き場を数えていない
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/distribution/spec.md（正典との関係）
- 根拠: 正典 `:2045` は、初年度の見積もり 40 GB より空きが少なければ知らせる。ST30 の最初の完全は原本の置き場を丸ごと写し（元の原本とは共有しない。`dd:11`。`deep-questions.json:126` の Q3 の context では、画像は写真と動画を合わせた約 29 GB のうちの画像のぶん）、DB の物理の完全も 5〜6 回分になる。C4 の余白（`dd:242`。20 GB 以上）が残らなければ、黙って取らない（Q5 の推奨は状態の口だけ）。本人の C: は測っていない（premises P12）
- kind: premise
- 提案: GO 資料の Q5（か Q8）の context に、最初の完全に要る空き（原本の置き場 1 つ分 + DB × 6 + 余白）を数で出す。インストールの見積もりを直すなら、distribution の MODIFIED に入れる（R1 と同じ節）
- 処置: escalated — 第 1 回の Q8 はまだ答え待ちなので、Q8 の context に最初の完全に要る空き（原本の置き場 1 つ分・DB の写し・余白）と、C: の空きを確かめていないことを足して本人に渡す（deep.md の Q8 の出所に R21）。design の Risks にも書いた

## R22. premises の前書きが、上げた後の P8 の確かさを写していない
- 成果物: openspec/changes/st30-daily-weekly-backup/premises.md
- 根拠: `premises.md:6`「Q1 の消す単位は P8（増分の鎖の形。確かさ 2）に依る」。同じ表の P8（`premises.md:19`）は 4 に上がっている（`premises.md:8` も「P2・P8 を 4 へ上げた」と言う）
- kind: technical
- 提案: `premises.md:6` の「確かさ 2」を 4 に直し、P8 が誤りだったときに備えた文が要るかを見直す

---

## 観点ごとの該当なし・確かめた範囲

- 観点 1: R3・R6・R13 のほかは該当なし。確かめた範囲: Q1〜Q9 の推奨と D12〜D20 を、spec の Requirement・Scenario と 1 件ずつ突き合わせた（Q1 30 日・鎖ごと・最新の 1 組／Q2 増分・組み直し／Q3 共有／Q4 2:00・日曜・10 分・1 回／Q5 口とログ／Q6 申し送り（Task 8）／Q7 時計／Q8 置き場の場所／Q9 写さないもの）。第 1 回の先読みなので、「当初案を覆したもの」と「要件へ戻すもの」はまだ無い（proposal `:29-30` も record の段に回している）
- 観点 3（実装の名前が specs に入っていないか）: 該当なし。確かめた範囲: 2 つの spec に関数名・crate 名・列名は無い。`summarize_wal`・`ashiato_backup`・`settings\server.json`・`GET /backup-status`・`.incoming` は、正典が既に使っている DB の設定・役割・置き場・口の名前と同じ層の語である。Capabilities と `specs/` のディレクトリは一致する（data-durability ADDED 11・distribution ADDED 1）。INDEX の distribution への前倒しには理由の節がある（`docs/stories/INDEX.md:114-116`）。design に置かれた観測できる振る舞いは R5・R10・R14 に書いた
- 観点 5: check_chain の観点 8（作り直しとの一致）は通っている（chain: OK）。R6・R7・R8 のほかに、satisfies に無い要件を specs が満たそうとしているものは無い（FR-109・FR-110 は導出元として引くだけで、distribution への前倒しには INDEX に理由がある）
- 観点 6: 該当なし（この回は `spec --draft`。`--answers` ではない）

観点 7: 該当なし（spec_overlap.py candidates が 0 件）
- 処置: fixed premises.md — 前書きの P8 を確かさ 4 に直し、実測で間の増分を抜くと組み直せないことを確かめたと書いた


---

# spec --answers Q8 の確かめ（2026-11-28）

対象は `git diff HEAD -- openspec/changes/st30-daily-weekly-backup docs/stories/stories.json`（未 commit。design・proposal・premises・tasks・2 つの spec・base/distribution.md・stories.json）。
観点 6 が主で、ほかの観点はこの差分にだけ当てた。

## 機械の検査（写し）

- `openspec validate st30-daily-weekly-backup --strict` → `Change 'st30-daily-weekly-backup' is valid`
- `python3 scripts/check_chain.py .` → `chain: OK (0 件 / 未回収 0 件 / warn 1 件)`（warn は `SHALL が 2 つ以上ある FR 1 件: FR-109`。★ 2026-11-28 で SHALL に「ただし」を足した文の形による）
- `python3 scripts/check_scenarios.py . st30-daily-weekly-backup` → `scenarios: FAIL (担保なし 93 件 / 名無しの確認待ち 0 件)`。93 件はどれもこの change が足した Scenario で、上流の段ではまだ印が無いのが当たり前（tasks.md:17 の 93 本と一致する）
- `python3 scripts/review_triage.py . st30-daily-weekly-backup` → `triage: OK`（指摘 37 件 / 仮決め 3 件 / 要件へ戻すもの 1 件）
- `python3 scripts/spec_overlap.py candidates . st30-daily-weekly-backup` → `[]`
- `python3 scripts/provisional.py check …` → D35・D36 は `provisional-review.md に別の席の確かめが無い` で rc=1。これはグラフの provisional_review が後で書くもので、今は指摘にしない
- MODIFIED の 8 本を、正典 `openspec/specs/distribution/spec.md` と `base/distribution.md` の同じ名前の Requirement と突き合わせた（Python で節を切り出して diff を取った）。base と正典の違いは「インストールの最後に、携帯から届く経路と置き場の空きを知らせる」の末尾の空行だけ。
  change の側の違いは、★ ST30 の行、「ただし…」の文、「消すと、選んだバックアップの置き場の場所も示し、その組は残る」と「repair の後に…」の 2 本の Scenario、それに前の版から続く 3 つの道具の文だけ。既存の Scenario 49 本のうち、文が変わったのは `Windows の配布物にインストーラと PostgreSQL が入り、管理画面は入らない` の 1 本だけだった

## R23. `repair` で選んだ置き場の設定は残らないのに、spec は「`repair` で変えない」と言う。手で戻す手順の後は、黙って既定の置き場に戻る
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/distribution/spec.md
- 根拠: `specs/distribution/spec.md:83`「走らせ直し・更新・`repair` で、選んだ置き場の設定を変えない」。一方、`repair` が走るのは「WHILE DB の置き場に DB があり、設定のファイルが無い」とき（`:231`）で、選んだ置き場の鍵 `ASHIATO_BACKUP_CHOSEN_DIR`・`ASHIATO_BACKUP_CHOSEN_ID` は `settings\server.json` にしか無い（design D34（仮）`design.md:218`）。`repair` が始まる時点で鍵は既に失われている。
  Task 7.1（`tasks.md:84`）の戻す手順は「繋げなければ `server.json` を退けてインストーラの `repair`」なので、戻した後のサーバは選んでいない状態になる。状態の口の `chosen_unavailable` は「選んでいなければ空」（`data-durability/spec.md:407`）なので、何も出ない。
  Scenario は `走らせ直しても、選んだ置き場の設定は変わらない`（`:132`）だけで、更新と `repair` の場合が無い
- kind: technical
- 提案: 本文を「走らせ直しと更新は変えない。`repair` で設定を作り直した後は、選んだ置き場が外れたことと `backup-dir` で選び直す手順を出力に示す」の形に直す（作り直しで鍵を守る別の経路を設けるなら、その D<n> を足す）。それを見る Scenario を足し、Task 7.1 の手順と検証に、戻した後に `backup-dir` で選び直すことを入れる。更新の場合の Scenario も 1 本足す
- 処置: fixed D34 仮 — 本文を「走らせ直しと更新は変えない。`repair` は選んだ置き場を持たない設定を作り、`backup-dir` で選び直す案内を示す」に直し、Scenario「更新しても、選んだ置き場の設定は変わらない」「repair で設定を作り直すと、置き場の選び直しを示す」を足した。Task 7.1 の手順と検証、Task 12 に入れた

## R24. 前に使ったフォルダ（印と組が既にある）を選び直したときの振る舞いが決まっていない。保持を当てる側を選ぶと、前の組を消すことになる
- 成果物: openspec/changes/st30-daily-weekly-backup/design.md（D34（仮）・D36（仮））・specs/data-durability/spec.md・specs/distribution/spec.md
- 根拠: D34（仮）の流れ（`design.md:218`）は `sets` を「作る」→ ACL を付ける →「印 `place.json` を置く」の順で、`ashiato-backups\sets` と `place.json` が既にあるフォルダの扱いを述べていない。
  D36（仮）は「前に選んでいた置き場の組は消さない」と言うが、E → F → E と戻ると E はまた「今選んでいる置き場」になる。その下の古い組は 30 日の保持の対象になる（`data-durability/spec.md:454`）。
  さらに `IF 作った組の置き場に権限を付けて読み返し…THEN … 作ったフォルダと印を消し`（`distribution/spec.md:80`）は、既にあった `sets` への ACL の付け替えに失敗したとき、何を消すのかが読めない。
  R23 の `repair` の後の選び直しも、この場合に当たる
- kind: technical
- 提案: 印と組が既にあるフォルダを選んだときの振る舞いを D<n>（仮）で決め、Scenario にする。失わない側は「印の `id` を引き継ぎ（無ければ新しく作り）、既にある組には触らない。付け替えに失敗したら、前からあったものは消さない」。
  前の組を保持の対象に戻す側を選ぶなら、組が消えるので台帳に載せる（または問いにする）
- 処置: fixed D36 仮 — 印を選ぶたびに新しく置き、各組の目録に置き場の印を書いて、今の印を持つ組だけを鎖と保持の対象にする（失わない側: 選び直す前の組には触らない）。読み返しが食い違ったら、この回に作ったものだけを消す。Scenario「同じフォルダを選び直す前の組は、保持で消えない」「前に使ったフォルダを選び直すと、印は新しくなり、前の組は残る」「前からある置き場で権限の読み返しが食い違っても、前の組は消さない」を足した

## R25. Task 10 の検証にある `check_scenarios.py … rc=0` は、後ろの Task 11・12 が担保する 20 本に依る
- 成果物: openspec/changes/st30-daily-weekly-backup/tasks.md
- 根拠: `tasks.md:114` の Task 10 の検証は `python3 scripts/check_scenarios.py . st30-daily-weekly-backup` rc=0 を求める。今回の差分で、その後ろに Task 11（`tasks.md:117`）と Task 12（`:124`）を足した。この 2 つは Q8 の 20 本の Scenario の印を置く Task なので、Task 10 を順に進めると Task 11・12 より前に rc=0 にはならない
- kind: technical
- 提案: Task 11・12 を Task 10 の前に移すか、Task 10 の `check_scenarios.py` の検証を最後の Task（12）にだけ置く
- 処置: fixed 10.1 — Task 10 の検証から `check_scenarios.py` を外し、Q8 の印を置く Task 12 の最後にだけ置いた

## R26. 状態の口に足した欄（どちらの置き場か・読める置き場の分の数・選んでいないときは空）を、どの Scenario も見ていない。`place` の語は design にしか無い
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/data-durability/spec.md
- 根拠: `data-durability/spec.md:407` の本文は、次の欄を足した: 「最後に取れた組（…既定の置き場か選んだ置き場か）」「残っている組（…その回に読める置き場の分）」「最後に選んだ置き場に届かなかった回（時刻。選んでいなければ空）」。
  ところが、この Requirement の Scenario は今回 1 本も増えていない（diff の `@@ -404` の節）。値の語 `default` / `chosen` は design D28（仮）（`design.md` の D28）にだけあり、spec は同じ Requirement の失敗の種類（`:408`）や消さなかった理由のようには語を挙げていない。
  Task 11 の「`GET /backup-status` の `place` と `chosen_unavailable` を 1 本ずつ」（`tasks.md:121`）は、名前の付いた Scenario を持たない
- kind: technical
- 提案: 本文に `place` の語（`default` / `chosen`）を `:408` と同じ形で挙げる。「選んだ置き場に取れた後は `chosen`」「選んでいなければ届かなかった回の欄は空」「選んだ置き場が読めない回の組の数は既定の置き場の分だけ」の Scenario を 1 本ずつ足し、Task 11 が名指す
- 処置: fixed D28 仮 — 本文に置き場の語 `default` / `chosen` を挙げ、Scenario「選んだ置き場に取れた後は、状態の置き場が chosen になる」「置き場を選んでいなければ、届かなかった回の欄は空」「選んだ置き場が読めない回の組の数は、既定の置き場の分だけ」を足し、Task 11 が名指す

## R27. 「届かない回は既定の置き場に取る」の Scenario が 3 つの主張を束ねている。「書けない」場合と「届かず、C: の空きも足りない」場合の Scenario が無い
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/data-durability/spec.md
- 根拠: `data-durability/spec.md:467` の THEN は「組は既定の置き場に完全として取れ」「状態の口とログに届かなかった時刻が出て」「失敗の種類は残らない」の 3 つを束ねていて、どれか 1 つが通るだけで緑になりうる。
  `:452` の IF は「書けない」を挙げているが、フォルダが無い場合（`:467`）と印が合わない・無い場合（`:473`）の Scenario しか無い。何をもって「書けない」とするか（試しに書いて消すのか、権限を読むのか）も書かれていない。
  `:412` の「失敗に数えない（その回の組は既定の置き場に取れる）」は、C: の空きが足りない回には偽になる（D35（仮）の費用、`design.md` の D35「足りなければ空きの守り（D4）が取らずに `no_space` を残す」）。その回に `chosen_unavailable` と `no_space` の両方が残ることを見る Scenario が無い
- kind: technical
- 提案: `:467` を「既定の置き場に完全として取れる」「届かなかった時刻が状態とログに出る」「失敗の種類が残らない」に分ける。
  「書けない」は測り方（例: 印は合うが書き込みが断られる）を本文に書いて Scenario を 1 本足す。「届かず、C: の空きも足りない回は `no_space` が残り、届かなかった時刻も出る」を 1 本足し、`:412` の括弧を「既定の置き場に取りにいく」に直す
- 処置: fixed D35 仮 — Scenario を 3 本に分け、「書けない」を試しのファイルを書いて消すことが断られる、と本文と D35 に書き、「印は合うが書けない…」「…既定の置き場の空きも足りなければ、どちらも残る」を足した。本文の括弧を「既定の置き場に取りにいき、そこで取れなければ、その失敗だけを残す」に直した

## R28. 「選んだ置き場が読めない回は、既定の置き場の最後の鎖を消さない」は、その回に既定の置き場へ組が取れたかを決めていない。THEN が今日の組だけで真になる
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/data-durability/spec.md
- 根拠: `data-durability/spec.md:497` の GIVEN は「既定の置き場の組はどれも 40 日より前で、選んだ置き場のフォルダが無い」、WHEN は「回が終わる」。
  D35（仮）と `:452` によれば、この回は既定の置き場に今日の組（完全）を取る。そうなると既定の置き場の「最も新しい完全とそれに続く増分」は今日の組なので、THEN は 40 日より前の鎖が消えても真になる。題の「最後の鎖を消さない」を、この Scenario では確かめられない
- kind: technical
- 提案: GIVEN に「既定の置き場の空きも足りず、その回は取れない」を足して THEN を「40 日より前の鎖の組が全部残っている」にするか、取れた場合の期待（40 日より前の鎖を消すのか）を決めて Scenario を 2 本に分ける
- 処置: fixed specs/data-durability/spec.md — GIVEN に「既定の置き場の空きが足りずにその回は取れない」を足し、THEN を「40 日より前の最も新しい完全とそれに続く増分の組は全部残っている」にした

## R29. 戻った回の増分（同じ置き場の 1 つ前の組に依り、鎖は置き場をまたがない）に Scenario が無い。間に別の置き場へ取った後の `--incremental` を、本物の PostgreSQL で確かめていない
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/data-durability/spec.md・premises.md・tasks.md
- 根拠: `data-durability/spec.md:453`「増分の組を、同じ置き場の 1 つ前の取れた組に対して取り、その置き場に取れた組が無ければ完全を取る」。Scenario は後ろの枝（`置き場を替えた後の最初の回は完全を取る`）だけで、前の枝（選んだ置き場に戻った回の増分が、間に既定の置き場へ取った組でなく、選んだ置き場の 1 つ前の組に依る）が無い。
  D35（仮）は「選んだ置き場に戻った回も、その置き場の 1 つ前の組に対する増分」と言う。しかし、間に別の置き場へ `pg_basebackup` の完全を取った後で、古い `backup_manifest` に対して `--incremental` を取り、`pg_combinebackup` で組み直せることは、premises の P2・P8（直線の鎖だけを実測した）にも Task 8（`tasks.md:91-95`。置き場は 1 つ）にも無い。Task 11 は偽の `pg_basebackup` で試す（`tasks.md:121`）
- kind: premise
- 提案: Scenario「選んだ置き場に戻った回は、その置き場の 1 つ前の組に対する増分を取る」を足す。P2 と同じ使い捨ての `postgres:17` で「完全 A → 別の場所に完全 B → A に対する増分 → `pg_combinebackup` A + 増分」を試して premises に載せ、Task 8 の台本にもこの形を 1 本足す
- 処置: rejected: 前提は成り立つ —— `postgres:17.6` の使い捨ての DB（`summarize_wal = on`）で、1,000 行 → 完全 A → 500 行 → 別の場所に完全 B → 250 行 → `pg_basebackup --incremental=/b/A/backup_manifest` → `pg_combinebackup /b/A /b/I -o /b/R` → `pg_verifybackup /b/R`（verify-ok）→ 組み直した DB を起こして `select count(*) from t` = 1750 を実測した（2026-11-28。premises.md P16・確かさ 4）。抜けていた Scenario「選んだ置き場に戻った回は、その置き場の 1 つ前の組に対する増分を取る」は足し、Task 8（本物）と Task 11（偽の道具）が名指す

## R30. 選ばせない置き場の Scenario に、ネットワークのドライブとプログラムの置き場の中が無い。権限を付けられないファイルシステムは、差し込みでしか試さない
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/distribution/spec.md・tasks.md
- 根拠: `distribution/spec.md:79` の IF は「ネットワークの場所（`\\` で始まる・ネットワークのドライブ）・状態の置き場かプログラムの置き場の中」を断る。ところが Scenario `ネットワークの場所と、状態の置き場の中は選ばせない`（`:105-107`）が試すのは `\\nas\keep`・`keep`・`C:\ProgramData\ashiato\keep` だけで、ドライブの文字を割り当てたネットワークのドライブと `C:\Program Files\ashiato\…` が無い。
  Task 12 の単体の試験（`tasks.md:128`）も、ネットワークのドライブの判定を挙げていない。`権限を付けられない置き場は選ばせない`（`:100`）は試験の組み立ての差し込みで食い違わせるだけで、P15（確かさ 1。FAT32 / exFAT が ACL を持たない）は確かめる道が無いまま残る
- kind: technical
- 提案: Scenario にネットワークのドライブ（`DriveType` が `Network` と見せる差し込みでよい）とプログラムの置き場の中の場合を足し、Task 12 の試験の一覧にも足す。Task 12 で VHD を使うなら、exFAT で作った VHD に `backup-dir` を当てて断ることを 1 本見て、P15 を上げる
- 処置: fixed 12.1 — Scenario にプログラムの置き場の中とネットワークのドライブ（差し込みで種類を見せる）を足し、Task 12 の試験の一覧にも足した。Task 12 で exFAT の VHD に当てて断ることを 1 回見て P15 を上げる手順を足した（見られなければ P15 は 1 のまま。決定は読み返しに依るので P15 に依らない）

## R31. 「状態の置き場と同じ権限」が、何と比べるのかが読めない。状態の置き場の根は 2 つのサービスが書け、組の置き場はサーバだけが書ける
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/distribution/spec.md・specs/data-durability/spec.md・design.md（D37（仮））
- 根拠: 正典の「状態の置き場は、2 つのサービスのアカウントだけが書け…」（change の MODIFIED、`distribution/spec.md` の該当節）は、根に「2 つのサービスのアカウントに読み書き」を付け、DB の置き場以外は「サーバのサービスのアカウントだけが書ける」とする。
  新しい本文 `:77`・`:80` は「状態の置き場と同じ権限を付け」「状態の置き場と同じ権限になっていない…なら断る」と言う。一方 Scenario `選んだ置き場の権限は状態の置き場と同じになる`（`:95`）の THEN は「書きを持つのはサーバのサービスのアカウントだけ」で、根の権限とは違う。
  D37（仮）の「項目が同じでなければ作ったものを消して断る」（`design.md:240`）を根と比べて作ると、正しく付けた置き場でも断ることになる。
  また data-durability の新しい Scenario `選んだ置き場も、サーバのサービスだけが書け、本人が読める`（`data-durability/spec.md:529-531`）は「選んだ置き場とその下の組の権限」が「親から受け継がず」と言う。組のフォルダが `sets` から受け継ぐ作りでは偽になり、既定の置き場の同じ Scenario（`:524-527`。組の置き場だけを読む）とも揃っていない
- kind: technical
- 提案: 本文と D37 の比べる相手を「既定の置き場（`backups\sets`）と同じ権限」と書く。data-durability の新しい Scenario は、既定の置き場の Scenario と同じく「組の置き場」の権限だけを読む形にするか、組のフォルダは受け継いでよいと書き分ける
- 処置: fixed D37 仮 — 比べる相手を既定の置き場（`backups\sets`）と書き、本文・D34・D37・Task 12 を揃えた。data-durability の Scenario は選んだ置き場（`ashiato-backups\sets`）の権限だけを読み、既定の置き場の権限と同じ項目であることを見る形にした

## R32. 台帳の D36 の行に、置き場をまたいで「最新の鎖」を読み替えたこと（選んだ置き場に新しい鎖があれば、既定の置き場の最後の鎖も消す）が無い
- 成果物: openspec/changes/st30-daily-weekly-backup/provisional.jsonl
- 根拠: D36（仮）の本文（`design.md` の D36）と `data-durability/spec.md:454` は、D5（仮でない。defaults.md C5）と正典になる保持の Requirement（`:229`「最新の完全とそれに続く増分の組を、期間を過ぎても消さない」）を 2 つの置き場にまたいで読み、残すのは 2 つの置き場の中で最も新しい鎖だけにしている。
  Scenario `選んだ置き場に新しい鎖があれば、既定の置き場の最後の鎖も期間を過ぎて消える` が、その結果として既定の置き場（C:）の組が 0 になることを決める。台帳の D36（`provisional.jsonl:2`）の `chosen` は「前の置き場の組は消さない…既定の置き場には保持を当て続ける」だけで、この読み替えを持たず、`rests_on` は `["D19", "D12"]` で D5 が無い。確認バッチで人間が見るのは台帳の文なので、この点が見えない。
  選んでいないときの振る舞いは変わらない（置き場が 1 つなので、D5 のまま）
- kind: technical
- 提案: D36 の行の `chosen` に「最新の鎖は読める 2 つの置き場をまたいで 1 つだけ残す（選んだ置き場に新しい鎖があれば C: の組は 0 になりうる）」を、`cost` に「外付けを失うと C: に組が残っていない日がある」を足し、`rests_on` に D5 を足す
- 処置: fixed provisional.jsonl — D36 の `chosen` に 2 つの置き場をまたいで最新の鎖を 1 つだけ残すこと（C: の組が 0 になりうる）、`cost` に外付けを失うと C: に組が無い日があること、`rests_on` に D5 を足した。design D36 にも同じことを書いた

## R33. backup-dir の口について本文だけが言うこと（管理者の確認は 1 回・組を写さず動かさず消さない）を、Scenario が見ていない
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/distribution/spec.md
- 根拠: `distribution/spec.md:77`「管理者の確認（UAC）を 1 回出し」、`:82`「置き場を選ぶ口で、組を写さず・動かさず・消さない」。9 本の Scenario のうち、前の組が残ることを見るのは選び直しの場合（`選び直すと前の置き場の場所を示し、前の組は残る`）だけ。
  既定の置き場から初めて選ぶ場合に、既定の置き場の組が残ること、新しい置き場に組が写されないこと、起こし直しの命令がちょうど 1 つであること（正典の `上がっていない状態から開くと、管理者に上がる起こし直しは 1 回だけ` と同じ形）を見る Scenario が無い。Task 12 の試験の一覧（`tasks.md:128`）にも無い
- kind: technical
- 提案: 「既定の置き場から選ぶと、既定の置き場の組は残り、選んだ置き場は空で始まる」「backup-dir の起こし直しの命令は 1 つ」の 2 本を足し、Task 12 が名指す
- 処置: fixed specs/distribution/spec.md — Scenario「既定の置き場から選ぶと、既定の置き場の組は残り、選んだ置き場は空で始まる」「backup-dir の管理者に上がる起こし直しは 1 回だけ」を足し、Task 12 が名指す

## R34. 置き場の Requirement の名前「…状態の置き場の決まった場所に置き…」が、本文（選んだ置き場は状態の置き場の外）と食い違ったまま正典に入る
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/data-durability/spec.md
- 根拠: `data-durability/spec.md:445` の名前は「拠点内の組は状態の置き場の決まった場所に置き、系統で分ける」。本文 `:448` は、選んでいれば「選んだフォルダの `ashiato-backups\sets`」に置く。go.json がこの名前を 7 か所で引くので、名前を変えなかった（呼び出し元の説明）。archive の後、正典の見出しが中身と逆のことを言う
- kind: technical
- 提案: 名前を「拠点内の組は既定の置き場か本人が選んだ置き場に置き、系統で分ける」の形に直し、go.json の refs を同じ commit で直す（合意の digest が変わるなら、その扱いを呼び出し元が決める）。直さないなら、理由を proposal に 1 行書く
- 処置: rejected: 名前を変えると、本人の答え（Q8）を refs に持たない go.json の点も直すことになる（`openspec/changes/st30-daily-weekly-backup/go.json:71`・`:894`・`:1289`・`:1755`・`:2556` がこの名前を引き、Q8 を refs に持つのは `:819`・`:2488` だけ）。答えに依らない変更として合意を引き継げなくなる。本文は既定の置き場と選んだ置き場を書き分けた（`specs/data-durability/spec.md` の同じ Requirement）ので、振る舞いの読み違いは起きない。理由を `proposal.md` の Impact に書いた

## R35. tasks.md の Scenario の数え方が 1 本ずれている（MODIFIED の文を変えていない既存の Scenario は 48 本）
- 成果物: openspec/changes/st30-daily-weekly-backup/tasks.md
- 根拠: `tasks.md:18`「ほかの既存の Scenario（47 本。Q8 の答えで MODIFIED に足した 4 本の 27 本を含む）」。MODIFIED の 8 本の Scenario は 51 本で、そのうち正典と同じ名前のものが 49 本、文が変わったのは 1 本（上の機械の検査）なので、文を変えていないのは 48 本（前からの 4 本の 21 本 + 足した 4 本の 27 本）。差分の前の「20 本」も 21 本の数え違いだった
- kind: technical
- 提案: 47 を 48 に直す（20 本の側の数え違いがそのまま残っていた）
- 処置: fixed tasks.md — 48 本に直した

## R36. proposal の Impact で、risky の文が手順書の箇条の行末にくっついている
- 成果物: openspec/changes/st30-daily-weekly-backup/proposal.md
- 根拠: `proposal.md:57` の「**手順書**: `docs/install.md`（…）・`docs/backup-restore.md`。`docs/stories/stories.json` の ST30 の予定のパスに `docs/install.md` を足した**`crates/installer/**` と `tools/release/**` は `tools/lanes.json` の `risky` に当たる**…」。差分の前は、この risky の文はインストーラの箇条にあった。分けたときに句点と改行が抜け、太字の境目も崩れている
- kind: technical
- 提案: risky の文をインストーラの箇条の末尾に戻す（または独立した箇条にする）
- 処置: fixed proposal.md — risky の文をインストーラの箇条の末尾に戻した

## R37. Task 7.1 の検証が、今回足した文（2 つの置き場を見ること・印の場所）を見ていない
- 成果物: openspec/changes/st30-daily-weekly-backup/tasks.md
- 根拠: `tasks.md:84` の 7.1 に「組は既定の置き場か選んだ置き場にあり、1 つの鎖は 1 つの置き場の中で閉じる…両方の置き場を見る」と、戻した印 `backups\restored` を足した。しかし `:87` の検証は `Q6`・`repair` の grep と台本の有無だけで、`ashiato-backups` も `backups\restored` も見ないので、書かなくてもチェックが付く
- kind: technical
- 提案: 検証の `bash -c` に `grep -q "ashiato-backups" docs/backup-restore.md` と、印の場所の grep を足す
- 処置: fixed 7.1 — 検証に `ashiato-backups`・`backup-dir`・`backups\restored` の grep を足した

## R38. 新しい文の「口」が、インストーラのサブコマンドと HTTP のエンドポイントの両方を指している（観点 8。重大度: 低）
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/distribution/spec.md・specs/data-durability/spec.md・design.md
- 根拠: `distribution/spec.md:75` の Requirement の名前「本人はインストーラの口で…」・`:77`「インストーラの口 `ashiato-setup.exe backup-dir <フォルダ>`」・`data-durability/spec.md:448`「インストーラの口で」は、コマンドラインのサブコマンドを指している。同じ change の `data-durability/spec.md:405`・`:407` の「口 `GET /backup-status`」と D28（仮）は、HTTP のエンドポイントを指す。
  `python3 scripts/wording.py` も、新しく書いた `:401`・`:490`・`design.md:218`・`:223` などに「の口 → API / エンドポイント」を出す。正典が既に「`repair` の口」と書いているのは引き継ぎとして指摘しないが、新しい Requirement の名前と本文は読み分けられない
- kind: technical
- 提案: 新しく書いた文では「インストーラのサブコマンド `backup-dir`」「エンドポイント `GET /backup-status`」と書き分ける（Requirement の名前を変えるなら R34 と同じく go.json の refs も直す）
- 処置: fixed specs/distribution/spec.md — 新しく書いた文で、インストーラの側を「サブコマンド `backup-dir`」、HTTP の側を「エンドポイント `GET /backup-status`」に書き分けた（新しい Requirement の名前も「インストーラのサブコマンドで」に。go.json はこの名前を引いていない）。正典から引き継いだ「`repair` の口」は変えていない

## R39. 1 つの置き場を前提にした「その日の組」「前回の取れた回」「通し番号で 1 つ前の組」を、2 つの置き場でどう数えるかが書かれていない
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/data-durability/spec.md・design.md
- 根拠: 次の 3 つの数え方は、置き場が 1 つの前提で書かれている（どれも Q4・Q1・Q7 の答えの部分）。
  - 取り直し: `data-durability/spec.md:120`・`:121` は「その日の組が無い」なら取る。D24（仮）・D33（仮）（`design.md:152`・`:213`）も同じ判定を使う
  - 保持の日付: `:230` は「通し番号で 1 つ前の組の時刻」を使う
  - 時計の守り: `:274`・`:275` は「前回の取れた回」と「通し番号で 1 つ前の組」を使う

  Q8 で足した本文（`:452`〜`:455`）と D35（仮）・D36（仮）は、増分の依る組だけを「同じ置き場の 1 つ前」と決め、この 3 つが置き場ごとか 2 つの置き場を通してかを言わない。
  置き場ごとに数えると、届かずに既定の置き場へ取った日の後で外付けが戻ったとき、60 秒ごとの見直しが「選んだ置き場にその日の組が無い」に当たり、同じ日にもう 1 回取る。2 つの置き場を通して数えると、選んだ置き場が読めない回は、通し番号で 1 つ前の組が読めないことがある。
  どちらの読みでも Scenario が無い
- kind: technical
- 提案: 3 つの数え方を「2 つの置き場を通して数える（その日の組はどちらかの置き場にあれば有る。通し番号は 2 つの置き場を通した番号で、読めない置き場の組は前回に数えない）」の形で D<n>（仮）に決め、本文に 1 文を足す。
  「届かずに既定の置き場へ取った日に外付けが戻っても、その日はもう取らない」の Scenario を足し、Task 11 が名指す
- 処置: fixed D38 仮 — 「その日の組」と「前回の取れた回」は 2 つの置き場を通して（`status.json` の最後の成功で）数え、通し番号・保持の日付・順の食い違いは鎖ごとに数える、を D38（仮）と本文に書いた。Scenario「既定の置き場に取った日に外付けが戻っても、その日はもう取らない」を足し、Task 11 が名指す

## 観点ごとの該当なし・確かめた範囲（spec --answers Q8）

- 観点 1:
  - Q8 の答えが効く先は、deep.md の「当初案を覆したもの」（`deep.md:69-80`）と「要件へ戻すもの」（`:82`）。1 件ずつ当てた。
  - D19 は本人の選択に書き直され、古い「推奨。答え待ち」と「答えが…なら」の枝は消えている。
  - FR-109 は `docs/requirements.md:1024` の SHALL に「ただし…」があり、★ 2026-11-28 訂正が 2 つある。
  - 監査の C2（MODIFIED に状態の置き場・インストール・状態の置き場を固定する、の 3 本）、C3（消す口の Scenario・stories.json の paths の `docs/install.md`・Task 12 の手順書）、C6（`権限を付けられない置き場は選ばせない`・持ち運びの代償の本文・D37 のハードリンク）、C7（data-durability の導出元 `:457`・D22・D32・届かない回）は、どれも差分にあった。
  - 数値の決定（30 日・2:30・10 %・20 GB）は Q8 では足していない。
  - 指摘は R23・R24・R27〜R33・R39
- 観点 3:
  - specs に関数名・crate 名・列名は入っていない（`place.json`・`ashiato-backups\sets`・`chosen_unavailable` は、観測できるファイルの場所とログの語）。
  - design に置いた観測できる振る舞いは、`place` の語（R26）のほかは spec にもある（D34 の出力の文・D35 の状態の欄・D37 の断る条件）。
  - proposal の Capabilities（data-durability ADDED 11・distribution ADDED 2 / MODIFIED 8）は、specs の数（Python で数えた）と一致する
- 観点 4: R25・R35・R37 のほか、Task 11・12 は `-- --list` で 1 本以上（12・8）を確かめるコマンドと終了条件を持ち、Windows の本物は「終わりの条件（CI 待ち）」として書かれている。今回足した 20 本の Scenario の名前は、Task 11・12 の印と一字一句一致した（Python で突き合わせた）
- 観点 5:
  - check_chain の観点 8 は通っている。
  - ST30.md の完了の判定「拠点内に 30 日分が残っており、それより古いものは消えている」は、2 つの置き場への保持（D36）と矛盾しない（前の R6 の record の扱いのまま）。
  - satisfies に FR-109 があり（★ 2026-11-28 で足した）、specs が FR-109 の外を満たそうとしているものは無い
- 観点 6: `review/answers.md` に書いた

観点 7: 該当なし（spec_overlap.py candidates が 0 件）

- 範囲の外で見えたもの（指摘にしない）: design の D12〜D18・D20 の見出しは、まだ「推奨。答え待ち」のまま（`design.md:81`・`:86`・`:92` など）。本人の答えは推奨と同じなので、今回の差分の外で record か次の段が見出しを揃える

---

# R23〜R39 の処置の確かめ（2026-11-28）

## 機械の検査（写し）

- `openspec validate st30-daily-weekly-backup --strict` → valid
- `check_chain.py .` → `chain: OK (0 件 / 未回収 0 件 / warn 1 件)`
- `check_scenarios.py . st30-daily-weekly-backup` → `scenarios: FAIL (担保なし 109 件)`。数は tasks.md:17 の 109 本と一致する（data-durability ADDED 81・distribution ADDED 26・MODIFIED で足した 2）。上流の段なので当たり前
- `review_triage.py . st30-daily-weekly-backup` → `triage: OK`（指摘 54 件 / 仮決め 9 件 / 要件へ戻すもの 1 件）
- この change で足した Scenario 36 本の名前は、どれも tasks.md の Task 8・11・12 のどこかに一字一句ある（Python で突き合わせた）

R23〜R33・R35〜R39 は、処置の行どおりに specs・design・tasks・provisional.jsonl が直っていた。R29 の rejected は、抜けていた Scenario を足し、Task 8 を本物で回し、P16 を確かさ 4 で載せたうえでのもの。前提が成り立つという理由に異論は無い（処置の名前は rejected だが、中身は直っている）。
R34 の rejected も、proposal.md:58 に理由が書かれていて、異論は無い。
直しで新しく出た食い違いを、下に書く。

## R40. 「その日の組」の数え方が、spec は「どちらかの置き場にあれば」、D38（仮）は「`status.json` の最後の成功で見る」で、選んだ置き場が読めない日に違う答えになる
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/data-durability/spec.md・design.md（D38（仮））
- 根拠:
  - `data-durability/spec.md:473`「…2 つの置き場を通して数える（その日の組がどちらかの置き場にあれば、その日はもう取らない）」。
  - D38（仮）（`design.md:244` の節）は「（状態の置き場の `status.json` の最後の成功で見る）」とし、「読めない置き場の組は前回に数えない」とも言う。
  - 月曜 2:00 に選んだ置き場に取れ、10:00 に外付けを外してサーバが起き直した場合を考える。spec の字面では「どちらかの置き場に」その日の組が見えないので、もう 1 回取る。D38 では `status.json` に月曜の成功があるので、取らない。
  - 時計の守りの「前回の取れた回」も、spec は数える元を書いていない。
  - D38 は、置き場を選んでいないときに D9・D15・D18（仮でない）の数え方のまま変わらないかも書いていない（D36 は「選んでいなければ置き場は 1 つで、D5 のまま」と書いた）。
  - Scenario は、外付けが戻った場合（`:553`）だけで、外した場合が無い
- kind: technical
- 提案: 数える元を spec と D38 のどちらかに揃え、もう片方に同じ文を書く（`status.json` に揃えるなら、spec を「最後に取れた回（状態に残した時刻）がその日なら」とする）。D38 に「選んでいなければ D9・D15・D18 のまま」を 1 行足す。「選んだ置き場に取れた日に外付けを外して起き直しても、その日はもう取らない」の Scenario を足す
- 処置: fixed D38 仮 — spec と D38 を「選んでいるとき、その日の組は選んだ置き場で数える」に揃え、選んでいないときは D9・D15・D18 のままと D38 と本文に書いた。Scenario「選んだ置き場にその日の組があれば、その日はもう取らない」（外付けを外して起き直す場合）を足した

## R41. D38（仮）は、外付けが戻った日に取らない側を選んでいる。こちらは C: を失ったときにその日の状態を失う側で、取る側の費用は小さい
- 成果物: openspec/changes/st30-daily-weekly-backup/design.md（D38（仮））・specs/data-durability/spec.md・provisional.jsonl
- 根拠:
  - D38（仮）と Scenario `既定の置き場に取った日に外付けが戻っても、その日はもう取らない`（`data-durability/spec.md:553`）では、月曜の組は既定の置き場（C:）にしか無い。選んだ置き場の鎖は日曜から火曜へ飛ぶ。
  - Q8 の答えの理由は「C: の故障で DB と拠点内の写しを一緒に失わない」（FR-109 ★ 2026-11-28）。月曜の組が C: に在る 30 日のうちに C: を失うと、月曜の日の状態は戻せない。
  - 取る側（戻った日のうちに 1 回、選んだ置き場の 1 つ前の組に対する増分を取る）の費用は、増分 1 つ分の時間と空きで、P16 で組み直せることも確かめた。
  - D38 自身の反転条件（`design.md:249`）がこの代償を書いているのに、D38 は台帳（provisional.jsonl）に無い。確認バッチで人間が見ない。
  - この向きは、R39 の提案（「…外付けが戻っても、その日はもう取らない」の Scenario を足す）で私が書いたもので、提案の誤りだった
- kind: technical
- 提案: 失わない側に替える。D38 を「その日の組が選んだ置き場に無く、その日のうちに選んだ置き場に届くようになったら、1 回だけ選んだ置き場に取る（既定の置き場の組はそのまま）」にし、Scenario `:553` をそれに合わせて書き直す。D33（仮）の 1 日 3 回とどう数え合うかも書く。
  取らない側のままにするなら、D38 を台帳に `cost`（C: を失うとその日の状態が戻らない）つきで載せる
- 処置: fixed D38 仮 — 失わない側（戻った日のうちに選んだ置き場へ 1 回だけ取る）に替え、Scenario を「既定の置き場に取った日に外付けが戻ると、その日のうちに選んだ置き場へ 1 回だけ取る」に直した。provisional.jsonl に D38 を費用つきで載せた

## R42. R31 の直しが 2 本の Scenario に届いていない。もう 1 本の Scenario の名前が「状態の置き場」を別の意味で使っている
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/distribution/spec.md・specs/data-durability/spec.md
- 根拠:
  - 本文と D37 は比べる相手を「既定の置き場（`backups\sets`）」に直した（`distribution/spec.md:77`・`:80`）。しかし Scenario の名前 `選んだ置き場の権限は状態の置き場と同じになる`（`:96`）と、`権限を付けられない置き場は選ばせない` の WHEN「権限を読み返すと状態の置き場と違う置き場」（`:103`）は、まだ「状態の置き場」と言う。
  - `data-durability/spec.md:422` の名前 `選んだ置き場に取れた後は、状態の置き場が chosen になる` の「状態の置き場」は、状態の口の「置き場」の欄を指している。しかしこの change では「状態の置き場」は `C:\ProgramData\ashiato` の決まった呼び名で、読み違える
- kind: technical
- 提案: `:96` を「選んだ置き場の権限は既定の置き場と同じになる」、`:103` を「既定の置き場と違う」に、`:422` を「選んだ置き場に取れた後は、状態の口の置き場の欄が chosen になる」に直す（tasks の印も同じ字に直す）
- 処置: fixed specs/distribution/spec.md — Scenario 名を「選んだ置き場の権限は既定の置き場と同じになる」、WHEN を「既定の置き場（`backups\sets`）と違う置き場」に、data-durability の Scenario 名を「選んだ置き場に取れた後は、最後に取れた組の置き場が chosen になる」に直し、Task 11・12 の印も直した

## R43. 今の印を持たない組（同じフォルダを選び直す前の組）を、状態の口の「残っている組」と余白の見込みに数えるかが書かれていない
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/data-durability/spec.md
- 根拠:
  - R24 の直しで、同じ `ashiato-backups\sets` の中に、今の印を持つ組と持たない組が並ぶようになった（`data-durability/spec.md:475`・D36（仮））。
  - 状態の口の「残っている組（数・大きさの合計。その回に読める置き場の分）」（`:407`）と Scenario `状態の組の数と大きさの合計は、置き場の組と合う`（`:440`）は、今の印を持たない組を数えるかを言わない。
  - 今の印を持たない組は保持で消えないので、数えなければ、本人は置き場が減らない理由を状態から読めない。
  - 余白の確かめ（ドライブの空きで見る）は実物の空きを見るので影響しない
- kind: technical
- 提案: 本文に「残っている組は今の印を持つ組だけを数える」か「今の印を持たない組も数える」のどちらかを書き、Scenario を 1 本足す（数えないなら、今の印を持たない組の数を別の欄に出すかも決める）
- 処置: fixed D36 仮 — 状態の「残っている組」は今の印を持つ組だけを数える、を本文と D38 に書き、Scenario「今の印を持たない組は、状態の組の数に数えない」を足して Task 11 が名指す

## 観点ごとの該当なし・確かめた範囲（処置の確かめ）

- 観点 1・6:
  - 直しで足した D38（仮）、D34（仮）の `repair` の扱い、D35（仮）の「書けない」、D36（仮）の置き場の印、D37（仮）の比べる相手は、どれも design の（仮）の節の中身として書かれている。spec の対応する文と Scenario もある（R40・R42 の食い違いを除く）。
  - Q1〜Q7・Q9 の推奨で書いた Requirement の本文は、この直しでも変わっていない。ただし、D36 は D5 を、D38 は D9・D15・D18 を、2 つの置き場にまたがって読む
- 観点 4:
  - Task 10 の検証から `check_scenarios.py` が外れ、Task 12 の最後にある（R25）。
  - Task 8 の `--list` の数（9 以上）、Task 11（22 以上）、Task 12（12 以上）は、それぞれの名指しの数と合う。
  - Task 7.1 の検証は `ashiato-backups`・`backup-dir` を見る
- 観点 7: 該当なし（spec_overlap.py candidates が 0 件。前の回から変わっていない）
- 観点 8: R42 のほかは、新しく書いた文でサブコマンドとエンドポイントが書き分けられている

---

# R40〜R43 の処置の確かめ（2026-11-28）

## 機械の検査（写し）

- `openspec validate st30-daily-weekly-backup --strict` → valid
- `check_scenarios.py . st30-daily-weekly-backup` → `scenarios: FAIL (担保なし 111 件)`。数は tasks.md の計 111 本と一致する（data-durability ADDED 83・distribution ADDED 26・MODIFIED で足した 2）。上流の段なので当たり前
- `review_triage.py . st30-daily-weekly-backup` → `triage: OK`
- この change で足した Scenario 38 本の名前は、どれも tasks.md にある。古い字（「どちらかの置き場」「外付けが戻っても」「状態の置き場が chosen」「権限は状態の置き場と同じ」「状態の置き場と違う置き場」）は、specs・design・tasks・proposal のどこにも残っていない

R40〜R43 は、処置の行どおりに直っていた。
- D38（仮）は、選んでいないときは D9・D15・D18・D24・D33 のまま、と書いた。外付けが戻った日に 1 回取る側に替えた。台帳に費用つきで載っている（`provisional.jsonl` の D38）。
- Scenario 名の直し（R42）と、今の印を持たない組を数えないこと（R43）は、spec と Task 11・12 にある

## R44. 「その日の組を選んだ置き場で数える」は、選んだ置き場が読めない回に何を見て数えるかを書いていない
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/data-durability/spec.md・design.md（D38（仮））
- 根拠:
  - `data-durability/spec.md:479`「置き場を選んでいるとき、取り直しの『その日の組』を選んだ置き場で数える」。
  - Scenario `選んだ置き場にその日の組があれば、その日はもう取らない`（`:567`）は、月曜 2:00 に選んだ置き場に取れた後で外付けを外し、サーバを起こし直す。起き直したサーバは選んだ置き場を読めないので、そこにある月曜の組を数えられない。字面のままでは「選んだ置き場にその日の組が無い」になり、D35 で既定の置き場に取ってしまう。
  - R40 の前の D38 は「`status.json` の最後の成功で見る」と書いていたが、直しで「その日の組」の項からこの元が外れた（`design.md` の D38、`:247` の項）。今は時計の守りの項にだけ残っている
- kind: technical
- 提案: 本文と D38 に「選んだ置き場が読めない回は、状態に残した最後の取れた回（時刻と置き場 `chosen`）で、選んだ置き場のその日の組を数える」を 1 文足す。Task 11 の試験がこの元を使うことを名指す
- 処置: fixed D38 仮 — 選んだ置き場が読めない回は、状態に残した最後の取れた回（時刻と置き場）で数える、を本文と D38 に書いた

## R45. 外付けが戻った日の 1 回が失敗したときの扱い（D33（仮）の 1 時間空け・1 日 3 回とどう数え合うか）が書かれていない
- 成果物: openspec/changes/st30-daily-weekly-backup/design.md（D38（仮））・specs/data-durability/spec.md
- 根拠:
  - D38（仮）と `data-durability/spec.md:479` は「その日のうちに選んだ置き場へ 1 回だけ取る」と言うが、その 1 回が失敗したら（空きが足りない・書けない）どうするかを書いていない。
  - D33（仮）（`design.md:211`）は、失敗の後は 1 時間空けて 1 日 3 回まで、と決める。2:00 の既定の置き場への回を 1 回目に数えるのか、戻った日の回は別に数えるのかが、どちらにも無い。
  - R41 の提案は「D33（仮）の 1 日 3 回とどう数え合うかも書く」としていたが、処置の行（R41）にも D38 にも、この点が入っていない。
  - Scenario `既定の置き場に取った日に外付けが戻ると、その日のうちに選んだ置き場へ 1 回だけ取る`（`:561`）は、取れる場合だけを見る
- kind: technical
- 提案: D38 に「戻った日の回が失敗したら、D33 と同じく 1 時間空けて、選んだ置き場への回だけで 1 日 3 回まで（既定の置き場への回は数えない）」のような数え方を書く。失敗した後に 1 時間空けることを見る Scenario を 1 本足す
- 処置: fixed D38 仮 — 戻った日の 1 回が失敗したら、D33（仮）と同じく 1 時間空けて 1 日 3 回まで試し、既定の置き場の回の試しと別に数える、を本文と D38 に書き、Scenario「外付けが戻った日の 1 回が失敗したら、1 時間空けて 3 回まで試す」を足して Task 11 が名指す

## 観点ごとの該当なし・確かめた範囲（R40〜R43 の処置の確かめ）

- 観点 1・6: 直しで変わったのは D36（仮）と D38（仮）の中身、それに対応する本文と Scenario だけ。Q1〜Q7・Q9 の推奨で書いた Requirement の本文は変わっていない
- 観点 4: Task 11 の名指しは、足した 3 本と名前を直した 2 本の字と一致する
- 観点 7: 該当なし（spec_overlap.py candidates が 0 件）
- 観点 8: 該当なし（R42 の 3 か所は直った）

---

# R44・R45 の処置の確かめ（2026-11-28）

- 機械の検査:
  - `openspec validate st30-daily-weekly-backup --strict` → valid
  - `check_scenarios.py` → 担保なし 112 件。tasks.md の計 112 本と一致し、上流の段なので当たり前
  - `review_triage.py` → `triage: OK`
- R44: D38（仮）と `data-durability/spec.md` の本文が、処置どおりに直っていた。選んだ置き場が読めない回は「状態に残した最後の取れた回（時刻と置き場）で数える」と書かれ、D38 は `status.json` を名指す
- R45: 次の 3 つが処置どおりに入っていた
  - 本文の IF「その日のうちに選んだ置き場へ取る回が失敗する THEN … 1 時間空けて … この回だけで 1 日 3 回まで（既定の置き場の回の試しの数とは別に数える）」
  - D38 の同じ文
  - Scenario「外付けが戻った日の 1 回が失敗したら、1 時間空けて 3 回まで試す」。Task 11 が名指す（`st30_place_` の本数は 25 以上）
- 新しい R は足さない。直しが作った食い違いも、失う側がある抜けも見つからなかった（確かめた範囲: D38 の全文、置き場の Requirement の本文、取り直しの Requirement の D33 の Scenario との字の関係、Task 11 の名指し）

## R46. 状態の記録を失った次の回は守られるが、その次の回で進む前の組がまとめて消えうる
- 成果物: openspec/changes/st30-daily-weekly-backup/design.md（D50（仮））・specs/data-durability/spec.md・tasks.md 13.1
- 根拠:
  - `spec:278` と D50（`design.md:384`）は「状態の記録が無い、または読めない」ときだけ、組の時刻の間から時計が先へ進んだ回を読み取る。読み取った件を `clock_jumps` に書き戻すとは、どこにも書いていない。
  - 記録は毎回の終わりに書き直される（`run.rs:658`）。失った回が終わると、`clock_jumps` が空の新しい記録ができる。その次の回は「記録が無い」に当たらず、前回からは 1 日で、残す件も無い。
  - たどり: 時計が +40 日進んだ回 → 記録を失う → 次の日の回は残る → その次の日の回は 30 日の規則だけになり、進む前の組を全部消す。
  - Scenario「状態の記録を失っても、時計が先へ進んだ回より前の組は残る」（`spec:382`）は、失った直後の 1 回しか見ない。`deep-questions-r3.json` Q11 の `upstream_miss`（1 回目の回だけで確かめた）と同じ型
  - 読み取りにこの回に取れた組を含めるか・読み取った後に時計が戻っている組があるとき 30 日をどこから数えるか（`spec:277`）も書かれていない。選んだ置き場が読めない間に時計が進み、記録を失ってから選んだ置き場に取れた回では、その回の組を含めなければ間が見えない
- kind: technical
- 提案: D50 に「読み取った件は `clock_jumps` に書き、記録がある回と同じに扱う。読み取りはこの回に取れた組も含め、後の組の時刻が戻っていればそこから数え直す」を足す。`spec:382` の WHEN を 2 回続けて取れた後にするか、2 回目を見る Scenario を 1 本足す
- 処置: fixed D50 — 数え直しの結果を `clock_jumps` に書いて後の回でも使い、この回の組も含めて規則を最初から当てる。Scenario の WHEN を 2 回続けて取れた後にした

## R47. 30 日を過ぎた件を、時計が先へ進んだ回の日付で除くと、時計がすぐ直っても戻らない。本文は「残す」と言う
- 成果物: openspec/changes/st30-daily-weekly-backup/design.md（D50（仮））
- 根拠:
  - D50（`design.md:380`）「30 日を過ぎた件は次の回で除く」。除く回の時計が狂っていても除き、時計が直っても戻す道が無い。数え直し（`spec:277`）は「時計が先へ進んだ回より**前に**戻った」ときだけで、その回より後の正しい日に戻ったときは当たらない。
  - たどり（毎日取れていて、止める前の最後の回は日 −1 の土曜。最も古い鎖は日 −35〜日 −29）: 日 +4 に起こした回が時計が先へ進んだ回（日 −31 以降を含む鎖を日 +33 まで残す）→ 日 +5 の回 → 次の日、時計が 40 日進んで 1 回取れる（日 +46 の時刻。日 +4 の件は 30 日を過ぎたので除かれる）→ 日 +7 に直る（`clock_behind`）→ 日 +8 の回で、日 −35〜日 −29 の鎖の 7 組が消える。
  - 2 つ目の件が残すのは「1 つ前の回の日（日 +5）から 30 日前（日 −25）」以降を含む鎖だけで、日 −35〜日 −29 の鎖を含まない。止める前の最後の回の曜日によっては、その鎖が先に消えていて差が出ない（R49 と同じ）。
  - `spec:275` は「その回の日から 29 日後の日まで消さない」と言う。日 +8 は日 +33 より前なので、本文では残す。D50 のとおりに実装すると本文に反する
- kind: technical
- 提案: 件を除くのを、時計が狂ったと見える回（`clock_ahead`・`clock_behind`）とその数え直しの間はしない、または件は除かず回ごとに「今日が 29 日後の日まで」だけで判定し、除くのは数え直しの対象にならなくなってからにする。Task 13 に「止めた後の 30 日のうちに時計が 1 回だけ進んで直っても、止める前の組が残る」を足す
- 処置: fixed D50 — 除くのは数え方を当てた後だけ・狂ったと見た回では除かない。飛んだ間は 2 日と数え、戻れば数え直す（D52）。Scenario を 1 本足した

## R48. D49（仮）の台帳の `keeps` は「実際の経過で 30 日のあいだ残る」と言うが、30 日のうちに時計がもう一度 30 日を超えて進むと、数日で全部消える
- 成果物: openspec/changes/st30-daily-weekly-backup/provisional.jsonl（D49）・design.md（D49（仮））
- 根拠:
  - D49（`design.md:373-374`）は 30 日を時計の日付で数え、後の回は「前の回のためだけに残っている鎖」を残し直さない。
  - たどり: 時計が +40 日進んだ回（進む前の組を、時計の日 +69 まで残す）→ 進んだまま 10 日毎日取れる → 時計がもう一度 40 日進む（日 +89 の時刻）→ 次の日の回。1 つ目の件は時計の日付で 30 日を過ぎた。2 つ目の件が残すのは、1 つ前の回の日（+49）の 30 日前（+19）以降の鎖で、進む前の組（日 0 より前）は 1 つも入らない。実際には 11 日しか経っていないのに、進む前の 30 日分が全部消える。R47 と同じ前提（止める前の最後の回が日 −1 の土曜）で、時計が進んだまま 2 日目の回（日 +47 の時刻）が来ても、日 +4 の件が残していた鎖は実際の 3 日で消える
  - 台帳の `keeps`「時計が進む前の 30 日分の組が、実際の経過で 30 日のあいだ残る。…何度あっても」は、この筋で偽になる。D49 は「数え直しは実際の経過でも 30 日を下回らない」も書くが、これは時計が戻った場合だけの話
  - Q11 の得は「時計が進んだまま直らなくても、進む前の組がまとめて消えない」。反転条件（`design.md:376`）は、まとめて消えたと分かってから替えるもので、消えた組は戻らない。失わない側（下の提案）があるのに、仮で失う側を選んでいる
- kind: irreversible
- loss: discarded
- 提案: 進んだ幅が 30 日を超える回では、まだ残っている件の数え始めを、その幅だけ後ろへずらす（毎週 3 日止める使い方は幅が 30 日を超えないので、75 日の Scenario は変わらない。PC を 30 日を超えて止めた後は、止める前の件をその分だけ長く残すだけ）。そうしないなら、`keeps`・`cost` をこの筋に合わせて書き直し、別の席の判定に渡す
- 処置: escalated — deep.md 第 4 回 Q14 で本人に返した（別の席が D52 を否とした。`provisional-review.md`）。それまでの処置: 飛んだ間を 2 日と数える側に替えた。残している間に飛んだ間は 2 日とだけ数える。Scenario を 1 本足し、台帳の D49 を取り下げて D52 で載せ直した（design の D49 は D52 に改番）

## R49. Scenario「3 日止めた PC を起こした次の日も、止める前の組は残る」は、止める前の回の曜日によっては、残す規則が無くても通る
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/data-durability/spec.md・tasks.md 13.1
- 根拠: `spec:370-374`。止める前の最後の回を P とすると、P の回の保持は P−30 以降の組を含む鎖を残し、起こした次の日（P+4）の元の規則は P−26 より前で終わる鎖を消す。差が出るのは、土曜で終わる鎖の最後の組が P−30〜P−27 にあるときだけ。P が火・水・木ならその間に土曜が無く、規則が無くても 1 つも消えない（日ごとの表で 7 曜日を数えた: 土・日・月・金は 7 組が消え、火・水・木は 0 組）。GIVEN は曜日を決めていない
- kind: technical
- 提案: GIVEN に「止める前の最も古い鎖は、止める前の最後の回の 30 日前〜27 日前の土曜で終わる」を足すか、止める日を金曜（金曜の組を取って止め、月曜に起こす）と決める
- 処置: fixed 13.1 — 金曜に取って止め、月曜に起こす形に決めた

## R50. 「進む前の組を残している間の回は、消さなかった回に数えない」と「保持を走らせない失敗の回でも `clock_ahead` を残す」が、どの答えにも D にも書かれていない
- 成果物: openspec/changes/st30-daily-weekly-backup/design.md（D49（仮）・D50（仮））
- 根拠: `spec:282` の SHALL と Scenario `spec:352`、`tasks.md:136`。Q11・Q12 の案と補足は `retention_skipped` の数え方を言わない。D18（`design.md:116`）の「失敗した回でも数える」は、残す規則の起点に数える話で、状態に残す理由の話ではない。D42（仮）は「`retention_skipped` は最後に消さなかった回で、後の回が消せても残す」まで。D49・D50 に `retention_skipped` の語は無い。このため `review/answers.md` に `答え以外の変更の決定:` の行を書いていない
- kind: technical
- 提案: D50（仮）に「`retention_skipped` は、時計が先へ進んだ回なら取れたか失敗したかに依らず `clock_ahead` で残し、残している間の回は数えない（理由の語は 3 つのまま）」を 1 行足す。足せば、この 1 点は仮の D の中身になる
- 処置: fixed D50

## R51. 残す鎖と数え直しの言い方が、本文・D49・D5 の間で 2 通りに読める
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/data-durability/spec.md・design.md（D49（仮））
- 根拠:
  - `spec:276` は「30 日前の日以降の組を含む鎖（その時点で 30 日の保持が残す鎖）」と 2 つを同じものとして書く。30 日の保持は、期間を過ぎた最新の鎖も残す（`spec:229`・D5）。失敗が 30 日を超えて続いた後に PC を 3 日止めると、前の読みでは残す鎖が 1 つも無く、後の読みでは最新の鎖が 30 日残る。実装する人が選ぶことになる（前の読みだと、起こして 1 組取れた次の日に、それより前の組が 0 になる。30 日の規則のうちだが、`spec:275` の「その回より前の組を…消さない」とは逆に見える）
  - `spec:277` は「時計が戻った**最初の回**の日から数え直す」。D49（`design.md:375`）は「戻った先がさらに前へ戻れば、また数え直す」。時計が 2 段で直る（+40 日 → +35 日 → 正しい日）と、本文では +35 日の回から、D49 では正しい日の回から数える
- kind: technical
- 提案: `spec:276` の括弧を外すか「（最新の鎖も含む）」と書く。`spec:277` に「さらに前へ戻れば、その回から数え直す」を足す
- 処置: fixed D52 — 残す鎖に期間を過ぎた最新の鎖も含むと書き、さらに前へ戻ればまた数え直すと本文に書いた

## R52. 状態の記録を書けない回が 2 日を超えて続くと、時計が正しくても毎回 `clock_ahead` になり、古い組を消さない（重大度: 低）
- 成果物: openspec/changes/st30-daily-weekly-backup/design.md（D50（仮））・tasks.md 13.1
- 根拠: コードの読みで、走らせて観測していない。D50 は前回を `status.json` の `last_attempt` だけから読む。`run_to` は記録を書けないとログに残して進む（`run.rs:658-660`）ので、`last_attempt` が古い日のまま止まる。余白の守り（20 GB か 10 %）で出るふつうの `no_space` の日は記録を書けるので当たらず、当たるのは状態の置き場のドライブの空きが本当に 0 のときや、書き込みが断られるときだけ（今の `last_success` でも同じ）。失敗の回数は、同じ理由で起きている間は手元でも数えている（D43（仮）、`design.md:313`）
- kind: technical
- 提案: D50 に「記録を書けない回に備え、起きている間は手元の `last_attempt` と `clock_jumps` でも見る」を足すか、しないことを反転条件に書く
- 処置: fixed D50 — 反転条件に書いた（今の last_success と同じ弱さ。手元の値は足さない）

## R53. D23（仮）の反転条件が、Q11・Q12 で本人が選んだ規則そのものを外す形のまま残っている
- 成果物: openspec/changes/st30-daily-weekly-backup/design.md（D23（仮））
- 根拠: `design.md:151`「長く止める使い方で消さない回が続き置き場が溢れると分かったら、『2 日を超えて先』の判定を外し…」。Q11 の答え（D18。本人の選択）は「2 日を超えて先へ進んだ回」を起点にするので、外すと Q11 の規則が無くなる。仮の D の反転で、本人の答えが黙って戻ることになる。今回の差分は D23 の見出しと本文だけを直した
- kind: technical
- 提案: 反転条件を「2 日という数だけを変える。判定を外すのは Q11 を聞き直してから」に直す
- 処置: fixed D23

## R54. Story の完了の判定「それより古いものは消えている」が Q11 の後も変わらず、proposal と design に「答え待ち」が残っている
- 成果物: docs/stories/ST30.md・openspec/changes/st30-daily-weekly-backup/proposal.md・design.md
- 根拠: `docs/stories/ST30.md` の完了の判定と `stories.json` の `done` は「拠点内に 30 日分が残っており、それより古いものは消えている」。R6 の処置は「record の段が `stories.json` → `make_story.py` で直す」だったが、直っていない。Q11 で、PC を 2 日を超えて止めるたびに 30 日のあいだ古い組が残る（Scenario `spec:370`・`spec:376`。毎週止める使い方ではふだんの姿になる）ので、字の食い違いが広がった。`proposal.md:32` は今回触った行なのに「Q1・Q7 は答え待ちなので、record の段で…直し」が残り、`design.md` の D12〜D17・D20 の見出しの「答え待ち」と、今回書き換えた Open Questions「Q1〜Q13 は本人の答えを受けた」が合わない
- kind: technical
- 提案: `stories.json` の `done` を R6 の案に Q11 の例外を足した字に直して `make_story.py` で作り直す（check_chain の観点 8 を通す）。`proposal.md:32` と D12〜D17・D20 の見出しの「答え待ち」を外す
- 処置: fixed proposal.md — `stories.json` の done を直して作り直し、proposal の段を直した。D12〜D17・D20 の見出しは答えの後も推奨のままなので書き換えず、Open Questions に印の意味を書いた

## R55. 2 つの置き場を通した「前回に取りにいった回（失敗も含む）」を、どの Scenario も見ていない
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/data-durability/spec.md
- 根拠: `spec:565` の SHALL（D38 を Q12 で読み替えた本文）。置き場の Requirement に足した Scenario は、進む前の組が残ることだけを見る（`spec` の「選んだ置き場が読めない間に…」）。`spec` の「空きが足りない日が 3 日続いても…」は置き場が 1 つ。片方の置き場での失敗を、もう片方に取る回の前回に数えない実装（置き場ごとの `last_attempt`）でも、全部の Scenario が通る
- kind: technical
- 提案: 「選んだ置き場に届かず既定の置き場に取りにいって 3 日続けて失敗し、4 日目に選んだ置き場に取れた回は、30 日より古い鎖を消す」を 1 本足し、Task 13 が名指す
- 処置: fixed 13.1 — Scenario を 1 本足し、Task 13 が名指す

## R56. 14.1 の検証は `--self-test` の終了コードを見ない（重大度: 低）
- 成果物: openspec/changes/st30-daily-weekly-backup/tasks.md
- 根拠: `tasks.md:146` の `bash -c 'tools/check-st30-handoff.sh --self-test | grep -qx "OK: 6/6"'`。`pipefail` が無いので、rc は `grep` のもの。14.1 の本文「1 通りでも落ちなければ rc≠0」は、`OK: 6/6` を出した後に rc≠0 で終わる台本でも通る
- kind: technical
- 提案: `bash -c 'set -o pipefail; tools/check-st30-handoff.sh --self-test | tail -n 1 | grep -x "OK: 6/6"'` にする
- 処置: fixed 14.1

## R57. D50（仮）の「状態の口」（観点 8。重大度: 低）
- 成果物: openspec/changes/st30-daily-weekly-backup/design.md
- 根拠: `python3 scripts/wording.py` が今回足した行で挙げるのは `design.md:380` の「状態の口には出さない」の 1 か所（ほかの件は前からある行）。同じ行が `docs/openapi.json` と並べて言うので、`GET /backup-status` のことと読める
- kind: technical
- 提案: 「`GET /backup-status` には出さない」と書く
- 処置: fixed D50

## 観点ごとの該当なし・確かめた範囲（spec --answers Q8,Q11,Q12,Q13）

- 観点 1: R46〜R50 のほかは該当なし。確かめた範囲: deep.md「当初案を覆したもの（第 3 回）」の 6 項を 1 つずつ（D18・D23・時計の守りの Requirement の 2 回目の Scenario・tasks の Global Constraints・proposal・ST31 の Q6 の節・D38 と spec の読み替え・D38 のほかの決まりは不変・14.1 と plan-corrections の人間の承認・correction-review.md を書き換えていない）。`spec:129` と `spec:199` の「前回の成功」は取る側（C9）の規則で、Q12 の「時計の守りに限って」の外
- 観点 2: R46・R49・R55 のほかは該当なし。既存の Scenario との突き合わせ: 「時計が戻った後に取った組は…」（直った回の件は、1 つ前の回が 35 日前なので全部の鎖を残す）／「時計が直ってから 31 日経てば…」（直った日から 29 日後まで残り、30 日後の日に元の規則で消える。D49 の言うとおり同じ日）／「2 日ちょうど先」の境（直前が 1 日前なので件が無く消える）／「長く止まっていても…」「空きが足りずに取れなかった回も…」「空きが足りなくても…」／2 つの置き場の保持の 3 本（置き場ごとに組の間は 1 日なので、記録が無くても件を読み取らない）。どれも新しい規則と矛盾しない。29 日後 / 30 日後の 4 本・75 日の 1 本は日ごとにたどって合った（毎週止める使い方で最も古い組は 60 日前。残し直しを許すと 75 日を超えるので、規則の有無で変わる）
- 観点 3: 該当なし（確かめた範囲: spec に足した文に関数名・列名は無い。`clock_ahead` は前からある状態の語。D49・D50 の観測できる振る舞いは `spec:275-278`・`spec:568` にある。R50 だけは逆向きで、spec にあって design に無い）
- 観点 4: R56 のほかは該当なし。Task 13 は今のコード（`plan.rs` の `previous_success`・`retention_skip`・`expired`・`places_to_delete`、`run.rs` の `run_to`・`retention`・`StatusRecord`）の上で実装できる: 回の始まりの時刻は `started`、置き場の印ごとの通し番号は `place_success` と `scan_place`、失敗の回の書き込みは `run_to` の `write_status` の 1 か所。`docs/openapi.json` の `RetentionSkip` は語の列挙だけで、変わらない
- 観点 5: R54 のほかは該当なし（check_chain の観点 8 は通る。satisfies に無い要件は足していない）
- 観点 6: `review/answers.md` に書いた（Q8・Q10・Q11・Q12・Q13 は写った。決定の行は書いていない。理由は R50）
- 観点 7: 該当なし（spec_overlap.py candidates が 0 件）
- 観点 8: R57 のほかは該当なし

---

# R46〜R57 の処置の確かめ（2026-11-30。`git show 71199cf5a`）

## 機械の検査（写し）

- `openspec validate st30-daily-weekly-backup --strict` → valid（rc=0）
- `python3 scripts/check_chain.py .` → `chain: OK (0 件 / 未回収 0 件 / warn 1 件)`（warn は FR-109。前からある）
- `python3 scripts/check_scenarios.py . st30-daily-weekly-backup` → `scenarios: FAIL (担保なし 17 件 …)`。17 件は Task 13 が名指しする 17 本と差 0（実装前なので当たり前）。data-durability の Scenario は 101 本で、tasks の 101 + 26 + 2 = 129 と合う。試験の下限 20 / 198 も、17 + 3 と 184 + 20 = 204 に対して合う
- `python3 scripts/review_triage.py . st30-daily-weekly-backup` → `triage: FAIL (10 件)`。どれも code.md の re-review 待ち
- `python3 scripts/spec_overlap.py candidates . st30-daily-weekly-backup` → `[]`
- `python3 scripts/provisional.py check …` → D48・D51 が別の席の判定待ち（グラフが書く）
- `python3 scripts/plan_fix.py check …` → OK

## R58. 直しが「通し番号と時刻の順が食い違えば消さない」の SHALL を spec から消した
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/data-durability/spec.md
- 根拠:
  - `git show 71199cf5a` の時計の守りの Requirement で、`-IF 最新の組と通し番号で 1 つ前の組とで、時刻の順が通し番号の順と食い違う THEN THE SYSTEM SHALL 時計が狂ったとみなしてその回では古い組を消さない。` が消え、足し直されていない。いま spec にこの規則の字は無く、状態の理由の語 `order_mismatch`（`spec:505`）だけが残っている。
  - design の D18（`design.md:114`。本人の選択）・D46（仮）と、コード（`plan.rs` の `order_mismatched`）には残っている。どの答え（Q11・Q12）も、処置（R46〜R57）も、この規則を外すと言っていない。
  - この規則を見る Scenario は前から 1 本も無いので、`openspec validate` も `check_scenarios.py` も落ちない。このまま archive すると正典から落ち、後の実装が規則を外せば、時計が狂った回に古い組を消しうる（戻せば失うものは無い）
- kind: technical
- 補足: 初めは `loss: discarded` を付けたが、外した（2026-11-30）。loss は「どちらを選ぶかで失われるもの」に付けるもので、ここに決めることは残っていない。規則は Q7 の答え（D18）で決まっていて、design とコードに残り、組は 1 つも消えていない。写し間違いを元の字に戻すだけで閉じる
- 提案: 消えた 1 行を元の字で戻す。あわせて Scenario を 1 本足す（例: 状態の記録が無くなり、最新の組が通し番号で 1 つ前の組より前の時刻を持つ置き場で、空きが足りずに取れなかった回 → 組は 1 つも消えず、理由は `order_mismatch`）
- 処置: fixed 13.1 — 写すときに消した SHALL を元の字で戻し、理由が order_mismatch になる Scenario を 1 本足した（Task 13 が名指す）

## R59. 処置の書き直しが、前からある 9 件（R3・R4・R5・R9・R11・R13・R14・R16・R28）の処置の行まで書き換えた
- 成果物: openspec/changes/st30-daily-weekly-backup/review/spec.md
- 根拠: `git diff HEAD~1 HEAD -- review/spec.md` で、この 9 件の `- 処置: fixed specs/data-durability/spec.md — …` が `- 処置: fixed 13.1 — …` に替わった（節ごとに処置の行を突き合わせた。ほかの R1〜R45 は不変）。9 件は第 1 回・Q8 の段で spec を直して閉じたもので、今回足した Task 13.1 は関わっていない。後から処置を辿ると、まだ実装していない Task が閉じたことになる
- kind: technical
- 提案: 9 行を HEAD~1 の字に戻す。R49・R55 の `fixed 13.1` は、その Task が実際に名指すのでそのままでよい
- 処置: fixed review/spec.md — R1〜R45 を元の字に戻した

## R60. 「数え始めた日」と「その回までの間」が 2 通りに読め、時計が戻ったときに残す期間が変わる
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/data-durability/spec.md・design.md（D51（仮）・D50（仮））
- 根拠: spec の「WHILE … その回までの間を、残している 30 日の 2 日分と数える」「IF 時計が、残している 30 日を数え始めた日より前に戻った … 数え直す」。
  - 「数え始めた日」は、最初に時計が先へ進んだ回の日か、2 日と数えるために後ろへずらした起点（D50 の「30 日を数え始める時刻」）かが書かれていない。R47 の筋（日 +4 に起こす → 日 +46 の時刻の回 → 日 +7 に直る）では、前の読みだと日 +7 は日 +4 より後なので数え直さず、止める前の組は日 +72 まで残る。後の読みだと起点は日 +43 で、日 +7 から数え直し、日 +36 まで残る。日ごとの表では、消えるのがそれぞれ日 +73 と日 +37 だった
  - 「その回までの間」は、前回に取りにいった回からの間か、前の時計が先へ進んだ回からの間かが読めない（後の読みなら、毎週止める使い方の 1 週が 2 日になる）
  - どちらの読みでも今の Scenario は全部通る。組を失う側には倒れない（長く残る側）が、実装する人が選ぶことになり、D51 の「約 35 日」も読みで変わる
- kind: technical
- 提案: spec を「前回に取りにいった回からその回までの間を 2 日と数える（数え始めた日を、残りの分だけ後ろへずらす）」「ずらした後の数え始めた日より前に戻ったら」と書く。D50 の `clock_jumps` の「30 日を数え始める時刻」がずらした後の値であることも 1 句足す
- 処置: fixed D52 — 「30 日の 1 日目（ずらした後の日）」と「前回に取りにいった回からその回までの間」に決めた

## R61. 3 日以上空けてだけ PC を起こす使い方では、1 組も消えない。D51 の「3 日に 1 回だけ起こす使い方で約 45 日」と、台帳の `keeps`「残す組が際限なく増えて空きが尽き、取れなくなることも無い」が成り立たない（重大度: 低）
- 成果物: openspec/changes/st30-daily-weekly-backup/design.md（D51（仮））・provisional.jsonl（D51）
- 根拠: 起こすたびに 2 日を超えて先なので、どの取れた回も `clock_ahead` で保持を見送る（`spec:274`。D18。Q7 の規則で前からの形）。取れた日はもう取らないので、消す回が来ない。日ごとの表で 400 日（3 日ごと）続けると 134 組が全部残った。空きが尽きて `no_space` になった日は、1 時間後の試し直し（D33（仮））が前回から 1 時間なので保持が走り、そこで空く。ただし起きている時間が短ければ試し直しは来ず、その間は取れない（本人が選んだ Q7 の規則から来るもので、今回の直しが増やした失い方ではないので loss は付けない。直すのは文だけ）。D23（仮）の反転条件はこの場合を挙げている
- kind: technical
- 提案: D51 の例と `keeps` を「毎回 2 日を超えて空ける使い方では、空きが足りなくなって試し直す回まで消えない」に直し、別の席の判定に渡す
- 処置: fixed D52 — 文を直し、台帳を D52 で載せ直した（design の改番）

## 観点ごとの該当なし・確かめた範囲（R46〜R57 の処置）

- 処置どおりに直ったもの: R46（書き戻し・この回の組を含む・WHEN が 2 回）・R47（狂った回では除かない）・R48（D51）・R49（金曜に止めて月曜に起こす）・R50（D50 に 1 行）・R51（最新の鎖を含む・また数え直す）・R52（反転条件）・R53・R54（`done` を直し、check_chain が通る）・R55（Scenario と Task 13 の名指し）・R56・R57。R51 の数え直しの残りは R60
- 日単位の模型（spec と D50・D51 を写したもの。コードは走らせていない）での確かめ。どれも GIVEN・WHEN で THEN が成り立ち、規則が無いと落ちる:
  - 「PC を止めた後の 30 日のうちに…」: 新しい規則で 0 組、直す前の規則（除く・日付のまま数える）で 7 組消える。「2 日と数える」と「狂った回では除かない」は、どちらか一方だけでもこの Scenario を通る（両方を失うと落ちる）
  - 「…もう一度 40 日進んでも…」: 進む前の最後の回の曜日 7 通りで、新しい規則は次の日に 0 組（消えるのは最初に進んでから実際に 29 日後）、直す前は 31〜37 組が全部消える
  - 「3 日止めた PC…」: 残す規則が無いと 7 組消える
  - 「毎週 3 日止める使い方でも、90 日…」: 20 週目の金曜で最古 67 日前（40 週続けた途中の最大は 70 日前）。後の回が残し直す形では 137 日前で落ちる
  - 「状態の記録を失っても…」: 結果を書き戻さないと、2 回目で 35 組が全部消える
  - 「届かない回が…3 日続けて失敗した後も…」: 前回を取れた回だけ・置き場ごとで数えると 4 日目が `clock_ahead` になり落ちる
  - 既存の 29 日後 / 30 日後の 4 本・「時計が直ってから 31 日…」は、時計が先へ進んだ回が 1 回なので 2 日の規則に触れず、前と同じ日に残り、消える
- D49 の字が残るのは台帳の D49 の行とその取り下げの行だけ（design・spec・tasks・ST31 は D51）
- 観点 3・5・8: 該当なし（`wording.py` が今回足した行で挙げるもの 0 件）
- 観点 7: 該当なし（spec_overlap.py candidates が 0 件）
- 観点 6: `review/answers.md` に書いた（決定の行は書いていない。理由は R58）

---

# R58〜R61 の処置の確かめ（2026-11-30。`git show 6ef1c6711`）

- 機械の検査:
  - `openspec validate st30-daily-weekly-backup --strict` → valid ／ `check_chain.py` → OK ／ `spec_overlap.py candidates` → `[]` ／ `plan_fix.py check` → OK
  - `check_scenarios.py` → 担保なし 18 件（Task 13 が名指しする 18 本と差 0。実装前）。102 + 26 + 2 = 130 本、試験の下限 21（18 + 3）/ 199（184 + 21 = 205）は合う
  - `review_triage.py` → code.md の re-review 待ち 10 件だけ（R58 の loss を外した後）
  - `provisional.py check` → D48・D52 が別の席の判定待ち（グラフが書く）
- R58: 消えた SHALL は HEAD~2 と 1 字も違わない（行の md5 が一致）。`git diff HEAD~2 HEAD` で spec から消えた行をほかも全部見たが、書き換えの元の行だけで、失われた規則は無い
- R58 の Scenario「時計が戻った回が失敗した次の日に…」: 失敗した回（DB の写しの失敗）は保持を走らせず理由を残さない。次の日は前回（失敗した回）から 1 日なので `clock_behind`・`clock_ahead` に当たらず、最新の組が 1 つ前の組より前の時刻なので `order_mismatch` になる（`plan.rs` の `retention_skip` の判定の順のまま。曜日 7 通りで成り立つ）。規則が無いと理由が残らず、前回を取れた回で見る今のコードだと `clock_behind` になるので、どちらでも落ちる。戻った先の日に前の組があっても、名前は 1 秒ずれて取れる（D41（仮））
- R59: R1〜R45 の節は HEAD~2 と全部同じ
- R60: D52（仮）と spec の「30 日の 1 日目（ずらした後の日）」「前回に取りにいった回からその回までの間」で読みが 1 つになった。日単位の模型では R47 の筋は日 +36 まで残って日 +37 に消え、R48 の筋は次の日に 0 組（最初に進んでから実際に 29 日後に消える）。毎週 3 日止める 20 週は最古 67 日前
- R61: 例と `keeps` の言い過ぎが消え、`cost` に見送りだけで消えない使い方を書いた
- まとめての改番（D51 → D52）が、直す前の D51 を指す R60・R61 とその確かめの節の字まで D52 に替えていた。この席が書いた字なので D51 に戻した（処置の行は変えていない）
- 新しい指摘は無い（R62 は立てない）。確かめた範囲: 今回の差分の全部、D52・D50・D18・D23 と時計の守り・置き場の Requirement の突き合わせ
- 観点 3・5・8: 該当なし（`wording.py` が今回足した行で挙げるもの 0 件）。観点 7: 該当なし（spec_overlap.py candidates が 0 件）。観点 6: `review/answers.md` に書いた

---

# spec --answers Q8,Q14,Q15 の確かめ（2026-12-02。作業ツリーの `git diff HEAD`）

## 機械の検査（写し）

- `openspec validate st30-daily-weekly-backup --strict` → valid
- `check_chain.py .` → OK（0 件 / 未回収 0 件 / warn 1 件。FR-109 の SHALL が 2 つ。前からある）
- `check_scenarios.py . st30-daily-weekly-backup` → FAIL 担保なし 3 件（「時計が先へ進んだ後に 10 日続けて飛んでも…」2 本・「利用者名を表せない管理者で前の版から更新すると…」1 本）。Task 15・16 が名指しする 3 本と差 0（実装前）
- `review_triage.py . st30-daily-weekly-backup` → FAIL 2 件（code.md R5・R43 の「判定の後に成果物が変わった」）。どちらも、この段より前の commit（f519f97・606b193）が成果物に触れたもので、この段の差分からではない
- `spec_overlap.py candidates . st30-daily-weekly-backup` → `[]`
- 数の突き合わせ: data-durability の ADDED 104 本・distribution の ADDED 27 本・MODIFIED 51 本で、tasks の「104 本・27 本・計 133 本」と合う。`cargo test -p ashiato-server st30_ahead_ -- --list` は 33 本（下限 37 = 33 + 4）、`st30_` は 244 本（下限 248 = 244 + 4）、`cargo test -p ashiato-setup st30_setup_ -- --list` は 14 本（下限 15 = 14 + 1）で、どれも合う
- 日単位の模型（`plan.rs` の `count_kept`・`count_round`・`kept_chains`・`expired` を写したもの。コードは走らせていない）で、新しい 2 本の Scenario を、進む前の最後の回の曜日 7 通りで確かめた:
  - 飛んだ間を 1 日と数えると、29 回目は全部残り、30 回目は進む前の組が 0 になる（2 本とも通る）
  - 2 日と数える（今のコード）と、29 回目で進む前の組が欠ける（1 本目が落ちる）。0 日と数えると、30 回目に残る（2 本目が落ちる）。2 本の組で「1 日」に決まる
  - 2 本目の GIVEN の「完全で取れ」は効いている。進んだ最初の回が増分だと、その回が進む前の鎖に入り、後の飛ぶ回がその鎖を自分の 30 日で残すので、1 日と数えても 30 回目に残る（7 通りのうち 6 通り）
  - 既存の「毎週 3 日止める使い方でも、90 日より前の組は残らない」は、1 日と数えても 20 週目の金曜で最古 74 日前（途中の最大 78 日前。日曜を飛ばした次の回を完全とした —— `plan.rs:338` と試験 `st30_plan_missed_sunday_makes_the_next_set_full` のとおり）。期待は変えなくてよい（Task 15.1 の言うとおり）。2 日では 67 日前で、前回の確かめ（R60 の節）と合う。tasks.md 15.1 と Q14 の問いの「85 日前」は別の模型の値で、どちらも 90 日を割る

## R62. Task 16 の「どのコード頁でも表せない文字（絵文字など）」は、ANSI のコード頁が UTF-8（65001）の Windows では成り立たない
- 成果物: openspec/changes/st30-daily-weekly-backup/tasks.md
- 根拠: tasks.md:158「表せない名前は、どのコード頁でも表せない文字（絵文字など）を含む名前にする（CI の Windows のコード頁に依らない）」。`crates/installer/src/console.rs:288-297` は `code_page == CP_UTF8`（65001）のとき既定の文字の検出を切って変換するので、絵文字を含む名前もバイト列になり、`repair_ident_bytes` は `Ok` を返す。Windows の「ベータ: UTF-8 を使う」を有効にした環境（ACP が 65001）では、差し込みの名前が表せる名前になって飛ばす枝に入らないので、Scenario「利用者名を表せない管理者で前の版から更新すると…」は落ちる。CI の runner の ACP が何かは確かめていない。差し込みはまだ無く、65001 のときの落ち方は読んでいない
- kind: technical
- 提案: 16.1 の「どのコード頁でも表せない」「CI の Windows のコード頁に依らない」を、「ANSI のコード頁が 65001 でない Windows」という前提に直す。`backup-install.sh` は確かめの前に ACP を読み、65001 なら理由を示して止める
- 処置: fixed 16.1 — 前提を「ANSI のコード頁が 65001 でない Windows」に直し、65001 なら `backup-install.sh` が理由を示して落ちる形にした

## R63. 名前を表せない利用者の IF は 3 つの道と「前に整っていた設定と役割はそのまま使う」を言うが、Scenario は前の版からの更新 1 本だけ（重大度: 低）
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/distribution/spec.md
- 根拠: distribution/spec.md:13 の IF は「更新の手順・同じ版の走らせ直し・記録を残したまま消した後の入れ直し」を挙げ、THEN の括弧に「前に整っていた設定と役割はそのまま使う」がある。Scenario は :72-76 の 1 本（変更の要約と `ashiato_backup` の無い前の版からの更新）だけ。入れ直しは `crates/installer/src/main.rs:2938`（インストールの道）で、更新の :1911 とは別の呼び出し。「表せる名前の管理者で走らせ直せば整う」（:17）も印の付く Scenario が無い（Task 16 の「同じ所で見る」は印を置かない）。また THEN の「更新か走らせ直しをそのまま続ける」は入れ直しを言っていない。飛ばす判定は `configure_backup_database` の中で道に依らず 1 か所なので、今のコードで食い違いは起きない
- kind: technical
- 提案: どちらかにする。(a) 入れ直し（または走らせ直し）の Scenario と、「表せる名前の管理者で走らせ直すと設定と役割が揃う」Scenario を足し、Task 16 の Windows の本物に印を置く。(b) 足さないなら、飛ばす判定が道に依らず 1 か所にあることを design D56 に書き、16.1 の純粋な関数の試験がそれを見る。THEN の「更新か走らせ直し」は「更新・走らせ直し・入れ直し」に揃える
- 処置: fixed D56 — 提案 (b)。飛ばす判定が道に依らず 1 か所にあることを D56 に書き、16.1 の単体の試験の前提にした。IF の THEN を「更新・走らせ直し・入れ直し」に揃えた。表せる名前で走らせ直せば整うことは 16.1 の Windows の本物で同じ所で見る（印は置かない）

## R64. Q14 の「記録を失った後の数え直しも飛んだ間を 1 日と数える」を、どの Scenario も見ていない（重大度: 低）
- 成果物: openspec/changes/st30-daily-weekly-backup/specs/data-durability/spec.md
- 根拠: deep.md:171 と design D50・D53（design.md:393・398）は、数え直しも 1 日で数えると言う。spec の :280（IF 状態の記録が無い…「残している日数を数え直し」）がこれを含むが、数え直しの Scenario（:415「状態の記録を失っても、時計が先へ進んだ回より前の組は残る」など）は時計が先へ進んだ回が 1 回だけで、飛んだ間の数え方に触れない。Task 15.1 の「記録を失った後の数え直しも飛んだ間を 1 日と数える」は純粋な関数の試験で、Scenario の印を持たない。`recount_jumps` が `count_round` を通るので、今のコードでは数え直しと記録のある回の数え方は同じ定数に依る
- kind: technical
- 提案: 足すなら「時計が先へ進んだ後に 10 日続けて飛び、状態の記録を失っても、進む前の組は 29 日後まで残る」の形の Scenario を 1 本にする。足さないなら、15.1 の純粋な関数の試験の名前を報告に書き、spec-review の確かめの範囲とする
- 処置: rejected: 数え直しは `recount_jumps` が `count_round` を通り、記録のある回と同じ定数に依る（根拠の行のとおり）。1 日の数え方は記録のある回の 2 本の Scenario が固定し、数え直しの側は 15.1 の純粋な関数の試験で見る。Scenario を足しても同じ定数を二度見るだけ

## R65. Task 15 は `plan.rs` の説明の「2 日とだけ数える」を直すが、同じ所の「D52（仮）」を直す対象に入れていない（重大度: 低）
- 成果物: openspec/changes/st30-daily-weekly-backup/tasks.md
- 根拠: `grep -n "D52（仮）" crates/server/src/backup/*.rs` は 4 件（`plan.rs` の `ClockJump`・`count_round`・`kept_chains` の説明など）。tasks.md:150 は「関数と定数の説明の『2 日とだけ数える』を 1 日に直す」だけを言う。Task 16.1（tasks.md:159）は同じ種類の直しとして「D56（仮）」を「D56（deep.md Q15）」に替えると名指している
- kind: technical
- 提案: 15.1 の説明の直しに「`D52（仮）` を `D52（deep.md Q14）` に」を足す。あわせて、16.1 が足す差し込み `ASHIATO_SETUP_TEST_IDENT_ACCOUNT` を、Global Constraints の「名前は統一する」の試験の差し込みの一覧（tasks.md:24 の `ASHIATO_SETUP_TEST_STOP_AT=after-backup-role` の並び）に足す
- 処置: fixed 15.1 — 説明の「D52（仮）」4 件を直す対象に足し、差し込み `ASHIATO_SETUP_TEST_IDENT_ACCOUNT` を Global Constraints の名前の一覧に足した

## R66. deep.md の「要件へ戻すもの（第 4 回）」の FR-66・FR-67 の行が、K1・K2 で直す前の主語と範囲のまま（重大度: 低）
- 成果物: openspec/changes/st30-daily-weekly-backup/deep.md
- 根拠: deep.md:180「インストールした本人の利用者名を Windows の文字コードで表せない PC で、バックアップの準備が無いまま更新したときは」。直した ★（docs/requirements.md:944・946）と、この段の IF（distribution/spec.md:13）は「走らせた（管理者に上がった）利用者」「更新・同じ版の走らせ直し・記録を残したまま消した後の入れ直し」。同じ行の末尾に「主語と範囲は整合の確認 K1・K2 で直した」とあるが、要約の本文は直す前の字。tasks.md の「読む順」は deep.md を最初に読ませる
- kind: technical
- 提案: deep.md:180 の要約を ★ の今の主語と範囲に合わせる（答えの記録の行（:159）は変えない）
- 処置: fixed deep.md — 「要件へ戻すもの（第 4 回）」の FR-66・FR-67 の行を ★ の今の主語と範囲に合わせた

## 観点ごとの該当なし・確かめた範囲（spec --answers Q8,Q14,Q15）

- 観点 1: 該当なし。確かめた範囲: deep.md「当初案を覆したもの（第 4 回）」の 8 項を 1 つずつ。Q14: D52 の 1 日・約 42 日（毎週 3 日止めると 1 週の 7 日を 5 日と数える。模型の前提の「3 日の間」で合う）・最大 50 個・反転条件（0 日 / 2 日か実際の日付。どちらも聞き直す）、1 日 1 回なら 30 日を割らない・1 日に何度も飛べば早まる（design・spec の両方）、D52 のほかの決まりと境目の 2 日（`CLOCK_AHEAD_LIMIT`）は変えない、D50・D53 の参照と数え直し、spec の SHALL（:278）と 2 本の Scenario、末尾の Task 15（済んだ Task 1〜14 の行は変わっていない）。Q15: distribution の IF と Scenario、D25（仮）の 1 文、D56 の反転条件が残る、IF の主語（走らせた・管理者に上がった利用者）と範囲（更新・同じ版の走らせ直し・記録を残したまま消した後の入れ直し）が K1・K2 と ★ に合う、表せる名前の管理者で走らせ直せば整う、試験の Task 16、data-durability の例外の段落。数値（1 日・30 日・2 日の境目・29 回目 / 30 回目）は Scenario にある。Q8: この段で触っていない（FR-109 の ★ 2026-11-28・`backup-dir` の Scenario・D19 はそのまま）
- 観点 2: R63・R64 のほかは該当なし。新しい 3 本の WHEN / THEN は観測できる（組の有無・終了コード・出力の字・役割と印と設定の鍵とファイルの有無）。distribution の新しい Scenario の THEN は 7 つを束ねるが、どれも「準備に触らない」という 1 つの主張の観測で、前からある「更新と走らせ直しの後に…」と同じ形
- 観点 3: 該当なし（確かめた範囲: spec に足した文の `postgresql.conf`・`server.json`・`ashiato_backup`・`# ashiato backup settings` は前からある Scenario と同じ観測の対象の名前。関数名は design D56 の `whoami`・`main.rs` と tasks だけ。proposal の Capabilities と specs のディレクトリは変わっていない）
- 観点 4: R62・R65 のほかは該当なし。Task 15・16 の検証コマンドは走る形（`tools/check-openapi.sh` はある・`scripts/verify-run` に `--focused` がある・「絞った検証:」は前からある形・`check-artifacts.sh:244,355` が `ASHIATO_SETUP_TEST_` を見る・crate 名 `ashiato-server` / `ashiato-setup` は Cargo.toml と合う）。15 → 16 の順で、`check_scenarios.py` は 16 の最後で全部を見る。16 は CI の `install-windows` 待ちと書かれている
- 観点 5: 該当なし（check_chain は OK。完了の判定の C1 は整合の確認で leave と決まっている。satisfies に無い要件は足していない）
- 観点 6: `review/answers.md` に書いた
- 観点 7: 該当なし（spec_overlap.py candidates が 0 件）
- 観点 8: 該当なし（`wording.py` が今回足した行で挙げるのは「合言葉」「状態の口」だけで、どちらも正典 distribution の語（「合言葉」は 102 回）。Requirement の名前を逐語で引いた箇所は除いた）

---

# R62〜R66 の処置の確かめ（2026-12-02。作業ツリーの `git diff HEAD`）

- 機械の検査: 処置の後も `review/spec.md` の HEAD にある行の削除は 0。この確かめは、処置が触れた tasks.md（15.1・16.1・Global Constraints の差し込みの一覧）・distribution/spec.md:13・design D56・deep.md:180 を読んで行った
- R62: 処置どおり。16.1 の前提は「ANSI のコード頁（65001 以外）」になり、65001 のときは `backup-install.sh` が `die` で落ちる（黙って飛ばさない）
- R63: 提案 (b) のとおり。D56 に「飛ばす判定は道に依らず `configure_backup_database` の 1 か所にある」と書いた。`main.rs:1911`（更新）と `main.rs:2937-2939`（インストールの道で DB をそのまま使う回 = 走らせ直し・入れ直し）が同じ関数を呼ぶことは読んで確かめた。IF の THEN は「更新・走らせ直し・入れ直し」に揃った。16.1 の単体の試験は、道によらないことを「前提」とし、試験としては見ない。提案の (b) は、純粋な関数の試験が飛ばす判定を見ることを言っていて、呼び出し元が全部そこを通ることの試験までは求めていない。食い違いは無い
- R64: rejected の理由（`recount_jumps` が `count_round` を通り、同じ定数に依る）は `plan.rs:512-528` のとおり。提案の「足さないなら、15.1 の純粋な関数の試験の名前を報告に書く」は、15.1 の「記録を失った後の数え直しも飛んだ間を 1 日と数えることを 1 本」が受けている。新しい指摘は立てない
- R65: 処置どおり。15.1 は「D52（仮）」4 件を「D52（deep.md Q14）」に替える対象に入れ、tasks.md:24 の一覧に `ASHIATO_SETUP_TEST_IDENT_ACCOUNT` を足した
- R66: 処置どおり。deep.md:180 の主語と範囲は ★（requirements.md:944・946）と同じになった。答えの記録の行（:159）は変わっていない
- 新しい指摘は無い（R67 は立てない）
- 観点 6: `review/answers.md` を取り直した digest で書き直した。処置の直しは Q14・Q15 の答えの写しの続きとして数えた（D56 の 1 文は、Q15 の「今のコード」がどこで判定しているかと、何で確かめるかの記述で、決定の中身は変えていない）
