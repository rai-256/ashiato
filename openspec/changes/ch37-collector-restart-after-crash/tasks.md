# CH37 実装タスク — 異常終了の後の PC の収集アプリの起動を断らない

読む順: `deep.md`（Q1・Q2 と聞かずに決めたもの C1〜C7）→ `premises.md` → このファイル → `specs/desktop-collection/spec.md` → `specs/distribution/spec.md` → `design.md` → `CLAUDE.md`。

検証は各タスクの本文に書いてある。「動いた」ではなくコマンドと終了コードで判定する。件数つきの検証は `-- --list` の本数が下限以上かを同じコマンドの中で見る（0 本でも rc=0 になるため）。一時ファイルは `$TMPDIR` に書く。

**Windows の本物のプロセス・鍵・通知・タスク スケジューラの確かめは、下流の手元（WSL）では走らない。** Windows の CI の job `collector-windows-runtime`（`tests/runtime_windows.rs`）と
`install-windows`（置く段）が PR ごとに見る（ST58 と同じ形）。下流の手元の検証は、(a) 判定を組む関数の Linux の `cargo test`、(b) `x86_64-pc-windows-gnu` への `cargo clippy`、
(c) 台本の `--self-test` の 3 つで閉じる。

## Global Constraints

- **テストには `Scenario: <名前>` の印を置く。** Rust はコメント（`// Scenario: 動いている収集アプリがいれば、2 つ目は収集を始めない`）、bash は `echo "== Scenario: …"` か `# Scenario: …`。
  印の名前は spec の `#### Scenario:` と**一字一句合わせる**（`scripts/check_scenarios.py` が突き合わせる）
- **この change の Scenario**: desktop-collection の ADDED 25 本と MODIFIED で文を変えた 2 本（`自動起動の台本は実行ファイルの場所だけを持つ`・`前の形の台本は、設定を保存すると書き換わる`）、
  distribution の ADDED 9 本。全部このファイルのどこかの Task が名指しする。REMOVED した置く段の Requirement の Scenario のうち、置き換えの Requirement に同じ名前で無いもの
  （`止めてから起こし直すまでが二重起動の防ぎの秒数以下なら落ちる`・`配る形の PC の収集アプリは、設定せずに置くと配布元に問い合わせず、起こし直しても動き続ける`）は印を消す（Task 7）
- **本人の決定（下流は変えない）**: Q1・Q2 は第 1 回の答え待ち（推奨: Q1 窓を出さずに裏で動く／Q2 10 分ごとに起動を試みる）。答えが推奨と違えば上流が写してから下流へ渡す。
  聞かずに決めたもの C1〜C7 は design の D1〜D7（仮）。仮の決定 D1〜D14 の反転条件は design
- **Q1・Q2 に依る Task を分ける**: Task 5 は Q1、Task 6 は Q2 に依る。ほかの Task は答えに依らない
- **名前は統一する**（design D3・D7・D10・D14）: 鍵 `collector.lock`、止める頼み `stop-request.json`・`stop-request.ack.json`、わざと止めた印 `stopped-by-user.txt`、
  引数 `--collect`・`--autostart`・`--scheduled`・副命令 `stop`、通知の札 `collector-start`、ログの種別 `already_running`（今のまま）・`collector_unresponsive`・`start_notice_unavailable`・`schedule_register_failed`、
  タスク `ashiato-collector`・`ashiato-collector-dev`、新しいモジュール `launch.rs`（起動の判定と鍵）・`stop.rs`・`schedule.rs`、試験の名前の接頭辞 `ch37_`、
  試験の差し込み `ASHIATO_COLLECTOR_TEST_ALIVE_WATCH_MS`・`ASHIATO_COLLECTOR_TEST_LOCK_WAIT_MS`・`ASHIATO_COLLECTOR_TEST_TASK_NAME`・`ASHIATO_COLLECTOR_TEST_TOAST_LOG`
