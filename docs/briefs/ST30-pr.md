# ST30 —— 毎日と毎週のバックアップが回る

change: `openspec/changes/st30-daily-weekly-backup/`

## deep.md に積んだ未決（A）

なし

## 仮決め（B）と Ruling

design の（仮）:
- D21（仮）. 名前と置き場の形
- D22（仮）. 余白はドライブの 10 % と 20 GB の大きい方
- D23（仮）. 「時計がずっと先」は前回に取りにいった回から 2 日を超えて先
- D24（仮）. 予定の待ちは 60 秒ごとに壁時計と比べる（長く眠らない）
- D25（仮）. 写しの役割 `ashiato_backup` と、変更の要約の設定はインストーラが作る
- D26（仮）. 空きは `sysinfo` の `disk` で測る
- D27（仮）. 組の記録は DB の表でなく、組のフォルダの目録に持つ
- D28（仮）. `GET /backup-status` の形
- D29（仮）. 本物の PostgreSQL 17 で組み直す試験は、使い捨ての DB のコンテナで回す
- D30（仮）. 同梱の PostgreSQL に 3 つの実行ファイルを足す
- D31（仮）. 原本の増分は、相対の場所と大きさと SHA-256 で「増えた・消えた」を決める
- D32（仮）. 開発版は `sets-dev`・2:30
- D33（仮）. 失敗した回の後は、1 時間空けて 1 日 3 回まで
- D34（仮）. 置き場は、インストーラのサブコマンド `backup-dir` で選ぶ
- D35（仮）. 選んだ置き場に届かない回は、既定の置き場に取る
- D36（仮）. 保持は 2 つの置き場のそれぞれに当て、前に選んでいた置き場には触らない
- D37（仮）. 選ばせない置き場は、場所の形と、権限を付けて読み返した結果で決める
- D39（仮）. 判定の関数の細かい読み方（`plan.rs`）
- D40（仮）. 原本と書庫の写しの段の細かい形（`files.rs`）
- D41（仮）. 組を書く段の細かい形（`run.rs`）
- D42（仮）. 保持と空きの確かめの細かい形（`run.rs`）
- D43（仮）. 予定の仕事の細かい形（`mod.rs`・`purge_compaction.rs`）
- D44（仮）. 状態の口の細かい形（`status.rs`）
- D45（仮）. 手で戻す台本の細かい形（`tools/backup-restore-files.sh`）
- D46（仮）. 2 つの置き場の細かい形（`plan.rs`・`run.rs`・`mod.rs`・`status.rs`）
- D47（仮）. `backup-dir` の細かい形（`crates/installer/src/backup_dir.rs`）
- D48（仮）. 名前が UTF-8 でないファイルは写さずに数える（`files.rs`）
- D50（仮）. 前回に取りにいった回と、時計が先へ進んだ回の記録の形（`run.rs`・`plan.rs`）
- D53（仮）. 時計の記録の細かい形（`run.rs`・`plan.rs`）
- D54（仮）. 書きかけの組は、サーバ自身が書き始めたものだけ引き継ぐ（`run.rs`）
- D55（仮）. 道具は 6 時間で打ち切り、サーバが止まるときは途中でやめる（`run.rs`・`files.rs`）
- D57（仮）. 選んだ置き場に書く回は、既定の置き場の書きかけも片付ける（`run.rs`）
- D58（仮）. 回の途中で置き場が替わったら、その回を失敗にして書きかけを残さない（`run.rs`）

