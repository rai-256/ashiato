# ST30 深掘りの問いの独立検査（deep-review）

対象: `openspec/changes/st30-daily-weekly-backup/deep-questions.json`（第 1 回 Q1〜Q7）・`premises.md`（P1〜P7）・`defaults.md`（C1〜C7）。
手順 1〜8 は一覧を見る前にやり直し、その後で突き合わせた。指摘は R1〜R15。

## 手順ごとの記録

- 手順 1（要件どうしの衝突）:
  FR-66（毎日の増分）・FR-67（毎週の完全）・FR-70（30 日分）の組では、増分は鎖の元が無いと戻せないので、「30 日より古いものは消えている」（完了の判定）と「30 日目を戻せる」は字どおりには両立しない。Q1 の context が扱っているが、鎖の形は Q2 に依る → R1。
  FR-109（拠点内のバックアップは ProgramData の下）とこの Story の価値（失いたくない）: DB・原本と同じドライブに乗る。一覧に問いが無い → R3。
  FR-51（本文の物理削除。「本文」は D-01 の記録と前の版、書庫の写しは含めず確認に数を出す）と FR-70（拠点内 30 日・拠点外 12 か月の保持）: バックアップに消した本文が残ることを FR-51 の本文が扱っていない → R10。
  FR-70 の「30 日分保持する」は下限とも読め、「消す」は Story の完了の判定から来る → R9
- 手順 2（扉の幅）: 扉 20（原本はファイルの置き場）は幅なし。扉 23（拠点外を採る）は ST31 の範囲だが、ST30 が決める「完全」の形がそのまま拠点外へ送るものになる（FR-68）→ R14
- 手順 3（一方通行）: 古いバックアップを消す（`discarded`）→ Q1・R1・R2・R9。秘密（`server.json` / `owner.json`）を完全に入れると、ST31 で拠点外へ出る（`exported`）→ R5。
  消去の台帳の写しを DB の外に持たない間に戻すと、その後の消去の行が失われる（`uncaptured`）→ R10。
  バックアップの保存形式（物理か論理か）は大きな版を上げた後の戻し方を縛る → R14。鍵の計算に使う入力（原本の増分で「変わった」をどう見るか）は、原本を書き換えない（P4。確かめた）ので幅は小さい
- 手順 4（日常）: C: の容量 → R4。取る時刻と、夜の書き直し（03:30）との重なり → R8。PC が止まっていた・眠っていたとき → R12。失敗に気づく道 → R11。開発版と正式版で 2 つ分になる容量 → R13
- 手順 5（既存コードと要件の突き合わせ）:
  FR-66 / FR-67 / FR-70 を満たすコードは無い（`grep -n backup crates/server/src/lib.rs` は移行の前の退避だけ）。
  `tools/release/pgsql.lock:11` に `pg_basebackup` / `pg_combinebackup` / `pg_verifybackup` は無い（P3 のとおり）。
  `crates/installer/src/db.rs:40-48` は `postgresql.conf` へ足す行を印（`CONF_MARKER`）で 1 回だけ足すので、入れ済みの環境には `summarize_wal` が届かない → R7。
  `owner.json` はサーバのサービスから読めない（`crates/installer/src/lib.rs:1561`）→ R5。
  サーバは空きを測るコードを持たない（`grep -rn -i 'free_space\|GetDiskFreeSpace\|statvfs' crates/server/src` は 0 件）→ R4。
  `crates/server/src/purge_compaction.rs:4,18` は毎日 03:30 に `core.event` と `core.event_version` を `VACUUM FULL` する → R6・R8
