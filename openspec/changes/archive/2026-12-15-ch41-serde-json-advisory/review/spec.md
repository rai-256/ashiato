# CH41 spec-review（成果物どうしの整合）

対象: `openspec/changes/ch41-serde-json-advisory/`（proposal・tasks・deep・.openspec.yaml・lane.json・lane-verdict.json）と `docs/changes/CH41.md`
照らした実物: `Cargo.toml`・`Cargo.lock`・`crates/*/Cargo.toml`、`tools/check-vulns.{sh,py}`・`tools/check-vulns-issues.py`（nightly）、`.github/workflows/{ci,vulns-nightly}.yml`、`osv-scanner.toml`、
`scripts/{evidence,pr_body,wording}.py`、`.harness2/skills/story-upstream/stages/spec.md`、`crates/server/src/{st42_tests,contract_version,lib}.rs`、
osv.dev の勧告 3 件、serde-rs/json の 1.0.152〜1.0.157 のリリースノート、issue #466・#399、走っている change のブランチ（ch21・ch31・ch40・st31）
前例: `openspec/changes/archive/2026-12-04-ch27-cross-spawn-upgrade/`（review/spec.md の R1〜R4 は、この change の 1.2・1.5・CH41.md の判定 3 に反映済みであることを確かめた）
確かめた日: 2026-12-11（HEAD 7a7fec9a1、`origin/main` = merge-base = 9b644ffd9）。軽い路（`lane.json` の `reason: same`）、`skip_specs: true`

## 機械の検査

| コマンド | 結果 |
|---|---|
| `openspec validate ch41-serde-json-advisory --strict` | valid（rc=0。`skip_specs: true` で delta 0 を受ける） |
| `python3 scripts/check_chain.py .` | chain: OK（0 件 / 未回収 0 件 / warn 1 件。warn は FR-109 で、この change と無関係） |
| `python3 scripts/check_scenarios.py . ch41-serde-json-advisory` | scenarios: OK（rc=0。warn は既存の印だけ） |
| `python3 scripts/review_triage.py . ch41-serde-json-advisory` | triage: OK（指摘 0 / 仮決め 0。この review を書く前） |
| `python3 scripts/spec_overlap.py candidates . ch41-serde-json-advisory` | `[]`（0 件） |
| `python3 scripts/evidence.py lint …` / `unverified … --task 1` | `[OK]` / `[]` |
| `python3 scripts/wording.py <proposal・tasks・CH41.md>` | 0 件（rc=0） |
| `evidence.items` / `declared` / `focused` で 1.3 を取り出す | 証跡（`検証:`）は 1 本目の `bash -c '… cargo test --workspace --locked'` だけ。`check-openapi.sh` と `check-licenses.sh rust` は「絞った検証」に分類される（R1） |

検証コマンドは `evidence.declared` で取り出した字面を、使い捨ての clone（同じ HEAD に、この worktree の未 commit の proposal・tasks・CH41.md・.openspec.yaml を写したもの。`bash`）で走らせた
（`verify-run` ではないので、項目ごとの `TMPDIR` と作業箱は通っていない）。この worktree の `Cargo.lock` と成果物は変えていない（serde_json は 1.0.151 のまま）。

| 項目 | base の木 | `cargo update -p serde_json`（tasks の字面）の後 | 壊した木 |
|---|---|---|---|
| 1.1 | rc=1（`違う鍵: []`） | rc=0（lock の差分は `version`・`checksum` の 2 行。1.0.157） | `--precise 1.0.156`・`memchr` も上げる・serde_json の `dependencies` に 1 行足す・版を 1.1.0 にする・`Cargo.toml` に 1 バイト足す・`osv-scanner.toml` に 1 バイト足す、のどれも rc=1。commit の後も rc=0 |
| 1.2 の 1 本目 | rc=1（serde_json の 3 行と minimatch の 1 行） | rc=0（minimatch の 1 行だけ） | 1.0.156 の lock: rc=1。例外の表の 1 行を期限切れにした木: rc=1（`error: 例外の表: 期限切れ`。CH27 R1 の穴は塞がっている） |
| 1.2 の 2 本目 | rc=0（新しく持ち込んだ 0 件） | rc=0 | — |
| 1.3 | 走らせていない（下記） | 走らせていない | — |
| 1.4 | rc=0 | rc=0（commit の前も後も） | `Cargo.toml`・`osv-scanner.toml` を変える、未追跡の `tools/zz` を置く、のどれも rc=1 |
| 1.5 | rc=2 | ledger の 1 行で rc=0。`pr_body.py` が `- Ruling: Closes #466（…）` を出す | — |
| 参考: `tools/check-vulns.sh nightly <dir>` | — | rc=1、材料は `minimatch` の 1 件だけ（依頼の「nightly 相当」が serde_json で落ちないことを、nightly の経路でも確かめた） | — |

