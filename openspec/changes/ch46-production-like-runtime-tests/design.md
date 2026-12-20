# CH46 design — 本番相当の実行時試験

> 先読み（`spec --draft`）で推奨（全問 A）で書き、2026-12-19 の答えで Q13 だけを B（前の版を入れてから今の版に更新する経路も通す）に差し替えた（`spec --answers Q13`。D15 を足し、D5・D6・D12 と「答えに依る部分」の Q13 の行を直した）。ほかの 12 問は推奨のまま。

## Context

動機は proposal の Why。土台にできるもの（依頼の「下ごしらえ」と `premises.md`）:

- Windows Sandbox は本人の PC で窓なしに起こせ、`wsb exec -r System` で中の命令を走らせられる。PC の収集アプリ（利用者のセッションで動く）を走らせるには `wsb connect` で窓を開く（CH21 の premises 29・30 行。確かさ 5）
- CH21 の作業ブランチに、Sandbox へ配る形のサーバを入れ（`tools/tsukau/pc/install-server.ps1`）、PC の収集アプリを起こす（`start-collector.ps1`）部品と、Sandbox を立てて畳む `tools/tsukau/env-hook.sh`・`pc.sh` がある
- 既にある試験: CH29 は `install-check.sh`（CI の `install-windows`）、CH34 は smoke の縦串（送信の部品を直に回す `send_byte_limit_smoke`）、CH35・CH37 は `runtime_windows.rs`（CI の `collector-windows-runtime`）、
  CH44 は CI の `install-windows`（`update-check-install.sh`。ただし CH44 の直しはまだ main に無い）、CH33 は携帯の計測試験（`Ch33LargeBacklogInstrumentedTest`）
- PC の未送信の置き場は追記のみの JSONL で、積んだ時刻の控えは隣の `<置き場>.enq.jsonl` にある（`crates/collector-windows/src/outbox.rs:21-26`）。6 時間の知らせ（`unsent_notice.rs:24`）は控えの最も古い時刻で決まる
- 携帯の未送信の古さは、端末のファイルに書く年齢の控え（`AgeClock`）で数える。壁時計を進めても進まない（`AgeClock.kt:71-95`）
- PC の収集アプリの Windows の通知は、試験の組み立て（`ashiato_test_build`。`tools/release/package.sh windows … --test-build`）でだけ、`ASHIATO_COLLECTOR_TEST_TOAST_LOG` のファイルに書き出せる（`start_notice.rs:113-125`）。配る zip には無い
- 確認バッチの準備（`tools/verify-prep.sh`）は zip を組まず、確認バッチの PR と CI より前に走る（`.harness2/scripts/verify_batch.sh` の手順 2 と 5）。確認バッチに入る PR は、それぞれの head の CI が通ったもので、配る物を変えた PR の CI は `package-windows-release` の成果物を持つ
- 配る物を変えたかの判定は、CI と同じ `tools/release/changes.sh code`（`docs/`・`openspec/`・`*.md` のほかは全部「製品」。サーバは画面を埋め込んで組むので `web/src` も入る）
- 夜間の組み立て（`nightly.yml`）は試験を 1 本も走らせず、番号が進まない夜は組まない。夜の脆弱性の検査（`vulns-nightly.yml`）は落ちたら issue を開く

## Goals / Non-Goals

**Goals**: 3 種の試験を足し、過去の 7 件のうち当たるものが戻した版で落ちることを一度示し、毎晩（または確認バッチで）走って、落ちた・走らなかったときに受け皿へ届く。

**Non-Goals**:
- 見つかった不具合の直し（受け皿へ。依頼の範囲外）
- 携帯の実機での試験（エミュレータまで）
- 本人の PC が使う更新の窓（更新係が配布元から取ってきて更新する）そのものの試験。前の版から更新する経路は、前の版を入れた Sandbox で今の版のインストーラを走らせて通す（D15 の選ばなかった側 (c)）
- レビューの席や確認バッチの削減
- 既にある試験の置き換え。新しい試験は既にある試験と別に足す（同じ不具合を 2 か所で持つことになるが、既にある方は差分ごとの CI で速く落とし、新しい方は本番に近い通し方で落とす）

## Decisions

### D1. 新しい capability `runtime-tests` を作る

開発の道具の約束で、`test-hygiene`・`test-timing`・`install-check-diagnostics` と同じく change が作る。既存の capability に混ぜると、製品の振る舞いの正典に試験の置き場の約束が入る。
選ばなかった側: `install-check-diagnostics` に足す（Windows の導入の試験の観測の約束で、量と異常終了が入らない）。

### D2. 過去の 7 件の当て先