- 手順 6（過去の取りこぼし。`python3 scripts/upstream_misses.py report` の観点を 1 つずつ当てた）:
  「時刻を入力にして状態を一方向に動かす決定には時計が進む／戻る 1 件を問う」「最終成功時刻で動く判定には前回が未来にある場合を問う」→ R2。
  「見積もりを実物で測っていない」→ R4・R6。「秘密をファイルに置く決定は、鍵ごとに読む者を表にする」→ R5。
  「DB や写しを増やす決定に、その写しに削除が届くかを確かめる」「新しい保存先は削除・可視化の全経路を確かめる」→ R10・R11。
  「〜が解消するまで止める規則には、解消しないまま続いたときを書く」「送らずに止める決定は、止めたことを本人がどう知るか」→ R4（C4）・R11。
  「手元に状態を持って保証する決定には、保存場所が丸ごと消えた場合を問う」→ R13。
  「OS のサービス・コマンドを情報源にする決定は既定の振る舞いを実機で確かめる」→ R7・R12。
  「申し送りの全項目 ID を突き合わせる」: R23 → Q6、D13・D14 → P7、C9 → Q6（ただし C9 の案 (a) が選択肢に無い → R10）
- 手順 7（族の網羅）: Q4（時刻と PC の停止）の族に、時計の飛び・眠り（休止）・何日も続けて取れなかった・毎週の日を逃した・前の回がまだ走っている・夜の書き直しとの重なり・更新の途中の印・初回の完全が毎回途中で止まる、が無い → R2・R8・R12。
  Q1（消す規則）の族に、時計が進んだとき・鎖の途中を消すとき・ST31 が動くまでの橋渡し、が無い → R1・R2・R9
- 手順 8（前提の確かさ）: premises.md は「Q1 は外の形式に依らない」と言うが、Q1 の「最大 6 日前の日曜」は P2（確かさ 2）の鎖の形と Q4 に依る → R1。
  Q2 の容量の比べは測っていない（測ると成り立たなかった）→ R6。P2 に無い PostgreSQL 17 の前提（`summarize_wal` の既定・要約の保持の 10 日）→ R7。
  C3 の「読める人は増えない」は premises に行が無く、コードと合わない → R5

---

## R1. Q1 の「依る完全は最大 6 日前の日曜」は、Q2 の増分の鎖の形と Q4 の毎週の取り直しに乗っている。premises の「Q1 は外の形式に依らない」は誤り
- 成果物: openspec/changes/st30-daily-weekly-backup/premises.md:5 / deep-questions.json Q1 の context
- 根拠: premises.md:5（「Q1 は外の形式に依らない」）/ premises.md P2（`pg_basebackup --incremental=<前の backup_manifest>` —— 前の回の目録に対して取るので、毎日の増分は前の日の増分に依る鎖になりうる。確かさ 2）/ 同梱の zip の `pgsql/doc/src/sgml/man1/pg_basebackup.1`（「the reference backup」「combine it with the previous backups upon which it depends」—— 依る先は 1 つ前の回で、毎週の完全とは限らない）/ Q1 context「毎日の増分は、その前の毎週の完全が無いと戻せない…最大 6 日前の日曜の分」/ Q4 の選択肢は、日曜の完全を逃したときに月曜に完全を取り直すかを書いていない
- kind: premise
- loss: discarded
- 提案: Q1 の context を「戻すには、その日の増分・それより前の同じ週の増分の全部・その週の完全が要る。消す単位は『完全とそれに続く鎖』」に直す。premises に「増分が前の日の増分に依るか、毎週の完全だけに依るか」の行を足す（P2 に依る。確かさ 2 のままなら、Q1 の消す規則はその前提が誤りでも鎖を切らない形（鎖ごと消す）で書く）。「最長 37 日」は毎週の完全を逃したら翌日に取り直すとき（R12）だけ成り立つと書く
- 処置: escalated —— Q1 の context を「完全とそれに続く鎖ごと消す」に直し、最長 37 日は毎週の完全の取り直し（defaults.md C9）に依ると書いた。premises に P8 を足し、冒頭の「外の形式に依らない」を直した

