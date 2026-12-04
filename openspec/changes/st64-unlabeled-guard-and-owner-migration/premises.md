# ST64 の前提（外の形式・今の実物の振る舞い）

問いより先に確かめた前提。確かさは 1 言っただけ / 2 出所を示した / 3 辿った / 4 走らせた / 5 実物で再現した。

| # | 前提 | 何が依るか | 確かめ方 | 結果 | 出所 | 確かさ |
|---|---|---|---|---|---|---|
| P1 | 本人の PC のサーバと PC の収集アプリは commit `de49710d1`（2026-11-18 19:08）、携帯は `dfdec6d15`（同日 20:34 の merge）の組み立て | 移す元の形 | requirements.md FR-137 の ★ 2026-11-21 訂正（本人の PC のサーバの記録から確かめた値）と `git log -1 de49710d1 dfdec6d15` | どちらの commit も木にある | 実物（本人の PC の記録・git） | 4 |
| P2 | `de49710d1` から今の HEAD まで、`migrations/` は 1 つも変わっていない（足しも書き換えもない） | 本人の D-01 に新しい形のサーバが当たれるか | `git diff --name-status de49710d1 HEAD -- migrations/` | 差分 0 行 | 実物（git） | 4 |
| P3 | 移行の凍結の検査は Git タグ `v[0-9]*` だけを「配った版」と数え、今はタグが 1 本も無い | 本人の D-01 に当たった移行が、移る前に書き換えられないか | `tools/check-released-migrations.sh:27-35`・`git tag -l 'v*' 'build-*'` | タグ 0 本。本人の D-01 に当たった移行は凍結されていない | 実物（コードと git） | 4 |
| P4 | 今のサーバのインストーラは、入っている版と系統が同じで版が違えば更新の手順へ進み、札の有無も古い番号への戻しも見ない | FR-136 の守りを置く場所 | `crates/installer/src/update_plan.rs:13-26`（`version_action`）・`main.rs:2369-2378` | 系統（`-dev.` の有無）と版の文字の一致だけを見る | 実物（コード） | 2 |
| P5 | ST55（インストーラ）・ST57（更新の確認）・ST58（更新の手順と戻し・PC の収集アプリの入れ替え・更新係）の実装は `de49710d1` に入っている（ST58 は確認バッチ 20261118-0905 で入った） | 0.1.0 の上に新しいインストーラの更新の手順が通るか | `git merge-base --is-ancestor 8509b659c de49710d1`（真）・`git show de49710d1:crates/collector-windows/src/update_apply.rs`・`de49710d1..HEAD` の `crates/installer` の差分は注釈だけ（review/deep.md R3 で直した。前は archive の commit を見て「入っていない」と誤った） | 入っている。0.1.0 の置き場の形で新しい版の更新が通るかは走らせていない（defaults C6 で CI に置く） | 実物（git） | 3 |
| P6 | PC の収集アプリは、実行ファイルを置き換えても同じ置き場（`%LOCALAPPDATA%\ashiato\collector`）の端末の識別子・未送信・除外の登録で続く | PC の収集アプリの移り方 | 正典 `openspec/specs/desktop-collection/spec.md` の Requirement「配る PC の収集アプリは、利用者のプロファイルの下の決まった置き場と…」 | 仕様が言っている。0.1.0 の置き場の形で新しい版が読めるかは走らせていない | 正典 | 2 |
| P7 | 携帯の未送信は `filesDir/outbox` の下にあり、アプリを消すと一緒に消える | 携帯の入れ直しで失うもの | `LocationService.kt:326-327`・`:1571-1572` | 端末の保存領域（アプリの中）にある | 実物（コード） | 2 |
| P8 | 本人の携帯の版（`dfdec6d15`）のアプリは、未送信の件数をふだんは出さない。常駐の通知が「未送信 N 日」を出すのは、最も古い未送信が 1 日以上たったときだけ。件数は送り先の確認待ちのときだけ出る | 「未送信 0 件を確かめる」（完了の判定）が今の携帯でできるか | `git show dfdec6d15:…/Retention.kt` の 165 行・`SetupActivity.kt` の 105 行（今の HEAD の同じ箇所も同じ） | 0 件と「1 日未満の未送信がある」を画面で見分けられない | 実物（本人の携帯の版のコード） | 3 |
| P9 | CI が `dfdec6d15` で組んだ 0.1.0 の APK（versionCode 10099）は、CI が毎回作り捨てる debug の鍵（証明書の SHA-256 `de6296097be7…`）で署名されている。開発の PC の `~/.android/debug.keystore`（2026-07-27 作成）は `54b02d70bc1e…` で別の鍵。本人の携帯がどちらかは確かめていない | 0.1.x の上に何かを上書きで入れられるか（件数を見せる中間の版） | run 44295995181 の成果物 `package-linux` を取り寄せ `apksigner verify --print-certs`・`keytool -list -v`（review/deep.md R7） | CI の APK は手元の鍵と違う。本人の携帯は照らしていない（Q4 の答えは「CI の鍵」だが、補足で本人も分からないと書いた。2026-12-05。どの決定もこれに依らない —— defaults P4） | 実物（CI の成果物と手元の鍵） | 4（本人の携帯は未） |
| P10 | 携帯の端末の識別子は最初の起動で作る UUID で、入れ直すと変わる。コメントに「別の端末として扱ってよい（本人受け入れ済み）」 | 入れ直した後の端末の扱い | `DeviceId.kt:13-23`・`AndroidIdStore.kt:11,20` | 入れ直すと別の端末として届く。サーバは端末の登録簿を持たない | 実物（コード） | 2 |
| P11 | 入れ直した携帯は、写真・画面の写し・画像・動画を MediaStore の一覧から全部読み直し、原本も送り直す。サーバは内容の SHA-256 で重ねない | 入れ直した後に記録が二重にならないか・送り直しの量 | `MediaScanner.kt:67`・`MediaRecord.kt:163,173`・`crates/server/src/lib.rs:1937-1938`・`media.rs:558-577` | 記録も原本も重ならない。原本のバイトは送り直す | 実物（コード） | 2 |
| P12 | 入れ直した携帯は、アプリの利用を OS が持つ範囲（最大 30 日）まで遡って読み直す。サーバは内容のハッシュで重ねない | 入れ直した間のアプリの利用が戻るか | `UsageWindow.kt:35-46`・`ingest.rs:254-276`・`lib.rs:1950-1951` | 戻る（重ならない）。位置は取った時の点だけで、遡らない | 実物（コード） | 2 |
| P13 | 配布元の下書きのリリースは、認証なしの版の一覧に出ない。ST62 は札を付けた番号だけを公開リリースにする | 収集アプリの自分の入れ替え（ST58）が札の無い組み立てを拾わないか | GitHub の REST 文書（下書きは push の権限を持つ利用者にだけ見える）・ST62 design D6 | 自分の入れ替えは、札の無い番号を拾わない | 公式文書 | 2 |
| P14 | ST62 は札を付けた配布物に記しを足さず（D3）、PC の配布物は下書きと公開リリースで SHA-256 が同じ（D18）。携帯の APK だけは札を付けるときに正式な鍵の署名を足す（D7） | 記しを足すと ST62 の「指紋が同じ」の定義に触れる | `openspec/changes/st62-promote-labels/design.md` の D3・D7・D18 | 記しの形は ST64 が決め、最初の本物の札の前に足す（`docs/handoff/ST64.md`） | 実物（文書） | 2 |
| P15 | 0.1.0 の PC の収集アプリは ST58 の入れ替えの置き場（`versions\<版>`・受け渡しのファイル）を持ち、自動起動のスクリプトは実行ファイルの場所を持つ | PC の収集アプリを手で入れ替えたときに、未送信と自動起動が続くか | `git show de49710d1:crates/collector-windows/src/update_apply.rs:27-35,82`・`autostart.rs:30,85` | 走らせていない（defaults C6 で CI に置く） | 実物（コード） | 2 |

