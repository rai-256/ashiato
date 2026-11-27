# ST30 design — 毎日と毎週のバックアップが回る

## Context

動機は `proposal.md` の Why。振る舞いの正本は `specs/data-durability/spec.md`（ADDED 11）と `specs/distribution/spec.md`（ADDED 1・MODIFIED 4）。
いまの形（premises の実物）:

- 写しは移行の前の退避（`crates/server/src/migrate_backup.rs`。`pg_dump -Fc` を `backups\pre-migrate` へ）だけ。毎日の写しは無い
- 同梱の PostgreSQL は 17.6（P1）。実行ファイルは 7 つで、`pg_basebackup`・`pg_combinebackup` を入れていない（P3。EDB の zip には入っている）
- PostgreSQL 17.6 で、完全 → 増分 → 増分の上の増分 → `pg_combinebackup` → 起動まで走らせ、行の数が合った。間の増分を抜くと `pg_combinebackup` が LSN の食い違いで断る（P2・P8。確かさ 4。2026-11-27 に `postgres:17.6` の使い捨ての DB で実測）
- `initdb` の既定の `pg_hba.conf` は `host replication all 127.0.0.1/32 scram-sha-256` を持ち、インストーラは `pg_hba.conf` を書き換えない（同じ実測。`crates/installer/src/db.rs` は `-A scram-sha-256` で `initdb` するだけ）。`wal_level` の既定は `replica`、`summarize_wal` の既定は `off`、`wal_summary_keep_time` は 10 日（P10）
- インストーラは `postgresql.conf` に足す塊を印 `CONF_MARKER` で 1 回だけ足す（`db.rs:28-48`）。管理者の合言葉は保存しない（`secrets.rs:86`）が、`repair` は一時の `hba_file`（`sspi map=repair`）で管理者として繋ぐ道を持つ（`commands.rs:1307-1345`）
- 原本は置いた後に書き換えない（P4）。書庫の確認待ちの写しは消えることがある（P5）
- 夜の書き直し（`purge_compaction.rs`）は 3:30 に `tokio::time::sleep` で待って起きる。眠りから覚めた後の振る舞いは確かめていない（P11）
- サーバに空きを測るコードは無い（P12）

## Goals / Non-Goals

**Goals**: 毎日の増分と毎週の完全が、サーバを止めずに、本人の操作なしに取れる。30 日分が残り、それより古い組は消える。取れた組から DB と原本を組み直せることを、本物の PostgreSQL 17 で確かめる。

**Non-Goals**:
- 拠点外へ送ること・暗号化・12 か月の保持（FR-68・FR-69・FR-70 の拠点外。ST31）
- 本人が使う戻す命令と、戻す練習を促すこと（FR-71。ST32。D10）
- 失敗を画面の帯や通知で知らせること（Q5 の推奨。後の Story）
- 消した本文を戻した後に消し直すこと（Q6 の推奨。ST32・ST31 へ申し送り。D17）
- Linux の配るサーバ（ST60）。Linux では開発と試験の形だけを持つ

## Decisions

### D1. DB を先に、原本と書庫の写しを後に写す（defaults.md C1）

1 つの組の中で DB の写しを取り終えてから、原本の置き場と書庫の写しの置き場を写す。原本は置いた後に書き換えない（P4）ので、後で写した置き場は先に写した DB が指すファイルを全部持つ（余分はあってよい）。

### D2. 止めずに取り、書いている途中のファイルは写さない（defaults.md C2）

サーバも受け取りも止めない。DB は `pg_basebackup` が 1 つの時点の写しを止めずに取る。原本の置き場の `.incoming` の下は写さない。

### D3. 写すもの・写さないもの（defaults.md C3・deep.md Q9）