出所は依頼の「その種に当たるもの」。既に試験があることは、当たる・当たらないの理由にしない（review/deep.md R7）。

| 不具合 | 当て先 | 戻した版の作り方 |
|---|---|---|
| CH28 VC ランタイムの欠け | まっさらな Windows | 戻せない（欠けたのは外の依存）。配るサーバの zip から `vcruntime140_1.dll` を抜いて同じ型を作る（`--self-test` でも作る） |
| CH29 原本の置き場を作らず 503 | まっさらな Windows | 直しの commit（`archive/2026-12-06-ch29-create-default-dirs` の実装）を一時の木で戻して組む |
| CH44 更新係が状態の置き場を読める | まっさらな Windows | CH44 の直しの commit を一時の木で戻して組む（CH44 は requires で取り込んである。main に入るのは待たない） |
| CH34 413 で溜まる | 本物の量 | 直しの commit を一時の木で戻し、送信の部品を組む。統計の大きさでは 200 件の束が本文の上限（2 MiB）を超えない（1 件の平均が約 10 KB 未満）なら戻した版でも落ちないので、上限を超える大きさの行を並べた入力で同じ型を作る |
| CH33 携帯の未送信を期限で捨てる | 本物の量（携帯のエミュレータ）【Q1】 | 直しの commit を一時の木で戻して APK を組む |
| CH35 生存信号が「届かない」を隠す | 異常終了と再起動 | 直しの commit を一時の木で戻し、一時の枝に push して Windows の runner で試験の組み立ての zip を組む（D12） |
| CH37 異常終了の後に起動を断る | 異常終了と再起動 | 同上 |

一時の木は repo の外（`$TMPDIR`）の `git worktree`。戻した差分は main に置かない。Windows の runner で組む CH35・CH37 だけは一時の枝（`runtime-check/<名前>`）に push し、証跡を取ったら枝を消す（【Q8】。D12）。戻す commit が今の main に当たらない（衝突する）ときは、同じ型を作り出す側（設定・入力・置き場の状態で型を作る）に替え、`evidence/reverted.md` にその旨を書く。

### D3. requires に CH21 と CH44 を入れる

CH21 は【Q3】の部品。CH44 は、直しが無いと、まっさらな Windows の試験が今の版で通らない（更新係の段で落ちる）。requires は、下流の入口が依存の下流の gate を通った実装を取り込むまで待つ（`story_deps.py`）。main に入るのは待たないので、「今の版」はこの change のブランチ（CH21・CH44 を取り込んだ木）の PR の CI が組んだ zip で示す。上流は待たない。
選ばなかった側: CH44 を待たずに、更新係の段に xfail の印を付けて入れる（【Q10】の形）。CH44 は下流の最後の段にいて近く入る見込みなので、待つ方が後片付けが無い。

### D4（仮）. 本番の守りの見分け方

入口で `sc.exe query` を `ashiato-server`・`ashiato-db`・`ashiato-server-dev`・`ashiato-db-dev` に当て、どれかが登録されていれば断る（rc=3。開発版のサービスも本人の PC にありうる）。
Sandbox の中は利用者名 `WDAGUtilityAccount`、CI は `GITHUB_ACTIONS=true` で見分けて、そのときだけ断らない。
`install-check.sh`・`soak-install.sh` は入口に同じ守りの部品（`tools/runtime-tests/guard.sh`）を読み込む。強制終了は `taskkill /PID`（試験が起こしたときに控えた番号）だけにし、`/IM` を使わない（`soak-install.sh` の 2 か所の `/IM` は守りの後でしか走らないので、この change では残す）。
- 反転条件: 本人の PC でサービスの登録を消した状態（入れ直しの途中など）で本番の置き場が残る場合が見つかったら、`C:\ProgramData\ashiato\settings\server.json` の有無も断る条件に足す

### D5（仮）. Sandbox は網を切って起こし、CH21 の部品で入れる【Q3】

`.wsb` に `<Networking>Disable</Networking>` を書く。中のサーバと PC の収集アプリは loopback で通じる見込みで、確かさ 1（CH21 の premises 37 行）。下流の最初の Task で確かめる。
外への接続で初めて出る型（#329 の更新係）は、網につないで起こす CH21 の試用の席が見る（review/deep.md R11）。
入れるのは CH21 の `install-server.ps1`・`start-collector.ps1` を呼ぶ形で、Sandbox の立て方と片付けは `env-hook.sh` の up / down を使う。CH21 の部品に、試験に要る口（zip の置き場を指す・網を切る）が無ければ、CH21 の部品に引数を足す（別のスクリプトは作らない）。
下流の途中の今の版と戻した版の zip は、CH21 の `tools/tsukau/build-pc.sh`（本人の PC の Windows 側で組む。最長 40 分）で組む（PR の CI の zip は publish の後にしか無い）。
- 反転条件: 網を切った Sandbox で loopback の接続が通らなければ、CH21 の `block.ps1` で外と私設網だけを塞ぐ形に替える
- 前の版から更新する経路（D15）も同じ部品で入れる。前の版を入れた後に今の版のインストーラを走らせる引数が CH21 の `install-server.ps1` に無ければ、同じく引数を足す