## R2. 時計の族が無い。Q1 は日付で消し、Q4 は「時刻を過ぎていたら取る」なのに、PC の時計が大きく進む／戻る場合を問うていない
- 成果物: openspec/changes/st30-daily-weekly-backup/deep-questions.json（Q1・Q4）/ defaults.md C5
- 根拠: Q1 推奨「日付で数える（30 日より前の日の分を消す）」/ Q4 推奨「時刻を過ぎていたら、起動後に取る」/ C5（最新の 1 組だけは消さない）/ `scripts/upstream_misses.py report` の繰り返し出た族「時計が狂う・戻る（4 件）」と観点「最終成功時刻・間隔で動く判定には『前回が未来にある』場合を必ず問う」
- kind: irreversible
- loss: discarded
- 提案: Q1 に 1 行足す（または兄弟の問いを立てる）: 時計が 30 日以上進むと、C5 の 1 組を除いて全部が「30 日より前」になり消える。時計が戻った後に取った回は古い日付を持ち、時計が直ると直ちに消える。前回が未来にあると Q4 の「その日の分はもう取った」が続く。どの時計で数えるか（取った回の通し番号・DB の WAL の位置・壁時計）と、時計が前回より前・大きく先にあるときは消さない、のどちらを採るかを問いにする。消す側に効くので A の問いの中に置く
- 処置: escalated —— Q7（loss: discarded の A）として時計の族を足した。取る側は止めないことを defaults.md C9 に書いた

## R3. 拠点内のバックアップが DB・原本と同じドライブに乗ること（FR-109）を、本人に選ばせる問いが無い
- 成果物: openspec/changes/st30-daily-weekly-backup/deep-questions.json / premises.md P7
- 根拠: docs/requirements.md:1024（FR-109 は「拠点内のバックアップ」を ProgramData の下と名指す）/ crates/installer/src/layout.rs:22-24（状態の置き場と DB の置き場はどちらも `C:\ProgramData\ashiato`）/ crates/server/src/service.rs:246-255（原本は `media`、書庫の写しは `archive-copies`、どちらも同じ根）/ Q1 points 2「それまでは拠点内が唯一の写しで、DB と同じドライブに乗る」（知らせているが、別の置き場の案が無い）
- kind: conflict
- 提案: 失うものの無い問い（B）として 1 問足すか、Q1 の points に案として書く。「FR-109 のまま C: の ProgramData（推奨。ドライブの故障には ST31 まで無力で、守れるのは誤操作・壊れた移行・論理の壊れだけ）」「別のドライブ・外付けを選べる（FR-109 を直す。外付けは挿したままにする手間）」「ST31 を早める」。どの案でも、拠点内の写しがドライブの故障を守らないことを、この Story の価値の文と並べて本人に見せる
- 処置: escalated —— Q8（FR-109 のまま／別のドライブ／拠点外を先に）を足し、ドライブの故障を守らないことを Story の価値と並べた

## R4. C4 の「空きが足りない」に、DB と原本の余白が無い。バックアップが C: を埋めると記録を受け取れなくなる。容量も測っていない
- 成果物: openspec/changes/st30-daily-weekly-backup/defaults.md C4 / premises.md
- 根拠: defaults.md C4（「空きが足りなければ取らず失敗」—— 何に対して足りないかが無い）/ `grep -rn -i 'free_space\|GetDiskFreeSpace\|statvfs\|空き' crates/server/src --include=*.rs` は空きを測るコードを返さない / docs/requirements.md:1359-1366（NFR-5・NFR-6。初回に約 29 GB のうちの画像のぶんが載る）/ docs/stories/ST35.md:49（「ST30 のバックアップ（容量が桁で増える）」）/ docs/requirements.md:NFR-7（携帯の未送信は 90 日・2 GB で上限）/ C: の空きは premises に行が無い
- kind: daily
- loss: uncaptured
- 提案: C4 を「取った後も、DB と原本の置き場の伸びに X GB（または空きの Y %）を残せないなら取らない」に直し、残す量を design の D にする。バックアップが空きを使い切って DB の書き込みが止まると、収集アプリが溜め、携帯は 90 日・2 GB を越えた分を捨てる（取れなかった記録になる）ことを C4 の理由に書く。取らない状態が続いたときの行き先（R11 の知らせ）を C4 に結ぶ。premises に「本人の PC の C: の大きさと空き」「ST35 が入ったときの原本の伸び」を確かさ付きで足す
- 処置: escalated —— Q5 の context に、余白が無いと取らずに止まり続けること（defaults.md C4）を置き、知らせ方を問う。C4 は「取った後に DB と原本の伸びの余白を残せないなら取らない」に直し、理由（携帯の 90 日・2 GB）を書いた。premises に P12（C: の空き。未確認）

