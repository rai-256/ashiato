<!-- 処置の判定: re-review -->

# CH41 コード検証（code_verify。2026-12-14。HEAD 39b940158 / base 2a3de17fe）

## 申告と実測

申告: 5/5（tasks.md の 1.1〜1.5 がすべて `[x]`）。evidence.jsonl の最新はどの項目も PASS（1.1・1.2・1.4・1.5 は head 6d56a76、1.3 は head 030eab9。`git log 6d56a76b9..HEAD -- Cargo.lock Cargo.toml crates` は 0 件で、どちらの head の後にもこれらを変えた commit は無い）。
差分（base..HEAD と作業ツリー）: 製品の側は `Cargo.lock` の serde_json の `version`（1.0.151 → 1.0.157）と `checksum` の 2 行だけ。ほかは `openspec/changes/ch41-serde-json-advisory/` の中だけ。

| 項目 | 検証コマンド（tasks.md のとおり） | 実測（この席で走らせた） | 一致 |
|---|---|---|---|
| 1.1 | `python3 -c '…tomllib…'`（lock の差分・版・Cargo.toml / osv-scanner.toml） | rc=0 | 一致 |
| 1.2 | `scripts/quiet-run vulns -- bash -c 'out=$(tools/check-vulns.sh …'` | rc=0（中の check-vulns.sh は rc=1。出るのは `npm minimatch 10.2.6 GHSA-c859-jr93-m5j4` の 1 行だけ） | 一致 |
| 1.2 | `scripts/quiet-run vulns-base -- bash -c 'tools/check-vulns.sh --base …'` | rc=0（`新しく持ち込んだ: 0 件`・例外の表の変更 `なし`） | 一致 |
| 1.3 | `cargo fmt … && cargo clippy … --locked -D warnings && scripts/quiet-run all -- cargo test --workspace --locked` | rc=0（fmt OK・clippy OK・test 828s、`test result` 30 行、合計 passed 3785 / failed 0 / ignored 6。証跡のログの 30 行・3785 と同じ） | 一致 |
| 1.3 | `scripts/quiet-run openapi -- tools/check-openapi.sh` | rc=0（`API の契約 OK`） | 一致 |
| 1.3 | `tools/check-licenses.sh rust` | rc=0（`395 件を確認 / 不許可 0 件`） | 一致 |
| 1.3（絞った検証。証跡には入らない） | `cargo test -p ashiato-server --locked st42_contract_` と `-- --list` で 10 本以上 | rc=0（`--list` で 10 本） | 一致 |
| 1.4 | `bash -c 'set -o pipefail; base=… git diff --name-only … git ls-files -o …'` | rc=0 | 一致 |
| 1.5 | `bash -c 'grep -qsE "^(- )?Ruling: Closes #466" …'` | rc=0（gitignore された ledger `.superpowers/sdd/ch41-task-1/progress.md` の 1 行目で当たる） | 一致 |

実測: **一致**（5/5。指摘 0 件）。

## 手 1: 固定値を独立に再計算する

- lock の `checksum`（`debc07d7…eb9cc`）を、cargo の外で 2 通りに出して比べた。
  - `python3 -I -c 'hashlib.sha256(…serde_json-1.0.157.crate)'`（`~/.cargo/registry/cache/…/serde_json-1.0.157.crate`）→ `debc07d7854b58dfc9e9b75c1ed833dbc8fa7e5a1458fc0c7e33d217567eb9cc`。一致
  - `curl https://index.crates.io/se/rd/serde_json` の `cksum` → 1.0.157 が `debc07d7…eb9cc`（yanked=False）、1.0.151 が `c841b55e…3f14`（base の lock の値）。一致
- 1.1 の検証が直書きしている値（旧版 `1.0.151`・下限 `(1,0,157)`）は、依頼（CH41.md）と proposal の勧告の表（0649・0650 が 1.0.157 で直る）と合っている。

## 手 2: ガードをわざと壊す

作業ツリーで一時的に壊し、検証が rc≠0 になるかを見た。終わった後に `git status --porcelain` と `git diff` が壊す前と同じであることを確かめた（`RESTORED`）。