1.3 は、この clone に DB の `.env` が無く（worktree ごとに立てる）、裏で同じ repo の別の cargo の組み立てが走っているので走らせなかった。字面は読んで確かめた（観点 4）。

## R1. 1.3 の「絞った検証」が 2 本目に置かれているので、後ろの `check-openapi.sh` と `check-licenses.sh rust` が証跡の検証から外れる
- 成果物: openspec/changes/ch41-serde-json-advisory/tasks.md（1.3）・docs/changes/CH41.md（完了の判定 4）
- 根拠: tasks.md:26-29。`scripts/evidence.py:183-200`（`declared`）は、最初の `検証:` の後ろを `FOCUSED_LABEL`（`絞った検証:`）で切り、その前だけを証跡のコマンドにする。`focused`（:203-）は `絞った検証:` より後ろの backtick を全部拾う。
  実測（`evidence.items` で tasks.md を読んだ）: 1.3 の declared は `bash -c '… cargo fmt … && cargo clippy … && scripts/quiet-run all -- cargo test --workspace --locked'` の 1 本だけで、focused は `st42_contract_` の行・`scripts/quiet-run openapi -- tools/check-openapi.sh`・`tools/check-licenses.sh rust` の 3 本。
  そのため `scripts/verify-run 1.3` は API の契約と許諾の検査を走らせず、evidence.jsonl にも残らない（`--focused` でだけ走り、それは `[x]` の証跡に数えない。`.harness2/skills/story-upstream/stages/spec.md:173-176`）。
  CH41.md:38-39 の完了の判定 4 は `tools/check-openapi.sh`・`tools/check-licenses.sh rust` を「tasks 1.3」で見るとしているので、判定 4 の 2 つは機械の証跡を持たない
- kind: technical
- 提案: 27 行目の `絞った検証:` の行を、1.3 の最後（29 行目の `check-licenses.sh rust` の後）へ移す。移した写しを `evidence.items` で読むと、declared が 3 本（全体・openapi・licenses）、focused が 1 本（`st42_contract_`）になることを確かめた

- 処置: fixed 1.3

## R2. 「走っている change との重なり: 無い」が ST31 を挙げていない（判定は独立のままでよい）
- 成果物: openspec/changes/ch41-serde-json-advisory/proposal.md（Impact の 6 つ目）
- 根拠: proposal.md:41 は ch21・ch31・ch40 だけを挙げる。`openspec/changes/st31-offsite-encrypted-copy/` も走っていて（worktree `ashiato2-st31` で実装中、`feat/st31-offsite-encrypted-copy` は 8d03a5b75）、
  そのブランチは既に `tools/check-vulns.sh` を変えている（`git diff --name-only origin/main...feat/st31-offsite-encrypted-copy`）。ST31 の tasks.md:23 は Rust の依存 `age`・`hkdf` を足す（`Cargo.lock` が変わる）。
  ch21・ch31・ch40 が `Cargo.lock`・`Cargo.toml`・`osv-scanner.toml` に触れないことは、各ブランチの merge-base からの差分と作業ツリーの両方で確かめた（記述は正しい）。
  ST31 とは独立と判断する: CH41 は serde_json の項目の 2 行だけを変え、1.1 は分岐点と比べるので、どちらが先に入っても lock は別の箇所の変更として合わさり、1.1 の意味も変わらない。
  ST31 が serde_json を動かしたときだけ 1.1 の `oj["version"]=="1.0.151"` が落ちるが、それは止まるべき場面で、誤検知ではない
- kind: technical
- 提案: proposal.md:41 に ST31 を足す（例:「ST31 は `tools/check-vulns.sh` を変え、Rust の依存を足して `Cargo.lock` に触れるが、serde_json の項目には触れず、1.1 は分岐点と比べるので、どちらの順でも意味は変わらない」）