### D6（仮）. 確認バッチでは、配る物を変えた PR ごとに、その PR の CI の zip で準備の中で走らせる【Q2】

確認バッチの準備は確認バッチの PR の CI より前に走るので（Context）、統合した木の commit の zip はその場に無い。そこで、確認バッチに入る PR のうち配る物を変えるもの
（PR の base と head の差分に `tools/release/changes.sh code` が真）について、その PR の head の CI が既に組んだ `package-windows-release` を落とし、準備の中で 1 回ずつ試験を走らせる。
CI が zip を組むかの判定と同じ式なので、「zip があるのに走らせない」「zip が無いのに走らせる」が起きない。
準備の中で、CH21 の試用と Sandbox を使うほかの段より前に、順に 1 つずつ走らせて畳むので、窓が出るのは準備の間だけで、録画・試用の席と同時に Sandbox を起こさない（Q2 の推奨の「順に並べる」）。
選ばなかった側: (a) 統合した木の CI の zip を背後で待つ（窓が準備の 1〜4 時間後に出て、候補の作り直しのたびに出うる。review/spec.md R1・R2）、
(b) 準備の中で手元で組む（CH21 の `build-pc.sh`。最長 40 分で、CI の組み立てと別の組み立てになる）。
- 統合した木と PR の head は、ほかの PR の変更の分だけ違う。ほかの PR どうしの組み合わせで初めて出る型は、この試験では見ない（main に入った後、次に配る物を変えた PR の試験の土台に入る）
- 1 つの PR で Sandbox を 2 回（新しく入れる経路と前の版から更新する経路。D15）起こすので、1 PR あたりの時間は新しく入れる経路だけのときの倍近くになる
- 反転条件: 確認バッチに配る物を変える PR が 3 つ以上入る回が続き、準備が試験だけで 60 分を超えるなら、最も新しい PR の 1 回だけにするかを本人に返す（人が見て決める。仕組みは作らない）

### D7（仮）. 量の統計の取り方と置き場【Q4・Q5】

`tools/runtime-tests/stats.sh <写しの置き場>` は、`backup-roundtrip.sh` と同じ使い捨ての `postgres:17` のコンテナに写しを戻し、決まった SQL（件数・`octet_length` の分布・日ごとの件数の最大）だけを走らせる。
psql は `-X -q -t -A -v VERBOSITY=sqlstate` で走らせ、標準エラーは一時のファイルに受けて、`^[0-9A-Z]{5}$` の形の行（SQLSTATE）だけを拾い、ファイルは読んだら消す。戻しの道具（`pg_combinebackup`・`pg_restore`）の出力も一時のファイルに受けて終了コードだけを使う。
AI の席は戻した DB に直接つながない。**本番の写しで落ちたら直さずに本人へ返す**（Q5 の context）。直してよいのは、偽の写しの自己試験で落ちたときだけ。
本番の写しに当てるのは、`stats.sh` を書いた Task（と `--no-acl` を足した Task）のレビューが通った後の、最後の Task だけ（Q5 の「決まったスクリプトは repo に置き、レビューを通す」。review/spec.md R5）。それまでの Task は D8 の仮の値の `volumes.env` で試験を通す。
統計の JSON は `~/.local/state/ashiato2/runtime-tests/stats-<日付>.json`（repo の外）。JSON に出す日付は統計を取った日 1 つだけ。量は `tools/runtime-tests/volumes.env` に有効数字 2 桁で書く。
`pg_dump` のカスタム形式の写しは `pg_restore --no-owner --no-acl --exit-on-error` で戻す。権限の設定（GRANT / REVOKE）は戻さない —— 使い捨ての DB には本番の DB のロールが無く、権限の設定は集計に要らない。
2026-12-20 に Task 12（旧番号）で D: の写し（`ashiato-db-20261212-1431.dump`）を戻すと、戻しの段が `XX000` で落ちた。`XX000` は `stats.sh` が SQLSTATE を拾えなかったときの代わりの値で、権限の設定が原因とは確かめていない（`--no-acl` は本人の見立て）。Task 12 で、SQLSTATE が無いときは戻しの道具の終了コードを出す形に直す（spec の「SQLSTATE か終了コード」）。本人の答え（【Q15】）は、写しの扱いは Q5 の A のままにし、`--no-acl` を足す変更がレビューを通ってから、**同じ写し**で統計を取り直す。
そのため、`--no-acl` を足す Task（Task 12）と本番の写しに当てる Task（Task 13）を分ける（Task ごとのレビューが、本番の写しに当てる前に済む）。`--no-acl` でも戻しの段が落ちたら、別の写しや別の直しを試さずに止め、A の問いとして本人に返す。
- D: の写しを戻せなければ（鍵・パスワードが要る・形が分からない）、Q5 の context のとおり本人がスクリプトを走らせる形（C）に倒す。そのときは A の問いとして人間に返す（下流の Task 1 で止まる）
- 反転条件: 2 倍の量が CI の runner のディスク（14 GB）を超えるなら、量を runner に収まる上限で切り、切ったことを `docs/testing.md` の CH46 の節に数を書かずに 1 行書く

