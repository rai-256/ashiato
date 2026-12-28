# テストの書き方 —— 1 枚にまとめたもの

2026-09-14。テスト監査（`docs/briefs/test-audit.html`）で「規範が skill・agent・design.md・tasks の規律節・
testdb.rs の docstring に散っている」と出たので、ここに寄せる。**判断の出所は各所の D 番号と実測**で、
ここは目次と要点。矛盾したら D 番号の側が正しい（そのときはここを直す）。

## 1. どこに何を置くか

| 実行体 | 単体 | 本物を使う結合 | 実行時（OS を触る） | 縦串・検査 |
|---|---|---|---|---|
| server（Rust） | `ingest.rs` / `heartbeat.rs` の `#[cfg(test)]` | 同じ `src/` の `*_tests.rs` と `coverage/tests/`（**本物の PostgreSQL**。`testdb.rs`。★ 2026-10-11: ファイルの列挙をやめた。Story ごとに増えて古くなる —— 2026-10-11 の整合の確認） | — | `tools/smoke.sh`（curl で外から）/ `tools/check-*.sh` |
| collector-windows（Rust） | 各モジュールの `#[cfg(test)]`（ubuntu で走る。~~86 本~~ ★ 2026-10-11: 本数は書かない。2026-10-11 の整合の確認で数えたら 133 本だった） | — | `tests/runtime_windows.rs`（**Windows の上でだけ**。テストが自分で窓を作る） | — |
| collector-android（Kotlin） | `src/test`（JUnit4 + Robolectric） | — | `src/androidTest`（エミュレータでも実機でも同じ） | — |
| 組み立ての印（server・collector-windows・collector-android の `<版番号>+<commit>[.dirty][.debug]`。ST49 の design D5・D6） | 印を組む関数は `crates/build-stamp` の `#[cfg(test)]` | — | — | `tools/check-build-stamp.sh tool\|server\|windows\|android`。節ごとに repo を使い捨ての場所へ clone し、本物の組み立て（cargo / gradle）を走らせて成果物に埋め込まれた印を読む。commit を進めた後・add していない変更の後の差分の組み立てで印が作り直されること（`.dirty`・release の `.debug` なし）と、C-01 では環境変数 `ASHIATO_BUILD_COMMIT` が git の HEAD より先に使われることを担保する（これを見るのはこの台本だけ）。CI の `build-stamp` job が 4 節を走らせる。節ごとに使い捨ての target で組み立てて重い（server・windows は数分）ので、`changes` の `stamp`（`crates/build-stamp/`・2 つの `build.rs`・`app/build.gradle.kts`・この台本・`Cargo.*`・`.github/` が変わったとき）だけで走る。各節は、ほかの部品の木だけの変更で `.dirty` にならず、部品の道の別の場所（S-01 の `migrations/`・`crates/build-stamp`）の変更で `.dirty` になることも見る |
| web（React） | `src/__tests__`（vitest + jsdom） | — | **`web/e2e`（playwright + 本物の Chromium）**。実寸・スクロール・フォーカスはここ | `tools/stack.sh up`（DB → サーバ → 偽データ → 画面。確認バッチの `run.sh` と**同じもの**） |
| 本番相当の実行時試験（CH46。§5.5） | 各台本の `--self-test`（`tools/runtime-tests/self-test-all.sh`） | `volume-pc.sh`（Linux の本物の DB とサーバ。**夜間**） | まっさらな Windows は **Windows Sandbox**、携帯の量はエミュレータ、異常終了と再起動は Windows の runner（**夜間**） | — |

**CI は何が変わったかで出し分ける**（2026-09-19）。`changes` job が差分を見て、
`code`（`docs/` `openspec/` `*.md` 以外）/ `android` / `windows` の 3 つの旗を立てる。
飛ばした job は `skipped` になり、run 全体は success のままなので `merge_gate.sh` はそのまま通る。
**base が引けないときは全部走らせる**（黙って飛ばさない）。

> 実測 2026-09-19: Actions の 2,000 分/月を使い切った。**1 PR = 約 52 分**
> （課金は Linux 1x / **Windows 2x** / macOS 10x）。内訳は android-instrumented 22 /
> collector-windows-runtime 12 / e2e 4.5 / rust 4 / android 4 / smoke 3 / web・collector-windows 2 / chain 0.2。
> ST06 の PR #65 は `docs/` と `openspec/` だけでコードを 1 行も触っていないのに **9 job 全部が走った**。
> 上流の PR は毎回これになる。**docs だけの PR は 52 分 → 0.5 分。**

**CI が走らせる job**（正本は `.github/workflows/ci.yml`）:

| job | 走るとき | 中身 |
|---|---|---|
| `rust` | `code` か `satellite`（衛星向けの契約の置き場・README・CONTRIBUTING・その検査と出し分けの台本。ST42） | DB を立てて役割を整える（`ci-db-env.sh` → `docker compose up` → `db-roles.sh`）→ fmt / clippy / test → 検査（test-db-growth の self-test・lint・本体 / migrations / contract-version の self-test と本体（ST50） / satellite-contract の self-test と本体（ST42。比べる相手は `changes` の job と同じ） / boundaries / openapi / offsite ×2 / exposure / private の self-test / no-time-server ×2 / ports の self-test / check-verify-env-reset の self-test と本体 / satellite-boundary ×2 / CH05 の 4 本: check-test-db-killed の self-test・docker-tidy の self-test と `--verify-env-check`・check-test-db-killed の本体 / CH11 の 3 本: `tools/check-vulns-wiring.sh` の self-test と本体・`tools/check-pg-minor.sh --self-test`） / ST30: `tools/backup-roundtrip.sh`（本物の PostgreSQL 17 でバックアップを組み直す。`--list` の全部が記録に印を持つことも見る） |
| `collector-windows` | `code` | windows 向けクロスの clippy |
| `collector-windows-runtime` | `windows` | windows-latest で `--lib` と実行時テスト（走った本数も確かめる） |
| `web` | `code` | `tools/check-licenses.sh` / tsc / lint / vitest / build |
| **`e2e`** | `code` | playwright + 本物の Chromium（`STACK_RESET=1`） |
| `android` | `android` | lint（detekt + ktlint。★ 2026-10-11: 既存の違反は `config/detekt-baseline.xml` に凍結し、新しい違反で落ちる）/ `tools/check-gradle-locks.sh --self-test` と本体 / assembleDebug / 単体 |
| `android-instrumented` | `android` | エミュレータ。3 つの組を別々の端末で同時に走らせる: `retention`（未送信を大量に置く `RetentionInstrumentedTest`）/ `reinstall`（入れ直しの予行）/ `rest`（ほかの全部。**足した計測テストは何もしなくてもここに入る**） |
| `android-tests-ran` | `android` | 3 つの組の結果を合わせ、runner が数えた全部の計測テストが走って通ったかを見る（`tools/android-tests-ran.py`。飛ばした試験も落とす）。1 本ごとの時間の上位 10 本を job の summary に出す（全部は成果物 `android-tests-*` の XML） |
| `build-stamp` | `stamp`（印の作り方を触ったとき。ST49） | `tools/check-build-stamp.sh tool` / `server` / `windows` / `android` |
| `package-windows` | 配布物の流れ（`package` の run） | Windows の 2 つの配布物（`package-windows-release` / `package-windows-test`）を組む。**前の組み立てを使い回す**（CH17）: 鍵は `tools/release/windows-build-key.sh` が、git の木から「組み立てが読まないパス」（試験の台本 3 つ・`docs/`・`openspec/`・`*.md`。台本の `EXCLUDE_PATHS`）を除いた木の行と、道具の版・走っている run の CI の定義から出す。**PR の run だけ**が前の組み立てを引き、鍵が**完全に一致**したときだけ使う（`restore-keys` は書かない）。引けたら組み立ての step を飛ばして同じ成果物の名前で上げ、引けなければ組んで同じ鍵で保存する。Rust の依存のビルド（`target` など）は、ビルドするときだけキャッシュから戻す。**使い回しを止めたいとき**: キャッシュの `windows-package-` の項目を `gh cache delete` で消す（`EXCLUDE_PATHS` を空にしても止まらない —— 同じ木の Re-run は鍵が完全に一致して引き、自己試験は除くパスが spec の 6 つちょうどでないと落ちる）。鍵の台本の自己試験（`--self-test`）と使い回しの形の検査（`--check-workflow`）は `chain` の job（Linux）で走る。**印の見方**: 使い回した run の `release-package` の Windows の 2 つの zip の印と `SOURCE.txt` は、前の commit（それを組んだ commit）を指す（design D3。手順は `docs/release.md` §11.1） |
| `install-windows` | 配布物の流れ | `package-windows` の成果物を受け取り、Windows でインストールと更新の Scenario を通す（使い回しの影響は受けない。成果物の名前が同じ）。毎日のバックアップに要る整えと、サービスのサーバが取る組、`backup-dir` の置き場の選び直し（diskpart で作る VHD の NTFS・exFAT のドライブ）は `tools/release/backup-install.sh`（ST30。出た印が `--list` と一致すること）。最後に置く段（配る形を外につながる状態で入れて 5 分置き、起こし直し・止まり・同じ誤りの続き・panic・更新係が配布元に確かめた記録・送り先を設定しない PC の収集アプリの問い合わせ 0 件を見る）を走らせる |
| `install-windows-update-apply` | 配布物の流れ | 更新の適用と戻しの試験（`tools/release/update-apply-install.sh`）だけを、`install-windows` と同時に別の runner で走らせる（時間の半分を占めるため。2026-12-27）。場面ごとに PC を空に戻すので前の段に頼らない（空に戻しても残る拠点外の鍵は、先に `backup-install.sh --leave-offsite-key` で置く）。段を足すときは、前の段の残りに頼る物と置く段の前に要る物を `install-windows` に置く |
| `install-windows-restore` | 配布物の流れ | 手で戻す手順（`docs/backup-restore.md`）を、`tools/release/restore-install.sh` が手順書から命令を取り出して最初から最後まで打つ。組を取る → 戻す → 起こす → 記録・原本・書庫の写しが組の時点と合う・権限の形・次の組が取れるまで。今の権限の形・合言葉が替わって `repair` が要る形・中身のフォルダを閉じた形（途中でやめて帰る所も）の 3 回（出た印が `--list` と一致すること）。手順書だけを変えた PR でも走る |
| `vulns` | `PR` かつ `deps` | `tools/check-vulns.sh --self-test` / `--base` / `allow-ghsas` / dependency-review（依存を変えた PR のみ） |
| `vulns-nightly.yml`（別の workflow） | 毎晩（UTC 15:30）と手動 | `tools/check-vulns.sh nightly` と `tools/check-pg-minor.sh --findings` が材料を書き、`issues` の job だけが `tools/check-vulns.sh file-issues` で issue（ラベル `脆弱性`）にする。`file-issues` が落ちた夜は同じ job の `tools/check-vulns.sh report-unfiled` が題 `脆弱性: 毎晩の知らせを issue にできなかった` の issue（ラベル無し）で知らせる。公開の流れ（`nightly.yml`）とは独立 |
| `smoke` | `code` | 縦串 + panic-log + immutable |
| `required` | **毎回**（`always()`） | ほかの全 job の結果をまとめる。落ちた・取り消された job があれば赤、飛ばした job は通す。**main のルールセットが必須にするのはこれ 1 つ**。job を足したら `needs` にも足す（`check-ci-required.sh` が `chain` で見る） |
| `chain` | **毎回**（出し分けの対象外） | `check-private.sh`・`check-secrets.sh`（gitleaks）・`check-log-private.sh` ×2・`check-tmp-hygiene.sh` ×2・`check-db-secret.sh` は**毎回**走る。token（`HARNESS2_TOKEN`）が無いときに飛ぶのは `check_chain.py` だけ |