全 Task の ledger の `Ruling:`（逐語）:
- 全 Task の ledger の `Ruling:`（逐語）:
- Ruling: 「その日の組」は通し番号が最後の組の時刻が [今日の取る時刻, 今] にあること（design D39（仮）） — 時計が戻っても取る Scenario を満たすため — 違えば `decide` の 1 行。余分な組が 1 つ増える側
- Ruling: 前の見直しの時刻は `decide` の入力に持たせない（design D39（仮）） — 眠りから覚めた回は次の見直しが同じ判定で拾い、結論が変わらない — 違えば `ScheduleInput` に欄を 1 つ足す
- Ruling: 起きた時刻が今より先なら起動の待ちを当てない・今より先の失敗は回数には数え 1 時間の起点にしない（design D39（仮）） — 時計が戻って待ち続けるのと毎分やり直すのを避ける — 違えば `decide` の条件 2 つ
- Ruling: 余白の 20 GB は 20 × 1024^3 バイト（`plan::GIB`。design D39（仮）） — Windows の表示と同じ — 違えば定数 1 つ
- Ruling: 保持は最後の組の鎖も残し、消す組は新しい方から返す（design D39（仮）） — 消さない側。途中で止まっても残りが組み直せる — 違えば `sets_to_delete` の 2 行
- Ruling: 目録の断片は増えた・消えたに加えてその回の全ファイル（files）も持つ（design D40（仮）） — 次の回が 1 つ前の目録だけで比べられる（鎖を畳まない） — 違えば欄を落として畳む関数を足す。目録が 1 件あたり約 150 バイト太る
- Ruling: 前の回にファイルのあった置き場が見えない回は失敗にする（design D40（仮）） — 外したドライブを「全部消えた」と数えた組を取れた回にしない — 違えば `copy_tree` の条件 1 つ
- Ruling: 共有の前に前の完全の組のファイルの SHA-256 を読んで確かめる（design D40（仮）） — 組の中で壊れた原本を次の完全へ引き継がない — 違えば `holds` の 1 呼び出し。完全の回の読みが原本 1 つ分増える
- Ruling: 置き場の中のリンクは辿らず数だけ返す（design D40（仮）） — 置き場の外の設定・秘密を組に入れない — 違えば `walk` の分岐。リンクの先の原本は写らない（Task 3 が数をログに出す）
- Ruling: 増分の pg_basebackup が失敗したら理由を読まずに同じ回で完全を 1 回試す（design D41（仮）） — 断りの文は DB の言語で変わり、要約の欠け以外（時系列の食い違い）でも毎回断られ続けうる。完全は増分より失わない側 — 一時の失敗でも完全を試すので、その回の組が大きくなりうる（Task 4 の空きの見込みは増分の分）。違えば `take` の分岐 1 つ
- Ruling: 鎖の上の組の欠け・DB の写しの目録の指紋の不一致・壊れた状態の記録・DB の位置が読めない回も完全にする（design D41（仮）） — 組み直せない増分を作らない — 完全が余計に 1 回取れる。違えば `extendable` / `read_status`
- Ruling: 目録の無い組の片付けは、写し終えた原本のあるいちばん新しい残りを名前を替えて引き継ぐ（design D41（仮）） — 「次の回が片付ける」と「写し終えた原本を写し直さない」を両方満たす — 違えば `prepare_part`
- Ruling: 同じ秒の名前は 1 秒ずらす・道具の既定はサービスなら実行ファイルの隣の pgsql/bin（design D41（仮）） — 既に入れた環境の server.json に PG_BASEBACKUP が無くても動く — 違えば `free_name` / `from_values`
- Ruling: 本物の pg_verifybackup は pg_waldump を要る。D30（仮）の 3 つに pg_waldump を足すよう design D30 に実測を書いた（実装は Task 9） — 足さないと配った形の全部の回が verify_failed — `--no-parse-wal` にする場合は WAL の確かめを失う
- Ruling: ドライブを測れない回は取らず no_space にする（design D42（仮）） — 余白を確かめられないまま書くと DB のドライブを埋めうる — 測れない置き場ではどの回も取れない（状態の口とログに出る）。違えば `ensure_room` の分岐 1 つ
- Ruling: 完全の見込みは相対の場所と大きさだけで共有を数え、引き継ぐ書きかけの原本は数えない。増分は前の増分の組の全部の大きさの 2 倍（design D42（仮）） — 2:00 の回で原本を 2 度読まない — 同じ大きさで中身の違う原本だけ見込みが小さくなる。違えば `unshared_bytes`
- Ruling: 増分を断られて完全に替える回は完全の見込みで空きを確かめ直す（design D42（仮）） — Task 3 の ledger が残した穴（増分の見込みで完全を書く） — その回は組が取れず次の試しに回る。違えば `take` の呼び出し 1 つ
- Ruling: 残す組が目録の読めない組に依る回は何も消さない（design D42（仮）） — 鎖が分からないまま依り先の完全を消すと戻せない — 置き場がその鎖の期間の分だけ長く膨らむ。違えば `retention` の条件 1 つ
- Ruling: 時計の守りの前回は状態の記録、無ければ置き場の 1 つ前の組（design D42（仮）） — 記録が壊れた回に時計の守りが外れない — 違えば `retention` の 3 行
- Ruling: rustix を 1.1.6、url を 2.5.9（連れて form_urlencoded 1.2.3）へ上げた — `sysinfo` を足して依存を変えた Task の検査が落ち、CH26（PR #377）が未 merge のため。AGENTS.md の「互換の範囲で上げる」。lock の差分は CH26 と同じ行 — 違えば Cargo.lock を戻して CH26 の merge を取り込む
- Ruling: 例外の表に RUSTSEC-2026-0459（libsqlite3-sys 0.30.1。期限 2027-02-20。「届かない: 開くのは本人のブラウザが書いた履歴の写しで、書ける者は収集アプリの記憶をもともと読める」） — 直る 0.39 は rusqlite 0.32 と互換でない。開くのは history/read.rs の写しだけと確かめた。CH26 と同じ行 — 違えば表の 4 行を消して rusqlite を上げる
- Ruling: 例外の表に RUSTSEC-2026-0543（chrono 0.4.45。期限 2027-02-20。「届かない: 保守終了の知らせで、直す版も既知の欠陥も無い」） — 直す版が無い。CH26 と同じ行 — 違えば表の 4 行を消して chrono を置き換える
- Ruling: その日の失敗の時刻を status.json の recent_failures にも残す（design D43（仮）） — 手元の一覧だけだと起き直すたびに 1 日 3 回と 1 時間の間が数え直しになる — 状態の記録の欄が 1 つ増えるだけ。違えば欄と `watch` の読み込みを消す
- Ruling: 更新の途中の印の有無を確かめられないときは取る（design D43（仮）） — 取らない日が黙って続くほうが失う。印はサーバのアカウントが読める（ST58 の ACL）ので通常は起きない — 更新の途中に 1 回取りうる。違えば `Schedule::updating` の 1 行
- Ruling: バックアップの設定を読めないときはサーバを起こしたまま予定の仕事を起こさない（design D43（仮）） — 記録の受け取りを止めない — 取れていないことは状態の口（Task 6）とログでしか分からない。違えば `backup::start` で起動を断る
- Ruling: tools/smoke.sh と tools/check-panic-log.sh も ASHIATO_BACKUP=off（design D43（仮）） — どちらも MIGRATE_BACKUP=off を渡す使い捨ての DB — 違えば各 1 行を消す
- Ruling: ログの「取れた」の語は `taken`（`kind="backup"` の `reason`。design D44（仮）） — spec は「同じ語で 1 行」と言うが取れた回の語を決めていない — 違えば run.rs の 1 行と試験の語
- Ruling: 写しの無い確認待ちは目録の `stored_path` にファイルがあるかで、全部の利用者をファイル 1 つ 1 件で数え、確かめられなければ null（design D44（仮）） — 取り込み器が読むのはこの場所で、0 と言うと失ったことが見えない — 写しの置き場を移すと「無い」に数える。違えば `missing_archive_copies` の 1 関数
- Ruling: 状態の記録が読めない・1 MB を超えるときは記録の 3 欄を null、置き場が読めなければ sets は 0（design D44（仮）） — 口は 500 にせず分かる欄を返す — 違えば status.rs の分岐
- Ruling: 手で戻す台本は bash の入口 + Python 3 の標準ライブラリで書き、配布物に入れない（design D45（仮）） — 目録が JSON で、Task 8 の試験と手順が同じ処理を使うため — Windows で戻すのに WSL か Git Bash と Python が要る。不便なら ST32 で製品の命令に書き直す
- Ruling: 台本に `--chain` を足した — 欠けた組の名前を DB の組み直しの前に示すため（pg_combinebackup の誤りは位置の番号だけ） — 要らなければ消すだけ
- Ruling: 7.1 の検証の入口を tools/check-st30-handoff.sh に訂正（plan_fix、承認 machine） — 元のコマンドは引数なしで必ず落ちる — 新しい入口が見る範囲が足りなければ入口を直し直す
- Ruling: backup-roundtrip.sh は RUSTFLAGS を付けず、ASHIATO_RELEASE を外した cargo build で試験の組み立てを作る — build.rs がこの組み立てに cfg(ashiato_test_build) を付けるので同じ中身になり、RUSTFLAGS を付けると CI と手元で依存を丸ごと組み直す — 間違っていれば台本の 1 行を替えるだけ（差し込みが無ければ Scenario が落ちるので黙っては通らない）
- Ruling: Scenario「選んだ置き場に戻った回…」は、置き場ごとに状態の置き場も分けて取る — いまのサーバは置き場を 1 つしか知らず、状態の記録を共有すると 3 回目が完全になる（2 つの置き場の判定は Task 11 の st30_place_ が偽の道具で見る）。Task 8 が見るのは本物の PostgreSQL の側（premises P16） — Task 11 の後に 1 つの状態の置き場と印 place.json で通す形へ替えるなら台本のこの 1 本を直す
- Ruling: --only は後ろの引数を空白で繋いで 1 つの名前にする — tasks.md の絞った検証が名前を引用せずに渡す — 台本の数行
- Ruling: 写しの役割の合言葉の `ALTER ROLE` は、合言葉を作った回だけでなく毎回、設定の値で流す（D25（仮）の 3. より広い） — 設定に書いた後・ALTER の前に落ちると、作った回だけの形では走らせ直しで揃わないため — 違っていれば、走らせ直しのたびに同じ合言葉の検証値が作り直されるだけ（`role_sql` を条件つきに戻す）
- Ruling: 組の置き場は ACL を足さず状態の置き場から継ぐ。作る間だけ親 `backups` に作る権限を足し、作った置き場の持ち主を管理者にする（D19「継ぐ」） — 作った者に明示の項目を残さない — 違っていれば `backup_sets_acl_commands` に明示の ACL を足す
- Ruling: 差し込み `ASHIATO_SETUP_TEST_STOP_AT=after-backup-role` は、合言葉を設定から外してから止まる — 並びは設定が先なので、止まるだけでは spec の GIVEN「役割はあるのに合言葉が無い」にならない — 違っていれば試験の台本の側で外す
- Ruling: 初めてのインストールでは、この差し込みは役割の完了記録を書いた後で止まる — 役割の途中で止めると走らせ直せず repair になる（ST55 の形） — 違っていれば止める位置を移す
- Ruling: 「ST30 より前の版」の GIVEN は、試験の旧 zip（同じ commit から版番号だけを替えて組むので ST30 の整えを含む）を入れた後に、要約の塊・`ashiato_backup`・設定の合言葉・組の置き場を外して作り、外れたことを読んでから更新する — tasks.md の「前の版の zip」は ST30 より前の中身を持たず、ST30 より前の commit の zip を CI で別に組むと組み立てが 1 回ぶん増える — 違っていれば（前の版の本物の形と食い違う所を見落とすなら）`package-windows` に ST30 の前の commit の zip を足し、`make_pre_st30` を消す
- Ruling: サービスのサーバに組を取らせる差し込みは `ASHIATO_SERVER_TEST_BACKUP_NOW`（試験の組み立てだけ。組がまだ無いときに、取る時刻の前と起動の後の待ちを飛ばして完全を取る） — tasks.md の言う「予定を今にする差し込み」がサーバに無く、時計を差し替える形は起動の後の 10 分の待ちを残す — 違っていれば差し込みの条件を `backup/mod.rs` の 1 か所で替える
- Ruling: 選んだ置き場の指定が絶対の場所でない・印の鍵が無いときは、設定の誤り（予定の仕事を起こさない）にせず届かない置き場にする（design D46（仮）） — 既定の置き場には取り続けられる — 気づきにくければ状態の口の `chosen_unavailable` を見る。誤りにするなら `from_values` の 1 か所
- Ruling: 戻した後の最初の組の通し番号より前の組には、どちらの置き場でも増分を積まない（`extend_floor`。D46（仮）） — 戻した印は最初に取れた回で消えるので、別の置き場の戻す前の鎖に積んでしまう（D11） — 要らなければ 1 回ぶん完全が減るだけ
- Ruling: 置き場を替えた直後の原本の比べる相手は、もう一方の置き場の最後の組（D46（仮）） — 原本の置き場が見えないことを空として取らない D40 の守りを保つ — 原本の置き場をわざと消した直後の切り替えは `media_copy_failed` になる
- Ruling: 時刻の順の食い違いは、書く置き場なら回の全体、もう一方なら その置き場だけを消さない（D46（仮）） — 書かなくなった置き場の食い違いで両方の保持が止まり続けないため — 消しすぎる側に倒れると分かったら全体を見送る形に戻す
- Ruling: 選んだ置き場の権限は、受け継ぎを切って既定の置き場と同じ 2 項目に特権で置き換え、SDDL を受け継ぎの印を除いて比べる（design D47（仮）） — 別の PC で付いた明示の項目が残ると読み返しが食い違う — 足りなければ `backup_dir.rs` の 2 関数だけを直す
- Ruling: ドライブの根が無い種類（NoRootDirectory）もネットワークと同じく断る（D47（仮）） — 上がった側からは割り当てたネットワークのドライブが見えない — 誤って断れば理由が出るだけで、設定は変わらない
- Ruling: サーバを止めるのは置き場の読み返しが通った後、印と設定は止めている間に書く（D47（仮）） — 断る回にサーバを止めない — 順の入れ替えは `select_backup_dir` の 1 か所
- Ruling: 本人の SID は設定の値が SID の形のときだけ使う（D47（仮）） — 設定はサーバのサービスが書け、値は管理者の PowerShell の式に載る — 状態の置き場の権限からの読みに落ちるだけ
- Ruling: 前からある `sets` は持ち主が管理者か SYSTEM のものだけ受け入れる（D47（仮）） — ほかの利用者が先に作ったフォルダに DB の写しを書くと、中に仕込んだ権限で読まれうる — 本人が手で作った `sets` は断られる。持ち主の条件は `sets_acl_command` の引数 1 つ
- Ruling: 置き場の持ち主と権限は、リンクでなく解いた場所と一致することを見た同じハンドルで書き換え、`takeown` を使わない（D47（仮）） — 確かめと書き換えの間のリンクの差し替えで、ほかの場所の権限を管理者が替えてしまう — 正当な置き場が一致しないと分かれば断られるだけ
- Ruling: 持ち主の確認はどの書き換えにも当て、この回に作った直後だけ作った管理者本人も受け、作った置き場が権限を絞った後も空でなければ使わない（D47（仮）） — 作ってから絞るまでの間の差し替えと仕込みを塞ぐ — 誤って断れば理由が出るだけで、設定は変わらない
- Ruling: `last_attempt` の無い状態の記録は失ったときと同じに数え直し、置き場の中身を読めない回は何も消さず `last_attempt` も書かない（design D53（仮）） — 読めない置き場を空と数えると進む前の組が次の回で消える — 読めない回が続くと古い組が消えない。直すのは `retention` の 1 か所
- Ruling: 数え直した件はほかの置き場の通し番号を持たず、次に読めた回の組を全部、前の組とみなす（D53（仮）） — D50 の読めない置き場と同じ消さない側 — 残り過ぎれば `recount_jumps` だけを直す
- Ruling: 記録を失った回に読めなかった選んだ置き場は印を `recount_pending` に残し、読めた回に数え直す（D53（仮）） — 数え直さないとその置き場の進む前の組が消える。読めるまで全部を止めると空きが戻らない — 直すのは `recount` の 1 関数
- Ruling: 数え直しでこの回に取れた組の件ができていなければ、この回を記録がある回と同じにもう 1 回数える（D53（仮）） — 失敗した回と置き場をまたぐ間は組の時刻の並びに現れない — 数え方は `count_clock` の 1 か所