### D8（仮）. 量の決め方【Q6】

PC の溜まり = PC のソースの 1 日の件数の最大の合計 × 11 日 × 2。携帯の未送信 = 携帯のソースの 1 日の件数の最大の合計 × 11 日 × 2。
1 件の本文の大きさは、1 日の本文の合計の大きさの最大 × 22 日に合計が合うように、大部分を中央値、5% を 95 パーセンタイル、1 日に 1 件を最大で混ぜる（3 段を同じ比で混ぜると、実運用より何十倍も大きくなる。review/spec.md R17）。
統計を取るまでの仮の値（下流の最後の Task より前はこの値で通す）: PC は CH34 の実測（7,013 行・14.5 MB）の 2 倍（14,000 行・29 MB。1 件は平均約 2 KB）、携帯は 20,000 件（1 件は PC と同じ混ぜ方）。
- 反転条件: 統計の日付から 90 日たったら、統計を取り直すかを本人に返す（人が見て決める。仕組みは作らない。`volumes.env` の `STATS_DATE` で分かる）

### D9（仮）. 時間のかかる場面は控えを古くして置く【Q7】

- PC の 6 時間（CH35）: PC の収集アプリを起こす前に、置き場の `.enq.jsonl` に 7 時間前の積んだ時刻を書いた未送信を置く
- 携帯の 90 日（CH33）: 年齢の控えのファイルを 91 日前の値にして置いてから収集アプリを起こす（`OutboxTestSupport.kt` の置き方に合わせる）
- PC の 5 分の間隔（CH34）: 本物のプロセスでは数束だけ流し、溜まりの流しきりは送信の部品を直に回す例（`crates/collector-windows/examples/`。`send_byte_limit_smoke` と同じ形）で行う
- 24 時間ごとの送り直し（CH34 の 1 件の束の 413）: 本物の量の試験では起こさない（413 が 1 つも無いことを見るので、送り直しの場面に入らない）
製品のコードには差し込みを足さない。
- 反転条件: 控えの形が変わって置けなくなったら（ファイル名・欄の名前）、試験を控えの新しい形に合わせる。控えでは起こせない場面が見つかったら、Q7 の B（試験の組み立ての差し込み）を A の問いとして返す（製品のコードに触れる）

### D10（仮）. 異常終了の場面と、どこで走らせるか【Q12】

3 つの場面（spec）を `tools/runtime-tests/crash-restart.sh` 1 本で、Windows の CI の runner（`windows-latest`）に**試験の組み立ての zip**（`package.sh windows … --test-build`。通知をファイルに書き出す試験用の機能がある）を入れて通す。夜間の workflow の job にする。
各場面で積む未送信は 1〜2 束（400 件まで。量は本物の量の試験が見る）。「送信の最中」は DB の行数が増え始めたのを見てから、起こしたプロセスの番号で殺す。
「取り込みの最中」は、サーバのプロセスの番号を `sc.exe queryex` で取り、行数が増え始めたのを見てから `taskkill /PID /F` で殺す。
25 秒は CH37 の本番の実測（落ちてから本人が起こし直すまで）。止まっていた期間の記録は、起動時に収集アプリが書く「止まっていた期間」の記録を DB で数える。
所要時間の見積もり: 送る間隔は 5 分なので、1 場面は 2 束を流すまで最大 10 分＋待ち 5 分。(1) の 2 回・(2)・(3) で約 50 分。job の上限は 90 分。
強制終了が試験の起こしたプロセスにだけ向くことは、Windows の場面の前に同じ名前の別のプロセス（収集アプリの exe を別の置き場に写して起こす）を立て、試験の後もその番号が生きていることで見る。自己試験では偽の `taskkill.exe` に `/IM` が 1 度も渡らないことを見る。
- 反転条件: runner で 1 回が 90 分を超えるなら、5 分おいて起こす場面を外すかを本人に返す（止まっていた期間の記録が残る最短の間隔は CH37 の決まりで確かめてから）