## spec の段で足した前提（2026-12-05）

| # | 前提 | 何が依るか | 確かめ方 | 結果 | 出所 | 確かさ |
|---|---|---|---|---|---|---|
| P16 | 携帯の未送信は古い順に送る（先頭から取り出す）。ある記録が届いたなら、それより前に積んだ記録は先に届いている | 「追いついた」の判定（design D10（仮））を、最も新しく届いた記録の作られた時刻で見てよいか | `collector-android/…/Outbox.kt:123`（`oldest()` は `store.head(1)`） | 古い順 | 実物（コード） | 2（エミュレータの予行 Task 13 のエミュレータの予行で 4 に上げる） |
| P17 | 携帯の生存信号は 6 時間ごと。「最後の数分」を生存信号の時刻では見分けられない | 「追いついた」の判定に生存信号を使えるか | `collector-android/…/Heartbeat.kt:22`（`HEARTBEAT_INTERVAL_MS = 6 時間`） | 使えない。位置の記録で見る | 実物（コード） | 2 |
| P18 | Ed25519 の確かめに使える `ring` は、PC の収集アプリと更新係が `ureq` の `_ring` 経由で既に組み込んでいる（`Cargo.lock` にある） | 署名の確かめに新しい依存を足さずに済むか | `crates/collector-windows/Cargo.toml:21`・`Cargo.lock` の `name = "ring"` | ある。インストーラはまだ直に持たない | 実物（コード） | 2 |
| P19 | GitHub の Ubuntu の runner の `openssl` は Ed25519 の鍵を作り、生のバイトに署名できる（`genpkey -algorithm ed25519`・`pkeyutl -sign -rawin`） | ラベルの操作で署名ファイルを作れるか | OpenSSL 3 の文書 | 走らせていない（`label-key.sh --self-test` が手元と CI で走らせて 4 に上げる。Task 2） | 公式文書 | 2 |
| P20 | 今の更新の確認（0.1.x を含む）の配布物の選び方は、名前の頭と尾（`ashiato-server-`＋`-windows-x86_64.zip` など）で選ぶ。`ashiato-label-<番号>-build.sig` はどの部品の候補にもならない | 署名ファイルを公開リリースに足しても、今の確認と入れ替えが拾わないか | `crates/update-check/src/lib.rs:302-312`（`asset_version`）・`de49710d1` の同じ関数 | 拾わない | 実物（コード） | 3（Task 8 の材料で 4 に上げる） |
| P21 | インストーラのサブコマンドは install・password・repair・update-check・rollback・uninstall の 6 つ。実行ファイルを置き換えるのは install（初めて・入れ直し・更新・中断した更新の再開）だけ | 守りを掛けるサブコマンド（design D5） | `crates/installer/src/main.rs:3108-3140`・`install()` の 2335 行〜 | install だけ | 実物（コード） | 2 |
| P22 | CI の Windows の更新の試験（`install-windows`）は、試験の zip（`package.sh windows --test-build`）を同じ runner に続けて入れ、配る形の zip も入れる（`install-check.sh`・`update-check-install.sh`・`soak-install.sh`） | ST64 の守りの後も、CI の試験が正式版の系統の上にラベルの無い組み立てを入れて止まらないか | `.github/workflows/ci.yml:742-800` | 続けて入れる段がある。どの段が「入っている」PC に当たるかは走らせていない（Task 5 で確かめ、当たる段は試験の鍵の署名ファイルを持つ試験の zip に替える） | 実物（コード） | 2 |
| P23 | 携帯は位置を 1 分ごとに取り、未送信を 5 分ごとに送る。網に繋がっていれば、最も新しく作られた位置の記録は 10 分以内にサーバに届いている | 「追いついた」の判定の 10 分（design D10（仮））が、繋がっている携帯で「まだ」を出し続けないか | `collector-android/app/src/main/kotlin/dev/ashiato/collector/LocationFix.kt:14`（`FIX_INTERVAL_MS = 60_000`）・`:17`（`SEND_INTERVAL_MS = 300_000`）・`LocationService.kt:1194` | 取る 1 分・送る 5 分。止まっている間も取るかは走らせていない（Task 13 のエミュレータの予行で 4 に上げる。外れたら D10 を上流へ返す） | 実物（コード） | 2 |
