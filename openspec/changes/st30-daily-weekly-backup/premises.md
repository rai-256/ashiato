# ST30 の前提（外の形式・振る舞い）

問いを立てる前に確かめたもの（2026-11-27）。確かさは story-upstream の 1〜5（1 言っただけ / 2 出所を示した / 3 辿った / 4 走らせた / 5 実物で再現した）。

**失われるもの（`loss`）のある問いは Q1（30 日を過ぎたバックアップを消す: `discarded`）・Q6（消した本文が戻った後: `uncaptured`）・Q7（時計が狂ったときの消し方: `discarded`）。**
Q1 の消す単位は P8（増分の鎖の形。確かさ 2）に依る。P8 が外れても鎖を切らないよう、Q1 は「完全とそれに続く鎖ごと消す」形で書いた（P8 が誤りでも残しすぎるだけで、戻せない鎖は作らない）。
Q6・Q7 は外の形式に依らない（repo のコードと要件だけ）。
P2・P3・P6・P8・P10・P11 は Q2〜Q4 の推奨（B。後から替えれば次の回から替わる）の土台。spec の段か下流の最初の Task で、本物の Windows（CI の `install-windows`）か同梱の zip に当てて 4 へ上げる。

| # | 前提 | 何が依るか | 確かめ方 | 結果 | 出所 | 確かさ |
|---|---|---|---|---|---|---|
| P1 | 同梱の DB は PostgreSQL 17（EDB の Windows の zip 17.6-1） | Q2（17 から入った増分の物理バックアップを使えるか） | `tools/release/pgsql.lock:2` を読む | `version=17.6-1` | 実物（repo） | 2 |
| P2 | PostgreSQL 17 は `pg_basebackup --incremental=<前の backup_manifest>` で増分の物理バックアップを取り、`pg_combinebackup` で完全と増分を 1 つに組み直して戻す。DB 側に `summarize_wal = on` と、複製の権限（`REPLICATION`）を持つ役割と `pg_hba.conf` の `replication` の行が要る | Q2 の推奨・インストーラが DB の設定に足すもの | 公式文書 https://www.postgresql.org/docs/17/app-pgbasebackup.html ・ https://www.postgresql.org/docs/17/app-pgcombinebackup.html ・ https://www.postgresql.org/docs/17/runtime-config-wal.html#GUC-SUMMARIZE-WAL | 文書にそう書いてある（走らせていない） | 公式文書（知識からの URL。この段では開いていない） | 2 |
| P3 | 同梱している実行ファイルは `postgres` `initdb` `pg_ctl` `psql` `pg_dump` `pg_restore` `pg_isready` の 7 つで、`pg_basebackup` と `pg_combinebackup` は入れていない（EDB の zip には入っている見込み） | Q2 の推奨を選ぶと `pgsql.lock` の `executables` に 2 つ足す | `tools/release/pgsql.lock:11` を読む。zip の中身は開いていない | 7 つ。EDB の zip（sha256 は `pgsql.lock:4` と一致）の一覧には `pgsql/bin/pg_basebackup.exe` `pg_combinebackup.exe` `pg_verifybackup.exe` `pg_walsummary.exe` `pg_dumpall.exe` がある（review/deep.md R7。走らせていない） | 実物（repo と zip の一覧） | 3 |
| P4 | 原本の置き場（D-02）のファイルは、置いた後に書き換えない。受け取りは `.incoming/<uuid>.part` に書いて名前を変えて置き、サーバが消すのは `.incoming` の `.part` だけ | Q3（毎週の完全で、変わらないファイルを共有してよいか）・バックアップ中も書き込みが続くこと（壊してはいけないもの） | `crates/server/src/media.rs:1-9`（受け取りの流れ）・`:173-183`（起動時に `.part` だけ消す）・`grep -rn remove_file crates/server/src` で原本を消す口が他に無いことを辿った | 置いた原本を消す・書き換える口は見つからなかった | 実物（repo） | 3 |
| P5 | 書庫の写しの置き場（`ASHIATO_ARCHIVE_COPY_DIR`。ST12 がバックアップの対象に入れると決めた）は、確認待ちの写しを消すことがある（追記だけではない） | 増分で「消えたファイル」を扱う必要がある（defaults.md C11） | `crates/server/src/archive/worker.rs:1955-1969` | 確認待ちの書庫が使わなくなった写しは消す | 実物（repo） | 3 |
| P6 | Windows の NTFS は同じボリュームの中でハードリンクを作れる（1 つの中身を 2 つの名前で指す） | Q3 の推奨（毎週の完全の中で、変わらないファイルを前の完全と共有する） | 知識。ProgramData は C: の上にある | 走らせていない | 知識 | 1 |
| P7 | 拠点内のバックアップの置き場は ProgramData の下（Windows では `C:\ProgramData\ashiato\backups`）。DB と原本の置き場と**同じドライブ**に乗る | 同じドライブが壊れると、拠点外（ST31）ができるまでは全部失う（Q1〜Q3 の前提として points に書く） | 要件 FR-109・`docs/handoff/ST30.md` の ST55 D13・D14 | 要件がそう定めている | 要件 | 2 |
| P8 | 増分は 1 つ前の回の目録（`backup_manifest`）に対して取るので、毎日の増分は前の日の増分に依る鎖になる（毎週の完全だけに依るのではない） | Q1 の消す単位（完全とそれに続く鎖） | 同梱の zip の `pgsql/doc/src/sgml/man1/pg_basebackup.1`（「combine it with the previous backups upon which it depends」）を review が読んだ | 鎖になる | 公式文書（zip の man） | 2 |
| P9 | 試験の記録の DB（`ashiato2-verify-db-1`、PostgreSQL 17.11、`core.event` 43,360 行。本人の記録ではない）は 52,254,387 B、`pg_dump -Fc` は 9,195,399 B（17.6 %）。`core` の表 41 MB のうち索引が 23 MB | Q2 の容量の比べ（毎日の全体 30 回 ≒ DB の 5 倍で、毎週の物理の完全 5〜6 回と同じ桁） | review/deep.md R6 が `pg_database_size` と `pg_dump -Fc` を走らせた（2026-11-27） | 上のとおり。本人の記録の大きさでは測っていない | 実物（試験の DB） | 4 |
| P10 | `summarize_wal` は既定で off、`wal_summary_keep_time` は既定 10 日。インストーラは `postgresql.conf` に足す行を印（`CONF_MARKER`）があれば足さないので、入れてある環境に新しい設定が届かない。管理者の合言葉は保存しないので、サーバは設定も複製の役割も作れない | Q2 の推奨の費用（入れてある環境へ届ける手順・10 日止まったら次は完全） | Docker の 17.11 で `SHOW`（review R7）・`crates/installer/src/db.rs:28-48`・`crates/installer/src/secrets.rs:86` | 上のとおり | 実物（Docker・repo） | 4（設定の既定）／3（インストーラ） |
| P11 | Windows の眠り（休止）から覚めた後、サーバの `tokio::time::sleep` で待っている夜の仕事がいつ起きるか | Q4 の「覚めた後に取り直す」 | 確かめていない（`crates/server/src/purge_compaction.rs:57-66` が同じ待ち方） | 未確認 | 知識 | 1 |
| P12 | 本人の PC の C: の大きさと空き、原本の置き場の伸び（ST35 の後を含む） | defaults.md C4（取った後に残す余白） | 確かめていない。サーバに空きを測るコードは無い（`grep -rn -i 'free_space\|GetDiskFreeSpace\|statvfs' crates/server/src` が 0 件） | 未確認 | —— | 1 |