- 処置: fixed proposal.md

## R3. 「JSON の読み書きの結果は同じ」の裏付けが、使っていない機能（`RawValue` など）の確認だけで、1.0.153・1.0.156 のエラーの文の変化に触れていない
- 成果物: openspec/changes/ch41-serde-json-advisory/proposal.md（Impact の 2 つ目）・docs/changes/CH41.md（壊してはいけないもの 4 つ目）
- 根拠: proposal.md:37-38 は `RawValue`・`arbitrary_precision`・`unbounded_depth` を使っていないことだけを挙げる（grep 0 件は確かめた）。serde-rs/json のリリースノートでは、1.0.152・1.0.155 は `arbitrary_precision` と `Display` の内部の話、1.0.157 は `RawValue` で、どれもこの repo に効かない。
  ただし 1.0.153（無効な UTF-8 を最初の不正なバイトの位置で報告する）と 1.0.156（map の鍵の `bool` のエラーの文）は、読めない本文のエラーの文を変える。
  サーバは `Result<Json<serde_json::Value>, JsonRejection>` の断りをそのまま応答にする（`crates/server/src/contract_version.rs:157-160`、`lib.rs:2607-2611`）ので、無効な UTF-8 を含む本文への 400 の本文の文（位置）が変わりうる。
  状態符号と収集アプリとの契約（`docs/collector-contract.md:164-165`）は変わらず、`same` の判断は覆らない。重大度は低
- kind: technical
- 提案: proposal.md の Impact に 1 行足す（例:「1.0.152〜1.0.157 のリリースノートを確かめた。この repo で見える違いは、読めない JSON の本文に返す 400 のエラーの文（位置の数え方）だけで、状態符号と契約は変わらない」）。CH41.md の「JSON の読み書きの結果」は「読み書きできる JSON の結果」に絞る

- 処置: fixed proposal.md

## R4. 範囲の外にした minimatch の行き先（issue #399）が書かれていない
- 成果物: openspec/changes/ch41-serde-json-advisory/proposal.md（範囲の外）・docs/changes/CH41.md（末尾の注記）
- 根拠: proposal.md:45-46・CH41.md:43-44 は「毎夜の検査は minimatch を片付けるまで rc=1 のまま」と書くが、それを誰がどこで片付けるかを書かない。
  `gh issue list --label 脆弱性` で `#399 脆弱性: npm minimatch` が OPEN。毎夜の `file-issues` は依存ごとに 1 件の issue に寄せる（`tools/check-vulns.sh` の自己試験 :503-525 の既存の issue の扱い）ので、CH41 の後も新しい issue は増えず #399 に載り続ける。
  範囲の外にした判断自体は依頼（「この勧告で落ちない」）と合い、nightly の経路でも serde_json が消えて minimatch だけが残ることを確かめた。書かれていないと、確認バッチで「毎夜がまだ赤い」を CH41 の失敗と読み違えうる
- kind: technical
- 提案: proposal.md:46 と CH41.md:44 に「minimatch は issue #399 で追う（この change では閉じない）」を足す

- 処置: fixed proposal.md

## 観点 1: deep の決定が正典に写っているか
観点 1: 該当なし（確かめた範囲: deep.md は軽い路の申告だけで、本人の答え・覆した当初案・要件へ戻すものが無い。申告の「同じ 1.x の範囲で上げる」「Cargo.toml・製品のコード・契約・移行は変えない」は proposal・tasks・CH41.md と食い違わない。
申告の「上げられない勧告があれば osv-scanner.toml に足す」に対し、tasks の Global Constraints は「触れる前に止めて上流へ返す」としているが、3 件とも 1.0.157 で直っていること（osv.dev の `fixed`: 0649・0650 が 1.0.157、0659 が 1.0.156）を確かめたので、実際に分かれる場面は無く、止める側に寄せた理由も tasks に書かれている。要件定義書は凍結済みで、この change は要件に触れない）

## 観点 2: Scenario が検証可能か
観点 2: 該当なし（確かめた範囲: `skip_specs: true` で Scenario を持たない。正典の `dependency-vulnerability-scan` の振る舞いは変えない、という proposal の説明は、この change が `tools/**` に触れないことと合う）