> ★ 2026-10-11 訂正（2026-10-11 の整合の確認）。従来は 1 行で「`rust`（… + 検査 4 本）」「`chain`（token があるとき）」と
> 書いていた。rust の検査は 9 本に増えていて、chain は token が無くても毎回走り、私的データの検査（網の名前・ログ・
> DB の合言葉）を持っている。「token が無いから chain は飛ぶ」と読むと、これらの検査も飛ぶと読み違える。

## 1.5 一時フォルダ（CH03）

試験の一時フォルダは、**落ちても・panic しても消える書き方**だけを使う。手で作ると、落ちた試験の後に残って `/tmp` を埋める
（2026-10-23 に 16G の `/tmp` が満杯になり、並走する Story の検証が落ちた）。

- **Rust**: `tempfile::TempDir`（名前の頭を残すなら `tempfile::Builder::new().prefix("ashiato-…-").tempdir()`）を**束縛して試験の最後まで持つ**。
  手伝いは `PathBuf` でなく `TempDir`（かそれを持つ型）を返す。`tmp_dir("x").path().to_path_buf()` のように一時の値から取り出さない（その行で消える）。
- **Kotlin**（`app/src/test`）: `@get:Rule val tmp = TemporaryFolder()` と `tmp.newFolder()`。共通の手伝いはフォルダを引数で受け取る。
  property の初期化では `tmp.newFolder()` を呼ばない（`by lazy` か `@Before`。規則の `before()` より前は `IllegalStateException`）。
- **検査**: `tools/check-tmp-hygiene.sh`（`--self-test` つき。CI の `chain` と commit 前）が `temp_dir()`・`"/tmp`・`.keep()`・`.into_path()`・`.persist(`（Rust）と
  `createTempDirectory`・`createTempFile`・`createTempDir`・`java.io.tmpdir`・`"/tmp`・規則の無い `TemporaryFolder(`（Kotlin）を落とす。
  製品のコードも対象。携帯の `main` / `androidTest` と bash は対象外。
- **印**: 手で要る箇所（一時フォルダを読むだけ、など）は同じ行か 1 行上に `// tmp-ok: <理由>`。理由の無い印と 2 行以上離れた印は数えない。
- **残りを測る**: `tools/tmp-leak-check.sh rust [cargo test の引数…]`（無ければ `--workspace`）/ `tools/tmp-leak-check.sh android [gradle の引数…]`
  （`:app:testDebugUnitTest --rerun` に足す）/ `tools/tmp-leak-check.sh --self-test`。一時フォルダを `/tmp` の下の専用の空のフォルダ
  （`/tmp/ashiato-tmp-leak-<rust|android>-<日時>-<乱数>`。`mktemp -d` で新しく作る）へ向けて試験を走らせ、終わった後に残ったものがあれば名前を挙げて落ちる。
  走った試験が 0 本（android は飛ばした分を引く）でも落ちる。通れば根を消し、落ちた回・残りがあった回は `target/tmp-leak/<rust|android>-…` へ移して残す（種類ごとに新しい方から 5 個。中断した回も）
  （`/tmp` を名前の頭で消す台本は書かない）。

## 2. テストは spec の Scenario から生まれる

```
specs/**/spec.md の #### Scenario:   → test に // Scenario: <名前> の印（一字一句。空白は無視）
                                    → scripts/check_scenarios.py が突合。印の無い Scenario は FAIL
                                    → 実機でしか確かめられないものは tasks.md「人間の確認待ち」に - Scenario: <名前>
```

- 1 つのテストに印を複数置いてよい。1 つの Scenario に印が複数あってもよい
- **印の先のテストが Scenario の主張の階層を本当に観測しているか**を、code-verify の手 3 が 1 件ずつ見る。
  spec が「バイト列」なら `->>` で取り出した文字列を見てはいけない（実測 ST01。`raw` が jsonb で全緑）
- 「人間の確認待ち」に置けるのは**機械が再現できない物理**だけで、**理由を次の行に引用で名付ける**。
  名付けられないものは `check_scenarios.py` が落とす（2026-09-18。`review_triage.py` の `loss` と同じ型）

  ```markdown
  - Scenario: 実際に歩くと滞在が区切られる
    > 物理: gps —— 実際に移動しないと区間が生まれない
  ```

  使える名前は `lock`（ロック / スリープ）/ `battery` / `gps`（本物の GPS・実際の移動）/
  `time`（時間そのもの）/ `realdata`（本人の実データ）/ `device`（実機の物理・別 OS の実環境）。
  実機の OS を触る部分は実行時テスト（§5）、**画面は e2e（§4.5）**で確かめる

## 3. 本人の決定はテストが固定する

deep.md の「本人の答え」にある数値・列挙・する/しないは、**その値を書き換えたときに落ちるテスト**を持つ。
実測で毎 Story 同じ穴が開いた（ST01 R1: 60 秒・5 分を差し替えても全緑 / ST02 R3〜R7 / ST07 R7・R8・R19）。

