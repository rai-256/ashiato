# CH30 の前提（問いの前に確かめたもの）

依頼の「確認済みの事実」（動画 17 本・0.79 GB、C: の空き 52 GB、原本 1 本の上限 1 GiB など）は調べ直していない。ここに挙げるのは、依頼に無く、問いが依る前提だけ。

| 前提 | 何が依るか | 確かめ方 | 結果 | 出所 | 確かさ |
|---|---|---|---|---|---|
| 毎日・毎週のバックアップは、取った後にドライブの 10 % と 20 GB の大きい方の余白が残る回だけ取る | Q1（空きが足りないとき何を先に止めるか） | 正典を読む | `openspec/specs/data-durability/spec.md`「取った後に余白が残らないときは取らない」。C:（931 GB）では余白が約 93 GB | 公式文書（正典） | 2 |
| バックアップの既定の置き場は状態の置き場の下（`backups`）で、原本の既定の置き場（`media`）と同じドライブ | Q1・Q2（同じドライブを取り合う） | コードを読み、本番の設定と状態の置き場を読み取りだけで見る | コードは `crates/server/src/backup/run.rs:211`（`state_root.join("backups")`）・`service.rs:326`（`state.join("media")`）。本番の `settings\server.json` に `ASHIATO_MEDIA_DIR`・`ASHIATO_BACKUP_DIR`・`ASHIATO_BACKUP_CHOSEN_DIR` は無く、状態の置き場 `C:\ProgramData\ashiato` の下に `backups` がある | 実物 | 5 |
| 空きが足りずに取れない日が続くと、30 日より古い組は消えるが、最新の完全とそれに続く増分は残る | Q1（バックアップが止まったままだと何が残るか） | 正典を読む | data-durability「空きが足りない日が 3 日続いても、30 日より古い鎖は消える」と `spec.md:1247`・「長く止まっていても、最新の 1 組は消えない」 | 公式文書（正典） | 2 |
| 本番のサーバでは、毎日・毎週のバックアップはまだ取られていない | Q1（いま守っているバックアップがあるか） | 本番の `C:\ProgramData\ashiato\backups` の中身とサーバのログ（11-2x〜12-05）を読み取りだけで見る | `backups` の下は `pre-migrate`（移行前の退避）だけ。ログに backup / バックアップ / no_space の行は 0。設定（server.json）に `ASHIATO_BACKUP*` のキーは無い | 実物 | 5 |
| バックアップの組の原本は、元の原本の置き場と中身を共有しない（同じドライブなら原本 1 つにつき少なくとももう 1 つ分の空きを使う） | Q2（増え方の見込みに写しの分を数えるか） | 正典を読む | data-durability「バックアップの組の中身と、元の原本の置き場のファイルの中身を共有しない」。毎週の完全は前の完全とだけ共有する | 公式文書（正典） | 2 |
| 携帯は原本の受け口の 503 で原本の送り待ちの印を消さず、送り直す | Q1（断っている間、原本は端末に残る） | 正典とコードを読む | device-collection「D-02 に書けない状態で写真の原本を送る」Scenario（送り待ちの印が残る）。CH29 の依頼（`OriginalUploader.kt` は 409 以外で諦めない） | 公式文書・実物（コード） | 2 |
| バックアップは設定が無くても動く（`ASHIATO_BACKUP=off` のときだけ止まる） | Q1・C9（CH30 を本番に入れた日からバックアップが走る） | コードを読む | `crates/server/src/lib.rs:5114-5124`、`crates/server/src/backup/mod.rs:35-38` | 実物（コード） | 2 |
| 本番のサーバは、毎日・毎週のバックアップ（2026-12-05 archive）より前の版 | Q1・C9 | 上の「本番ではまだ取られていない」と、設定が無くても動くことから導く | バックアップの行がログに 0 件なので、バックアップを含む版はまだ入っていないと読める | 実物からの導出 | 3 |
| いまのバックアップの余白（10 % と 20 GB の大きい方）では、C:（931 GB・空き 52 GB）で 1 回も取れない | C9（余白を 20 GB に下げる） | 正典の式と依頼の事実から計算 | 余白 約 93 GB > 空き 52 GB。`crates/server/src/backup/plan.rs:32-34,658-663` | 実物（コード）・依頼の事実 | 3 |