| 壊したもの | 走らせた検証 | 結果 |
|---|---|---|
| `Cargo.lock` を base の版（serde_json 1.0.151）に戻す | 1.1 | rc=1（`AssertionError: 違う鍵: []`） |
| 同上 | 1.2 の 1 本目 | rc=1（`crates.io serde_json 1.0.151 RUSTSEC-2026-0649` / `0650` / `0659` の 3 行が出る。osv-scanner が本当に問い合わせていて、空の結果で緑になっているのではない） |
| ほかの依存（`itoa`）の版だけを変える | 1.1 | rc=1（`serde_json の外が変わった`） |
| serde_json の版を 1.0.156 にする（下限を割る） | 1.1 | rc=1（`AssertionError: 1.0.156`） |
| `osv-scanner.toml` に 1 行足す | 1.1 | rc=1（`変わった: ['osv-scanner.toml']`） |
| 同上 | 1.4 | rc=1（`osv-scanner.toml` を挙げる。予定のパスにあるが触れない約束も、1.4 の正規表現で守られている） |
| 予定のパスの外に未追跡のファイル（`crates/server/src/zz_ch41_probe.rs`）を置く | 1.4 | rc=1（そのパスを挙げる） |

1.2 の 2 本目（`--base`）は壊していない。base の lock にある勧告は「新しく持ち込んだ」に数えない作りなので、壊して確かめるのは CI の `tools/check-vulns.sh --self-test` が持つ。

検査の外側について: repo で追跡している `Cargo.lock` は根の 1 つだけ（`git ls-files | grep Cargo.lock`）。ほかの lock に serde_json 1.0.151 が残る経路は無い。

## 手 3: Scenario と test を突き合わせる

該当なし（確かめた範囲: `.openspec.yaml` が `skip_specs: true` で、この change の Scenario は 0 件。`python3 scripts/check_scenarios.py . ch41-serde-json-advisory` は rc=0・`scenarios: OK`。出た `[warn]` はどれも既存のファイルの印で、この change の差分に関わらない）。

## 手 4: 本人の決定が test で固定されているか

軽い路で、deep.md に「本人の答え」は無い（依頼の逐語だけ）。依頼から取れる値を 1 件ずつ、値を変えたら落ちるかで見た。

| 依頼の値 | 固定している検証 | 変えたら落ちるか |
|---|---|---|
| serde_json を 1.0.157 以上の 1.0.x へ | 1.1 の `(1,0,157)<=v<(1,1,0)` | 落ちる（手 2 の 1.0.156） |
| ほかの依存を動かさない | 1.1 の `serde_json の外が変わった` | 落ちる（手 2 の itoa） |
| `Cargo.toml`・`osv-scanner.toml` を変えない | 1.1 のバイト比較・1.4 | 落ちる（手 2） |
| 3 つの勧告 ID が出ない | 1.2 の grep | 落ちる（手 2 の base の lock） |
| `Closes #466` を PR 本文に | 1.5 の grep | 下の手 5 を参照 |
| `Closes #466` を commit の本文に書かない（Global Constraints） | 固定する検証は無い | この席で `git log --format='%h %B' <base>..HEAD \| grep 'Closes #466'` → 0 件（grep rc=1）を確かめた |

## 手 5: tasks の `[x]` と実体

- tasks.md の base からの差分は `[ ]`→`[x]` の 5 行だけで、検証コマンドは書き換わっていない（`git diff <base> -- tasks.md`）。
- 1.1〜1.5 の検証コマンドはどれも実在し、この席で rc=0（上の表）。`cargo test --test <名前>` 型のターゲット指定は無い。`st42_contract_` は `-- --list` で 10 本あり、0 本で緑になってはいない。
- 1.5: 今 rc=0 にしているのは gitignore された ledger だけで、`docs/briefs/CH41-pr.md`（いまは上流の要約）にはまだ `Closes #466` が無い。グラフの `finish`（`.harness2/graph/harness_graph/story.py:3152-3154`）は ledger を片付ける**前に** `pr_body.py` を呼ぶ。
  この席で `python3 scripts/pr_body.py . CH41 -o /tmp/ch41-pr.md` を走らせると、本文の 14 行目に `- Ruling: Closes #466（依頼の指定。…）` が出た（最後の表示で `relative_to` が落ちて rc=1 になったのは、出力先を repo の外の `/tmp` にしたため。本文は書けている）。
- 依頼の完了の判定の「`tools/check-vulns.sh nightly` 相当」は、1.2 の素の起動とは別のモード（`check-vulns-issues.py`）なので、それも走らせた: `tools/check-vulns.sh nightly <tmp>/findings` → rc=1。`vulnerabilities.json` は minimatch の 1 件だけで、`serde_json` は 0 件。

## 手 6: 隙間