写す: DB・原本の置き場（`ASHIATO_MEDIA_DIR`）・書庫の写しの置き場（`ASHIATO_ARCHIVE_COPY_DIR`）。
写さない: 書き出しの置き場（`ASHIATO_EXPORT_DIR`）・`backups\pre-migrate*`・取り込み待ちの置き場（`ASHIATO_INBOX_DIR`）・`settings\`（D20）。
DB の物理の写しは、DB の中の役割の合言葉の照合用の値（`pg_authid`）と、DB の置き場の中の `postgresql.conf`・`pg_hba.conf` を含む。これは DB が持つもので、`settings\server.json` の合言葉の値そのものではない（Scenario「組に設定のファイルの合言葉の値が無い」）。

### D4. 余白が残らない回は取らず、古い組を先に消して空けない（defaults.md C4）

写す見込みの大きさ（完全は DB の大きさと、共有できない原本の大きさの和。増分は前の増分の大きさの 2 倍か、無ければ DB の大きさ）を足しても余白（D22（仮））が残るかを取る前に見る。残らなければ失敗「空きが足りない」で、組を作らない。

### D5. 最新の完全とそれに続く増分は消さない（defaults.md C5）

保持（D12）は、最新の完全とそれに続く増分を、期間を過ぎても対象から外す。

### D6. 目録を最後に書き、目録の無い組は数えない（defaults.md C6）

組のフォルダは `<組の名前>.part` で作り、中身を書き終えたら目録 `manifest.json` を書いてから名前の `.part` を外す。`.part` の組と目録の無い組は数えず、次の回の始めに消す。

### D7. 移行の前の退避には触らない（defaults.md C7）

保持が見るのは `backups\sets`（開発版は `sets-dev`）の下だけ。`backups\pre-migrate*` の名前を保持の関数に渡さない（試験で固定する）。

### D8. 夜の書き直しと重ならない（defaults.md C8）

サーバの中に 1 つの錠（`tokio::sync::Mutex`）を置き、バックアップと夜の書き直しの両方が走る間だけ握る。組を取るのは予定の仕事だけで、予定を待たずに 1 回取る口 `ashiato-server backup run` は試験の組み立て（`cfg(ashiato_test_build)`）にだけ置く（別のプロセスからの回はこの錠の外になるため。review/spec.md R10）。書き直しの「書き出しの間は始めない」と同じ形で、握れなければ `POLL`（60 秒）ごとに見直す。取る時刻は 2:00 で、書き直しの 3:30 より前。

### D9. 取り直しの細かい規則（defaults.md C9）

spec の「取る時刻を逃したら、起動の後に 1 回取る」の Requirement のとおり。眠りから覚めた後も同じ規則に入れるため、待ち方は D24（仮）（長く眠らない）にする。

### D10. 本人が使う戻す命令は作らない。戻せることは試験で確かめる（defaults.md C10）

組み直しの道具（`pg_combinebackup`）と、原本の組み直しの手順（目録を完全から順に当て、消えたファイルを戻さない）は `docs/backup-restore.md` の手で打つ手順に書き、試験の台本（`tools/backup-roundtrip.sh`）は同じ手順を関数にして使う。サーバに戻す口・画面を足さない。
依る組が欠けたときに断るのは `pg_combinebackup` 自身（premises P8 の実測）。原本の手順は、目録の「依る組」が置き場に無ければ先へ進まないと書く（spec の「組は、それとそれが依る組だけで組み直せるものを持つ」。review/spec.md R9）。配る戻す命令は ST32 の上流で決める（申し送り）

### D11. 増分の目録・鎖の元が無いとき・開発版（defaults.md C11）

- 目録は組ごとに、種類（`full` / `incremental`）・通し番号・依る組の名前・取った時刻（UTC）・DB の写しの `backup_manifest` の指紋・原本と書庫の写しの増えたファイル（相対の場所・大きさ・SHA-256）と消えたファイルの一覧を持つ
- 前の目録が無い・読めない・`pg_basebackup --incremental` が要約の欠けで断った（P10）・前の回の確かめが通らなかった・置き場に「戻した」の印（`backups\sets\restored`。手で戻す手順の台本が置く）がある・今の DB の位置（`pg_current_wal_lsn()`）が前の組の `backup_manifest` の終わりの位置より前のときは、その回を完全にし、取れたら印を消す（失敗にしない。review/spec.md R11）。
  **位置の比べだけでは足りない**: 戻した DB が前の組の終わりの位置を書き越えると、`pg_basebackup --incremental=<前の組>` は受け付け、`pg_combinebackup` も通る（premises P14。分かれた歴史が黙って混ざる）。主な合図は印で、位置の比べは印を置き忘れたときの一部を拾うだけ
- 組み直した後に、書庫の確認待ちのうち写しが無いものを数えて `GET /backup-status` に出す（取り違えて消さない）
- 開発版は置き場を `sets-dev`、時刻を 2:30 にする（D32（仮））

### D12. 30 日分は日付で数え、鎖ごと消す（deep.md Q1。推奨。答え待ち）

回が終わるたびに（取れた回も、空きが足りずに取れなかった回も）保持を走らせる（review/spec.md R4）。組の日付は、その組の時刻と、通し番号で 1 つ前の組の時刻の遅い方で数える（時計が戻っていた間の組は、前の正しい組の日付で古くなる。review/spec.md R3）。「戻せる日」の下限を「今日（日本時間）の 30 日前の日」とし、下限の日以降の組が依る鎖（完全とそれに続く増分）を全部残し、それより前の鎖を丸ごと消す。最長でおよそ 37 日分が残る（毎週の完全の間が 7 日のため）。D5・D18 を先に当てる。
- 答えが「回数で数える」なら、下限を「取れた組を新しい順に 30 個目の組」にする。「拠点外ができるまで毎週の完全を残す」なら、完全の組を消す対象から外す。「消さない」なら保持を走らせない

### D13. DB の毎日の分は増分の物理バックアップで取る（deep.md Q2。推奨。答え待ち）

完全は `pg_basebackup -D <組>\db -c fast -X stream --manifest-checksums=SHA256`、増分は同じに `--incremental=<1 つ前の組>\db\backup_manifest` を足す。役割は `ashiato_backup`（D25（仮））。合言葉は引数に載せず `PGPASSWORD` で渡す（`migrate_backup.rs` と同じ）。
写し終えたら `pg_verifybackup` で組の DB を確かめ、通らなければ失敗 `verify_failed` とし、次の回は完全にする。組み直しは `pg_combinebackup <完全> <増分…> -o <出力>`。
- 答えが「毎日も全体を写す」なら、DB は毎日 `pg_dump -Fc` の完全にし（増分の鎖は原本と書庫の写しだけ）、インストーラの D25（仮）の役割と設定の段は要らなくなる

### D14. 原本の毎週の完全は、変わらない原本をハードリンクで前の完全と共有する（deep.md Q3。推奨。答え待ち）

前の完全の組にある同じ相対の場所・大きさ・SHA-256 の原本は、新しい完全の組の中で前の組のファイルへのハードリンクにする。作れなければ（別のボリューム・上限）写す（D31（仮））。元の原本の置き場のファイルとはリンクしない。
- 答えが「毎週すべてを写し直す」なら、リンクを作らず写す

### D15. 2:00・日曜は完全・時刻を過ぎていたら起動後に取る（deep.md Q4。推奨。答え待ち）

正式版は毎日 2:00、日曜は 2:00 に完全だけ（日本時間。夏時間が無いので +09:00 の固定。`purge_compaction::next_run_after` と同じ数え方）。起動・覚めた後の取り直しの待ちは D24（仮）。
- 答えが「次の時刻まで待つ」なら、取り直しの判定を外す

### D16. 状態は口とログに残すだけ（deep.md Q5。推奨。答え待ち）

`GET /backup-status`（D28（仮））とログの 1 行。画面と収集アプリには触らない。
- 答えが「画面の帯にも出す」なら、画面の帯（`web/src`）と e2e の Task を足す。「通知でも知らせる」なら、収集アプリの Task も足す（要件を 1 つ足す）

### D17. 戻した後に消した本文が戻ることは受け入れ、ST32・ST31 へ申し送る（deep.md Q6。推奨。答え待ち）

`docs/handoff/ST32.md` と `docs/handoff/ST31.md` に、「戻すと、組を取った後に本文ごと消した記録の本文と消去の行、その後の書き出しの台帳が戻らない（ST23 C9・ST33 R23）。戻す手順で見せるか消し直すかを決める」を Q6 の番号つきで書く。`docs/backup-restore.md` の手で戻す手順にも同じ注意を書く。
- 答えが「消すときの確認に出す」なら、記録の消去の確認の文（ST23）に「バックアップにも最長 37 日残る」を足す Task を足す。「消し直せるようにする」なら、消去の台帳の写しを置き場に書く Task を足す（範囲が広がる）

### D18. 時計が狂ったと見える回は消さない（deep.md Q7。推奨。答え待ち）

保持の前に、今の時刻を前回の取れた組の時刻と比べ、前より前（`clock_behind`）か、2 日（D23（仮））を超えて先（`clock_ahead`）なら、その回は保持を走らせない。最新の組と通し番号で 1 つ前の組とで時刻の順が食い違うとき（`order_mismatch`）も同じ。比べるのはこの 2 つだけなので、時計が直って次の組が取れれば元どおり消す（Q7 の図。review/spec.md R3）。消さなかったことは状態の欄 `retention_skipped` とログに残す。取る方は止めない（D9）。
- 答えが「時計のまま消す」なら、この判定を外す

### D19. 置き場は C: の ProgramData（deep.md Q8。推奨。答え待ち）

`C:\ProgramData\ashiato\backups\sets`。権限は状態の置き場のもの（ST55 の ACL）を継ぐ。インストーラが作る（distribution の ADDED）。
- 答えが「別のドライブを選べるようにする」なら、置き場の設定（`server.json` の鍵）と権限を整える Task を足し、FR-109 を直す

### D20. 設定と合言葉は写さない（deep.md Q9。推奨。答え待ち）

`settings\` を写さない。物理の写しを戻すと DB の役割の合言葉は写したときのものになる。`settings\server.json` は消えずに残るので、合言葉がその後に変わっていれば（`repair`・ST59 の合言葉の変更）サーバが繋げない。そのときは `server.json` を退けてからインストーラの `repair` を走らせ、DB の役割（`ashiato_backup` を含む）と設定を揃え直す（`repair` は設定のファイルがあると断る。review/spec.md R2）。`docs/backup-restore.md` に書く。
- 答えが「設定と合言葉も写す」なら、`server.json` を組に写す（`owner.json` は管理者だけが読めるので写さない側に残すかを問い直す）

### D21（仮）. 名前と置き場の形

- 組のフォルダ: `backups\sets\<UTC の YYYYMMDDTHHMMSSZ>-<full|incr>\`（書く間は末尾に `.part`）。中に `db\`（`pg_basebackup` の出力）・`media\`・`archive-copy\`・`manifest.json`
- サーバのモジュール: `crates/server/src/backup/`（`plan.rs` 純粋な関数・`files.rs` 原本と書庫の写しの段・`run.rs` 組を書く段・`status.rs` 口・`mod.rs` 予定の仕事）。試験は `crates/server/src/st30_tests.rs`、純粋な関数は `plan.rs` の `#[cfg(test)]`。試験の名前の接頭辞は `st30_`
- サーバの設定の鍵: `ASHIATO_BACKUP_DIR`（既定は状態の置き場の `backups\sets` / `sets-dev`）・`ASHIATO_BACKUP_ROLE_PASSWORD`（`server.json`）・`PG_BASEBACKUP`・`PG_COMBINEBACKUP`・`PG_VERIFYBACKUP`（実行ファイル。既定は同梱の場所。開発は `PATH`）
- 開発と試験で切る: `ASHIATO_BACKUP=off`（使い捨ての DB。縦串・CI・確認バッチ。`MIGRATE_BACKUP=off` と同じ形）
- 反転条件: ST31 の上流が拠点外へ送る形で別の名前を求めたら、名前だけを替える（中身の形は変えない）