### D11（仮）. 夜間の workflow と、受け皿への置き方【Q9】

新しい workflow `.github/workflows/runtime-nightly.yml` を足す（`nightly.yml` に混ぜない。組まない夜にも走らせるため）。起動は 3 つ:
`schedule`（毎晩 16:00 UTC。`nightly.yml` の 15:00 と `vulns-nightly.yml` の 15:30 の後）・`pull_request`（`paths: tools/runtime-tests/**`・`.github/workflows/runtime-nightly.yml`。merge の前の証跡のため。新しい workflow は main に入るまで手動で起こせない）・
`push`（`branches: runtime-check/**`。下流の途中は feat ブランチを push できないので、今の版と戻した版の Windows の証跡はこの一時の枝で取る。D12）。
job は `volume-pc`（ubuntu。DB はサービスのコンテナ）・`volume-android`（ubuntu のエミュレータ。CI の `android-instrumented` と同じ立て方）・`crash-restart`（`windows-latest`。同じ workflow の中で `package.sh windows … --test-build` を組んで入れる）・`issues`。
`issues` の job は **`schedule` の起動のときだけ**走り（`vulns-nightly.yml` の issues と同じ形）、PR と戻した版の run は受け皿に issue を開かない。
受け皿の issue はラベル `依頼`・`寝かせ中`・`実行時試験` で開き、表題は `実行時試験: <試験の名前> が<落ちた|走らなかった>`。同じ表題の開いた issue があれば追記する。確認バッチの準備の中の試験（D6）も同じスクリプト（`tools/runtime-tests/report.sh`）で置く。
GitHub Actions の費用: 公開の repo の標準の runner は課金されない見込み（確かめていない。「確かめていないこと」）。
- 反転条件: 操作盤の受け皿にこの issue が出ない（本文の印が要る）なら、`scripts/intake.py` が読む印を本文に足す

### D12（仮）. 戻した版の証跡の形【Q8】

`evidence/reverted.md` に 1 件 1 節（`## CH28` …）で、`- 戻し方:`・`- 戻した版: <コマンドか CI の run の URL> rc=<n>`・`- 今の版: <コマンドか CI の run の URL> rc=0`・`- 落ちた段:` の 4 行を書く。`tools/runtime-tests/check-reverted.sh` が 7 節と各 4 行・rc の値を確かめる。
個々の「戻した版で落ちる」は Scenario にせず、この証跡の中身にする（一度だけ示すもので、archive の後に毎回の試験を持たないため。review/spec.md R12）。
Windows の runner で組む必要がある CH35・CH37 は、今の木と戻した木をそれぞれ一時の枝 `runtime-check/<名前>` に push して `runtime-nightly.yml` の `crash-restart` を走らせ（`push` の起動。issue は開かない）、run の URL を証跡にして、枝を消す。
選ばなかった側: 本人の PC の Windows で戻した版の exe だけを組んで差し替える（手元の Windows に Rust の組み立ての道具を置く要がある）。
まっさらな Windows の 3 件（CH28・CH29・CH44）の戻した版は、新しく入れる経路だけで示す（`sandbox-install.sh --path fresh`）。3 件とも新しく入れる経路で出た型で、前の版から更新する経路を足しても示すものが増えない。

### D13（仮）. xfail の印【Q10】

`tools/runtime-tests/xfail.txt` に `<試験の名前><TAB>#<issue の番号>` を 1 行ずつ。各スクリプトの最後で共通の部品（`tools/runtime-tests/xfail.sh`）が結果を読み替える。表が空なら何もしない。
印を当てるのは本物の試験の実行だけで、`--self-test` の rc には当てない（印のある試験の自己試験が「印が残っている」で落ちないように。2026-12-20 に Q14 で `volume-android` に印が付くことになって見つかった。review/spec.md R35）。`volume-android.sh` は、印を当てる前に、当てる前の rc を `試験の rc=<n>` の 1 行で出す（印の付いた試験で CH33 の証跡を取るため。D17）。ほかの試験には、印を付けたまま証跡を取る必要が出たときに足す。
- 反転条件: 印のまま 90 日を超えた行が出たら、本人に返す（人が見て決める。仕組みは作らない）