- **試験の差し込みは試験の組み立て（`cfg(ashiato_test_build)`）でだけ読む**。`tools/release/check-artifacts.sh` の「配る組み立てに無い」一覧に 4 つの名前を足す
- **止まっていた期間の印 `last-seen.txt` の書き方・読み方と、止まっていた期間の記録の作り方を変えない**（design D4）。`marker.rs` の公開の関数の形を変えない
- **`unsafe` を書かない・新しい依存を足さない**（`File::try_lock` は std）。子のプロセスの形は `Command::new(std::env::current_exe()?)`（既に許す）と、新しく許す `Command::new(schtasks_program())` だけ
- **自動の試験と CI は本物のタスク `ashiato-collector`・`ashiato-collector-dev` を登録しない**。Windows の実行時試験は `ASHIATO_COLLECTOR_TEST_TASK_NAME` に使い捨ての名前を渡し、終わりに消す
- **送信の契約・サーバ・画面・移行・インストーラ（`crates/installer`）に触れない**
- **長いコマンドは `scripts/quiet-run`**。Windows の実行時試験は直列（`--test-threads=1`）

## Task 1: 起動の判定と鍵（`launch.rs`）

- [ ] 1.1 `crates/collector-windows/src/launch.rs` を足す（design D1（仮）・D2（仮）・D9（仮））: 置き場の `collector.lock` を `File::try_lock` で取る関数（取れた `File` を返し、持ち主が持ち続ける）と、
  起動の判定（鍵の取れ方・生存印 `update-alive.json` を見た結果・止まっていた期間の印・正しく止めた印・起動の種類から「始める／断る（動いている）／断る（応答していない）／何もしない（定期起動）」を返す）。
  時刻と待ちは差し込める形にし（試験は時計を進める）、見る長さ 3 秒・待つ長さ 30 秒・D9 の 5 秒・150 秒を定数に置く。試験の組み立てだけ `ASHIATO_COLLECTOR_TEST_ALIVE_WATCH_MS`・`ASHIATO_COLLECTOR_TEST_LOCK_WAIT_MS` で縮める。
  試験（Linux。`crates/collector-windows/tests/ch37_launch.rs`。同じプロセスの中で別に開いた `File` で鍵を持ち、別の thread で生存印を書き進める・鍵を手放す）:
  `// Scenario: 応答していない収集アプリが鍵を持っていれば、起こさずに知らせる`（判定が「応答していない」で、未送信のファイルが作られず、ログの種別が `collector_unresponsive`）・
  `// Scenario: 鍵の持ち主が待つ間に終われば、収集を始める`・`// Scenario: 鍵を持たない前の版が動いていれば、収集を始めない`（鍵は取れるが別の thread が生存印を書き進め、判定の後に鍵が外れている）・
  `// Scenario: 生存印を書かない前の版が動いているかもしれないときは、今どおり 150 秒は収集を始めない`（印 30 秒前・生存印なし・正しく止めた印なし。同じ置き場で印 151 秒前なら始める、正しく止めた印があれば始める、の 2 本も）・
  `// Scenario: 正式版と開発版の鍵は別の置き場に掛かる`（正式版の置き場で鍵を持ったまま、開発版の置き場 `<置き場>/dev` の判定が「始める」）・
  `// Scenario: 一度も収集していない置き場では、定期起動は何もしない`（`last-seen.txt` の無い置き場で、定期起動の判定が「何もしない」になり、置き場のファイルの一覧が判定の前後で同じ）
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows --test ch37_launch && test "$(cargo test -p ashiato-collector-windows --test ch37_launch -- --list 2>/dev/null | grep -c ": test$")" -ge 8'` rc=0 / `cargo clippy -p ashiato-collector-windows --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0
  絞った検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows --test ch37_launch'` rc=0

## Task 2: 起動を判定に通し、断るときと起動できないときに知らせる（`main.rs`・`toast.rs`）