### D22（仮）. 余白はドライブの 10 % と 20 GB の大きい方

本人の C: の大きさを測っていない（P12）。DB と原本は年 3〜6 GB（NFR-5）と画像の初回の載り（NFR-6）で伸びるので、数か月分の伸びを吸える 20 GB を下限にした。
- 反転条件: 確認バッチか導入後に、本人の C: が余白を守れずに取れない日が続くと分かったら、数を下げる（数は `plan.rs` の定数 1 か所）

### D23（仮）. 「時計がずっと先」は前回の取れた組から 2 日を超えて先

毎日取るので、正しい時計なら前回からの間は 1 日前後。逃した日（PC が止まっていた）でも取り直しは起動の後なので、2 日を超えるのは「2 日以上 PC が止まっていた」か「時計が進んだ」のどちらか。前者でも消すのを 1 回見送るだけで、次の日の回は 1 日前後の間になって消す。
- 反転条件: 長く止める使い方で消さない回が続き置き場が溢れると分かったら、「2 日を超えて先」の判定を外し、通し番号と時刻の順の食い違いだけで見る形に替える（DB の時刻は同じ PC の時計なので、比べる先にならない）

### D24（仮）. 予定の待ちは 60 秒ごとに壁時計と比べる（長く眠らない）

`tokio::time::sleep` で次の時刻まで 1 回で眠ると、眠り（休止）から覚めた後にいつ起きるかが確かめていない（P11）。60 秒ごとに起きて、差し込まれた時計（`purge_compaction::Clock` と同じ形）で「その日の組があるか・取る時刻を過ぎたか」を見る。起動の直後の取り直しは、起きてから 10 分待つ（収集アプリが溜めた分が一度に届くため）。
これで眠りの前提（P11）に依る決定は無い。
- 反転条件: 60 秒の見直しが PC の眠りを妨げると分かったら（Windows の電源の記録で見る）、間を延ばす

