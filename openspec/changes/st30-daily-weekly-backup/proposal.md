# ST30 — 毎日と毎週のバックアップが回る

## Why

いまサーバの PC にある写しは、更新で移行を当てる直前の退避（`backups\pre-migrate`。ST58）だけで、毎日の写しは無い。DB の壊れ・誤操作・壊れた移行のどれが起きても、溜めた記録（位置・アプリの利用・健康・窓・履歴・写真の原本）は取り戻せない。
FR-66・FR-67 は毎日の増分と毎週の完全を、FR-70 は拠点内に 30 日分を残すことを求めている。拠点外へ送る ST31 と、戻す練習を促す ST32 は、この Story の写しの上に積む。

## What Changes

> 第 1 回の深掘りは**推奨の答えで先に**書いた（2026-10-20 の流れ）。Q1・Q6・Q7 は失うものがある問いで、本人は答えを省けない。Q2〜Q5・Q8・Q9 は仮でよい問い。
> 本人の答えが推奨と違えば `spec --answers` が書き直す。聞かない既定 C1〜C11（`defaults.md`）は design の D1〜D11 に写し、答えに依る決定は D12〜D20 に Q の番号つきで置いた。

- **毎日の増分と毎週の完全**（FR-66・FR-67・Q2・Q4 の推奨）: サーバが毎日 2:00（日本時間）に増分を、日曜 2:00 に完全を取る。日曜は増分を取らず完全だけを取る。
  DB は同梱の PostgreSQL 17 の増分の物理バックアップ（`pg_basebackup --incremental`）で、1 つ前の回に対する変わった分を取る。原本の置き場と書庫の写しの置き場は、前の回から増えたファイルと消えたファイルの一覧を取る
- **時刻を過ぎていたら起動後に取る**（Q4 の推奨・C9）: 2:00 に PC が止まっていたら、起動から 10 分待って取る。何日逃しても 1 回。日曜の完全を逃したら次は完全。走っている間・更新の途中は始めない。夜 3:30 の書き直し（ST23）とは互いに待つ（C8）
- **取っている間も止めない**（壊してはいけないもの・C1・C2）: サーバも受け取りも止めない。DB を先に写し、その後で原本と書庫の写しを写す。書いている途中のファイル（`.incoming`）は写さない
- **原本の毎週の完全は、変わらない原本を前の週と共有する**（Q3 の推奨）: 同じドライブの中で 1 つの中身を 2 つの名前で指す（ハードリンク）。共有できなければ写す
- **30 日を過ぎたら日付で数えて消す**（FR-70・Q1 の推奨・C5・C7）: 30 日より前の日の分を、それが依る完全とそれに続く増分の鎖ごと消す（30 日前の日を含む鎖は丸ごと残す）。戻せる最新の 1 組は期間を過ぎても消さない。移行の前の退避には触らない
- **時計が狂ったら消さない**（Q7・Q11・Q12 の本人の選択）: 時計が、前回に取りにいった回（失敗した回も含む）より前か、その回から 2 日を超えて先なら、その回は古いものを消さない（取るのは止めない）。2 日を超えて先へ進んだ回より前の組は、その回から 30 日のあいだ消さない（PC を 2 日を超えて止めた後も同じ）
- **空きが足りなければ取らない**（C4）: 取った後に DB と原本の置き場が伸びる余白（ドライブの 10 % か 20 GB の大きい方）が残らない回は取らずに失敗として残す。古いものを先に消して空けない
- **写すもの・写さないもの**（C3・Q9 の推奨）: DB・原本の置き場・書庫の写しの置き場を写す。書き出しの置き場・移行の前の退避・取り込み待ちの置き場・設定のファイル（`settings\server.json`・`settings\owner.json`）は写さない
- **状態とログに残す**（Q5 の推奨）: 最後に取れた時刻・最後の失敗の種類・残っている組の数を、画面のログインが要る口 `GET /backup-status` とログに出す。画面の帯と通知は作らない（後の Story）
- **置き場**（Q8 の本人の選択・FR-109 ★ 2026-11-28）: 既定は `C:\ProgramData\ashiato\backups\sets`（開発版は `sets-dev`）。本人はインストーラの口 `ashiato-setup.exe backup-dir <フォルダ>` で別のドライブ・外付けを選べ、組はそのフォルダの `ashiato-backups\sets` に置く（`backup-dir default` で戻す）。
  どちらの置き場も、サーバのサービスだけが書け、それと本人だけが読める（正典の状態の置き場の権限と同じ）。権限を付けて読み返せない置き場・ネットワークの場所は選ばせない。
  外付けを外していて選んだ置き場に届かない回は、既定の置き場に取って状態のエンドポイントに残す（D35（仮））。選び直した後の前の置き場の組は消さない（D36（仮））。状態（`status.json`）と戻した印は C: の状態の置き場に置く