- **serde_json 1.0.151 → 1.0.157 のソースを直に比べた**（`diff -ru ~/.cargo/registry/src/…/serde_json-1.0.151/src …-1.0.157/src`）。上流の「見える違いは 400 の文だけ」は、リリースノートを読んだ申告だったため。
  - `ser.rs` は変わっていない（直列化の出力は同じ）。`Value` の `Display` は 128 バイトの溜めを足しただけで、出す文字列は同じ。
  - 読み取りの側の違い: `arbitrary_precision` の `-0`、`preserve_order` のハッシャ、`Number::as_f32` の非有限、map の鍵の `bool` の読み方（位置と文言）、無効な UTF-8 の位置の数え方、`ignore_value` の届かない分岐の削除（コードを読んで確かめた: `enclosing` が None になるのは最初の周だけで、そのとき `scratch` は直前の `clear()` で空）、`RawValue` の検証（入れ子・前後の空白・中身の JSON の妥当性）。
  - `src/` の外: `build.rs` は `OUT_DIR` に `__private<patch>` の再輸出の 1 モジュールを書くだけ（`lib.rs` の `include!` が読む。中身は `arbitrary_precision` のテスト用）。`Cargo.toml` は省略可能な依存 `foldhash`（`preserve_order` かつ `std` なしのときだけ）と、serde の下限 1.0.125 を足しただけ。lock の依存は 1.1 が同じだと確かめている。
  - `cargo tree -e features -i serde_json` を見ると、有効な機能は `std`・`default`・`raw_value` の 3 つ。`arbitrary_precision`・`preserve_order` は無い。`raw_value` は axum 0.8.9・sqlx-core / sqlx-postgres 0.8.6 が有効にしているが、axum が `RawValue` を使うのは `src/response/sse.rs` のテストの中だけ。sqlx が使うのは、利用側が `JsonRawValue` を読むときだけ。repo では `git grep RawValue` が 0 件で、`as_f32` も 0 件。
  - 400 の文言に依存する箇所も探した。`git grep -E 'EOF while parsing|expected value at line|invalid unicode|key must be a string|invalid type: |at line [0-9]+ column'`（crates・collector-android・web・tools）は 0 件。
  - 結論: 受け付ける入力と出力が変わる経路は、この repo からは届かない。軽い路の `reason: same` と食い違わない。
- 記録の消失（再起動・権限・時計）につながる経路: lock の 2 行だけの変更で、製品のコード・移行・送信の契約に触れないため、該当なし。
- 範囲の外の残り（指摘ではない）: merge の後も、毎夜の検査は minimatch（#399。OPEN）で rc=1 のまま。CH41.md の完了の判定と proposal の「範囲の外」に書いてある。

## 手 7: 機械が承認した検証コマンドの訂正

該当なし（確かめた範囲: `python3 scripts/plan_fix.py pending openspec/changes/ch41-serde-json-advisory` → `[]`・rc=0。`correction-review.md` は作っていない）。

## code-verify の結論
- 結論: 申告と実測が一致（5/5。指摘 0 件）。毎夜の検査は、merge の後も範囲の外の minimatch（#399）で赤いまま
- 確かめた範囲: 1.1〜1.5 の全検証を再実行した（cargo test --workspace は本物の DB で 3785 passed）。checksum は python の sha256 と crates.io の index の 2 通りで再計算した。lock・osv-scanner.toml・未追跡のファイルを壊して、1.1・1.2・1.4 が 7 通りで rc≠0 になることを見た。nightly のモードも直に走らせた。serde_json の 2 版のソースの差分（`src/`・`build.rs`・`Cargo.toml`）と有効な機能（raw_value の利用元）を読み、`pr_body.py` が組む本文に `Closes #466` が出ること、commit の本文には `Closes #466` が無いこと、処置の読み手（`review_triage.py --status`）が印を認識して指摘 0 件と読むことを確かめた
- 見ていない範囲: Windows 実機のビルドとテスト（`crates/collector-windows/tests/runtime_windows.rs` など、Linux では走らない部分）・PR の CI・GitHub 上の vulns-nightly の実行・publish が出す実際の PR 本文と、GitHub が `Ruling: Closes #466（…` を閉じる語として読むか

## security review（2a3de17..b725309）

