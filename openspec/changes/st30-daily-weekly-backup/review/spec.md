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