## R5. C3 の「設定を写す」は、`owner.json` をサーバのサービスが読めず、写せば読める人が増える。秘密は完全に入って ST31 で拠点外へ出る
- 成果物: openspec/changes/st30-daily-weekly-backup/defaults.md C3
- 根拠: crates/installer/src/commands.rs:873（`owner.json` は継承を切り、管理者と SYSTEM だけ）/ crates/installer/src/lib.rs:1561（`icacls …\owner.json /inheritance:r /grant:r *S-1-5-32-544:F *S-1-5-18:F`）/ crates/installer/src/commands.rs:468-480（状態の置き場の根は、サーバのサービスが書き・本人が読む。`backups` はこれを継ぐ）/ crates/installer/src/secrets.rs:70-73（表の所有者の合言葉は `server.json` に置かない、design D4・review R48）/ docs/requirements.md:945（FR-68: 完全ができたら写しを拠点外へ）・947（FR-69: 暗号化を設定で切れる）/ C3 の理由「戻した DB の役割の合言葉と設定が食い違わない」は、物理の写し（`pg_authid` を含む。Q2 の推奨）のときだけ成り立つ（論理の `pg_dump` は役割を含まない）
- kind: premise
- loss: exported
- 提案: C3 から `owner.json` を外す（サーバは読めず、写せば管理者と SYSTEM だけだった合言葉を本人も読めるようになる）。`server.json` の秘密（DB の合言葉・収集アプリの合言葉・画面のログインの鍵）を毎週の完全に入れるかは、ST31 で拠点外へ出る（暗号化を切れば平文で出る）ので、聞かない既定にしない。問いに上げるか、「秘密は写さず、戻した後は `repair` で作り直す」を既定にする。C3 の理由に Q2 への依りを書く
- 処置: escalated —— Q9（設定と合言葉を入れるか。推奨は写さない）を足した。defaults.md C3 から owner.json を外し、Q9 に結んだ

## R6. Q2 の容量の比べは測っておらず、測ると成り立たない。`pg_dump` は圧縮し索引を持たず、増分は書き直しの翌日に表ごと載る
- 成果物: openspec/changes/st30-daily-weekly-backup/deep-questions.json Q2 の context・options
- 根拠: Q2 context「毎日の全体だと、30 日分の置き場は DB の約 30 倍になる。増分なら DB の約 5〜6 倍…毎日の小さな差分で済む」/ 実測（2026-11-27、`ashiato2-verify-db-1`。PostgreSQL 17.11、試験の記録 `core.event` 43,360 行。本人の記録ではない）: `pg_database_size('ashiato')` = 52,254,387 B、`pg_dump -Fc` = 9,195,399 B（17.6 %）。`core` の表 41 MB のうち索引 23 MB / crates/server/src/purge_compaction.rs:2-4・18（本文を消した翌晩 03:30 に `core.event` と `core.event_version` を `VACUUM FULL`。ファイルが替わるので、次の増分にはその表の全部が載る）
- kind: premise
- 提案: context の比べを直す。この試料では毎日の `pg_dump` 30 回は DB の約 5 倍で、毎週の物理の完全 5〜6 回（索引を含み、組み直すには圧縮しない形が要る見込み）と同じ桁になる。本文を消した翌日の増分は、記録の表の全部が載る。本人の記録の大きさで測り直し、premises に確かさ 4 の行として置く。比べの結果、推奨の理由は「FR-66 の字どおり」と「大きな版をまたいで戻せるか」になる
- 処置: fixed deep-questions.json — Q2 の context を実測（P9。確かさ 4）に直し、比べを容量でなく要件の字・大きな版・仕組みの多さにした。翌日の増分が表の全部を持つことも書いた