失われるもの（`loss`）のある決定は Q1 だけ。Q1 が依る前提のうち「本番ではバックアップがまだ無い」は実物で確かめた（5）。余白の規則・置き場の既定・保持の規則は正典とコードの記述（2）で、Q1 の線の値（10 GB・約 25 GB）は説明用の例（線の値は後から変えられる）。Q1 の選択肢は「同じドライブを原本とバックアップが取り合う」ことだけに依り、それは本番の設定と状態の置き場で確かめた（5）。

## spec の段で足した前提（2026-12-06）

| 前提 | 何が依るか | 確かめ方 | 結果 | 出所 | 確かさ |
|---|---|---|---|---|---|
| 本番の C: の空きは 49 GiB、DB の置き場は 348 MB、書庫の写しのいちばん大きいファイルは 53 MB、移行の前の退避は 878 バイト、ログは 1.5 MB | design D5（仮）の下限 10 GiB の根拠・D12（空ける余地は作らない） | WSL から `/mnt/c/ProgramData/ashiato` を読み取りだけで `df`・`du`・`find -printf %s` | 値のとおり。原本の置き場 `media` はまだ無い（CH29 が作る） | 実物 | 5 |
| 原本の受け口の `HEAD` が 200・404 以外を返すと、携帯は本文を読まずにその回を止め、行を残して試し直す。`PUT` の 503 も行を残す | D5（仮）（受け口が 503 を返すだけで、携帯は端末に原本を残して送り直す） | コードを読む | `OriginalUploader.kt` の `headStep`（`else -> Step.Retry(..., stop = true)`）と `putResult`（`else -> Step.Retry("server_$status", stop = true)`） | 実物（コード） | 2 |
| メディアの台帳の行（`LedgerEntry`）は内容ハッシュ・大きさ・ソースを持つが、置き場・保存の時刻・記録の識別子を持たない | D3（流し込みは一覧の項目から行を作る） | コードを読む | `MediaLedger.kt` の `LedgerEntry`（`media_id`・`sha256`・`size`・`date_modified`・`generation_modified`・`source`・`trashed`・`raw_digest`）と `OriginalLedger.kt` の `OriginalEntry`（`volume`・`date_added`・`record_id` を要る） | 実物（コード） | 2 |
| 前のサーバは動画の `PUT` を 422 `video_not_accepted` で断り、今の携帯は 422 を「中身が変わった」と読んで行を残して試し直す | D13（仮）（携帯が先に新しくなったときの待ち） | コードを読む | `media.rs` の `Failure::VideoNotAccepted`（422）、`OriginalUploader.kt` の `putResult` の `HTTP_UNPROCESSABLE -> Step.Retry(kind, stop = false)` | 実物（コード） | 2 |
| `authorize` は収集アプリの資格情報と画面のログインを受け、衛星の資格情報を 403 で断る | D11（仮）（空きの口を携帯と画面の両方が読む） | コードを読む | `crates/server/src/lib.rs` の `authorize`（`Caller::Satellite` → `FORBIDDEN`） | 実物（コード） | 2 |
| 移行の前の退避は、インストーラが今回の実行の 1 つだけを残す。本番の 878 バイトの退避は、最初の移行の前（DB がほぼ空）に取ったもの | D5（仮）・D12（下限の内訳・消せるもの） | コードを読む（`crates/installer/src/main.rs` の `retain_update_artifacts` → `update_plan.rs` の `retain_backups`、試験 `st58_plan_backup_selection_keeps_only_current_completed_dump`）。878 バイトの正体は大きさからの推測 | 残すのは 1 つ。正体は確かめていない | 実物（コード） | 2 |

失われるもの（`loss`）のある決定のうち、Q1 の下限の値（D5（仮））は本番の実物の値（確かさ 5）に載せた。D2（仮）・D4（仮）の失う側は依頼が仮で進めてよいと認めたもので、前提には依らない。