### D25（仮）. 写しの役割 `ashiato_backup` と、変更の要約の設定はインストーラが作る

`REPLICATION` を持つ役割を作れるのは管理者だけで、管理者の合言葉は保存しない（P10）。インストーラは初めてのインストールでは DB を作るときに、更新と走らせ直しでは `repair` と同じ一時の `hba_file`（`sspi map=repair`）で DB を起こして管理者として、次をする（足りなければ足す）:
1. `postgresql.conf` の末尾に印 `# ashiato backup settings` の塊（`summarize_wal = on`）を足す（今の `CONF_MARKER` の塊には触らない）
2. 合言葉が `server.json` の `ASHIATO_BACKUP_ROLE_PASSWORD` に無ければ作って書く（秘密を書き終えてから DB を触る順。review/spec.md R2）
3. `ashiato_backup` が無ければ `CREATE ROLE ashiato_backup LOGIN REPLICATION PASSWORD …`、あって合言葉を 2. で作ったなら `ALTER ROLE … PASSWORD …`。表の権限は与えない
4. 一時の `hba_file` を消し、DB をいつもの接続の規則で起こし直す（`repair` と同じ片付け。review/spec.md R19）
`repair` は作り直す秘密に `ashiato_backup` の合言葉を足す（distribution の MODIFIED）。
`pg_hba.conf` の `replication` の行は `initdb` の既定にあるので足さない（実測）。
更新の手順（ST58 の D1）では、この段を新しい版の `migrate` の後・新しい版のサーバを起こす前に置く（サーバのサービスは止まっている）。この段が落ちたら、移行の失敗と同じく前の版へ戻す（`server.json` に足した鍵は前の版のサーバも読める —— 設定は文字列の平らな表で、知らない鍵を断らない。`crates/server/src/service.rs:218-235`）。
設定の鍵は今の設定と同じ環境変数の形（`ASHIATO_BACKUP_ROLE_PASSWORD`・`ASHIATO_BACKUP_DIR`）にする
実行時の役割 `ashiato_app` に `REPLICATION` を与えない（物理の写しは全部の表を読めるので、表の権限を絞った実行時の役割と分ける）。
- 反転条件: 一時の `hba_file` で起こす道が更新の手順の中で使えない（Windows の CI で落ちる）と分かったら、更新の手順の終わりに `repair` の口を呼ぶ形に替える