## R7. PostgreSQL 17 の増分の前提が P2 で足りない。要約は既定で切れ、10 日で消え、入れ済みの環境には設定が届かない
- 成果物: openspec/changes/st30-daily-weekly-backup/premises.md P2・P3 / deep-questions.json Q2 の cost
- 根拠: 実測（`ashiato2-verify-db-1`、PostgreSQL 17.11）: `summarize_wal = off`・`wal_summary_keep_time = 10d`・`wal_level = replica`。同じ image には `pg_basebackup` `pg_combinebackup` `pg_verifybackup` `pg_walsummary` がある。EDB の zip（`/mnt/c/dev/ashiato2-tsukau-build/pgsql-cache/postgresql-17.6-1-windows-x64-binaries.zip`。sha256 は `pgsql.lock:4` と一致）の中にも `pgsql/bin/pg_basebackup.exe` `pg_combinebackup.exe` `pg_verifybackup.exe` `pg_walsummary.exe` `pg_dumpall.exe` がある（一覧を読んだ。走らせていない）/ crates/installer/src/db.rs:28-48（`postgresql.conf` に足す行は `CONF_MARKER` があれば足さない＝入れ済みの環境に新しい行が届かない）/ crates/installer/src/secrets.rs:86（管理者の合言葉は保存しない＝サーバは `ALTER SYSTEM` も `REPLICATION` の役割も作れない）/ tools/release/pgsql.lock:11
- kind: premise
- 提案: premises に行を足す。(1) `summarize_wal` の既定は off（確かさ 4。Docker）、(2) 要約は既定で 10 日を過ぎると消え、PC が 10 日以上止まる・失敗が 10 日続くと次の増分は取れない。そのときは次の回を完全にする既定を C に足す、(3) 入れ済みの本人の環境へ設定と役割を届ける道（更新のたびの管理者の確認で足す）を Q2 の cost に書く、(4) `pg_combinebackup` が圧縮した形を受けるか（確かさ 1）、(5) C6 の「書き終えた印」に `pg_verifybackup` を使うなら同梱の道具は 3 つになる。P3 の「zip には入っている見込み」は上の一覧で確かさ 3 に上げられる。どれも P で、本物の Windows か zip に当てて 4 へ上げる時期を書く
- 処置: fixed premises.md — P3 を確かさ 3 に上げ、P10（summarize_wal の既定・10 日・入れてある環境に届かない）を足した。Q2 の cost と context に書き、10 日止まったら次は完全（defaults.md C11）

## R8. 取る時刻（Q4 推奨 3:00）が、夜の書き直し（03:30 の `VACUUM FULL`）と重なる。`pg_dump` の案では記録の受け取りが止まり、消した本文が追い出されない
- 成果物: openspec/changes/st30-daily-weekly-backup/deep-questions.json Q4・Q2
- 根拠: crates/server/src/purge_compaction.rs:4（毎日 03:30）・:183-233（ほかの接続の `backend_xmin` が消去より古ければ `not_rewritten` にして次の晩にやり直す）・:57-66（書き出しの間は始めない。バックアップには同じ待ちが無い）/ `VACUUM FULL` は `ACCESS EXCLUSIVE` を取り、`pg_dump` が持つ `ACCESS SHARE` の後ろで待つ。その後ろに `core.event` への書き込みが並ぶ（PostgreSQL の錠の規則。知識）/ ST30.md「壊してはいけないもの: バックアップ中も書き込みが続くこと」
- kind: conflict
- 提案: Q4 の context に 03:30 の書き直しを書き、時刻をずらすか、書き出しと同じく互いに待つ（重ならない）を既定にする。Q2 の「毎日も全体を写す」の cost に、`pg_dump` が 03:30 を越えると、書き直しが毎晩やり直しになって消した本文がファイルに残り続けることと、その間に記録の書き込みが止まることを足す
- 処置: escalated —— Q4 の推奨を 2:00 にずらし、context に 3:30 の書き直しを書いた。互いに待つ既定は defaults.md C8。Q2 の context にも書いた