- 値は `pub const` にし、テストはその定数を**名指しで**固定する（`assert_eq!(MIN_DWELL_SEC, 5, "深掘り Q6 の値が変わっている")`）
- **検査は定数と定数を突き合わせない**（ST02 design D27）。片側は固定の予算・期待値、もう片側は実際に入っている値
- 実行時テストで閾値を短くするときは `with_thresholds` のような注入口を使い、既定値の固定は単体に残す（ST07 §12）
- code-verify の手 4 が「値を変えても全部通る」を探す。見つかったら**テストを足す側**で閉じる

## 4. 本物を使う。飛ばさない

- DB を要するテストは**本物の PostgreSQL**を叩く（ST02 design D14）。振る舞いが DB の側にある（トリガ・一意索引・`AT TIME ZONE`）ので、
  模擬すると「3 手の迂回」の型の穴が残る。接続できなければ**落ちる**（飛ばすと DB の無い環境で全部緑になる）
- テストどうしの隔離は `logical_source` の接頭辞で取る（`testdb::source`）。表を作り直さない
- **`cargo test` と `tools/smoke.sh` を並列に走らせない。** smoke は先頭で `docker compose down -v` する
- **Story は共有の台本の本体に書き足さない**（2026-10-15）。並走する Story がみな同じ末尾を取り合い、open の 4 本がどの 2 本を合わせても
  衝突して確認バッチに 1 本ずつしか入らなかった。書き足す先は Story ごとの新しいファイル（名前は作成時刻 `YYYYMMDDHHMM_st<NN>-<slug>`）:

  | 足すもの | 置き場 | 読み方 |
  |---|---|---|
  | 移行の順 | `migrations/ORDER` の末尾に 1 行 | `crates/server/build.rs` が `MIGRATIONS` に組む（`merge=union`。ORDER に無い版はビルドが落ちる） |
  | 縦串の節 | `tools/smoke.d/*.sh` | `tools/smoke.sh` の末尾が名前の順に `.` で読む |
  | 書き換え禁止の節 | `tools/check-immutable.d/*.sh` | `tools/check-immutable.sh` の末尾が同じく |
  | 偽データの節 | `tools/seed.d/*.sh` | `tools/seed.sh` の末尾が同じく（MODE=normal のときだけ届く） |
  | 録画のシナリオ・waive | `tools/recording/scenarios.d/*.json` | ハーネスの `record_summarize.py` が `recording.json` の後ろへ足す |

  `feat/st*` の PR が台本の本体の末尾（最後の節の後ろ）に書き足すか、`recording.json` にシナリオ・waive を、`tools/recording/README.md` の表に行を足すか、
  `migrations/ORDER` の途中を変えると、CI の `tools/check-shared-appends.sh` が落とす。本体の途中の既存の節の中身を直すのは通す（本体の途中に新しい節の見出しを足しても落とす。見出しとみなすのは ST 番号を持つ 3 つの型 —— `# ====…ST<NN>` / `# ---…ST<NN>`・`echo "== ST<NN>:`・`echo "== 41. …（ST<NN>…）"` —— だけで、型の外の書き方は落ちないが、足してよいわけではない。既存の節の中に `# --- ST<NN>:` の小見出しで自分の検査を足すのも新しい節として落とす。読む口のかたまりをそのまま動かすだけは通す）
- **画面（jsdom）は実寸を測れない。が、機械が測れないのではない**（2026-09-18）。
  「指定と勘定」は jsdom（`web/src/__tests__`）で固定し、**実寸・スクロール量・フォーカスの位置・
  横溢れは `web/e2e` の本物のブラウザ**が測る。「画面が見えるか」を人間へ回さない ——
  「人間の確認待ち」に置けるのは機械が再現できない物理だけで、`check_scenarios.py` が
  `> 物理: <lock|battery|gps|time|realdata|device>` と名付けられないものを落とす。
  実測: 確認バッチ 2 回ぶん 15 問のうち 6 問が画面の Scenario だった
  （「キーボードで移るとフォーカスの位置が見える」「1 年ぶんが一目で読める」）
- Fake は判断の無い境界（送信・置き場）にだけ置く。DB・サーバ・OS は本物

## 4.4 試験の database は回ごとに作られる（CH04）

- 試験は `ashiato` database に書かない。過程ごとに回の id（`ashiato_run_<乱数>`）を決め、`testdb::pool()` の初回が
  移行と権限を当てたテンプレートと、その写し（試験が繋ぐ database）を作る。**回の database は次の回の始まりに片付く**
  （走っている回の印は助言ロック。殺された過程の回は、ロックが外れているので次の回が消す）。手で消さない
- 書き出しの試験のように他の試験と行を共有できないものは `testdb::isolated()`（回のテンプレートの写し）、
  空の database が要るものは `testdb::scratch()` を使う。どちらも試験が panic しても消える
- **`CREATE DATABASE` は `testdb.rs` の中だけに書く。** 書くと `tools/check-test-db-growth.sh --lint` が落とす
  （理由があるときは同じ行か 1 行上に `db-ok: <理由>`）。`ashiato` database を消す・空にする台本は書かない
- 試験の接続には問い合わせ 1 本の時間の上限がある（既定 60 秒）。変えるには環境変数 `ASHIATO_TEST_STATEMENT_TIMEOUT`
  （PostgreSQL の時間の書き方。`0` は上限なし）
- 台本:
  - `tools/check-test-db-growth.sh [cargo test の引数…]` —— 試験を 2 回続けて走らせ、database が積もらないことを見る。`--lint` で書き方を、`--self-test` で検査自体を確かめる
  - `tools/export-scaling.sh` —— 書き出しの量の試験が消した滞在の数を読み、N と M を一緒に倍にして時間を測る（残すだけ。判定は件数の比）

## 4.4.1 打ち切った run の後の検査と、消えた作業ツリーの片付け（CH05）