- [ ] 2.1 `main.rs` の `run` の頭の印の時刻の検査（`main.rs:144-156`）を Task 1 の判定に置き換え、取れた鍵を `run` の終わりまで持つ（design D1（仮）・D3（仮））。
  引数 `--autostart`・`--scheduled`・なし（手で）を起動の種類として読む。断るとき・`load_engine`・`Zone::current`・`Runtime::new` で起動できずに終わるときに、手での起動なら札 `collector-start` の通知を 1 回出し
  （文は design D3（仮）の 3 つ。種別は `telemetry::error_kind` と同じ名前）、出せなければ標準出力が端末なら同じ文を 1 行出してログに `start_notice_unavailable` を残す。自動起動と定期起動はログに 1 行だけ。
  札を `toast_names.rs` に足す。試験の組み立てだけ `ASHIATO_COLLECTOR_TEST_TOAST_LOG` があれば通知の代わりにそのファイルへ 1 行書く（`fail` なら出せなかったとみなす）。
  通知の文と窓の文に私的な内容を入れない（文は固定の文言と種別だけ）。
  試験（Linux。`crates/collector-windows/tests/ch37_launch.rs` に足す。知らせを組む関数に失敗する通知の口と書き先を渡す）: `// Scenario: 通知を出せないときは、起動した窓に 1 行出す`（書き先に「収集アプリはもう動いています」の 1 行、ログに `start_notice_unavailable` の 1 行）と、
  3 つの起動の種類 × 3 つの結果で通知を出すのが手での起動だけであること（1 本）
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows --test ch37_launch && test "$(cargo test -p ashiato-collector-windows --test ch37_launch -- --list 2>/dev/null | grep -c ": test$")" -ge 10'` rc=0 / `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows'` rc=0（既存の試験が通る）/ `cargo clippy -p ashiato-collector-windows --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0 / `tools/release/check-artifacts.sh --self-test` rc=0
  絞った検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows --test ch37_launch'` rc=0

## Task 3: 自動起動のスクリプトに `--autostart` を足す（`autostart.rs`）

- [ ] 3.1 `startup_script` の起動の行を `start "" /min "<exe>" --autostart` にする（`--install-autostart` と、`setup` の前の形の台本の書き換え・更新の後の書き換え（`rewrite_existing_for_setup`）のどれも同じ関数を通る）（design D3（仮）・正典 desktop-collection の MODIFIED）。
  既にある `autostart.rs` の試験 `// Scenario: 自動起動の台本は実行ファイルの場所だけを持つ`・`// Scenario: 前の形の台本は、設定を保存すると書き換わる` に、起動の行が `--autostart` を持つことの確かめを足す（印は消さない）。
  `runtime_windows.rs` の `st56_install_autostart_script_has_no_credentials`・`st54_side_by_side_autostart_and_aumid`・`st58_update_autostart_can_point_at_the_staged_executable` が中身を一致で見ていれば、新しい行に合わせる
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows autostart && test "$(cargo test -p ashiato-collector-windows autostart -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` rc=0 / `cargo clippy -p ashiato-collector-windows --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0

## Task 4: わざと止める命令 `stop`（`stop.rs`）

- [ ] 4.1 副命令 `stop` を足す（design D7（仮））: 置き場に `stop-request.json` を書き、最長 30 秒 `stop-request.ack.json` を待つ。収集のプロセスは見回りのたびに読み（`take_handoff` の隣）、`rt.stop()` の後に止まった印を返して終わる。
  `stop` は止まったのを見たら `stopped-by-user.txt` を書き、窓に「止めました」で終了コード 0。鍵が取れる（動いていない）なら「動いていません」で終了コード 0 で何も書かない。止まらなければ「止まりませんでした」で終了コード 1。
  手での起動と `--autostart` の起動は、収集を始めたときに `stopped-by-user.txt` を消す（定期起動は消さない。design D11（仮））。
  試験（Linux。`crates/collector-windows/tests/ch37_stop.rs`。止める頼みを受ける側を試験の thread で回す）: `// Scenario: 動いていないときの stop は何もしない`（置き場の `last-seen.txt`・`clean-stop.txt` が走らせる前とバイト単位で同じ）と、
  頼みを受ける側が `rt.stop()` の後でだけ止まった印を返すこと・30 秒で返らなければ終了コード 1 になること（待ちは差し込みで縮める）
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows --test ch37_stop && test "$(cargo test -p ashiato-collector-windows --test ch37_stop -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` rc=0 / `cargo clippy -p ashiato-collector-windows --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0