## R9. Q1 の選択肢が足りない。ST31 が動くまでの橋渡しの案が無く、要件を変えるかの書き方も字の読みに依っている
- 成果物: openspec/changes/st30-daily-weekly-backup/deep-questions.json Q1
- 根拠: docs/requirements.md:948（FR-70「30 日分保持する」。上限は言っていない）/ docs/stories/ST30.md「完了の判定: それより古いものは消えている」（消すのは Story の判定から来る）/ Q1 option 2 harm.link「要件の『30 日分』と字が合わないので、要件を直すことになる」（「30 日分」は「30 回分」とも読め、どの資料にも無い言い切り）/ option 3 cost「要件 FR-70 と完了の判定を変える」/ Q3 の推奨（変わらない原本は前の週と共有）なら、古い週の原本を残す費用はほぼ増えない / Q1 harm.link「拠点外の 12 か月分（ST31）ができれば、そちらから戻せる」（FR-68 は完全だけを送るので、戻せるのは週ごと）
- kind: irreversible
- loss: discarded
- 提案: 案を 1 つ足す。「ST31 が動くまでは、30 日を過ぎた毎週の完全を残し、毎日の増分だけ消す（ST31 が動いた後は 30 日で消す）」。費用はおよそ DB 1 つ分が週ごとに増えることだと書く。option 2・3 の「要件を直す」は、FR-70 ではなく完了の判定を直すのか、FR-70 に上限を足すのかを分けて書き、回数の読みは解釈の幅として書く（言い切らない）。harm.link の「戻せる」は「週ごとに戻せる」にする
- 処置: escalated —— Q1 に「拠点外の写しができるまで毎週の完全は残す」の案を足し、要件の読みの言い切りを直した（FR-70 は上限を言わず、消すのは完了の判定から来る）。harm.link は「週ごとに戻せる」にした

## R10. Q6 は失うものがあり、選択肢も足りない。台帳の写しが同じドライブなので「いつ戻しても消し直せる」は成り立たず、申し送り C9 の案 (a)（本人に見せる）が無い
- 成果物: openspec/changes/st30-daily-weekly-backup/deep-questions.json Q6
- 根拠: docs/handoff/ST30.md の C9（(a) 本文を消した記録がバックアップに残ることを本人に見せる / (b) 戻した後に消去を当て直す。(b) は台帳を DB の外の**拠点外**に持つ形）/ Q6 option 2 gain「いつ戻しても、消した本文を消し直せる」と context「消去の台帳の写しを、DB の外（バックアップの置き場）にも書く」—— バックアップの置き場は FR-109 で DB と同じ ProgramData（R3）なので、ドライブの故障で戻すときは台帳の写しも無い / Q6 why「足すまでの間に戻すことが無ければ何も失わない」（戻すと、その後の消去の行を失う＝取っていないデータ）/ docs/requirements.md:714-726（FR-51 は「本文」から書庫の写しを外して、確認に「写し N 個にも入っているかもしれない」と出す。バックアップには触れていない）/ docs/requirements.md:1073（ST58 Q10: 「本人が消した記録を、本人に見えず数も出せない…写しに残さない」）
- kind: irreversible
- loss: uncaptured
- 提案: `kind` を irreversible、`loss: uncaptured` にして A として聞く（失わない側は ST23 の消す口と戻す口に手が入り、範囲を越える）。案 (a)「本文を消すときの確認に『拠点内のバックアップ（最長 N 日）と拠点外の写し（12 か月）にも残る』を出す」を足し、FR-51 の本文がバックアップをどう扱うかを要件の側で決める（★の補足）ことを cost に書く。option 2 の gain を「誤操作で戻すときは消し直せる。ドライブの故障には、台帳を拠点外へ送る ST31 まで効かない」に直し、申し送り先に ST31 も挙げる
- 処置: escalated —— Q6 を A（irreversible・loss: uncaptured）に上げ、案「消すときの確認に出す」を足し、消し直しの案の gain をドライブの故障に効かないと直した。申し送り先に ST31 も挙げた