- `tools/check-test-db-killed.sh` —— 試験の run を途中（体積の行を入れる途中・確定した後）で殺し、次の回の後に殺した回の database が残らず、`ashiato` が増えていないことを見る。`--self-test` で検査自体を確かめる（DB は要らない）
- **同じ worktree で、別の `cargo test`・検証の準備（`tools/verify-env.sh`）と並べて走らせない。** 検査は回の database の一覧と統計を読むので、並べると他方の回を「残り」と数える
- 検証の準備が DB を作り直す（`--plan` が `reset`）ときは、先に `tools/docker-tidy.sh` が、作業ツリーが消えたことを機械で確かめられるコンテナとネットワークだけを外す。`--dry-run` で挙げるだけ、`--self-test` と `--verify-env-check` で確かめる（この 2 つは docker の daemon と `postgres:17-alpine` を要する。偽の docker のほかに本物の docker で探りのコンテナを 1 つ起こす）
- **volume は消さない**（`docker volume rm`・`volume prune`・`system prune` は書かない）
- CI の `rust` job は、この 4 行を `check-verify-env-reset.sh` の後ろで走らせる（`check-test-db-killed.sh --self-test` → `docker-tidy.sh --self-test` → `docker-tidy.sh --verify-env-check` → `check-test-db-killed.sh`）

## 4.5 画面の e2e（`web/e2e`）

- **起動は `tools/stack.sh up`。確認バッチの `run.sh` が呼ぶのと同じもの。** 分けると
  「e2e は緑なのに人間が見る画面は違う」が起きる
- 走らせ方: `cd web && npm run test:e2e`（`TMPDIR` と、`.env` の読み込み（`set -a; . ./.env; set +a`）が要る。無ければ始まらない。手元で `run.sh` を立てたままでも `reuseExistingServer` で走る）。
  別の番号で立てるなら `BIND=127.0.0.1:18799 WEB_PORT=5199 npm run test:e2e`
- **CI は `STACK_RESET=1`** で DB を作り直してから始める。**seed が落ちたらそこで止まる** ——
  溜まった DB でごまかすと、何が入っているか分からない画面をテストすることになる
- **アサートするのは数値と経路**（`boundingBox` / `scrollWidth` / `document.activeElement` / 可視 / URL 遷移）。
  **視覚回帰（`toHaveScreenshot`）は使わない** —— 差分の是非を毎回人間が判断することになり、
  機械に移したはずの判断が人間へ戻る。失敗時の trace とスクショは残すが、比較には使わない
- **器は製造準備が作り、テストは Story ごとの change が足す。** 画面を持つ Story は
  `tasks.md` に e2e の task を置く（`web/e2e/*.spec.ts` に `// Scenario: <名前>` の印）
- 並列にしない（`workers: 1`）。1 つの DB を共有するので、並列にすると偽データが互いを踏む

## 4.6 バックアップの組み直し（`tools/backup-roundtrip.sh`。ST30 / design D29）

- 手元と Linux の CI に `pg_basebackup` は無いので、使い捨ての `postgres:17` のコンテナを Scenario ごとに空いた番号で起こす（共有の DB には触らない）。道具は `tools/pg_backup-docker.sh` がコンテナの中のものを呼ぶ
- サーバの試験の組み立てを自分で組み、`backup run` で組を取って、`docs/backup-restore.md` の手順（`backup-restore-files.sh` と `pg_combinebackup`）で組み直して比べる
- 走らせ方: `scripts/quiet-run roundtrip -- tools/backup-roundtrip.sh`。`--list` で Scenario の名前、`--only <名前>` で 1 つだけ。要るもの: docker・cargo・curl・jq・python3・zip

## 4.7 使ってみる席の差し込み口（`tools/tsukau/`。CH21）

確認バッチの前に、その回で足した機能を AI の席（`/tsukau`）が利用者として使ってみる。席の本体は harness2 で、ここは差し込み口だけを持つ。

- **何を立てるか**: 画面は開発のスタック、PC は収集アプリ、携帯は収集アプリの APK。席が触るのは立てたものだけ
  - PC: 私設網と手元の網を塞ぎ、外には（GitHub だけ）つないだ Sandbox。塞いで確かめてから入れる。確かめられなければ `UNAVAILABLE=` で席を起こさない（手で緩めない）
  - 携帯: 網を切った専用の AVD `ashiato-tsukau-api35` のエミュレータ。網の無い箱の中で起こし、自分の serial だけを操作する。実機とほかのエミュレータには入れない・止めない
- **既定では確認バッチから席を呼ばない**: 手元のスイッチが入っているときだけ、確認バッチの準備が席を呼ぶ（design D41（仮））。切のあいだ、手順書には「使ってみる席: 回さなかった（確認バッチから席を呼ぶスイッチが切ってある）」の 1 段落だけが足される
  - 入れ方: `mkdir -p ~/.local/state/ashiato2/tsukau && touch ~/.local/state/ashiato2/tsukau/verify-batch.on`（通常のファイルなら入。symlink は切として扱う。`~/.local` や `~/.local/state` など置き場の途中のフォルダが symlink のときも、dotfiles の管理による正当なものでも切になる —— 置き場は実体のフォルダで作る。中身は読まない）
  - 切り方: `rm ~/.local/state/ashiato2/tsukau/verify-batch.on`
  - スイッチは準備を走らせる利用者のホームで見る。確認バッチの木の中のファイルは読まない。PC ごとの設定なので、別の PC で確認バッチを作るときは入れ直す
  - 入れた後は、確認バッチから席がホストで動く（IMP-05 の残るリスク: 席がホストで `.env` や確認バッチの DB を読み、モデルへの入力にしうる）。入れるかは本人が決める
  - 確認バッチに入れた PR のコード（ビルド・依存の導入・`tools/verify-prep.sh` 自体の書き換え）が準備の中でホームにスイッチを作れば、切っていても席が回りうる（IMP-05 の残るリスクとして受け入れた。settle の Q-S3）
