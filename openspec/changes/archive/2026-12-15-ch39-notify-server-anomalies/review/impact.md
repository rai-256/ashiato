# impact-review — ch39-notify-server-anomalies

seen: IMP-01 medium, IMP-02 medium, IMP-03 low, IMP-04 low, IMP-05 low, IMP-06 low

## R1 — 「前の版へ戻すと止まる」だけと言い切っているが、配布版には戻す道があり、その帰結が書かれていない
- 対象: impact.findings[IMP-04].unknowns / impact.lost[0].after / impact.overview / sections.lost.tldr / impact.situations[rollback].cannot
- 種類: 言い切り
- 指摘: IMP-04 は「配布の手順で .down.sql を当てて戻す道があるかは確かめていない」と未確認にしている。だが `docs/install.md` の「サーバの更新」の節（:53〜66 付近）に答えがある。移行が失敗すると、インストーラが `C:\ProgramData\ashiato\backups\pre-migrate\<run_id>\` から DB と設定を戻して前の版を起こす（`rolled_back`）。手で戻したいときは `ashiato-setup.exe rollback` がある。`crates/installer/src/update_plan.rs:355` の `rollback_psql_command` が実体。つまり戻す道はあり、その代償は「migrate が止まる」ではなく、更新の直前の DB へ丸ごと戻ること。更新から戻すまでの間に入った記録と台帳の行は、その退避に無い。`lost.after` の「戻すには直しの移行を足した新しい版で進める」はこの道を挙げておらず、`overview` の「できなくなることは…だけ」、`sections.lost` の「ほかはこの分析では見つけていない」と合わせて、実際の戻し方を見ていない言い切りになっている。この道は docs を読むだけで確かめられるので、`unknown` に残す理由が無い。
- 直し方の案: `docs/install.md` の更新・`rollback` の節を読み、「前の版への戻しは退避から DB を戻す。戻した後の台帳は退避の時点の中身（この版の表は無い）になる」を `lost` と IMP-04 に書き、`unknown` を解く。
- 処置: fixed: lost[0]・IMP-04・overview・sections.lost・situations.rollback・D4 に、更新の前の退避から DB を丸ごと戻す道（自動の rolled_back と ashiato-setup.exe rollback）と、戻すまでに入った記録と台帳の行を失うことを書いた。unknown は「更新が通った後に任意に rollback で戻せるか」に絞った（install.md は途中で止まった更新の手順として書いている）

## R2 — IMP-03 の起きる操作が「古い退避から戻す」に限られており、起きやすさが軽く見えている
- 対象: impact.findings[IMP-03] / impact.dependencies[D5].who・holds
- 種類: 依存の見落とし / 重大度
- 指摘: 異常の識別子は `bigserial` の行の番号（design.md D8「`opened` の行の `id` が異常の識別子」）で、端末は識別子で鳴らしたかを覚え、一覧が空になるまで消さない（D6）。この識別子を巻き戻す操作は 2 つある。(a) 古い退避からの復元。「バックアップが何日も取れていなかった」の後で DB を戻すなら、使える退避は異常が始まる前のものだけで、これは異常の最中の復元として最も普通の経路。(b) R1 の `ashiato-setup.exe rollback` と、その後の再更新。台帳の表が無い DB に戻り、再更新で表が作り直されると番号は 1 からになり、端末が覚えている番号とぶつかる。D5 の `who` は (a) の「DB を退避から戻す操作」だけで、(b) が無い。`unknown`「番号が実際に重なるかは確かめていない」も、PostgreSQL の標準の動き（`pg_dump` は sequence の値を写す）から導ける部分が多い。重なると、まだ出ている古い通知は残るが、新しい異常は音なしで出る。バックアップが止まったことを知らせる機能が、バックアップを使う場面（復元）の直後に黙るので、`low` は低めに見える。ただし通知は音なしで出るので `medium` までは言わない。
- 直し方の案: D5 の `who` に更新の戻し（`rollback`・`rolled_back`）を足し、重なりの条件を調べて `unknown` を減らす。直すなら識別子に台帳の行番号以外の要素（例: 数え始めの時刻）を混ぜる。
- 処置: fixed: D5 の who に更新の戻しの後の再更新を足し、IMP-03 の題と本文を「起きやすい」に直し、options（識別子に数え始めの時刻を混ぜる案）を足した。重さは low のまま（通知は音なしで出る）

## R3 — D11 が携帯に残す「最後に読めた空きの段」は古いまま効き続けうる（IMP-01 に無い第 2 の黙る条件）
- 対象: impact.findings[IMP-01] / impact.dependencies[D8, D9] / impact.situations[normal].cannot
- 種類: 新しい帰結
- 指摘: design.md D11 は、`StoragePoller` が最後に読めた空きの段を SharedPreferences（鍵 `last_read_level`）に残し、「読めなかった回は書き換えない」、`backup_stopped` の間は `backup_stale` を除くとしている。ところが D9 の依存表と Scenario は「同じ契機で読めた空きの段」を前提にしている（`holds: yes`）。現行の `StoragePoller.settleStorage`（`StoragePoller.kt` の `parse` と `StorageLevel.parse`）は、応答が 200 でない・JSON が読めない・知らない `level` の文字列のどれでも `StorageResult.Unreachable` にする。一覧（`GET /server-alerts`）は読めるのに空き（`GET /media/storage`）だけ読めない状態は起こりうる（空きの口の 5xx・将来の新しい段の追加など）。すると、前に `backup_stopped` を読んだ値が残ったまま、バックアップの通知が除かれ続ける。一方、空きの通知も古い覚えのままで、最新の状態を知らせない。IMP-01（チャネルを切った場合）と違い、本人が何も操作しなくても起きる。空きの段が `ok` に戻ったことを読めない限り消えない。
- 直し方の案: 空きの段に「読めた時刻」を持たせ、同じ契機で読めたときだけ除く（D9 の前提のとおり）。読めなかった回は除かない側に倒す。IMP-01 の `unknowns`・`verify` に「空きだけ読めない」ケースを足す。
- 処置: fixed: 依存 D11（最後に読めた空きの段）と IMP-07（medium・derived）を足し、situations.normal.cannot と受け入れ条件・findings の要約に入れた。直し方は options に「同じ契機で読めた段だけで除く」を置いた（仕様はこの段では直さない）

## R4 — スリープ・休止から戻った直後は「起動の直後の待ち」が働かず、偽の「取れていない」が鳴りうる
- 対象: impact.situations[normal / recovery] / impact.findings（該当なし）/ impact.rules[R4]
- 種類: 新しい帰結
- 指摘: 待ちは `booted_at`（予定の仕事を起こした時刻）に結びつく（design.md D4 の表）。サーバのプロセスは、PC のスリープ・休止では再起動しない。`backup/plan.rs` の起動の待ち `BOOT_WAIT` も `booted` との差だけを見ていて（`plan.rs:314`）、復帰の扱いは無い。サーバの PC を 3 日以上スリープにした（旅行など）後に戻ると、最後に取れた組から 50 時間を超えているので、収集アプリの最初の問い合わせ（PC は 1 時間以内・見張りは毎時）が、取り直しの回が済む前に一覧を `backup_stale` で返す。音つきの通知が 1 通出て、取り直しが取れると黙って消える。W1・R4 は「電源を切って入れた後」だけを扱っている。サーバの PC の使われ方（スリープ運用か）は確かめていないので `unknown` として書く必要がある。重さは `low`（自然に消える）。
- 直し方の案: 起きていた間の経過時間が大きく飛んだ（時計のずれ・復帰）ことを `BackupProgress` が覚える形にするか、IMP を足して「スリープ明けに 1 回偽で鳴りうる」を `unknowns` つきで置く。
- 処置: fixed: IMP-08（low・guess）を足した。スリープの運用と復帰の後の取り直しの時機を unknowns に置いた

## R5 — 一覧の応答のたびに置き場の目録を読む。選んだ置き場が届かない状態で読む側が詰まらないか見ていない
- 対象: impact.targets[T1, T4] / impact.dependencies
- 種類: 依存の見落とし
- 指摘: D3 の 1 は、最後に取れた時刻のために、毎回の問い合わせで既定と「読める選んだ置き場」の目録を `count_sets` と同じ数え方で読む（design.md:71）。今まではこの読み方は画面のバックアップの状態の頁（`GET /backup-status`）だけだった。これからは携帯（6 時間）・PC（1 時間）・見張り（毎時）・画面の全頁の読み出しがこれを通る。`readable_chosen()` は事前に読めるか確かめる（`run.rs:305`）が、ネットワーク上の置き場（`crates/installer/src/backup_dir.rs` が `\\` の形を扱う）が途中で応答しなくなる場合は見ていない。そういう置き場が、まさに `backup_chosen_unavailable` を出したい状態。依存の表に D3 のこの読み方を読む側の項目が無い。design の反転条件は「重い」ときだけを挙げ、「止まる」は挙げていない。
- 直し方の案: 一覧の読み出しがどの置き場の読み取りでも時間を区切る（または目録の最新の時刻を予定の仕事が覚えて渡す形を最初から採る）ことを依存に足し、`unknown`（ネットワークの置き場の応答の無さ）を書く。
- 処置: fixed: 依存 D12（一覧のたびに置き場の目録を読む）と IMP-09（low・unconfirmed）を足した

## R6 — `situations[normal].can` の「PC は 1 時間以内、携帯は 6 時間以内」が、条件を落とした言い切りになっている
- 対象: impact.situations[normal].can / impact.overview
- 種類: 言い切り
- 指摘: PC の問い合わせは「送り先が開いている・測り直しでない」ときだけ（design D6）。携帯は `canQuery = destinationGate.maySend`（`LocationService.kt:177・194`）が閉じていると `OutagePoller` も `StoragePoller` も何もしない（`OutagePoller.kt:67`・`StoragePoller.kt:120`）。ここに新しい `ServerAlertPoller` が同じ糸で乗る（D6）。携帯のサービスが OS に止められている間や、送り先の門が閉じている間は、「最大 6 時間後」は成り立たない。`preconditions` に断片はあるが、`overview` と `normal.can` は条件を付けずに「6 時間以内」と書いている。`can` が仕様の Scenario（契機で読む）を写しただけで、門が閉じる場合を見ていない。
- 直し方の案: `can` に「送り先の門が開いている間」を足し、閉じている間は知らせない旨を `cannot` に移す。
- 処置: fixed: situations.normal の can に「送り先が開いていて収集アプリが動いていれば」を足し、閉じている・OS に止められた間を cannot に移した。overview も「送り先が開いている携帯」に直した