- **インストールと更新で増分の設定を整える**（Q2 の推奨・P10）: インストーラが、DB の設定に変更の要約（`summarize_wal = on`）を足し、写しを取るだけの役割 `ashiato_backup`（`REPLICATION`。表の権限を持たない）を作って、その合言葉を `settings\server.json` に置く。
  既に入れてある環境へは、更新の手順（ST58）と走らせ直しで、足りなければ足す。同梱の PostgreSQL の実行ファイルに `pg_basebackup`・`pg_combinebackup`・`pg_verifybackup` を足す
- **戻せることは試験で確かめる**（C10）: 本人が使う戻す命令は作らない（ST32）。取った写しから DB と原本を組み直し、中身が合うことを本物の PostgreSQL 17 で確かめる。ST32 より前に手で戻す手順は `docs/backup-restore.md` に置く
- **申し送り**（Q6 の推奨）: 戻すと、その後に本文ごと消した記録の本文と、その後の書き出しの台帳が戻らないこと（`docs/handoff/ST30.md` の ST23 C9・ST33 R23）を、ST32（戻す手順）と ST31（拠点外）の上流へ申し送る

**要件の改訂（record の段で本人の答えを受けてから。この draft では `docs/requirements.md` に触らない）**:
- **Story の完了の判定**（review/spec.md R6）: 今の字「それより古いものは消えている」は、鎖ごと消す・最新の 1 組を残す（C5）・時計が狂った回は消さない（Q7・Q11）と合わない。Q1・Q7 は答え待ちなので、record の段で本人の答えに合わせて `stories.json` の `done` を直し、`make_story.py` で作り直す（推奨のままなら「拠点内に 30 日前の日の状態に戻せる組が残り、それより前の組は鎖ごと消えている（最新の 1 組と、時計が狂った回は消さない）」。「消さない」なら判定の後半を外す）。GO 資料で判定の字と推奨の食い違いを見せる
- 答えが推奨のままなら、要件の本文は変えない（FR-66・FR-67・FR-70 の字どおり）。Q2 で「毎日も全体を写す」なら FR-66 の「増分」を原本の置き場だけに直す。Q5 で帯・通知を選べば要件を 1 つ足す。
- **Q8 は推奨と違う答え（別のドライブ・外付けを選べる）だった**。record の段で FR-109 を改訂した（★ 2026-11-28。選んだ置き場も同じ権限・ほかの状態の置き場は変えない・外付けを外したときの振る舞いはこの spec が決める）。整合の確認 `docs/audit/2026-11-28-st30-fr109-consistency.md` の C2・C3・C6・C7 をこの spec に写した

**BREAKING ではない**: 送信の封筒・送信契約の版・取り込みの口・DB の表は変えない（移行を足さない。D27（仮））。

## Capabilities

### New Capabilities

（無し）

### Modified Capabilities