- **呼ばれ方**: スイッチが入っているときだけ、確認バッチの準備（`tools/verify-prep.sh`）が `tools/tsukau/verify-batch.sh` を呼ぶ。落ちても準備は止まらず、決まった段落になる。
  目録は `dist/verify-<tag>/tsukau.json`（git が無視する）。候補の本文と根拠は目録が指す手元の結果で確認し、人間が直す・本人に聞く・違和感の issue にする。公開の文書・issue・commit には候補の本文と根拠を書かない
- **手で呼ぶとき**: `tools/tsukau/build-pc.sh` で PC の収集アプリを組んでから `/tsukau`。差し込み口は `tools/tsukau/tsukau.json`
- **確認バッチから呼ぶ席の `PATH` に `adb` を置かない**（design D32）: その席は `adb` を名前で呼べず、携帯は `tools/tsukau/phone.sh` だけで触る。手で呼ぶ `/tsukau` の席は CH21 では `adb` を隠さないが、端末を操作する必要があるときも、その回の端末を名指す `tools/tsukau/phone.sh` だけを使う。差し込み口と `phone.sh` は `$ANDROID_HOME` の下から道具を見つける
- **結果の置き場**: `~/.local/state/ashiato2/tsukau`（repo の外）。席の `RESULT.md`・候補・ログはここにだけ置く
- **公開に出るもの**: 止まり方・件数・番号つきの題だけ。題は必ず `tools/tsukau/public-title.sh` を通す。候補の本文・根拠・実行のフォルダのパスは公開の文書・issue・commit に書かない
- **自己試験**: `tools/tsukau/{public-title,verify-batch,env-hook}.sh --self-test` を CI の `rust` の job が走らせる（偽の命令だけ。本物の Sandbox・エミュレータ・claude は使わない）

## 5. 実行時テスト（OS を触る部分）

**Windows**（`crates/collector-windows/tests/runtime_windows.rs`、ST07 design D25）

- テストが自分で窓を作る（WinForms の相手役 `tests/support/helper_window.ps1`、Edge）→ 本物の `WindowsSource` に読ませる → `Engine` に通して記録を数える
- 前景にするのはテスト側の UI Automation `SetFocus`。相手役はメッセージポンプを止めない（stdin を同期で待つと固まる）
- 走らせ方: Windows の上で `cargo test -p ashiato-collector-windows --test runtime_windows -- --test-threads=1`。**触らない**
- 手元は `C:\dev\ashiato2-rt` のような Windows 側の clone で（`\\wsl$` 越しのビルドは遅い）
- WSL から回すとき（2026-09-14 実測）: 作業の worktree を `rsync -a --delete --exclude target --exclude .git <worktree>/ /mnt/c/dev/ashiato2-rt/` で写し、
  `cmd.exe` は**フルパス**で呼ぶ（バックグラウンドの bash の PATH に無い）:
  `/mnt/c/Windows/System32/cmd.exe /c "cd /d C:\dev\ashiato2-rt && set PATH=%USERPROFILE%\.cargo\bin;%PATH% && cargo test -p ashiato-collector-windows --test runtime_windows -- --test-threads=1"`。
  `tail` などは cmd の中で使えないので WSL 側でパイプする。Windows PowerShell 5.1 に渡す `.ps1` は **UTF-8 の BOM 付き**で書く（無いと日本語のコメントが化けて構文エラー）
- Windows Sandbox の `wsb` は **Windows 側のフォルダから**呼ぶ（`cd /mnt/c/Windows` など）。WSL のフォルダ（`\\wsl.localhost\…`）から呼ぶと
  Sandbox のサーバが約 14 分後にスタックあふれで落ち、それまで応えない（2026-12-02 実測）。`wsb list` は失敗しても rc=0 なので出力の `Status(` を見る
- 手元の Windows で動いている本番のサーバの様子は `tools/prod-status.py` で見る。聞かずに読んでよい範囲と、本人に聞く物は `docs/running.md` の「本番の様子を見る」

**Android**（`collector-android/app/src/androidTest`）

- 本物の framework で前景サービス・権限の入口・HTTP を通す。位置は Play services の mock mode、HTTP は端末の中の 127.0.0.1
- 手元: `./tools/android-emulator.sh`（AVD を作って画面なしで起動 → `connectedDebugAndroidTest` → 止める。起こせなければ理由つきで rc=1（/dev/kvm を開けない・起動の途中で終わる・120 秒で端末が現れない・同じ AVD が動いている）。WSL2 は `/dev/kvm` が要る）
- 実機: adb で繋いで `./gradlew :app:connectedDebugAndroidTest -Pashiato.baseUrl=http://127.0.0.1:18787`（同じテスト）
- `-Pashiato.baseUrl` は平文 HTTP を 127.0.0.1 に許すためだけ

**release の台本**（`tools/release/install-check.sh`・`update-check-install.sh`・`update-apply-install.sh`・`backup-install.sh`・`restore-install.sh`・`tools/release/soak-install.sh`。Windows の実地の確かめ。CH16・CH22・ST30）

- 判定は `die` / `die_seen`（`tools/release/check-ng-observations.sh` の部品）で落とす。NG の行に続く観測（サービス・healthz・設定のキー・命令の記録・ログの末尾）は部品が標準エラーに出し、台本は `echo 'NG:` や裸の `exit 1` で落とさない
- 観測を出さずに NG で終わる道は、`tools/release/check-ng-observations.sh <台本>…` が静的に落とす。`install-check.sh` と `update-apply-install.sh` の `--self-test`、および `soak-install.sh` の `--self-test` がこれを呼ぶ
- `soak-install.sh` も観測の部品を使い、`--self-test` は `rust` の job で走らせる
- `backup-install.sh --self-test`（`rust` の job）は、判定が壊れた値で落ちること・合言葉を psql の引数に載せないこと・`--list` と実地の印の一致を偽の道具で見て、観測の検査も呼ぶ