### D26（仮）. 空きは `sysinfo` の `disk` で測る

std に空きを測る関数は無い。`sysinfo`（0.37）は PC の収集アプリが既に使い（`crates/collector-windows/Cargo.toml`）、`disk` の機能だけを選べる。`unsafe` を書かずに済む。サーバの `Cargo.toml` に `default-features = false, features = ["disk"]` で足し、`tools/check-licenses.sh`・`tools/check-vulns.sh` に通す。
- 反転条件: 検査が通らない・機能を絞っても依存が膨らむと分かったら、`windows`（`Win32_Storage_FileSystem` の `GetDiskFreeSpaceExW`）に替え、`tools/check-unsafe-scope.sh` の許可に 1 か所足す

### D27（仮）. 組の記録は DB の表でなく、組のフォルダの目録に持つ

DB の表に持つと、DB を戻したときに記録も戻り（後の組を知らない DB になる）、移行・権限（`grants.sql`）・書き出しの分類（data-durability の「書き出しは台帳・導出・内部の表…」）・書き換え禁止の検査に手が入る。目録は組と一緒に消え、DB を戻しても残る。
`GET /backup-status` の失敗の記録は、置き場の `backups\sets\status.json`（最後の成功・最後の失敗・時計の守り。1 回ごとに書き直す）に持つ。
- 反転条件: ST31・ST32 の上流が、組の記録を書き出しや画面の一覧で使うと決めたら、DB の表へ移す（移行を足す）

