# 戻した版の証跡

Task 10.2 の実測の結果。どの節も、直しを戻した版が落ち、今の版が通ったことを、同じ台本・同じ入力で測った。
ここに書いた値はすべて実測で、測っていない値は書かない。試験が通ったことは、その型の不具合が製品から無くなったことの証明ではない（同じ型が今の版で出ないことを、この入力で確かめただけ）。

- 測った日: 2026-12-21〜22（本人の PC の Windows Sandbox・Android エミュレータ・GitHub Actions）
- 今の版: 節ごとに測った木を書く。CH28・CH29・CH34・CH35・CH37 は main を取り込む前の木（5be2b5fe7〜161e3d90c。この間の製品のコードの差は `crates/collector-windows/examples/volume_backlog.rs` だけ）で測った。今の HEAD は main の取り込み（34d402695。ST64 のラベルの守りなど）で、この木と `crates/*/src` が 48 ファイル違う（`git diff --name-only 161e3d90c HEAD -- 'crates/*/src/**'`）。携帯（`collector-android/app/src/main`）は差が無い。CH44 は取り込みの後に、製品のコードが今の HEAD と同じ main の木（2273dfdd7。`git diff --name-only 2273dfdd7 HEAD -- crates` は `examples/volume_backlog.rs` だけ）で測り直した（review/code.md R1・design D22）
- 戻した木は `~/.cache/ch46-rev/` の一時の木に作り、測った後に消した。CI の戻した版は `runtime-check/` の一時の枝で走らせ、走った後に消した
- 戻し方の「型を作り出す側」は、直しの commit をそのまま revert できない（後の変更とぶつかる）ので、直す前の振る舞いを最小の差分で作り出したもの

## CH28

- 戻し方: 今の版の配る zip（`tools/tsukau/build-pc.sh` で組み直したもの）から `pgsql/bin/vcruntime140_1.dll` を抜く（CH28 の直しは配る zip にこの DLL を入れること）
- 経路: `tools/runtime-tests/sandbox-install.sh --no-report --path fresh --zips <zip>`（まっさらな Windows Sandbox。網を切る）
- 戻した版: `fresh: 落ちた（DB の初期化）` 89 秒 rc=1
- 今の版: `fresh: 通った` rc=0
- 落ちた段: DB の初期化（DLL が無く、Sandbox の中でサーバを入れる段が失敗し、目録にも DLL が無い）

## CH29

- 戻し方: 型を作り出す側。`crates/server/src/service.rs` の `apply_settings_for_service` で、補った原本の置き場を作る呼び出し（`create_filled_media_dir`）を効かなくする（CH29 の直しは、サーバが原本などの既定の置き場を無ければ作ること。直しの commit の revert は 3 つのファイルでぶつかった）
- 経路: `tools/runtime-tests/sandbox-install.sh --no-report --path fresh --zips <zip>`
- 戻した版: `fresh: 落ちた（原本の受け口（HTTP 503））` 原本の受け口の答え `{"error":"storage_unavailable"}` 466 秒 rc=1
- 今の版: `fresh: 通った` rc=0
- 落ちた段: 原本の受け口（入れた直後のサーバが原本を受け取れない）

## CH44

- 戻し方: CH44 の直しの commit（9b86d01c2）を一時の木で戻す（`crates/installer/src/commands.rs`・`main.rs`・`lib.rs`。更新係が登録済みなら更新の置き場の ACL に更新係を足し、前の版が足した項目を消さない）。戻した木は今の HEAD の上に作り、`lib.rs` の試験の衝突は戻す前の側にした。組む前に木のソースの時刻を新しくした（design D18）。更新に使う組み立ては、戻した木を試験の組み立て（`package.sh windows … --test-build`、版 0.0.1）で組み、その試験の署名と公開鍵を添えた（design D22）
- 経路: `tools/runtime-tests/sandbox-install.sh --no-report --path upgrade --zips <配る zip> --upgrade-zips <試験の組み立て> --prev-zips <build-0.12.0 の zip> --commit 2273dfdd7…`（前の版 build-0.12.0 を入れてから更新する。design D18・D22）。今の版の配る zip と試験の組み立ては CI の `ci` の run 50834536473（2273dfdd7）の `package-windows-release`・`package-windows-test-new`・`package-windows-test-label-keys`
- 戻した版: `upgrade: 落ちた（更新係のアカウントが状態の置き場を読めない）` 611 秒（2026-12-22） rc=1
- 今の版: `fresh: 通った`（同じ CI の zip。`--path both` の 1 回目）、`upgrade: 通った` 611 秒（2026-12-22。`--path upgrade`） rc=0
- 落ちた段: 更新係のアカウントが状態の置き場を読めない（更新の後の ACL の確かめ）
- 取り込み前の木（161e3d90c）でも同じ結果だった: 戻した版 `upgrade: 落ちた（更新係のアカウントが状態の置き場を読めない）` 659 秒、今の版 `fresh: 通った` `upgrade: 通った` 1075 秒（前の版 build-0.10.0、配る zip で更新。そのときは戻した版の ACL に `NT SERVICE\ashiato-updater:(OI)(CI)(RX)` があり、今の版はどちらの経路でも無かった）
- 新しく入れる経路では、戻した版でも型が出なかった（組み直した zip で `fresh: 通った`。design D18）

## CH34