## 5.5 本番相当の実行時試験（CH46）

CH46 の実行時試験は `tools/runtime-tests/` に置く。製品のコードや配布物は変更せず、次の置き場と入口で走らせる。

| 試験の種類 | 置き場 | 走らせ方 |
|---|---|---|
| まっさらな Windows への導入 | 本人の Windows 側の Windows Sandbox（網を切ったもの）。確認バッチの準備では PR の入口から走る | `tools/runtime-tests/sandbox-install.sh --path fresh --zips <置き場>`。更新経路は `--path upgrade --upgrade-zips <置き場> --commit <sha> [--prev-zips <置き場>]`（`--upgrade-zips` は今の版の試験の組み立て（`package.sh windows … --test-build` の zip と署名ファイル、隣の `*.label-test-key.pub`。前の版の正式版の系統が入った Windows はラベルの署名の無い組み立てを入れないため）。`--commit` は今の版の commit。`--prev-zips` を省くと前の版の配布物は台本が取る）。手では `tools/runtime-tests/sandbox-install.sh <commit>` で、その commit の `ci` の run から配る zip と試験の組み立てを取って両方の経路を走らせる。手元の木から更新の経路を走らせるときは `tools/runtime-tests/sandbox-upgrade-local.sh` が、配る zip（`tools/tsukau/build-pc.sh <置き場>`）と試験の組み立て（`tools/tsukau/build-pc.sh --test-build 0.0.3 <置き場>`。CI の `package-windows-test-new` と同じ版で、署名ファイルと公開鍵も置き場に並ぶ）を組んで渡す。Sandbox と `gh` が必要な入口は `tools/workbox.json` の `host_only` で作業箱の外へ出す |
| 本物の大きさのデータ | 夜間の `runtime-nightly.yml`。PC は Linux の本物の DB（job `volume-pc`）、携帯は Android エミュレータ（本物の量の job `volume-android` と、判定まで届く 2,000 件の job `volume-android-reach`） | `tools/runtime-tests/volume-pc.sh` と `tools/runtime-tests/volume-android.sh`（2,000 件は `--rows 2000`）。後者は `am instrument -e ashiatoVolumeRows <量>` で専用の計測テストを呼ぶ。PC の 1 件の本文の大きさは `core.event.raw` の長さで数え（統計と同じ物差し）、作った本文の合計が `PC_DAY_BYTES × 22` から外れたら「走らなかった」にする。自己試験は各スクリプトの `--self-test` |
| 異常終了と再起動 | 夜間の `runtime-nightly.yml` の Windows runner（job `crash-restart`） | `tools/runtime-tests/crash-restart.sh <サーバの zip> <収集アプリの zip>`。収集アプリを 25 秒後・5 分後に起こす場面、サーバの再起動、6 時間超の未送信通知を確かめる |

全スクリプトの終了コードは、`0` = 通った、`1` = 試験が落ちた、`2` = 前提を満たせず走らなかった、`3` = 本番の守りで断った、で統一する。各試験の台本は終わりに自分の rc を `xfail.sh apply` に通す。既知の失敗は `tools/runtime-tests/xfail.txt` に `<試験の名前><TAB>#<issue番号>`（ときどき起きる不具合は、後ろに `<TAB>flaky`。印が受ける落ち方を限るときは、さらに `<TAB><落ちた段に含まれる語>`）で置く。印のある rc=1 は既知の失敗として 0 にする（落ち方を限った印は、ほかの段で落ちたら 1 のまま）。印のある rc=0 は印が古いとして 1 にする（`flaky` の印は 0 のままで、issue は開いたままにする）。rc=2・3 は置き換えない。

夜間の workflow（`runtime-nightly.yml`）は 4 つの試験の job（`volume-pc`・`volume-android`・`volume-android-reach`・`crash-restart`）と、結果を受け皿へ送る `issues` の job を持つ。定時（毎日 16:00 UTC）のほか、`tools/runtime-tests/**` か workflow 自身を変えた PR と、`runtime-check/**` の push（`evidence-run.sh` が使う）でも起動する（`issues` の job は定時の run だけ）。各試験の job は成果物（artifact）に `rc`（終了コード）と `stage`（`report.sh stage` が抜いた段の名前の 1 行）を置き、`volume-*` はさらに試験のログ `log` も置く。`crash-restart` のログは成果物に入れない（job のログの伏せ字が成果物には効かず、合言葉が写るため）。job summary には `| 試験 | rc |` の表と、`xfail.sh list` の表（試験の名前・issue・種類・受ける落ち方）を出す。

rc=1 または rc=2 の結果は `tools/runtime-tests/report.sh <試験の名前> <failed|not-run> <段の名前> <ログの URL か置き場>` で受け皿へ送る。夜間の試験は定時の run の `issues` の job が呼び（PR と push の run では送らない。段の名前は各試験の job が `report.sh stage <ログ>` で残した 1 行）、`sandbox-install.sh` は自分で呼ぶ（段の名前は通らなかった経路の結果の行、ログは `~/.local/state/ashiato2/runtime-tests/logs/` へ写した置き場。手で `--no-report` を付けたときは送らない）。確認バッチの準備（`sandbox-prs.sh`）は `--no-report` を付けずに呼び、試験まで進まなかった PR と、確認バッチの PR の番号を読めないときは自分で送る。結果は手順書の冒頭にも書く。同じ試験の名前の開いた issue（落ちた・走らなかったのどちらの表題でも）があれば追記し、無ければラベル `依頼`・`寝かせ中`・`実行時試験` を付けて開く。issue 本文には試験名・段名・結果の種類・ログへのリンクだけを書く。