## R11. Q5 の選択肢に、画面の帯で知らせる中間の案が無い。「サーバの状態」をどこで見られるかも書かれていない
- 成果物: openspec/changes/st30-daily-weekly-backup/deep-questions.json Q5
- 根拠: web/src/UpdateBand.tsx:7（更新の失敗を画面の帯に出す部品が既にある。FR-120 の帯）/ Q5 option 1 cost「本人が自分で状態を見に行くか」—— どの画面・口で見るかが無い / Q5 context「ST32…はバックアップの状態を本人に見せる場所の候補」—— docs/stories/ST32.md の完了の判定は「6 か月経つと促される」「復元できる」だけで、状態を見せるとは書いていない（資料に無い言い切り）/ C4（空きが足りないと取らない）は、知らせが無いと黙って止まり続ける
- kind: daily
- 提案: 案を足す。「画面の帯に『N 日バックアップが取れていない』を出す（収集アプリには触らない。画面に手が入る）」。option 1 に、状態をどこで読めるか（API の口か、ログだけか）を書く。ST32 を候補とする文は、ST32.md に無いので「ST32 の上流で決める」に直すか消す
- 処置: escalated —— Q5 に「画面の帯にも出す」の中間の案を足し、状態の口（画面の API）とログに残すと書いた。ST32 を候補とする言い切りを消した

## R12. Q4 の族が欠けている。眠り（休止）・何日も続けて逃した・日曜の完全を逃した・前の回がまだ走っている・更新の途中・初回の完全が毎回途中で止まる
- 成果物: openspec/changes/st30-daily-weekly-backup/deep-questions.json Q4
- 根拠: Q4 は「PC が止まっていた」だけを扱う / crates/server/src/purge_compaction.rs:57-66（既存の夜の仕事は、次の時刻までの長さを計って `tokio::time::sleep` する。Windows の眠りの後にいつ起きるかは確かめていない＝premises に行が無い）/ docs/requirements.md FR-119 の★（更新の途中の印がある間、サーバは起動時に起きない）/ C6（途中で止まった回は数えない —— 初回の完全（原本の初回は約 29 GB のうちの画像のぶん）が毎回、終わる前に PC を止められると、元になる完全が 1 つもできない）
- kind: daily
- 提案: Q4 の context か C に足す。(1) 眠りから覚めたときも「時刻を過ぎていたら取る」に入れ、premises に Windows の眠りでの待ちの振る舞いを確かさ付きで置く、(2) 何日逃しても取り直しは 1 回、(3) 日曜の完全を逃したら、次に起きたときに完全を取る（R1 の「最長 37 日」はこれに依る）、(4) 前の回が走っている間は次を始めない、(5) 原本の写しは途中から続ける（取れたファイルは次の回で使う）ので、初回が 1 回で終わらなくても進む。どれも失うものは無いので B か C でよい
- 処置: escalated —— Q4 の context に族を挙げ、規則は defaults.md C9（逃した日数・日曜の完全・走っている間・更新の途中・途中から続ける・眠り）に置いた。premises に P11（眠り。未確認）