揺れる印（3 つ目の欄 `flaky`。2026-12-20 追記）: `volume-android` の起動が応えない不具合は、同じ 20,000 件・同じコードで 2 回落ち 1 回通った。ふつうの印のままだと、通った回に「印が残っている」で落ち、試験の結果が運で決まる。
揺れる印は、落ちれば「既知の失敗」、通れば「再現しなかった（#<番号> は開いたまま）」を出し、どちらも rc=0 にする。通ったことを直った根拠にしない（本人 2026-12-20: 試験の通過と不具合の解消を分ける）。
印を外すのは、不具合を直す change だけ（直しの原因を示し、その change の中で印を外す）。印と issue が残るので、不具合は追跡から落ちない。一覧（`xfail.sh list`）に種類の列を出し、揺れる印も job summary に毎回出る。
選ばなかった側: 試験を何回か回して多数決にする（1 回の夜間の試験の時間が倍になり、それでも運は残る）。印を外して試験を通常に戻す（不具合を追う印が消える）。

### D14. 試験の置き場の名前

スクリプトは `tools/runtime-tests/` にまとめる（`lane.json` の予定のとおり）。`tools/workbox.json` の host_only に `tools/runtime-tests/(sandbox-install|volume-android|evidence-run)\.sh` を足す（Windows Sandbox とエミュレータは作業箱の中で起きず、作業箱の `gh` には資格情報が無い。`evidence-run.sh` は `gh` で CI の run と成果物を引く証跡の取り方）。
携帯の量の計測試験は、`UsageVolumeInstrumentedTest` と同じく `ci.yml` と `tools/android-emulator.sh` の `notClass` に足して毎回の実行から外し、`volume-android.sh` が `am instrument -e ashiatoVolumeRows …` で直に呼ぶ。
`docs/testing.md` の層の表に「本番相当の実行時試験」の行を足し、走らせ方と置き場（Sandbox・夜間）を書く。

### D15（仮）. 前の版から更新する経路の前の版と、更新の仕方【Q13】

前の版は、番号の下書き（`build-<番号>`。`gh release list`）のうち、組んだ commit が今の版の commit と違い、その祖先にあるもので、番号が最も大きいもの。
番号は 3 つの数字を数として比べる（`0.10.0` は `0.9.0` より大きい）。祖先でない番号は選ばない —— 前の版の DB に今の版の知らない移行が入っていると、今の版の不具合でないのに更新が断られる（`update-apply-install.sh` の「DB に新しい版の知らない版があると、戻さずに前の版のまま起きる」。2026-12-19 に、最新の `build-0.10.0` がこのブランチの祖先でないことを確かめた。review/spec.md R26）。
今の版の commit は、`sandbox-install.sh <commit>` ならその commit、`--zips` なら `--commit <sha>` で渡す（確認バッチは PR の head、手で呼ぶときは手元の `HEAD`）。分からなければ、この経路は「走らなかった」にする。
前の版のサーバと PC の収集アプリの Windows の zip は `gh release download` で取る（作業箱の外。`gh` の資格情報が要る）。`--prev-zips <置き場>` で直に渡すこともできる。
更新の仕方は、前の版を入れた Sandbox の中で今の版の `ashiato-setup.exe` を走らせる（CI の `update-apply-install.sh` が通す、新しい版のインストーラで更新する経路と同じ）。PC の収集アプリは止めてから今の版の zip に入れ替えて起こす。
今の版の zip は PR の CI か手元で組むので、版は出所の版（番号を持たない `0.0.1`）で、前の版の番号より小さい。インストーラは系統が同じで版が違えば更新に入り、版の大小は見ない（`crates/installer/src/update_plan.rs` の `version_action`）ので、この組み合わせでも更新に入る見込み（確かめていない。下流の 4.3 の実地で分かる）。
更新する前の記録は、前の版の収集アプリを止めて送りかけの分が DB に入り終わってから（行数が 2 回続けて変わらない）、更新する直前に DB の記録の行の識別子を Sandbox の中の一時のファイルに控え、更新の後に控えた識別子が全部あること（「更新する前の記録が残る」）と、控えに無い行が 1 件以上あること（「更新の後の記録が入る」）を別の段として見る。全体の行数だけで比べると、欠けた分を新しい行が埋めたときに通ってしまう（review/spec.md R25）。
前の版の配布物を取れない・前の版そのものがまっさらな Windows に入らないときは、この経路を「走らなかった」（rc=2）にする。前の版が入らないのは今の版の不具合ではないので「落ちた」にしないが、受け皿には「走らなかった」として届く。
結果の行は経路ごとに必ず 1 行（`fresh: 通った`・`upgrade: 落ちた（<段の名前>）`・`upgrade: 走らなかった（<理由>）` の形）。確認バッチの準備（D6）はこの行を読んで PR ごとに 1 行に並べる。
選ばなかった側: (a) 本人の PC と同じ版を前の版にする（本人の PC の本番を読むことになる。Q11）、(b) 正式版のラベル（`official`）の公開リリースを前の版にする（いまは公開リリースが 1 つも無い。2026-12-19 に `gh release list` で確かめた）、
(c) 本人の PC と同じく、更新の窓（更新係が配布元から取ってくる）で更新する（網を切った Sandbox では配布元に届かない。取ってきた後はインストーラで更新するので、更新の中身は同じ。更新の窓そのものは CI の `install-windows` と CH21 の試用が持つ）。
- 反転条件: 正式版のラベルの付いた公開リリースが出たら（ST63・ST64 の後）、前の版をそのリリースに替える（利用者の機器が更新してくる元がそれになるため）
- 反転条件: 前の版がまっさらな Windows に入らずに「走らなかった」が 2 回続くなら、前の版をその前の番号へさかのぼるかを本人に返す（人が見て決める。仕組みは作らない）
- 反転条件: 出所の版（`0.0.1`）の zip ではインストーラが更新に入らないと分かったら、試験の中で今の版に前の版より後の番号を付けて組む形（`ASHIATO_BUILD_VERSION`）に替える