見た経路: 製品の側の差分は `Cargo.lock` の serde_json の `version`（1.0.151 → 1.0.157）と `checksum` の 2 行だけ（`git diff <base>..HEAD -- . ':!openspec/changes/ch41-serde-json-advisory'` の +/- 行が 4 行）。新しい入口・listen・接続先・移行・コードは無い（4）
見た経路: 依存の取り違えと差し替え: lock の checksum = registry cache の `serde_json-1.0.157.crate` の sha256 = crates.io の index の `cksum`（yanked=False）。名前・source（`registry+https://github.com/rust-lang/crates.io-index`）は base と同じ（4）
見た経路: ビルド時に走るコード: 1.0.157 の `build.rs` は `OUT_DIR` に `private.rs` / `private_test.rs` を書いて `cargo:` 行を出すだけ。`Command`・`std::net`・`OUT_DIR` の外への書き込みは無い（2）
見た経路: 外から届く入力（取り込み・画面の API の JSON 本文 → axum `Json` → serde_json）: 有効な機能は `default`・`std`・`raw_value` の 3 つで、base から変わらない（`cargo tree --locked --offline -e features -i serde_json`）。`unbounded_depth` は無く、再帰の上限は残る。読み取りの側の違いは code-verify の手 6（2 版の `src/` の diff）に任せた（4）
見た経路: 秘密と私的データ: 差分で足した `evidence.jsonl`・`lane-verdict.json`・`review/code.md`・`tasks.md` に、メール・token・URL・`/home/` の絶対パス・記録の中身は無い（`grep -Ei 'gmail|@|token|secret|password|passphrase|/home/|https?://'` が 0 件）（4）
安全の決め手: 「この差分で新しく届くコードは crates.io が公開した serde_json 1.0.157 の成果物だけで、有効な機能も lock のほかの項目も base と同じ」—— 確かさ 4。`/tmp/ch41sec/check.sh`（差分の行数・lock の checksum と cache の sha256 と index の cksum を突き合わせ、機能の一覧を出す。外れたら `FAIL` で rc=1）を走らせて rc=0。出力: `diff lines(+/-): 4`、`lock=cache=index=debc07d7…eb9cc`（index は `False` ＝ yanked ではない）、機能は `default` / `raw_value` / `std`
見ていない範囲: Windows のビルド（collector-windows・installer は同じ lock を使うが Linux でしか走らせていない）、上流の serde_json の 1.0.152〜1.0.157 で直していない既知の勧告（osv-scanner の結果を信じた。`tools/check-vulns.sh` は serde_json について 0 件）

指摘なし

範囲外: serde_json の型エラー（`invalid type: string "…"`）は入力の値をそのまま文言に含む。サーバが 400 の本文にその文を返すなら、送った本人に自分の値が戻るだけで、ログに書いているかはこの差分では辿っていない（既存の振る舞いで、版を上げても変わらない）

## /code-review（2a3de17..9f0a574）

見た: Claude Code の組み込みの `/code-review`（1 件）。写しは scripts/code_review_record.py

## R1. このブランチの commit の題は `docs(ch41):`（969ad1479・39b940158・b72530950・9f0a574ae）と `chore(CH41):`（0e5ea1c82）で、括弧の scope が付いています。プロジェクトの規約は `feat:` / `fix:` / `docs:` / `chore:` の接頭辞に日本語 1 行を続ける形と定めており、scope 付きの形はそれに合いません。Fix: グラフの席が作る commit の題を `docs:` / `chore:` + 日本語 1 行の形にそろえてください。scope 付きを許すなら CLAUDE.md の規約を直してください。
- 成果物: openspec/changes/ch41-serde-json-advisory/review/code.md:1
- 根拠: /home/yosis/dev/ashiato2-ch41/CLAUDE.md の「git」節の規則「コミットは `feat:` / `fix:` / `docs:` / `chore:` + 日本語 1 行、本文に「なぜ」」に反します。違反している行は `docs(ch41): security-review の指摘を記録する` と `chore(CH41): Task 1 を完了にする` などです。（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: rejected: `git log --format='%h\t%s' 2a3de17fe..HEAD` で指摘された `docs(ch41):` と `chore(CH41):` の題を再現した。`.harness2/graph/tests/test_settle_flow.py` の `test_commit_paths_commits_a_tracked_file_under_an_ignored_directory` は、グラフが作る commit の題として `docs(ch13): PR 本文を組む（台本）` を期待値にしている。CLAUDE.md の git 節は scope を禁じておらず、これらは `docs` / `chore` の種別と日本語 1 行の題を満たす。既存の履歴を書き換えることは settle の規則でも禁じられており、この change の成果物を変える修正ではない。
- 判定: ADDRESSED（re-review 1 @a7e5be1939d80b89663a1b10abf11fe0dcffea71）
