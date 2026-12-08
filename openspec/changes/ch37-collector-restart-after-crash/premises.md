# CH37 の前提（外の形式・既存の振る舞い）

失われるもの（`loss`）のある決定は Q1・Q2（どちらも `uncaptured`。推奨でない側が、止まってから戻るまでの記録を作らない）。
この 2 つの loss は「作らない側を選ぶと記録が作られない」ことから来ていて、下の前提の真偽には依らない。
推奨の側が下の前提（P4・P5・P8・P11〜P13。確かさ 1〜2）で作れるかは、外れても作り直しで済み、記録は失わない。
下流の Windows の実行時試験（`tests/runtime_windows.rs`、CI の Windows）で走らせて確かさ 4 にしてから実装を進める（review/deep.md R12）。

| # | 前提 | 何が依るか | 確かめ方 | 結果 | 出所 | 確かさ |
|---|---|---|---|---|---|---|
| P1 | 二重起動の検査は印 `last-seen.txt` の時刻だけで決め、150 秒（`TOUCH_INTERVAL_SEC*2+30`）より新しければログに `already_running` を 1 行書いて何も表示せずに終わる | 直す対象そのもの | コードを読む | そのとおり | `crates/collector-windows/src/main.rs:144-156`・`marker.rs:17` | 2 |
| P2 | 正しく止まるときも、止まる直前に印を書き直す（`rt.stop()` が `marker.touch` と `mark_clean_stop` を呼ぶ）。そのため、正しく止めた直後の 150 秒も起動は断られる | 「異常終了の後」だけでなく「正しく止めた後」も同じ族として直す | `runtime.rs` の `stop` を辿る | 止まる直前に `touch` している | `crates/collector-windows/src/runtime.rs:626,634` | 3 |
| P3 | 更新の入れ替え（ST58）は、前の版が止まった印を返した直後に新しい版を起こし、60 秒のうちに新しい版の生存印を待つ。P2 により新しい版は二重起動の検査で断られ、戻しで起こす前の版も 150 秒のうちなら断られうる | 更新の入れ替えも直す範囲に入れるか（deep.md C3） | `update_apply.rs` の `apply` → `spawn_staged_collector` → `wait_for_alive`、`main.rs` の handoff を辿る | 時間を数えると必ず断られる: 止めるときの印の書き直し → handoff の応答 → 新しい版を起こす → 60 秒待つ → 戻しで前の版を起こす、のどれも 150 秒より前に起きる。動いている収集アプリを ST58 の更新で上げると、毎回止まったまま残る。CH37 の版へ上がる最初の更新は、古い版の更新の窓が行う（走らせて確かめてはいない） | `crates/collector-windows/src/update_apply.rs:171-197`・`main.rs:300-311` | 3 |
| P4 | 名前付き mutex は、持っているプロセスが終わる（強制終了を含む）と OS が手放す。死んだプロセスの mutex で次の起動が断られることはない | 二重起動の検査の基準（deep.md C1） | 公式文書 | 手放される（abandoned として次の待ち手に渡る） | https://learn.microsoft.com/windows/win32/api/synchapi/nf-synchapi-createmutexw | 2 |
| P5 | コンソールの窓を閉じると、Windows はそのプロセスに閉じる合図を送り、数秒で強制終了する（合図を受けても止められない） | 窓を閉じても収集が止まらない形にするには、窓を持たないプロセスで動かすしかない（Q1） | 公式文書 | 閉じる合図の後、既定で 5 秒ほどで終わる | https://learn.microsoft.com/windows/console/handlerroutine | 2 |
| P6 | 自動起動の台本は `start "" /min "<exe>"` で最小化した窓として起こす。更新の入れ替えは窓を持たないプロセス（`DETACHED_PROCESS`）で起こす | 窓の出し方の今の姿（Q1） | コードを読む | そのとおり | `crates/collector-windows/src/autostart.rs:39`・`update_apply.rs:343` | 2 |
| P7 | 設定が要るとき（送り先が未設定）で、標準入力が端末なら、収集を回しながら窓で設定の文字列を読む | 窓を無くすときに設定の流れを残す方法（Q1） | コードを読む | そのとおり | `crates/collector-windows/src/main.rs:159-189` | 2 |
| P8 | 利用者は管理者の権限なしで、自分の権限で走るタスク（タスク スケジューラ）を登録できる | 止まった後に戻す道（Q2） | 知識。下流が CI の Windows で登録と起動を走らせて確かめる | 未確認 | 知識 | 1 |
| P9 | 正式版と開発版は同じ置き場を渡されても両方が動く（開発版は `<置き場>/dev` を使う） | mutex の名前を置き場ごとに分ける（deep.md C1） | 正典を読む | そのとおり | `openspec/specs/distribution/spec.md:763-767` | 2 |
| P10 | 印 `last-seen.txt` は二重起動の検査のほかに、PC が止まっていた期間の記録（起動時に前回の印から空白を書く）にも使う | 印を消さず、書き方も変えない（壊してはいけないもの） | コードを読む | そのとおり | `crates/collector-windows/src/marker.rs:1-10`・`runtime.rs:448-452` | 2 |
| P11 | 実行ファイルを窓なし（`windows_subsystem = "windows"`）にすると、同じ実行ファイルを新しいコンソールで起こす設定と更新の窓（`CREATE_NEW_CONSOLE`）が開かない | 窓なしの案を「実行ファイルはコンソールのまま、収集を窓を持たないプロセスに移す」形にする（Q1） | 公式文書（コンソールの作られ方）とコード | 開かない見込み（走らせて確かめてはいない） | `crates/collector-windows/src/toast.rs:183-197`・https://learn.microsoft.com/windows/console/creation-of-a-console | 2 |
| P12 | タスク スケジューラがコンソールの実行ファイルを起こすと、すぐ終わる起動でも窓が一瞬出る | 定期起動の起こし方（Q2・design） | 知識。下流が CI の Windows で確かめる | 未確認 | 知識 | 1 |
| P13 | std の `File::try_lock`（Rust 1.89 で安定）は Windows では `LockFileEx` の排他のロックで、プロセスが終わると OS が外す。置き場の中の 1 つのファイルに掛ければ、置き場の書き方の違いやログオンのセッションに依らず効く | 二重起動の検査の基準（deep.md C1。名前付き mutex の代わり） | 公式文書。下流が CI の Windows で「書き方の違う同じ置き場を 2 つ起こすと片方が断られる」を走らせる | プロセスが終わるとロックが外れる（走らせてはいない） | https://doc.rust-lang.org/std/fs/struct.File.html#method.try_lock | 2 |
| P14 | `schtasks /Create` で登録したタスクには既定で実行時間の上限（72 時間）が付き、上限に当たるとタスクが起こしたプロセスを終わらせる。起こした側がすぐ終わり、収集のプロセスを `DETACHED_PROCESS` で別に起こすなら、収集のプロセスはタスクの終わりで終わらされない見込み | 定期起動で起こした収集が途中で終わらされないか（Q2・第 2 回 Q3・design D10。review/spec.md R17） | 知識と公式文書。下流が CI の Windows で `schtasks /Run` でタスクを 1 回走らせ、`schtasks /Query /XML` の `ExecutionTimeLimit` を読み、タスクが起こしたプロセスの終わりの後も収集のプロセスが動き続け生存印が進むかを見る（Task 8.1。Scenario「定期起動のタスクから戻した収集は、タスクが終わった後も動き続ける」）。外れたら定期起動のプロセスが自分で収集し `PT0S` で登録する形に替える（深掘り第 2 回 Q3 の本人の答え。design D10（仮）・Task 8.3） | 未確認 | https://learn.microsoft.com/windows/win32/taskschd/tasksettings-executiontimelimit | 2 |