### D28（仮）. `GET /backup-status` の形

欄と語の正本は spec の「バックアップの状態を、画面のログインが要る口とログで読める」。JSON の鍵の名前は `{ last_success: {at, kind} | null, last_failure: {at, reason} | null, sets: {count, bytes}, retention_skipped: {at, reason} | null, missing_archive_copies: number | null }` にする。
時計の狂いと更新の途中は失敗ではない（時計が狂っても取り、更新の途中は待つ）ので `last_failure.reason` に入れない。画面の口と同じ認証。`docs/openapi.json` を作り直す。
- 反転条件: 後の Story が帯や通知を足すときに欄が足りなければ足す（今の欄は消さない）

### D29（仮）. 本物の PostgreSQL 17 で組み直す試験は、使い捨ての DB のコンテナで回す

手元と Linux の CI に `pg_basebackup` は無く、共有の試験の DB（`docker compose` の `db`）で `summarize_wal` を入れると他の試験の DB に効く。新しい台本 `tools/backup-roundtrip.sh` が、使い捨ての `postgres:17` のコンテナを空いた番号で起こし（`summarize_wal = on`・`ashiato_backup`）、
サーバの実行ファイルの `PG_BASEBACKUP` などに、コンテナの中の道具を同じ場所に組の置き場を据えて呼ぶ包み（`tools/pg_dump-docker.sh` と同じ形の `tools/pg_backup-docker.sh`）を渡し、試験の組み立ての `ashiato-server backup run` で組を取って組み直し、行の数と原本の指紋を比べる。
Windows の本物（同梱の道具・ProgramData の権限・サービスのアカウント）は、新しい台本 `tools/release/backup-install.sh` を CI の job `install-windows` で回す（ST58 の `update-apply-install.sh` と同じ形。`--self-test` は偽の道具で確かめの論理だけを試す）。
- 反転条件: Linux の CI で docker の中の docker が使えないと分かったら、組み直しの試験を `install-windows` の job だけに置く

### D30（仮）. 同梱の PostgreSQL に 3 つの実行ファイルを足す

`tools/release/pgsql.lock` の `executables` に `pg_basebackup`・`pg_combinebackup`・`pg_verifybackup` を足す（EDB の zip にある。P3）。依る DLL は今の 7 つと同じ組（`libpq` など）で、`tools/release/pgsql.sh` の写す一覧の検査が見る。
- 反転条件: 足した実行ファイルが今の DLL の組で動かない（`install-windows` で落ちる）と分かったら、要る DLL を足す

### D31（仮）. 原本の増分は、相対の場所と大きさと SHA-256 で「増えた・消えた」を決める