本番の守りは、入れる・止める処理の前に `runtime_guard` を呼ぶ。Windows Sandbox の `WDAGUtilityAccount` と GitHub Actions runner 以外では、`ashiato-server`・`ashiato-db`・`ashiato-server-dev`・`ashiato-db-dev` の登録を検査し、登録があれば何も変更せず rc=3 で断る。本人の PC の `C:\ProgramData\ashiato`・`C:\Program Files\ashiato`・サービス・動いている収集アプリには触れず、強制終了は試験が起こした PID にだけ `/PID` で向ける。

## 6. tasks の検証コマンドは実在し、rc=0 になる

- 各タスクの本文に検証を書く。「動いた」ではなく**コマンドと終了コード**
- `cargo test <名前>` は前方一致。`cargo test --test <名前>` は `tests/<名前>.rs` が**実在する**こと
  （実測 ST03 1.1: `--test migrations` は無いターゲットで、`[x]` のまま残っていた）
- code-verify の手 5 が `[x]` を 1 件ずつ走らせ直す

## 7. 人間の確認

- Story ごとに求めない。確認バッチ（`scripts/verify_batch.sh` → `/verify`）で 1 回
- **正しさのテストではない。** 手順書が聞くのは、`> 物理:` と名付けられた項目と、
  Story ごとに 1 問の「触ってみて違和感は無かったか」だけ
  （完了の判定からは問いを作らない —— `verify_checklist.py` の注記）
- **手順書に画面の Scenario が並んでいたら、それは上流の取りこぼし。** 実寸・スクロール・
  フォーカスは `web/e2e` が測る（§4.5）
- 実機は「同じテストを走らせられる」形だけ用意し、手順には組み込まない（常に繋げるわけではない）

## 8. 送る前に走らせるもの（CI と同じ）

> ★ 2026-10-11 訂正（2026-10-11 の整合の確認）。従来の手順は `db.sh up` の直後に `cargo test` を走らせていたが、
> DB の役割が無いと `testdb.rs` が「`tools/db-roles.sh` を先に実行する」で落ちる（ST28 で役割を分けた）。
> CI の rust / chain job が走らせているのにここに無かった検査（offsite ×2・exposure・private ×2・log-private ×2・
> no-time-server ×2・db-secret）も足した。正本は `.github/workflows/ci.yml` の `run:` 行。

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
./tools/db.sh up -d --wait db && ./tools/db-roles.sh && cargo test --workspace   # 本物の DB（ポートは worktree ごと。tools/ports.sh）。役割を整えてから
./tools/check-migrations.sh && ./tools/check-released-migrations.sh --self-test && ./tools/check-released-migrations.sh   # 後ろ 2 つ: 配った印（タグ v*）の移行の凍結。手元にタグが無ければ「0 個」で通る
./tools/check-boundaries.sh && ./tools/check-openapi.sh
./tools/check-offsite.sh --self-test && ./tools/check-offsite.sh && ./tools/check-exposure.sh --self-test
./tools/check-private.sh --self-test && ./tools/check-private.sh
./tools/check-secrets.sh --self-test && ./tools/check-secrets.sh   # gitleaks（初回だけ ~/.cache へ取りに行く）
./tools/check-log-private.sh --self-test && ./tools/check-log-private.sh
./tools/check-tmp-hygiene.sh --self-test && ./tools/check-tmp-hygiene.sh
./tools/tmp-leak-check.sh --self-test
./tools/check-no-time-server.sh && ./tools/check-no-time-server.sh --self-test
./tools/check-satellite-boundary.sh --self-test && ./tools/check-satellite-boundary.sh   # 本体が衛星のコードを読み込む部品を持たない（FR-77）
./tools/check-contract-version.sh --self-test && ./tools/check-contract-version.sh   # 送信契約の版の上げ忘れ（ST50）。写しは docs/contract/envelope.json、作り直しは --write。手元にタグが無ければ印との比較は「0 個」で通る
./tools/check-db-secret.sh                                        # DB を使う（上で立てたもの）
./tools/backup-roundtrip.sh                                       # 本物の PostgreSQL 17 の使い捨てのコンテナでバックアップを組み直す（ST30。§4.6）
(cd web && npm ci && ../tools/check-licenses.sh rust node && npx tsc -b && npm run lint && npm run test && npm run build)
(cd web && npx playwright install chromium && npm run test:e2e)                  # 画面の e2e（本物のブラウザ）
(cd collector-android && ./gradlew detekt :app:assembleDebug :app:testDebugUnitTest)   # ★ 2026-10-11: detekt（formatting = ktlint を含む）を足した
cargo clippy -p ashiato-collector-windows --all-targets --target x86_64-pc-windows-gnu -- -D warnings
./tools/smoke.sh && ./tools/check-panic-log.sh && ./tools/check-immutable.sh && ./tools/check-db-version-stop.sh
# Windows の上で:  cargo test -p ashiato-collector-windows
# エミュレータ:    ./tools/android-emulator.sh
```

## 9. 検査の検査

code-verify（`.claude/agents/code-verify.md`）の 6 つの手が、道具を使わない mutation testing になっている
（固定値の再計算・ガードを壊す・Scenario と test の突合・決定の固定・`[x]` の実在・隙間）。
機械化するなら `cargo-mutants` を純粋関数（`ingest.rs` / `coverage.rs` / `collector-windows` の engine）に限って。
