# CH46 の前提（問いを立てる前に確かめたもの）

失われるもの（`loss`）のある問いは Q4（量の統計をどこに置くか・`exported`）と Q5（統計をどう取るか・`exported`）。
Q4 が依る「repo は公開」は確かさ 4（`gh` で走らせた）。Q5 が依る「手動の写しが D: にある」は、問いを立てた時点では確かさ 2 で、戻せるか（復元に要る鍵・合言葉）は確かめていなかった。CH46 の Task 13 で戻して確かめた（下の表。確かさ 4）。

| 前提 | 何が依るか | 確かめ方 | 結果 | 出所 | 確かさ |
|---|---|---|---|---|---|
| repo は公開（public） | Q4（統計を repo に置けば誰でも読める） | `gh repo view --json visibility`（2026-12-18） | `PUBLIC` | 実物 | 4 |
| この PC から Windows Sandbox を窓なしで起こし、中で命令を走らせられる（`wsb start` / `wsb exec -r System`）。`wsb exec` は終了コードしか返さず、出力は共有フォルダで受け取る | Q2・Q3（まっさらな Windows の試験を走らせる道） | CH21 の `premises.md` 29 行（2026-11-20 にこの PC で実測） | 走る | 実物（CH21） | 5 |
| 利用者のセッションで動くもの（PC の収集アプリ）を Sandbox で走らせるには、Sandbox の窓を開く（`wsb connect`）必要があり、窓は本人のデスクトップに出る | Q2（試験の間、本人の画面に窓が出る） | CH21 の `premises.md` 30 行 | 窓を開く前は `ExistingLogin` が走らない | 実物（CH21） | 5 |
| Sandbox は同時に 1 つしか起こせず、録画（`record-run`）は動いている Sandbox を止める | Q2（確認バッチの準備・録画・CH21 の席と取り合う） | CH21 の `premises.md` 34 行（`.harness2/scripts/record-run:317`） | 録画は別の Sandbox があれば撮らずに止まり、片付けで全部止める | 実物（コード） | 2 |
| CH21 の作業ブランチに、Sandbox へ配る形のサーバを入れ、PC の収集アプリを起こす部品がある（`tools/tsukau/pc/install-server.ps1`・`start-collector.ps1`・`block.ps1`・`tools/tsukau/wsb-bin.sh` ほか） | Q3（CH21 を待って使うか） | `git ls-tree -r feat/ch21-trial-use-before-verify tools/tsukau` | ある。CH21 は下流の処置の判定（re-review 22、2026-12-18）にいる | 実物 | 2 |
| GitHub の Windows の CI（`windows-latest`）には VC ランタイムが入っていて、CH28 の欠けが見えなかった | Q1（CH28 は CI では捕まらず、Sandbox が要る） | `docs/changes/CH28.md` の依頼（「本人の PC と CI の Windows にはランタイムが入っているので見えなかった」） | そのとおり | 実物（CH28 の調査） | 2 |
| GitHub の Windows の CI では Windows Sandbox を起こせない（入れ子の仮想化が無い） | Q2（Sandbox の試験は本人の PC でしか走らない） | 確かめていない | 不明。下流で 1 回試すかは決めない（どちらでも、本人の PC で走る道は要る）。失うものは載せない | 知識 | 1 |
| CH44 の ACL の違反は、CH43 の直しの後の CI の `install-windows`（`update-check-install.sh`）で見つかった | Q1（CH44 は既に CI で捕まる） | `docs/changes/CH44.md` の出所 | そのとおり（PR #522 の CI run） | 実物（CH44 の依頼） | 2 |
| CH37 の「印を書いたまま死んだ前のプロセス」の試験は、既に Windows の実行時試験にある | Q1 | `crates/collector-windows/tests/runtime_windows.rs:2806` | `// Scenario: 前のプロセスが印を書いたまま終わっていれば、すぐ収集を始める` がある | 実物（コード） | 2 |
| 本番の DB の手動の写しは、配布の前に D: に取る決まり | Q5（写しの出所） | `ls -l`・`icacls`・先頭 5 バイトの読み取り、`tools/runtime-tests/stats.sh` で使い捨ての DB に戻す（2026-12-22） | D: の `ashiato-db-20261212-1431.dump` は `pg_dump` のカスタム形式（`PGDMP`）。ACL は読み取りを許し、戻すのに鍵・合言葉・本人の操作は要らない。`--no-acl` で戻り、集計まで通った | 実物 | 4 |
| PC の送信の溜まりの実測は 7,013 行・14.5 MB（CH34。11 日の途切れ）で、既に公開の repo に書いてある | Q4（新しく出る数の重さ）・Q6（量の目安） | `docs/changes/CH34.md` | そのとおり | 実物（CH34 の依頼） | 2 |
| 本番（C:\ProgramData\ashiato）は、試験を走らせるこの PC に入っている | Q11（host_only の試験が本番の置き場や収集アプリに触れうる） | `ls -d /mnt/c/ProgramData/ashiato`（2026-12-18） | ある | 実物 | 5 |
| 携帯の未送信の古さは壁時計でなく、端末のファイルに書く年齢の控え（AgeClock）で数える。エミュレータの時計を進めても 90 日にならない | Q1（CH33 の当て先）・Q7 | `collector-android/.../AgeClock.kt:71-95`（deep-review R3） | そのとおり。控えを古くして置けば起こした直後から古い | 実物（コード） | 2 |
| PC の収集アプリは 5 分に 1 束・200 件までしか送らない | Q6・Q7（本物のプロセスで溜まりを流す時間） | `crates/collector-windows/src/runtime.rs:58`・`sender.rs:17`（deep-review R2） | 1 万行を超える溜まりは数時間かかる | 実物（コード） | 2 |
| 網を切った Sandbox の中でも、CH21 の `install-server.ps1` で入れたサーバへ loopback で HTTP が届く | D5（仮）の反転条件 | Windows Sandbox の `.wsb` に `<Networking>Disable</Networking>` を指定し、`install-server.ps1` 後に `/healthz` を 1 回確認（2026-12-19） | 通った | 実物 | 5 |