原本は書き換えない（P4）ので、相対の場所が前の目録に無いものを「増えた」、前の目録にあって今の置き場に無いものを「消えた」にする。前の目録と大きさか SHA-256 が違うもの（書き換えた・壊れた）は「増えた」に入れて写す（数は目録に残るだけで、状態の口には出さない）。
途中で止まった回の続きは、`.part` の組の中で写し終えたファイル（大きさと SHA-256 が合うもの）を使う。ハードリンク（D14）が作れなければ写す。
- 反転条件: 原本の数が多く SHA-256 の計算が 2:00〜3:30 に収まらないと分かったら、前の目録と大きさと更新の時刻が同じものは計算を省く

### D32（仮）. 開発版は `sets-dev`・2:30

同じ PC で正式版と開発版が並ぶ（FR-109 ★ 2026-11-03）。置き場を分け、時刻を 30 分ずらして同時に写さない。
- 反転条件: 開発版の DB の大きさで 30 分に収まらないと分かったら、錠（D8）を PC 全体で取る形にする

### D33（仮）. 失敗した回の後は、1 時間空けて 1 日 3 回まで

60 秒ごとの見直し（D24（仮））のままだと、失敗した回の後も「その日の組が無い」に当たり続け、毎分やり直す（review/spec.md R12）。失敗の後は 1 時間空け、1 日に 3 回まで試す。3 回とも失敗した日は次の日の取る時刻まで取らない。
- 反転条件: 一時の失敗（DB が起き直した直後など）で 1 日に 3 回とも落ちる日があると分かったら、間を短くして回数を増やす

## Risks / Trade-offs

- [拠点内の組は DB と同じドライブにある] → ドライブの故障は守らない。拠点外（ST31）までは誤操作・壊れた移行・DB の壊れだけを守る（Q8。GO 資料で見せる）
- [増分の物理の写しは同じ大きな版（17）でしか組み直せない] → 大きな版を上げた後も 30 日（拠点外は 12 か月）は 17 の道具が要る。`docs/handoff/ST31.md` に書いてある（review/deep.md R14）。FR-114 の大きな版の上げ方の未決（`docs/requirements.md` の [NEEDS CLARIFICATION]）に結ぶ
- [10 日以上止まると、次は完全] → 失敗にしないので記録は失わない。完全が 1 回で終わらなければ続きから進む（D31（仮））
- [印を置かずに DB を戻すと、次の増分が分かれた歴史に積まれうる] → 戻す道は `docs/backup-restore.md` の手順（台本が印を置く）だけにし、戻した後の最初の回は完全になることを手順に書く。配る戻す命令（ST32）は印を必ず置く形にするよう申し送る（`docs/handoff/ST32.md`。Task 7）
- [書き直し（3:30）の翌日の増分は表の全部を持つ] → 本文を消した翌日だけ増分が大きい。余白（D4）の見込みに入れる
- [目録の無い組・壊れた組は数えない] → 壊れた組に依る増分は組み直せない。`pg_verifybackup` で取った直後に確かめ、通らなければ失敗 `verify_failed` とし、次の回は完全にする（spec の完全に落とす条件）
- [最初の完全には原本の置き場 1 つ分と DB の写しと余白の空きが要る] → 本人の C: の空きは測っていない（P12）。足りなければ黙って取らない（状態の口にだけ出る）。数は第 1 回の Q8 の context に出した（review/spec.md R21）
- [ハードリンクを共有する原本が壊れると、どの週の写しも壊れている] → Q3 の代償。元の原本とは共有しない

## Migration Plan

- 既に入れてある本人の環境: ST58 の更新の手順でこの版を入れると、インストーラが設定の塊と `ashiato_backup` を足し（D25（仮））、DB を起こし直す（`summarize_wal` は起こし直しで効く）。次の 2:00 か起動の 10 分後に最初の完全を取る
- 移行は足さない（D27（仮））ので、戻し（FR-119）は今のまま。前の版に戻すと、前の版のサーバはバックアップを取らず、`backups\sets` は残る
- 開発と確認の DB は `ASHIATO_BACKUP=off` で取らない（`tools/stack.sh`・`tools/dev.sh`・確認バッチ）

## Open Questions

（無し。Q1〜Q9 は第 1 回の深掘りの答え待ち）