## Task

16 Task のうち、埋めた Task は 16 本。
残した項目は無い。

## 通した検証（`evidence.jsonl` の項目とコマンドごとの最新）

- 1.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-server --lib st30_plan_ && test "$(cargo test -p ashiato-server --lib st30_plan_ -- --list 2>/dev/null | grep -c ": test$")" -ge 30'` → rc=0（PASS・head f34682a）
- 2.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_media_ && test "$(cargo test -p ashiato-server st30_media_ -- --list 2>/dev/null | grep -c ": test$")" -ge 8'` → rc=0（PASS・head 1b0559d）
- 3.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_run_ && test "$(cargo test -p ashiato-server st30_run_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` → rc=0（PASS・head 51d25fd）
- 3.1 `tools/release/check-artifacts.sh --self-test` → rc=0（PASS・head 51d25fd）
- 4.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_keep_ && test "$(cargo test -p ashiato-server st30_keep_ -- --list 2>/dev/null | grep -c ": test$")" -ge 16'` → rc=0（PASS・head f1eb10e）
- 4.1 `tools/check-licenses.sh` → rc=0（PASS・head f1eb10e）
- 4.1 `tools/check-vulns.sh` → rc=0（PASS・head f1eb10e）
- 5.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_sched_ && test "$(cargo test -p ashiato-server st30_sched_ -- --list 2>/dev/null | grep -c ": test$")" -ge 15'` → rc=0（PASS・head a3c8d76）
- 5.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server purge_compaction && test "$(cargo test -p ashiato-server purge_compaction -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` → rc=0（PASS・head a3c8d76）
- 5.1 `tools/check-scheduled-clock.sh` → rc=0（PASS・head a3c8d76）
- 6.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_status_ && test "$(cargo test -p ashiato-server st30_status_ -- --list 2>/dev/null | grep -c ": test$")" -ge 6'` → rc=0（PASS・head be87a36）
- 6.1 `./tools/check-openapi.sh` → rc=0（PASS・head be87a36）
- 6.1 `tools/check-log-private.sh` → rc=0（PASS・head be87a36）
- 7.1 `tools/check-handoff-reaches-brief.sh` → rc=1（FAIL・head 50fbab7）
- 7.1 `tools/check-st30-handoff.sh` → rc=0（PASS・head 0b2e274）
- 7.1 `bash -c 'grep -q "Q6" docs/handoff/ST32.md && grep -q "Q6" docs/handoff/ST31.md && grep -q "repair" docs/backup-restore.md && grep -q "ashiato-backups" docs/backup-restore.md && grep -q "backup-dir" docs/backup-restore.md && grep -qF "backups\\restored" docs/backup-restore.md && test -x tools/backup-restore-files.sh'` → rc=0（PASS・head 0b2e274）
- 8.1 `scripts/quiet-run roundtrip -- tools/backup-roundtrip.sh` → rc=0（PASS・head 6c4b4a2）
- 8.1 `bash -c 'test "$(tools/backup-roundtrip.sh --list | grep -c .)" -ge 9'` → rc=0（PASS・head 6c4b4a2）
- 9.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup st30_setup_ && test "$(cargo test -p ashiato-setup st30_setup_ -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` → rc=0（PASS・head 7807f1e）
- 9.1 `cargo clippy -p ashiato-setup --all-targets --target x86_64-pc-windows-gnu -- -D warnings` → rc=0（PASS・head 7807f1e）
- 9.1 `tools/release/check-artifacts.sh --self-test` → rc=0（PASS・head 7807f1e）
- 10.1 `tools/release/backup-install.sh --self-test` → rc=0（PASS・head 0da5283）
- 10.1 `tools/release/check-ng-observations.sh tools/release/backup-install.sh` → rc=0（PASS・head 0da5283）
- 10.1 `tools/release/backup-install.sh --list` → rc=0（PASS・head 0da5283）
- 11.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_place_ && test "$(cargo test -p ashiato-server st30_place_ -- --list 2>/dev/null | grep -c ": test$")" -ge 25'` → rc=0（PASS・head c05270b）
- 11.1 `./tools/check-openapi.sh` → rc=0（PASS・head c05270b）
- 11.1 `tools/check-log-private.sh` → rc=0（PASS・head c05270b）
- 12.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup st30_backupdir_ && test "$(cargo test -p ashiato-setup st30_backupdir_ -- --list 2>/dev/null | grep -c ": test$")" -ge 12'` → rc=0（PASS・head f19e3a0）
- 12.1 `cargo clippy -p ashiato-setup --all-targets --target x86_64-pc-windows-gnu -- -D warnings` → rc=0（PASS・head f19e3a0）
- 12.1 `tools/release/backup-install.sh --self-test` → rc=0（PASS・head f19e3a0）
- 12.1 `bash -c 'grep -q "ashiato-backups" docs/install.md && grep -q "backup-dir" docs/install.md'` → rc=0（PASS・head f19e3a0）
- 12.1 `python3 scripts/check_scenarios.py . st30-daily-weekly-backup` → rc=0（PASS・head f19e3a0）
- 12.1 `tools/release/backup-install.sh --list` → rc=0（PASS・head f19e3a0）
- 13.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_ahead_ && test "$(cargo test -p ashiato-server st30_ahead_ -- --list 2>/dev/null | grep -c ": test$")" -ge 21'` → rc=0（PASS・head e96f492）
- 13.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_ && test "$(cargo test -p ashiato-server st30_ -- --list 2>/dev/null | grep -c ": test$")" -ge 199'` → rc=0（PASS・head e96f492）
- 13.1 `./tools/check-openapi.sh` → rc=0（PASS・head e96f492）
- 13.1 `tools/check-log-private.sh` → rc=0（PASS・head e96f492）
- 13.1 `python3 scripts/check_scenarios.py . st30-daily-weekly-backup` → rc=0（PASS・head e96f492）
- 14.1 `tools/check-st30-handoff.sh` → rc=0（PASS・head 0b2e274）
- 14.1 `bash -c 'set -o pipefail; tools/check-st30-handoff.sh --self-test | tail -n 1 | grep -x "OK: 6/6"'` → rc=0（PASS・head 0b2e274）
- 15.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_ahead_ && test "$(cargo test -p ashiato-server st30_ahead_ -- --list 2>/dev/null | grep -c ": test$")" -ge 37'` → rc=0（PASS・head 61479fa）
- 15.1 `bash -c 'set -a; [ -f .env ] && . ./.env; set +a; scripts/quiet-run ct -- cargo test -p ashiato-server st30_ && test "$(cargo test -p ashiato-server st30_ -- --list 2>/dev/null | grep -c ": test$")" -ge 248'` → rc=0（PASS・head 61479fa）
- 15.1 `./tools/check-openapi.sh` → rc=0（PASS・head 61479fa）
- 16.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-setup st30_setup_ && test "$(cargo test -p ashiato-setup st30_setup_ -- --list 2>/dev/null | grep -c ": test$")" -ge 15'` → rc=0（PASS・head ddb5d03）
- 16.1 `cargo clippy -p ashiato-setup --all-targets --target x86_64-pc-windows-gnu -- -D warnings` → rc=0（PASS・head ddb5d03）
- 16.1 `tools/release/backup-install.sh --self-test` → rc=0（PASS・head ddb5d03）
- 16.1 `tools/release/check-ng-observations.sh tools/release/backup-install.sh` → rc=0（PASS・head ddb5d03）
- 16.1 `python3 scripts/check_scenarios.py . st30-daily-weekly-backup` → rc=0（PASS・head ddb5d03）

## レビュー（`review/code.md`）

- 指摘 60 件（deferred 1・escalated 4・fixed 51・rejected 4）
- 処置の re-review: 8 回。最後の判定が NOT ADDRESSED のもの: なし

## 未処置の申し送り

- R6. Q5 の答え「サーバの状態に残すだけ（画面と通知は後の Story）」の「後の Story」が無い。バックアップが失敗し続けても本人が気づく道が、どの Story にも無い —— deferred ST32
- st33-data-export R23 — D-01 を戻した後、台帳に無い前の書き出しが置き場に残り続ける（`docs/handoff/ST30.md`。review/code.md で触れていない）
- ST55 D13・D14 — インストールした形のバックアップ置き場（`docs/handoff/ST30.md`。review/code.md で触れていない）
- st23-record-erasure C9 — 本文を消した記録と書庫の写しのバックアップ（拠点外の写しへの及び方）（`docs/handoff/ST30.md`。review/code.md で触れていない）