### D16. 携帯の本物の量は、利用者と同じ起動（`MainActivity`）で通す【Q14】

携帯の本物の量の計測試験（`Ch46VolumeInstrumentedTest`）は、未送信と古い控えを置いた後、`MainActivity` を開いて収集アプリを起こす（既にある `launchMainSkippingSetup()` と同じ開き方）。
送信のサービス（`LocationService`）を試験から直に起こす形にはしない。2026-12-20 に、20,000 件の未送信を置いて `MainActivity` を開くと `Input dispatching timed out` で計測試験が落ちることが 2 回続いた。
本人の答えは、これを製品の不具合として扱う。直しはこの change に入れない（依頼の範囲外。Non-Goals の「見つかった不具合の直し」）。Q10 の答えのとおり、受け皿に issue を開き（`report.sh volume-android failed …`）、その番号で `xfail.txt` に `volume-android` の印を付けて入れる。
起動が応えない不具合はときどきしか起きない（2026-12-20 に 3 回中 2 回）ので、印は揺れる印（D13）にする。試験が通っても印と issue は残り、印を外すのは不具合を直す change だけ。
選ばなかった側: 送信のサービスを直に起こして、送った件数と捨てた件数だけを見る（通常の起動で大量の未送信を送れない不具合を、この試験の結果から失う）。

### D17（仮）. CH33 の戻した版の証跡は、今の版で起動が通る件数で取る【Q14 に伴う】

D2 の CH33 の証跡（戻した版で落ち、今の版で通る）は、D16 のとおり `MainActivity` を開く同じ試験で取る。ただし今の版は本物の量（`volumes.env` の `PHONE_UNSENT_ROWS`）で起動が応えずに落ちるので、
その量では「今の版で通る」を示せない。証跡に限り、今の版で `MainActivity` 経由の起動が通る件数（`volume-android.sh --rows <件数>` で渡す）で、戻した版と今の版の両方を走らせる。件数は `evidence/reverted.md` の CH33 の節の `- 戻し方:` に書く。`volume-android` には D16 の xfail の印が付くので、証跡の rc は `volume-android.sh` が印を当てる前に出す `試験の rc=<n>` の行から写す。
CH33 の型（期限を過ぎた未送信を捨てる）は控えの年齢で起きて件数に依らないので、件数を減らしても戻した版で落ちる見込み（確かめていない。10.2 の実地で分かる）。本物の量の試験そのもの（夜間・`PHONE_UNSENT_ROWS`）は件数を減らさず、xfail の印のまま走る。
選ばなかった側: (a) CH33 の証跡を、製品の直しが入るまで取らずに残す（完了の判定 1 が閉じない）、(b) 送信のサービスを直に起こして証跡を取る（D16 で選ばなかった起こし方を、証跡にだけ持ち込むことになる）。
- 反転条件: 今の版で `MainActivity` 経由の起動が通る件数が無い（数百件でも応えない）か、減らした件数では戻した版でも落ちないと分かったら、A の問いとして本人に返す
- 反転条件: 製品の直しが入って本物の量で通るようになったら、CH33 の証跡を本物の量で取り直す

## 答えに依る部分