## R13. 聞かない既定に欠けがある。書庫の写しの増分での「消えたファイル」、鎖の元が無いとき、開発版の置き場
- 成果物: openspec/changes/st30-daily-weekly-backup/defaults.md
- 根拠: premises.md P5（書庫の写しは確認待ちが済むと消す。crates/server/src/archive/worker.rs:1955-1969）—— P5 は「増分で『消えたファイル』を扱う要るか」と書くが、C にも Q にもならなかった / C1（DB を先に、置き場を後に）: DB の写しの時点では確認待ちだった写しが、置き場を写す前に消えると、戻した DB が指す写しが無い / crates/server/src/migrate_backup.rs:41-46（退避の置き場は系統ごとに分けている。`ashiato-dev` を並べた PC では、毎日のバックアップも 2 つ分の容量と同じ時刻の負荷になる）/ バックアップの置き場を本人が消した・入れ直したときは、増分の元の目録が無い
- kind: technical
- 提案: C を足す。(1) 増分は消えたファイルを目録に記し、戻すときに消えた写しを戻さない、(2) 確認待ちの写しは C1 の順の例外として DB より先に写すか、戻した後に「写しが無い確認待ち」を数えて出す、(3) 開発版（`ashiato-dev`）は取るか・時刻をずらすか、(4) 前の目録が無い・読めないときは、次の回を完全にする（日曜を待たない）
- 処置: fixed defaults.md — C11 に消えたファイルの目録・確認待ちの写しの例外・鎖の元が無いときの完全・開発版の置き場と時刻を足した

## R14. 「完全」の形は ST31 が拠点外へ送る形になる。12 か月分の重なりの除き方と、大きな版を上げた後に戻す道具の要る期間が書かれていない
- 成果物: openspec/changes/st30-daily-weekly-backup/deep-questions.json Q2・Q3
- 根拠: docs/requirements.md:945（FR-68: 完全ができたら写しを送る）・948（拠点外 12 か月）/ docs/handoff/ST31.md（「毎週の完全バックアップ・拠点外の 12 か月分の重なりの除き方で費用を試算し直す」）/ docs/requirements.md NFR-9（月 100 円）/ Q3 推奨の共有（ハードリンク）は同じドライブの中だけで、拠点外へは効かない / Q2 context「DB を 18 へ上げるときは、30 日分が入れ替わるまで 17 の道具を残す」—— 物理の完全を拠点外に 12 か月置くなら、12 か月残す
- kind: defer
- 提案: Q2・Q3 の points か context に 1 行ずつ足す。週ごとの完全は年 52 回送られる。拠点内の共有は拠点外に効かないので、重なりの除き方は ST31 が決める（ST30 の形がそれを縛らないこと）。物理の形を選ぶと、大きな版を上げた後も 12 か月は前の版の道具が要る。docs/handoff/ST31.md に申し送る
- 処置: followup ST31 — docs/handoff/ST31.md に書いた。Q2・Q3 の context にも 1 行ずつ足した

## R15. Q7 は既に決まっていて幅が小さい。points に Story の番号をそのまま使っている
- 成果物: openspec/changes/st30-daily-weekly-backup/deep-questions.json Q7・Q1・Q6
- 根拠: docs/stories/ST32.md の完了の判定「促しに従って、拠点外の写しから別の場所に復元できる」（本人の戻す手順は ST32 の範囲と Story が決めている）/ ST30.md の完了の判定に戻す口は無い / points で言い換えずに使っている番号: Q1「ST31」「ST58」、Q6「ST33」、Q7「ST32」（`deep-questions.json` を正規表現で走査した結果）
- kind: defer
- 提案: Q7 は問いから外して C（試験で戻せることを確かめる。本人の戻す命令は ST32）にする。Q1・Q6・Q7 の points の番号は「拠点外へ送る機能（ST31）」「更新の前の退避」「書き出し」のように、その場で言い換える
- 処置: fixed deep-questions.json — Q7（戻す口）を問いから外して defaults.md C10 にした。points の Story の番号を言い換えた（Q6 の選択肢の名前には括弧で残した）