## 観点 3: 置き場の誤り
観点 3: 該当なし（確かめた範囲: design.md は無く、D 番号も無い。観測できる振る舞いを決める文は proposal・tasks に無い。Capabilities は「なし」で、`specs/` が無いこと・CH41.md の `capability: []` と一致する）

## 観点 4: tasks が検証を持つか
R1 のほかに該当なし（確かめた範囲:
- 1.1・1.2・1.4・1.5 は字面のまま走り、base で落ち（1.2 の 2 本目と 1.4 は base でも通る型で、それでよい）、直した木で通り、壊した木で落ちる（上の表）。1.1 は serde_json の項目の `dependencies` の変化も「違う鍵」で捕まえる
- 1.3 の `--locked`: `cargo fmt` には付けず（受け付けない）、`cargo clippy`・`cargo test --workspace`・絞った `cargo test` に付けている。付け方は正しい。lock が `Cargo.toml` と合わなければ clippy の段で落ち、`&&` で後ろへ進まない。絞った検証の `-- --list` の数え方の側に `--locked` が無いのは、直前の `--locked` の実行が通った後にしか走らないので害は無い
- 絞った検証のテスト名: `ashiato-server` の `st42_contract_` は `crates/server/src/st42_tests.rs` に `fn st42_contract_*` が 10 本あり、下限 `-ge 10`（呼び出し元の補足のとおり直っていた）と合う。中身は API の契約の文書を `serde_json::to_value` で組んで比べる試験で、
  エラーの文が変わる読み取りの経路（R3）は通らない。絞った検証は証跡ではなく速い往復用で、この change で直すコードは無いので、組み立てと書き出しの確かめとしては足りると判断した（指摘にしない）
- CI の rust の job（`.github/workflows/ci.yml:157-160`）は fmt → clippy → `tmp-leak-check.sh rust`（`cargo test --workspace`）の順で、1.3 の順と合う。許諾の検査（:389）と Windows の clippy・試験（:289-292・:346-369）は別の job で、Windows の側は完了の判定 6（PR の CI が緑）が見る
- 依存順: 1.1（lock を変える）が最初で、ほかはその後。人間の確認待ちに当たる実機・実データは無い）

## 観点 5: change と CH41.md の整合
R3・R4 のほかに該当なし（確かめた範囲: 完了の判定は 6 つとも空でなく、tasks 1.1〜1.5 と対応する（判定 4 の openapi と許諾は R1 を直すと証跡を持つ）。
壊してはいけないもの 5 つのうち、`Cargo.toml`（根）・lock のほかの項目・`osv-scanner.toml` は 1.1、各 crate の `Cargo.toml`・製品のコード・CI の定義・正典は 1.4、振る舞いは 1.3 で固定される。
依頼（逐語）の範囲を越える変更は無い。依頼の「tools/check-vulns.sh が通ること」を rc=0 でなく「serde_json の勧告が出ない」で見る理由（minimatch）は CH41.md:43-44 に書かれ、base と直した木の出力、nightly の経路の材料で確かめた。
勧告 3 件の summary と直った版は osv.dev と一致する。issue #466 は OPEN で、本文は 0649・0650 の 2 件（0659 は後から出た勧告で、依頼と proposal は 3 件を扱う）。serde_json を使う crate が 5 つで、どれも `serde_json.workspace = true` であることは `crates/*/Cargo.toml` で確かめた）

## 観点 6: 答えが写ったか
観点 6: 該当なし（`spec --answers` ではない。軽い路で問いが無い）

## 観点 7: 走っている change との前提関係
観点 7: 該当なし（spec_overlap.py candidates が 0 件。specs を持たない change。lock と検査のスクリプトの重なりは R2）

## 観点 8: 文
観点 8: 該当なし（確かめた範囲: Requirement・Scenario・design が無いので、新しく書いた proposal・tasks・CH41.md の文を `wording.py`（0 件）と目で読んだ。一般的な技術用語の言い換え（台本・印・組など、CH27 R4 で挙がった型）は残っていない。tasks の「ledger」「上流へ返す」は下流の agent 向けの手順の文で、人間に見せる文ではない）

## 観点 9: 人間向けの説明
観点 9: 該当なし（`explain.md` が無い。`reason: same` の軽い路は書かない規則）