- 戻し方: 量は未送信 2,000 件・1 件 15,000 バイト（両方の版で同じ）。型を作り出す側。`crates/collector-windows/src/sender.rs` の束の本文の上限（`BATCH_BODY_LIMIT_BYTES`）を `usize::MAX / 4` にして、束のバイトの上限を外す
- 経路: `RUNTIME_TESTS_VOLUMES=<量のファイル> tools/runtime-tests/volume-pc.sh`。量のファイルは両方の版で同じ: 未送信 2,000 件・1 件 15,000 バイト（`PC_BACKLOG_ROWS=2000`・`PC_BODY_P50_BYTES`・`PC_BODY_P95_BYTES`・`PC_BODY_MAX_BYTES` を 15000。200 件の束は約 3 MB で、サーバの本文の上限 2 MiB を超える。design D18）
- 戻した版: `sent=0 db_rows=0 duplicate=0 413=1 left=2000` 試験の rc=1
- 今の版: `sent=2000 db_rows=2000 duplicate=0 413=0 left=0` 118 秒 試験の rc=0
- 落ちた段: 送る（最初の束がサーバに 413 で断られ、そこで止まって 1 件も届かない）

## CH33

- 戻し方: 件数 2,000。型を作り出す側。`collector-android` の `Retention.enforce` に、積んでから 90 日を超えた未送信があれば記録の置き場を古い順に捨てる（理由 age）分岐を足し、`LocationService` から積んだ時刻の時計を渡す（CH33 の直しは、未送信を期限では捨てず、端末の空きが本当に足りないときだけ捨てること）
- 経路: `tools/runtime-tests/volume-android.sh --rows 2000`（エミュレータ。件数は 2,000 件で、今の版で `MainActivity` 経由の起動が通った件数。置いてから送る）
- 戻した版: `受け付けた件数が置いた件数と違う expected:<2000> but was:<7>` `落ちた（携帯の未送信の件数または捨てた件数が期待と違う）` 試験の rc=1
- 今の版: `件数=2000` `OK (1 test)` 470 秒 試験の rc=0
- 落ちた段: 受け付けた件数（置いた 2,000 件のうち 7 件しか届かず、残りは age で捨てられた）
- 置き方を 91 日に均等に替えた後（design D21）、今の版だけを測り直した: `件数=2000` `OK (1 test)`（試験 310 秒・台本 431 秒）、試験の rc=0。戻した版は均等に置く形では測っていない
- 印: volume-android には xfail の印（`volume-android #553 flaky`）があり、戻した版では台本の終了コードが 0 になった（`既知の失敗 #553: volume-android`）。上の rc は試験そのものの rc。今の版は `再現しなかった（#553 は開いたまま）` で、印は外していない

## CH35

- 戻し方: 型を作り出す側。`crates/collector-windows/src/runtime.rs` の `attach_notices` で、送れない通知（`set_unsent_notice`）を付ける行を外す（CH35 の直しは、記録が届かない状態を本人に知らせること）。今の木（d63c1fa44）の上に 1 commit 載せ、`runtime-check/ch35-reverted-2` の一時の枝で走らせた
- 経路: `tools/runtime-tests/evidence-run.sh`（GitHub Actions の `runtime-nightly.yml`。crash-restart の場面 3 は、サーバのサービスを無効にして止め、積んだ時刻を 7 時間前にした未送信を置いて収集アプリを起こす）
- 戻した版: https://github.com/rai-256/ashiato/actions/runs/50909110615 failure
- 今の版: https://github.com/rai-256/ashiato/actions/runs/50915438119（今の木 161e3d90c。crash-restart の 5 つの場面がすべて通り、volume-pc・volume-android も通った） success
- 落ちた段: crash-restart の場面 3「サーバが止まったまま未送信が 6 時間を超えると、PC が届いていないことを知らせる（通知を出した覚えが無い）」。そのとき収集アプリは動いており、サーバは止まったまま（収集アプリのログが `send_held error=transient`）。ほかの場面は通った

## CH37

- 戻し方: 型を作り出す側。`crates/collector-windows/src/launch.rs` の `decide_with_lock` の頭で、止まっていた期間の印（last_seen）が 150 秒より新しければ、異常終了の後でも起動を断る（CH37 の直しの前の判定。CH37 の直しは、異常終了の後の起動を断らないこと）。今の木（d63c1fa44）の上に 1 commit 載せ、`runtime-check/ch37-reverted-2` の一時の枝で走らせた
- 経路: `tools/runtime-tests/evidence-run.sh`（GitHub Actions の `runtime-nightly.yml`。crash-restart の場面 1 は、送信の最中に収集アプリを PID で強制終了し、25 秒後に起こす）
- 戻した版: https://github.com/rai-256/ashiato/actions/runs/50909109689 failure
- 今の版: https://github.com/rai-256/ashiato/actions/runs/50915438119（今の木 161e3d90c。crash-restart の 5 つの場面がすべて通り、volume-pc・volume-android も通った） success
- 落ちた段: crash-restart の場面 1「送信の最中に PC の収集アプリを強制終了し、すぐ起こしても記録が続く（起こした収集アプリが断った）」。続けて、置き場に残った 15 件が届かず（控え 27 件のうち識別子でも内容でも DB に無い 15 件）、場面 2 も収集アプリが送り始めずに落ちた