| Q | 推奨（いまの書き方） | 違う答えなら差し替えるもの |
|---|---|---|
| Q11 | 本番の入った PC では断る（D4） | B なら D4 を開発版の置き場で直に走らせる形にし、spec の「断る」Requirement を置き場の指定の Requirement に替える |
| Q4 | 統計は手元、repo は丸めた量と日付（D7） | B なら `volumes.env` の隣に統計の表を置き、spec の「repo に書く量は…」の Scenario を替える |
| Q5 | 写しを使い捨ての DB に戻し、レビューの後に AI がスクリプトを走らせる（D7） | B なら戻しを外して本番の DB に読み取りでつなぐ。C なら Task 1 を本人にスクリプトを渡す形にし、AI は出力の JSON だけを受ける |
| Q1 | CH33 を本物の量（携帯）に当てる（D2） | B なら携帯の量の Requirement を外し、`evidence/reverted.md` の CH33 の節を「当たらない」と理由にする |
| Q2 | 確認バッチの準備で、配る物を変えた PR があるときだけ（D6） | B なら本人の PC の毎晩の予定（Windows のタスク）にし、C なら確認バッチの準備から外して手で呼ぶ口だけにする |
| Q3 | CH21 の部品を使い、下流が CH21 を取り込めるまで待つ（D5・D3） | B なら `sandbox-probe.sh` を土台に別に作り、requires から CH21 を外す |
| Q6 | 最大の途切れの溜まりの 2 倍（D8） | B なら 1 日の最大 × 30 日、C なら 1 倍に `volumes.env` の式を替える |
| Q7 | 控えを古くして置く（D9） | B なら製品のコードに試験の組み立てだけの差し込みを足す（spec の「製品のコードを変えない」を外す）。C なら 6 時間の場面を夜間の長い job にし、90 日の場面を外す |
| Q12 | 3 つの場面（D10） | B なら (1) の 25 秒だけにし、サーバの場面と知らせの場面を外す |
| Q13 | **答え B**: 前の版を入れてから今の版に更新する経路も通す（D15）。spec の「まっさらな Windows に…」の Requirement と 4 つの Scenario・確認バッチの Requirement・受け皿の Requirement の「走らなかった」の列、D5・D6・D12、tasks 4.2・4.3・5.1・10.2・13.3（2026-12-20 に 14.3 へ番号を移した）に写した | — |
| Q14 | **答え**: `MainActivity` の起動が応えないのを製品の不具合として扱う（D16）。spec の携帯の量の Requirement と 2 つの Scenario、tasks 7.1・7.2、完了の判定 3 に写した。D17（仮。CH33 の証跡の件数、tasks 10.2・完了の判定 1）は Q14 に伴う AI の判断で、本人の答えではない | — |
| Q15 | **答え**: 戻すときに権限の設定を戻さない（`--no-acl`）。レビューの後に同じ写しで数え直す（D7）。spec の統計の Requirement と Scenario、tasks Task 12・Task 13、完了の判定 3 に写した | — |
| Q8 | 一度だけ示して証跡、作り出した型は自己試験（D12） | B なら戻す差分を repo に置き、夜間の workflow に戻した版の job を足す |
| Q9 | 走らなかったことも受け皿に置く（D11） | B なら rc=2 を job summary だけに出し、issue を開かない |
| Q10 | xfail の印（D13） | B なら印の表を外し、見つけた試験はブランチに残す |

## Risks / Trade-offs

- [Sandbox の窓が本人の画面に出る] → 確認バッチの準備の間で、配る物を変えた PR があるときだけ（D6）。窓は試験の数分だけで、終われば Sandbox ごと畳む
- [網を切った Sandbox で中のサーバに届かない] → 下流の最初に確かめ、届かなければ D5 の反転条件
- [夜間の試験が CI の時間を食う] → job の上限は 60 分（Windows の crash-restart だけ 90 分）。Windows の job は 1 本
- [統計のスクリプトの誤りで記録の中身が出る] → 出力を数と日付の JSON に限り、エラーの文を捨てる（D7）。偽の記録で漏れないことを Scenario で固定する
- [戻した commit が今の main に当たらない] → 型を作り出す側に替えて証跡に書く（D2）
- [CH21・CH44 の下流が遅れる] → この change の下流の着手が遅れる（D3）。上流は待たない

## Migration Plan

製品と配る物は変わらないので移行は無い。夜間の workflow は merge の後の最初の夜から走る。戻すときは workflow と `tools/runtime-tests/` を消し、`verify-prep.sh`・`workbox.json`・`install-check.sh`・`soak-install.sh` の数行を戻す。