## Task 5: 窓を持たない収集のプロセスへ移す（Q1 に依る）

- [ ] 5.1 引数 `--collect` の無い起動（手で・`--autostart`・`--scheduled`）は、同じ実行ファイルを `--collect` と起動の種類を付けて `DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP` で起こし（`Command::new(std::env::current_exe()?)`）、
  収集のプロセスが生存印を書くか終わるまで最長 15 秒待って、窓に結果を 1 行出す（「収集を始めました。この窓を閉じても止まりません」か断った理由）（design D8（仮））。
  設定が無く標準入力が端末なら、終わらずに `run_setup_flow` を起こした側で回す（`main.rs:159-189` の流れを移す。収集のプロセスは設定の流れを始めない）。
  `--scheduled` の起こした側は、収集のプロセスを起こす前に Task 1 の「何もしない」の判定を見る。実行ファイルのサブシステムは変えない（`setup`・`update` の窓は今どおり）。
  `runtime.rs` の既にある `// Scenario: 設定の無い起動は窓で貼らせ、待つ間も収集する` の試験が通ることを確かめる（印は消さない）
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows'` rc=0 / `cargo clippy -p ashiato-collector-windows --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0 / `tools/check-no-time-server.sh` rc=0

## Task 6: 定期起動のタスク（Q2 に依る。`schedule.rs`）

- [ ] 6.1 収集のプロセスが鍵を取って収集を始めた後に、`schtasks.exe /Create /F /SC MINUTE /MO 10 /TN <名前> /TR "\"<今の実行ファイル>\" --scheduled"` を走らせる（`/RU` なし。design D10（仮）・D13（仮））。
  名前は正式版 `ashiato-collector`・開発版 `ashiato-collector-dev`。`--config-from-env` を付けたときは登録しない。試験の組み立ては `ASHIATO_COLLECTOR_TEST_TASK_NAME` があるときだけその名前で登録する。失敗はログ `schedule_register_failed` で、収集を続ける。
  `schtasks_program()` は `%SystemRoot%\System32\schtasks.exe` の固定の道を返し、引数を組む関数は純粋な関数にする。
  `tools/check-no-time-server.sh` の許可に `Command::new(schtasks_program())` の形を 1 つ足し、`--self-test` に、許す形と名前を引数に取る形（`Command::new(program)`）を落とす植え付けを足す。
  試験（Linux。`crates/collector-windows/tests/ch37_schedule.rs`）: `ch37_schedule_arguments_are_pinned`（正式版・開発版で引数の並びが固定の形）・
  `// Scenario: 試験の印を付けて起動したときは、本物のタスクを登録しない`（`--config-from-env` の設定と、試験の組み立てで名前の差し込みが無いときに、登録する判定が「しない」）
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows --test ch37_schedule && test "$(cargo test -p ashiato-collector-windows --test ch37_schedule -- --list 2>/dev/null | grep -c ": test$")" -ge 3'` rc=0 / `tools/check-no-time-server.sh` rc=0 / `tools/check-no-time-server.sh --self-test` rc=0 / `cargo clippy -p ashiato-collector-windows --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0

## Task 7: 更新の入れ替えと戻し（`update_apply.rs`）と置く段（`soak-install.sh`）