- `data-durability`: 毎日の増分と毎週の完全・取り直し・保持と消し方・時計の守り・空きの守り・写すものの範囲・戻せること・状態の口・置き場（既定の置き場と本人が選んだ置き場。Q8）を **ADDED** で足す（11 本）。既にある Requirement は変えない
- `distribution`: インストールと更新で、増分に要る DB の設定と写しを取る役割を整える Requirement と、本人がインストーラのサブコマンドでバックアップの置き場を選べる Requirement（Q8）を **ADDED** で 2 本足す。既にある 8 本を **MODIFIED** にして ★ ST30 を足す（同梱の PostgreSQL の一覧に 3 つの道具・走らせ直しで足すもの・「DB の 3 つの役割」に 4 つ目の役割の注記・`repair` が作り直す秘密に `ashiato_backup`。review/spec.md R1・R2。
  Q8 の答えで、状態をすべて状態の置き場に置く 2 本（インストールの Requirement と状態の置き場の権限の Requirement）・消す口（選んだ置き場の場所も示す）・状態の置き場を固定する Requirement（選べるのはバックアップの組だけ）の 4 本を足した。整合の確認の C2・C3）

**capability の前倒し**: `docs/stories/INDEX.md` の `distribution` の行に ST30 は無い。増分の物理バックアップは DB の設定と役割をインストーラが作ることに依り（premises P10。管理者の合言葉は保存しないので、サーバは自分で作れない）、
インストーラの振る舞いの正本は `distribution` にある。ST30 を `distribution` に足し、INDEX.md に訂正の節を書いた。名前は変えない。

## Impact

- **サーバ**（`crates/server`）: バックアップの仕事（新しいモジュール `backup/`。予定・保持・時計の守り・空きの守りの純粋な関数と、写しを取る段）、`GET /backup-status`（`docs/openapi.json` を作り直す）、夜の書き直し（`purge_compaction.rs`）との互いの待ち
- **インストーラ**（`crates/installer`）: DB の設定の新しい塊（印 `# ashiato backup settings`。今の `CONF_MARKER` の塊とは別）・役割 `ashiato_backup`・`server.json` の新しい鍵・置き場 `backups\sets` の権限・置き場を選ぶサブコマンド `backup-dir`（Q8）と `repair`・`uninstall` の出力。**`crates/installer/**` と `tools/release/**` は `tools/lanes.json` の `risky` に当たる**。`docs/stories/stories.json` の ST30 に予定のパスを足して作り直し、ST30.md は `risk: high`・`risk_paths: [crates/installer/**, tools/release/**]` になった（review/spec.md R8）
- **手順書**: `docs/install.md`（選んだ置き場の使い方と消し方。Q8・整合の確認 C3）・`docs/backup-restore.md`。`docs/stories/stories.json` の ST30 の予定のパスに `docs/install.md` を足した
- **Requirement の名前**: data-durability の「拠点内の組は状態の置き場の決まった場所に置き、系統で分ける」は、Q8 で選んだ置き場も持つようになったが名前を変えていない。GO 資料（`go.json`）の答えと関係ない点がこの名前を引いており、名前を変えると本人の答えに依らない変更になって合意を引き継げないため（review/spec.md R34）。archive の前に名前を直すかは、次に合意を聞き直すときに一緒に直す
- **配布物**: `tools/release/pgsql.lock` の `executables` に 3 つ足す・Windows の CI の job `install-windows` に新しい台本 `tools/release/backup-install.sh`
- **依存**: サーバに空きを測る部品（D26（仮）: `sysinfo` の `disk` だけ。PC の収集アプリで既に使っている crate）。`tools/check-licenses.sh`・`tools/check-vulns.sh` に通す
- **走っている change との重なり**:
  - `st59-change-password-from-web`: `crates/installer/src/commands.rs`・`main.rs`・`server.json` を触る（画面の合言葉の変更）。ST30 が足すのは別の鍵と別の段で、Requirement は重ならない。衝突は後から merge する側が rebase で解く
  - `ch26-nightly-vulns-cleanup`: `tools/release/pgsql.lock`・`pgsql.sh` を触る。ST30 は `executables` の行に名前を足すだけ
  - `st61-auto-version-bump`・`ch21-trial-use-before-verify`: 触るファイルが重ならない
- **前提の Story**: ST09（原本の置き場）・ST12（書庫の写し）・ST23（夜の書き直し）・ST55（インストーラ）・ST58（更新の手順・移行の前の退避）は archive 済みで main にある
- **後の Story**: ST31 は「毎週の完全」の形を拠点外へ送る（`docs/handoff/ST31.md`）。ST32 は戻す手順と Q6 の申し送りを引き受ける