- [ ] 7.1 `update_apply.rs` の `collector_is_running` を、`collector.lock` に鍵を掛けてみて取れなければ動いているとする形にする（取れたらすぐ手放す）。`spawn_staged_collector` と `spawn_previous_collector` に引数 `--collect` を足す（design D6（仮））。
  `tests/st58_pc_update.rs` の既存の試験が通る（印は消さない）
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-collector-windows --test st58_pc_update'` rc=0 / `tools/check-no-time-server.sh` rc=0 / `cargo clippy -p ashiato-collector-windows --all-targets --target x86_64-pc-windows-gnu -- -D warnings` rc=0
- [ ] 7.2 `tools/release/soak-install.sh` を正典 distribution の ADDED「置く段は、…止めた直後に 1 回起こし直しても動き続けることを確かめる」に合わせる（design D5（仮））: `SOAK_COLLECTOR_RESTART_GAP_SECONDS=5`、
  `SOAK_COLLECTOR_GUARD_SECONDS` と `soak_collector_restart_gap` の 150 秒の判定と、自己試験の `main.rs` の式の grep と `起こし直しの間が二重起動の防ぎより長くない` の確かめを外す（間は 1 行出し続ける）。
  `soak_collector_pid` の読みを、起こしてから 15 秒（起こした側が終わるまで）の番号の移りを数えず、同じ名前のプロセスが 2 つある読みでは前の読みの番号を選ぶ形にする（`soak_record_sample` は全部の番号を 1 行に書く）。
  冒頭の 150 秒の説明のコメントを直す。`--self-test` に `# Scenario: 起こした側のプロセスから収集のプロセスへ番号が移るのは、終わったと数えない`（15 秒のうちの移りは通り、16 秒後の移りは落ちる）・
  `# Scenario: 定期起動からすぐ終わるプロセスが読みに混ざっても、終わったと数えない` を足し、既にある `# Scenario: 台本が止めたほかに PC の収集アプリが終われば落ちる`・`# Scenario: 起こし直した PC の収集アプリが置き終わりに動いていなければ落ちる`・
  `# Scenario: PC の収集アプリの記録に配布元へ問い合わせた行が 1 行でもあれば落ちる` は残す。`# Scenario: 止めてから起こし直すまでが二重起動の防ぎの秒数以下なら落ちる` の塊と印は消す。
  実地の口の `echo '== Scenario: 配る形の PC の収集アプリは、設定せずに置くと配布元に問い合わせず、起こし直しても動き続ける'` を新しい名前 `…止めた直後に起こし直しても動き続ける` に替える
  検証: `tools/release/soak-install.sh --self-test` rc=0 / `bash -c '! grep -n "SOAK_COLLECTOR_GUARD_SECONDS\|TOUCH_INTERVAL_SEC" tools/release/soak-install.sh'` rc=0 / `bash -c 'grep -q "止めた直後に起こし直しても動き続ける" tools/release/soak-install.sh'` rc=0 / 終了の条件: PR の CI の `install-windows` が緑（下流の手元では走らない）

## Task 8: Windows の実行時試験（本物のプロセス・鍵・通知・タスク）

- [ ] 8.1 `crates/collector-windows/tests/runtime_windows.rs` に `ch37_` の関数を足す（試験の組み立ての実行ファイルを使い捨ての置き場で起こす。通知は `ASHIATO_COLLECTOR_TEST_TOAST_LOG`、タスクは `ASHIATO_COLLECTOR_TEST_TASK_NAME` の使い捨ての名前で、終わりに `schtasks /Delete` で消す）。
  確かさ 1〜2 の前提（P5・P8・P11・P12・P13）をここで走らせて確かさ 4 にし、結果を `premises.md` に書く（外れたら design の反転条件の向きで人間に返す）:
  `// Scenario: 前のプロセスが印を書いたまま終わっていれば、すぐ収集を始める`（`taskkill /F` で終わらせる。P13）・`// Scenario: 正しく止めた直後に起こし直しても収集を始める`・
  `// Scenario: 動いている収集アプリがいれば、2 つ目は収集を始めない`・`// Scenario: 書き方の違う同じ置き場で起動しても、2 つ目は収集を始めない`・
  `// Scenario: 死んだプロセスの後に起動すると、止まっていた期間が今どおり 1 件残る`・
  `// Scenario: 手で起動して断ると、通知が 1 回出る`・`// Scenario: 自動起動と定期起動から断るときは、通知を出さない`・`// Scenario: 手で起動して起動できなければ、理由の種別を通知する`・
  `// Scenario: stop で止めると、正しく止めた印を残して終わる`・`// Scenario: stop で止めた期間は、落ちた期間と区別できる`・
  `// Scenario: 手で起動すると、窓を持たないプロセスが収集し、起動した窓は結果を出して閉じる`・`// Scenario: 起動した窓を閉じても、収集は止まらない`（起動した窓のプロセスを閉じる合図で終わらせる。P5・P11）・
  `// Scenario: 収集を始めると、今の実行ファイルを指す定期起動のタスクを登録する`（管理者でない利用者で `schtasks /Query /XML` を読む。P8。タスクを 1 回走らせ、コンソールの窓が作られるかを見る。P12・design D12（仮））・
  `// Scenario: 落ちた後、定期起動から収集を始める`・`// Scenario: stop で止めた後は、定期起動から起こさない`・`// Scenario: stop で止めた後も、手で起動すれば収集を始め、定期起動も戻る`・
  `// Scenario: 動いている収集アプリを更新で入れ替えると、新しい版が動き出す`・`// Scenario: 新しい版が動き出さずに戻すと、前の版が動き出す`・`// Scenario: 落ちた直後に更新しても、止まるのを待って失敗しない`
  （更新の 3 つは ST58 の `st58_update_*` と同じ受け手と差し込み `ASHIATO_COLLECTOR_TEST_UPDATE_NO_ALIVE` を使う）。関数は 12 本以上。
  `.github/workflows/ci.yml` の `collector-windows-runtime` の本数の下限を 19 から 31 に上げる
  検証: `cargo clippy -p ashiato-collector-windows --tests --target x86_64-pc-windows-gnu -- -D warnings` rc=0 / `bash -c 'grep -q "\-lt 31" .github/workflows/ci.yml'` rc=0 / `bash -c 'test "$(grep -c "^fn ch37_" crates/collector-windows/tests/runtime_windows.rs)" -ge 12'` rc=0 / 終了の条件: PR の CI の `collector-windows-runtime` が緑（下流の手元では走らない）

## Task 9: 説明と範囲の確かめ

- [ ] 9.1 `crates/collector-windows/README.md` に、起動の種類（手で・自動起動・定期起動）・`stop` の使い方・定期起動のタスクの名前と消し方（`schtasks /Delete /TN ashiato-collector /F`）・
  窓を閉じても止まらないことを書く。`docs/changes/CH37.md` の完了の判定の各項目が、どの Task の検証で確かめられたかを PR 本文に並べる（下流の最後の段の finish が組む）。
  この change が触ったファイルが proposal の Impact の「触れるパス」とこの change の中だけであることを見る
  検証: `bash -c 'base=$(git merge-base origin/main HEAD); git diff --name-only "$base"..HEAD | grep -vE "^(crates/collector-windows/(src|tests)/|crates/collector-windows/(README\.md|Cargo\.toml)$|Cargo\.lock$|tools/release/(soak-install|check-artifacts)\.sh$|tools/check-no-time-server\.sh$|\.github/workflows/ci\.yml$|docs/changes/CH37\.md$|docs/briefs/CH37|openspec/changes/ch37-collector-restart-after-crash/|\.superpowers/)" && exit 1 || exit 0'` rc=0 / `python3 scripts/check_scenarios.py .` rc=0

## 人間の確認待ち（確認バッチ。PR の CI が緑になった後）

Scenario ではない —— 機械が全部の Scenario を見る。ここは本人の PC で、結果は確認バッチが `premises.md` に書く。

- [ ] 10.1 **本人の PC で入れ替える**: 本人の PC に今入っている版から、この change の版へ更新の窓（`update`）で入れ替え、収集アプリが動き出し、窓が出ず、タスク スケジューラに `ashiato-collector` が今の実行ファイルを指して登録されていることを見る。
  前の版の更新の窓から上がる最初の 1 回は機械の試験では通らない（試験は両方がこの change の版。design D6（仮）の Risks）
  > 物理: realdata —— 本人の PC に入っている前の版の更新の窓は、試験の組み立てでは作れない
- [ ] 10.2 **本人の操作で確かめる**: ログオンの後、タスクバーに収集アプリの窓が出ないこと・`stop` で止めて 10 分以上起きないこと・手で起動すると「収集を始めました」が出て、もう一度起動すると「収集アプリはもう動いています」の通知が出ることを見る
  > 物理: device —— 本人の PC のログオン・タスクバー・通知の見え方は CI の runner では見られない
