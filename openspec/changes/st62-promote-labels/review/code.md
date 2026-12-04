<!-- 処置の判定: re-review -->
# code-verify — ST62 st62-promote-labels（2026-12-04）

## 申告と実測

申告: tasks.md の実装タスク 15/15 が `[x]`（1.1〜1.3・2.1・3.1〜3.3・4.1・4.2・5.1・6.1・7.1・8.1・9.1・10.1。`grep -c '^- \[x\]'` = 15）。人間の確認待ち 11.1〜11.6 は `[ ]`。検証コマンドは各タスクの本文のとおり。

| タスク | 検証コマンド | 実測 | 一致 |
|---|---|---|---|
| 1.1 | `tools/check-released-migrations.sh --self-test` / 引数なし | rc=0 / rc=0（「配った印が 0 個」） | 一致 |
| 1.2 | `tools/check-contract-version.sh --self-test` / 引数なし | rc=0（Scenario 23）/ rc=0（版 1） | 一致 |
| 1.3 | `tools/check-satellite-contract.sh --self-test` | rc=0（35） | 一致 |
| 2.1 | `tools/check-vulns.sh --self-test` | rc=0（61） | 一致 |
| 3.1 | `tools/release/check-artifacts.sh --self-test` / `notices.sh --self-test` / `! grep ASHIATO_SOURCE_REF tools/release/*.sh` | rc=0（43、762 秒）/ rc=0（16）/ rc=0 | 一致（注） |
| 3.2 | `number.sh --self-test` / `build.sh --self-test` / `grep ASHIATO_ASSET_VERSION number.yml` | rc=0（20）/ rc=0（3）/ rc=0 | 一致 |
| 3.3 | `number.sh --self-test` と本数 ≥20 / `check-guards.sh --self-test` / `check-guards.sh workflows` | rc=0（ちょうど 20）/ rc=0（37）/ rc=0 | rc は一致。名指しの Scenario 1 本を観測していない（R2） |
| 4.1・4.2 | `check-guards.sh --self-test` | rc=0（37） | 一致 |
| 5.1・6.1・7.1 | `label.sh --self-test` と本数 ≥14・≥36・≥41 / `sign-apk.sh --self-test` | rc=0（42）/ rc=0（4） | 一致 |
| 8.1 | `cargo test -p ashiato-update-check st62_` と `--list` ≥2 / gradle `*St62UpdateCheckTest*` | rc=0（2 本）/ rc=0（tests=2 failures=0） | 一致 |
| 9.1 | `check-guards.sh --self-test`・`workflows` / `check-vulns-wiring.sh --self-test`・引数なし / `version.sh --self-test` / release.yml と `tags: [v*]` と `ASHIATO_SOURCE_REF` の無いこと / actionlint `label.yml` | すべて rc=0（actionlint は手元に無く docker の `rhysd/actionlint:1.7.7` で rc=0） | 一致 |
| 10.1 | `check-guards.sh --self-test` / handoff と release.md の grep 2 本 / `python3 scripts/check_scenarios.py . st62-promote-labels` | rc=0 / rc=0・rc=0 / rc=0（`scenarios: OK`） | 一致 |

注: `check-artifacts.sh --self-test` は 1 回目に rc=1（`NG: 組み立ての印が読めない: ashiato-collector-dev-0.0.1-dev.20261102.apk`）。このとき自分が同じ `collector-android` で `sign-apk.sh --self-test`（gradle）を並べて走らせていた。単独で走らせ直すと rc=0。実装の不具合とは見ず、指摘にしない。

実測: **検証コマンドの rc と本数は全部一致**。ただし緑のまま残る隙間が 4 件（R1〜R4）。うち R2 は `[x]` の 3.3 が名指しした Scenario を試験が観測していない。

## 手ごとの結果

- 手 1: 固定値の独立した再計算 —— 差分で足された 40〜64 桁の値は、workflow の action の pin 2 つ（`actions/checkout@fbc6f399…` = v5、`actions/setup-java@c5195efe…` = v4.7.1）と試験の仮の commit（`0123…`・`1111…`・`2222…`）だけ。pin は `git ls-remote https://github.com/actions/checkout refs/tags/v5` と `…/setup-java 'refs/tags/v4*'` で独立に一致を確かめた。ハッシュを固定する試験は無い
- 手 2: ガードを壊す（どれも戻し、`git status --porcelain` と `git diff` が前と同じことを確かめた）
  - workflow の形: `label.yml` の `environment: release` を消す・plan の job に鍵の secrets を足す・`needs: plan` を消す・`on.push.tags` の workflow を足す・`ci.yml` から `label.sh --self-test` を消す・`number.yml` の `prune` / `!= 'pruned'` の条件 / `continue-on-error` を消す・apply の run を `gh release create` の直書きにする、の 9 つは、どれも `check-guards.sh workflows` が rc=1 で名指しした。`label.sh` の apply から `approvals` を外すと `check-guards.sh workflows` が rc=1、plan から `check-vulns.sh --number` を外すと `check-vulns-wiring.sh` が rc=1
  - 新しい検査の本体: `check-released-migrations.sh` の候補の検査から「前の番号の移行が候補に無い」の判定を外すと `--self-test` が rc=1、「中身が違う」の判定を外すと rc=1。`check-contract-version.sh` の候補の検査で記録のタグを全部「古い側」にすると rc=1（受け入れてしまう向きの誤りは捕まる）。全部「新しい側」にすると rc=0（候補より古い番号と版を上げて欄を変えた正しい候補を断る向き。安全な側の誤りなので指摘にしない）
  - 0 件で緑: `check-vulns.sh --number` に、許諾の一覧の見出しが `rust-std` と `(gms の中の第三者)` だけの 4 つの配布物を渡すと rc=0・`配る物に入る依存 0 件を検査`。単独では 0 件で緑になる。ただし `label.sh plan` は同じ置き場で先に `check-artifacts.sh` を走らせ、その自己試験に Scenario「部品を失った依存の一覧（rust-std だけ・…）の配布物は、公開しない」（`check-artifacts.sh:584`。自己試験 rc=0）があるので、指摘にしない
- 手 3: `check_scenarios.py` は rc=0。印の先の中身は `label.sh` の自己試験の 540〜700・775〜812・926〜940 行付近、`number.sh` の自己試験の消す手順（417〜503 行）、`crates/update-check` の st62_ の試験を読んだ。そこから R2・R3・R4。ほかの Scenario の印の先は読んでいない
- 手 4: 本人の決定の値を壊して確かめた（どれも戻した）
  - Q2・D19 の 90 日・91 日 —— 壊しても通る（R2）
  - Q11（消す手順は変数を見ない）: `prune` の頭に `ASHIATO_LABELS_OPEN` の関門を足すと `number.sh --self-test` rc=1
  - Q5（ベータ版も一緒に動く）: apply の `move_labels+=(beta)` を消すと `label.sh --self-test` rc=1（`正式版がベータ版を追い越すと、…` で落ちる）
  - Q4（前の番号へも動かせる）: apply で前の番号へ戻すと落ちるようにすると rc=1（`正式版のラベルを前の番号へ戻せる` で落ちる）
  - Q8（期限の切れた例外は効かない）: `check-vulns.py` の `effective_exceptions` で期限を見ないようにすると `check-vulns.sh --self-test` rc=1（`期限の切れた例外は効かない` で落ちる）
  - Q1・Q9 は値を変える変異を走らせていない（自己試験の Scenario `初めてのラベルで、署名していない APK に正式な鍵の署名を足す`・`ラベルの無い公開リリースを下書きへ戻し、記録のタグを残す` の中身を読んだだけ）
- 手 5: `[x]` の検証コマンドは全部実在し rc=0（上の表）。`cargo test --test` 型は無い
- 手 6: R1・R3
- 手 7: 該当なし（`python3 scripts/plan_fix.py pending openspec/changes/st62-promote-labels` が `[]`）

## R1. 取り下げの run は判定の job で配布物・凍結・脆弱性の検査を通さないと進まない。勧告の出た版を取り下げられない
- 成果物: `.github/workflows/label.yml` / `tools/release/label.sh` / `openspec/changes/st62-promote-labels/design.md` D17 / `specs/distribution/spec.md`
- 根拠: 実装は設計どおり。design D17 の表は `plan <op> <label> <number>` を op に依らず「D12 の変数・D16・D2・D5・…」とし、tasks 5.1 も `plan <move|retract>` を同じ順で書く。spec（286 行付近）は「判定が落ちたら承認の job を始めない」とする。`label.yml` の job `plan` は `op` に依らず `label.sh plan "$OP" "$LABEL" "$NUMBER"` を走らせ、取り下げを書く job `apply` は `needs: plan`。
  実測: `label.sh` の自己試験の偽の配布元（記録のタグ `v0.2.5` と、ラベルの行が空の公開リリース `v0.2.5`。Scenario「ラベルの無い公開リリースを下書きへ戻し、記録のタグを残す」と同じ形）で、`LABEL_FAKE_FAIL=tools/check-vulns.sh` にして `plan retract official 0.2.5` を走らせると rc=1・`NG: 配る物に入る依存の脆弱性の検査に落ちた`（落とさなければ rc=0）。試しの写し（`tools/release/label-probe.sh`）は走らせた後に消し、`git status --porcelain` と `git diff` が前と同じことを確かめた。
  design.md:116 は「今の確認から外すには取り下げ（D14）を使う」とする。外したい番号のうち、その番号の依存に勧告が出たもの・凍結の検査がその番号を断るものは、判定の job が落ちて承認の job まで届かない。取り下げで使わない入力 `label` も必須になっている
- kind: conflict
- 提案: 取り下げの判定は、変数と番号の形と公開リリースのラベルの行だけを見る（D16・D2・D5 を通さない）よう design D17・spec を直す。あわせて「脆弱性の検査が落ちる番号も取り下げの判定を通る」の Scenario と自己試験を足す
- 処置: fixed D21 仮
- 判定: ADDRESSED（re-review 1 @15eee4a0f4721a05a9e6cb572337609de14f021b）
- 判定: ADDRESSED（re-review 2 @cdc5a532632a938f75b6fa964d67bffe5ff2e330）
- 判定: ADDRESSED（re-review 3 @9f2a264162009b32ab86250c3df119f05d950944）
- 判定: ADDRESSED（re-review 4 @78aaf2982e1d3ba10dbe0a7e2e15a17d56a0e2e8）

## R2. 本人の決めた 90 日（ラベルの判定）と 91 日（消す手順）は試験で固定されていない。余白の Scenario の試験は 89.5 日前を見ている
- 成果物: `tools/release/number.sh` / `tools/release/label.sh`
- 根拠: `number.sh` の自己試験の `ago '90 days 12 hours'`（465 行）は、GNU date が「90 日前の 12 時間後」と読む。`now_s=2026-12-04T00:00:00Z` から `2026-09-05T12:00:00Z`（89.50 日前）になる（`date -u -d "$now_s - 90 days 12 hours"` で実測）。spec の Scenario「90 日を過ぎて 91 日を過ぎていない番号の下書きは、余白の間は消さない」の GIVEN（90 日と 12 時間前）を観測していない。
  壊して確かめた: `number.sh` の `PRUNE_AFTER_SECONDS` を `91 * 86400` → `90 * 86400` にしても `number.sh --self-test` は rc=0。`label.sh` の `EXPIRE_SECONDS` を `90 * 86400` → `30 * 86400` にしても `label.sh --self-test` は rc=0（試験の日時は 1 日前・91 日前・92 日前・120 日前だけ）。どちらも戻して前と同じことを確かめた。
  91 日が 90 日以下になると、承認の後の判定（90 日まで通す）を通った書き込みの途中で配布物が消えうる（spec 600 行の 1 日の余白）。Q2 の「90 日」は本人の答え
- kind: technical
- 提案: 余白の試験の日時を `date -u -d "$now_s - 90 days - 12 hours"`（実測で `2026-09-04T12:00:00Z` = 90.5 日前）にする。`label.sh` に「89 日前の番号にはラベルを付けられる」の試験を足し、90 日の下限も固定する
- 処置: fixed D19
- 判定: ADDRESSED（re-review 1 @15eee4a0f4721a05a9e6cb572337609de14f021b）
- 判定: ADDRESSED（re-review 2 @cdc5a532632a938f75b6fa964d67bffe5ff2e330）
- 判定: ADDRESSED（re-review 3 @9f2a264162009b32ab86250c3df119f05d950944）
- 判定: ADDRESSED（re-review 4 @78aaf2982e1d3ba10dbe0a7e2e15a17d56a0e2e8）

## R3. `--repo` は gh の宛先だけを変え、記録のタグの読み書き（git）は `origin` に向く。11.1 の手順のとおり手元から `--repo <使い捨て>` で走らせると、本物の配布元を読み、条件がそろえば本物へ書く
- 成果物: `tools/release/label.sh` / `openspec/changes/st62-promote-labels/tasks.md` 11.1 / `docs/release.md`
- 根拠: `label.sh:11` は `REMOTE="${ASHIATO_LABEL_REMOTE:-origin}"`。`--repo` は `GH_REPO` だけを export する（966〜971 行）。`remote_ref_commit`（`git ls-remote "$REMOTE"`）と apply の `git push -q "$REMOTE" "refs/tags/$release_tag"` は `--repo` を見ない。この worktree の `git remote -v` は `origin https://github.com/rai-256/ashiato.git`。
  `ASHIATO_LABEL_REMOTE` を書いているのは `label.sh:11` と design.md:168 だけで、`docs/release.md` にも tasks 11.1 にも無い（`grep -rn ASHIATO_LABEL_REMOTE tools docs .github openspec/changes/st62-promote-labels`）。
  Scenario「ラベルの操作のスクリプトは、渡したリポジトリにだけ要求を出す」の試験（`label.sh` 813〜814 行）は、偽の gh が受けた `GH_REPO` だけを見る。同じ run の記録のタグの push は `origin`（使い捨ての bare）へ出ており、試験はそれを宛先として数えていない。
  今の本物の配布元: `git ls-remote origin 'refs/tags/build-*' 'refs/tags/v*'` は rc=0 で 0 行、`git ls-remote origin refs/heads/main` は rc=0 で 1 行。今 11.1 を手順どおりに走らせると「番号が無い」で止まる。
  `number.yml` が本物の配布元に `build-<番号>` を作った後なら、判定は本物のタグと本物の main と、使い捨ての下書き（同じ commit を写した説明文）で通る。そのあと記録のタグ `v<番号>` を本物の配布元へ push する（ルールセットは 11.5 のとおりまだ無い）。記録のタグは「消さない」決まり（spec 103 行）で、凍結と契約の検査はそれを配ったリリースとして数え始める。
  逆に `ASHIATO_LABEL_REMOTE` を使い捨てに向けても、11.1 の使い捨てのリポジトリには main が無い（main を入れるのは 11.2）ので、`refs/remotes/<remote>/main` の祖先の確かめで止まる。11.1 は書いてある手順のままでは通らない
- kind: irreversible
- 提案: `--repo` を渡したら git の配布元も `https://github.com/<repo>.git` にする（か、`origin` の URL が `--repo` と違えば何もせずに止まる）。試験は push の宛先も `--repo` と突き合わせる。11.1 の手順に、使い捨てのリポジトリへ main と `build-<番号>` を入れることを書く
- 処置: fixed D22 仮
- 判定: ADDRESSED（re-review 1 @15eee4a0f4721a05a9e6cb572337609de14f021b）
- 判定: ADDRESSED（re-review 2 @cdc5a532632a938f75b6fa964d67bffe5ff2e330）
- 判定: ADDRESSED（re-review 3 @9f2a264162009b32ab86250c3df119f05d950944）
- 判定: ADDRESSED（re-review 4 @78aaf2982e1d3ba10dbe0a7e2e15a17d56a0e2e8）

## R4. 更新の確認の試験の「`<番号>-build` の名前」が、実際に置く名前の組と違う
- 成果物: `crates/update-check/src/lib.rs`（`st62_build_assets`）/ `St62UpdateCheckTest.kt`
- 根拠: 試験の名前は `server-…-build-windows-x86_64.zip`・`collector-windows-…`・`collector-…-build.apk`・`ashiato-setup-…-build-windows-x86_64.exe` の 4 つ（(b) はさらに `collector-dev-0.2.1-build.apk`）。`number.sh` の `expected_names`（60〜68 行）と `label.sh` の `public_names` は `server-…-build-linux-x86_64.tar.gz` と `collector-…-build-unsigned.apk` を持ち、`ashiato-setup-…exe` は持たない。spec の (b) の GIVEN は「`0.2.1-build` の名前の 5 つ」。
  壊して確かめた: 試験の名前を `expected_names` の 5 つに差し替えても `cargo test -p ashiato-update-check st62_` は 2 passed（結論は実際の名前でも成り立つ）。`-build` を外すと 2 failed（rc=101。試験は空振りでない）。どちらも戻して前と同じことを確かめた。Kotlin の試験の名前は読んだだけで、差し替えては走らせていない
- kind: technical
- 提案: 試験の名前を `number.sh` の `expected_names` と同じ 5 つ（(a) は `public_names` の 4 つ）にする
- 処置: fixed 8.1
- 判定: ADDRESSED（re-review 1 @15eee4a0f4721a05a9e6cb572337609de14f021b）
- 判定: ADDRESSED（re-review 2 @cdc5a532632a938f75b6fa964d67bffe5ff2e330）

## code-verify の結論
- 結論: 不一致（4 件。R1・R2・R3・R4）。検証コマンドの rc と本数は全部一致したが、R2 は `[x]` の 3.3 が名指しした Scenario を試験が観測していない。ほかは緑のまま残る隙間（R1 取り下げが判定の検査で止まる・R3 `--repo` が git の宛先を変えない・R4 試験の名前が実際の名前と違う）
- 確かめた範囲: tasks 1.1〜10.1 の検証コマンドを全部（cargo・gradle・actionlint（docker）・check_scenarios を含む）走らせた。workflow の形と配線のガードを 11 通り、候補の凍結・契約の検査の本体を 4 通り壊した。`check-vulns.sh --number` を見出し 0 件で走らせた。90/91 日の定数と Q4・Q5・Q8・Q11 の決定と、更新の確認の試験の名前を書き換えて走らせた。自己試験の偽の配布元で取り下げの判定を走らせた。action の pin と本物の配布元のタグを ls-remote で読んだ。plan_fix の pending を見た（空）
- 見ていない範囲: 本物の GitHub（ルールセット・Environment の承認・`draft: true` に戻す振る舞い・workflow の token での `label.yml` の通し）は 11.1〜11.6 の人間の確認待ちのまま。`label.yml` を同時に 2 本起こしたときのラベルの行の取り合い（`concurrency` が無い）は走らせていない。Kotlin の試験の変異と、Q1・Q9 の値の変異は走らせていない。`label.sh` / `number.sh` の自己試験のうち上に挙げた行の外の Scenario は、印の先の中身を読んでいない

## security review（cea2252..e7a7478）

見た経路:
- `label.yml` workflow_dispatch（op・label は choice、number は自由文字列）→ env で `label.sh` へ（run に埋め込まない）→ `check_number` が `^[0-9]+\.[0-9]+\.[0-9]+$` で弾く（label.sh:23-25, 109。apply/retract も同じ）（3）
- `label.yml` apply → Environment `release`（承認・配る枝は main）→ 署名の secrets（`ASHIATO_SIGNING_*`）→ `sign-apk.sh`。secrets は apply の step にだけ渡り、plan には無い（label.yml:36-48, 76-80）（3）。branch 規則の検査 `check-guards.sh environments` の開きすぎの判定は自己試験で確かめた（4）
- `label.yml` plan → `contents: write` の token（Environment なし）→ 作業木は dispatch で選んだ ref の `label.sh`（checkout に `ref:` も job に `if: github.ref` も無い）→ R5（3）
- 下書き `build-<番号>` の配布物 → `gh release download` → 署名 → `check-artifacts.sh apk-same`・`--expect-commit` → 公開リリースへ upload（label.sh:327-358）（2）
- 公開リリースの説明文（書く権限の人が書ける）→ `numbers_of_label` は `^ashiato-labels:` の行を `grep -wF` で読み、タグは `^v[0-9.]+$` に絞る（label.sh:70-82）。シェル・正規表現へそのまま入る値は無い（3）
- `number.yml` prune → 消す対象は `build-<数字.数字.数字>` の下書きで記録のタグ `v<番号>` の無いものだけ（number.sh prune）。公開リリースと記録のある番号には届かない（3）
- token の受け渡し: `GIT_CONFIG_*` の env で git にだけ渡し、checkout は `persist-credentials: false`（label.yml:34, 45-48）（2）
- `crates/update-check` と Kotlin の追加は試験だけ（本体の変更なし）（2）

安全の決め手: 署名の鍵は Environment `release` の job（apply）にしか渡らず、その Environment は配る枝を main だけに限る（GitHub 側の設定。`check-guards.sh environments` が `release` の branch 規則に main 以外があれば落ちる）—— 確かさ 4（`tools/release/check-guards.sh --self-test` rc=0。「Environment の開きすぎを通した」の変異を含む）。ただし本物の配布元の Environment の設定そのものは未証明（11.x の人間の確認待ち）。鍵ではなく **ルールセットの例外（GitHub Actions）を持つ token** については、この決め手が効かない（R5）
見ていない範囲: 本物の GitHub での workflow_dispatch の ref の選び方・ルールセットの例外の実際の挙動（走らせていない）。`check-vulns.py` の osv.dev への問い合わせの中身（既存の送信先で、差分は対象の絞り込み）。`label.sh` の自己試験の偽 gh の外の経路

## R5. 判定の job（plan）は承認なしに、dispatch で選んだ任意の枝のコードを、ルールセットの例外になる `contents: write` の token で走らせる
- 成果物: .github/workflows/label.yml
- 根拠: `label.yml:27-48` の plan は `environment` を持たず `permissions: contents: write`、checkout は `ref:` なし（= dispatch で選んだ ref の `GITHUB_SHA`）、job に `if: github.ref == 'refs/heads/main'` も無い（`grep -c 'github.ref' .github/workflows/label.yml` → 0）。走るのはその ref の `tools/release/label.sh` で、これは workflow のファイルではないので、変えるのに Workflows の権限は要らない。docs/release.md:101 のとおりルールセットの例外は GitHub Actions（全 workflow の token）なので、この token は `v*`・`build-*` の作成・削除・付け替えの規則を越え、公開リリースの配布物と説明文（ラベルの行）も書ける。D13 の Environment `release` の承認（本人）を通らずに、記録のタグを打つ・ラベルを動かす・公開の配布物（署名の無い Windows の zip を含む）を差し替える経路になる。`check-guards.sh workflows` はこの形を通す（rc=0 を実行して確かめた）。差分の前は、書く権限の token を持つ job は main の commit だけを走らせていた（number.yml は main の workflow_run の head_sha、nightly の publish は main に限る Environment）。なお §3.1 のエージェントの資格情報は Actions の書き（dispatch）を持たず、Workflows の書きは持つので、エージェントにとっては既存の経路（PR の workflow の書き換え）と同じ高さで、新たに届くのは「Actions の書きを持ち、Workflows の書きを持たない資格情報」から（確かさ 3。本物の dispatch は走らせていない）
- kind: technical
- 提案: plan の job に `if: github.ref == 'refs/heads/main'` を置く（apply は Environment の枝の規則で既に main に限られる）。`check-guards.sh workflows` の `label_workflow` で、plan にこの条件があることを見る
- 処置: fixed D4
- 判定: ADDRESSED（re-review 1 @15eee4a0f4721a05a9e6cb572337609de14f021b）
- 判定: ADDRESSED（re-review 2 @cdc5a532632a938f75b6fa964d67bffe5ff2e330）
- 判定: ADDRESSED（re-review 3 @9f2a264162009b32ab86250c3df119f05d950944）

## /code-review（cea2252..46581e2）

見た: Claude Code の組み込みの `/code-review`（6 件）。写しは scripts/code_review_record.py

## R6. 取り下げ（op=retract）も、承認の前に move 用の判定をすべて通らないと進めない。plan の job は op に関わらず `label.sh plan` を呼び、plan() の中は op で分かれず、ASHIATO_LABELS_OPEN・下書きの 5 つの配布物の検査・凍結と契約・`check-vulns.sh --number` を全部要求する。apply は needs: plan なので、plan が落ちると取り下げは走らない。Fix: retract では plan を軽い確かめ（番号の形・公開リリースの有無・ラベルの行が空か）に分けるか、plan の job で op=retract のときは配布物と脆弱性の検査を飛ばす。
- 成果物: .github/workflows/label.yml:38
- 根拠: 公開済みの v0.4.1（ラベル無し）に入っている依存に新しい勧告が出て、取り下げたい。label.yml を op=retract で起こすと、plan の check-vulns.sh --number が rc=1 になり job が落ちる。apply（retract）は起動せず、脆弱な版は公開されたままになる。取り下げが一番要る場面で取り下げられない。（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D21 仮
- 判定: ADDRESSED（re-review 1 @15eee4a0f4721a05a9e6cb572337609de14f021b）
- 判定: ADDRESSED（re-review 2 @cdc5a532632a938f75b6fa964d67bffe5ff2e330）
- 判定: ADDRESSED（re-review 3 @9f2a264162009b32ab86250c3df119f05d950944）

## R7. 下書きの説明文に `ashiato-built-at:` の行が無いと、90 日の期限の確かめを丸ごと飛ばす。行が無いのは、この change より前（ST61）に作った下書きと、place が既にある下書きへ配布物を足した場合。place が built-at を書くのは create のときだけ。number.sh prune も行が無い下書きを消さないので、こうした番号は何日経ってもラベルを付けられる。Fix: 行が無いときは断るか、印 build-<番号> の commit の日時か下書きの作成日時を代わりに使う。
- 成果物: tools/release/label.sh:137
- 根拠: ST61 で作った build-0.2.1 の下書きに、number の run を走らせ直して -build 名の配布物を足す（built-at の行は付かない）。200 日後に `label.sh plan move official 0.2.1` を走らせると、90 日の判定を通ってラベルが付く。D19 の「90 日を過ぎた番号にはラベルを付けない」が破られる。（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D19
- 判定: ADDRESSED（re-review 1 @15eee4a0f4721a05a9e6cb572337609de14f021b）
- 判定: ADDRESSED（re-review 2 @cdc5a532632a938f75b6fa964d67bffe5ff2e330）
- 判定: ADDRESSED（re-review 3 @9f2a264162009b32ab86250c3df119f05d950944）
- 判定: ADDRESSED（re-review 4 @78aaf2982e1d3ba10dbe0a7e2e15a17d56a0e2e8）

## R8. 前の公開リリースからラベルを外す手順で、一覧の読み込みの失敗を握りつぶしている。`mapfile -t held < <(numbers_of_label ...)` はプロセス置換なので、中の gh release list/view が落ちて die しても apply は止まらず、held が空のまま進む。新しい番号にはラベルが付き、前の番号からは外れない。その後 verify_labels が「official が 2 つ」で落ちるが、その時点で書き込みは全部済んでいる。Fix: 一覧はコマンド置換で一度変数に受け、失敗なら die してから配列にする（`list=$(numbers_of_label "$name") || die ...`）。
- 成果物: tools/release/label.sh:392
- 根拠: official を 0.2.5 から 0.2.6 へ動かす途中で、GitHub API が一時的に 502 を返す。v0.2.6 にラベルが付いた後、held が空になり v0.2.5 の official が残る。verify_labels が落ちて run は赤になるが、配布元では official を持つ公開リリースが 2 つある状態のまま止まる。（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D17
- 判定: ADDRESSED（re-review 1 @15eee4a0f4721a05a9e6cb572337609de14f021b）
- 判定: ADDRESSED（re-review 2 @cdc5a532632a938f75b6fa964d67bffe5ff2e330）
- 判定: ADDRESSED（re-review 3 @9f2a264162009b32ab86250c3df119f05d950944）
- 判定: ADDRESSED（re-review 4 @78aaf2982e1d3ba10dbe0a7e2e15a17d56a0e2e8）

## R9. `--repo <owner/repo>` は GH_REPO だけを差し替え、git の宛先は REMOTE（既定は origin）のまま残る。そのため印 build-<番号> と記録のタグの読みや push（remote_ref_commit・git push）は、gh が書くリポジトリと別の場所へ行く。Fix: --repo のときは REMOTE も `https://github.com/<repo>` に合わせるか、手元の origin と --repo が違えば断る。
- 成果物: tools/release/label.sh:968
- 根拠: 手元が rai-256/ashiato2 の clone で、`label.sh --repo rai-256/ashiato apply official 0.4.1` を走らせる。build-0.4.1 と v0.4.1 は ashiato2 の origin で読んで push し、リリースは ashiato に作る。記録のタグとリリースが別のリポジトリに分かれて書かれる。（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D22 仮
- 判定: ADDRESSED（re-review 1 @15eee4a0f4721a05a9e6cb572337609de14f021b）
- 判定: ADDRESSED（re-review 2 @cdc5a532632a938f75b6fa964d67bffe5ff2e330）
- 判定: ADDRESSED（re-review 3 @9f2a264162009b32ab86250c3df119f05d950944）
- 判定: ADDRESSED（re-review 4 @78aaf2982e1d3ba10dbe0a7e2e15a17d56a0e2e8）

## R10. 判定の要約の「効いている例外」に、この番号の検査で実際に使った行ではなく、osv-scanner.toml の期限内の行を全部出している。承認する人は、どの例外がこの番号を通したのかを要約から読み取れない。check-vulns.py --number は「== 効いた例外」を出しているが、label.sh はその出力を >/dev/null で捨てている。Fix: check-vulns.sh --number の「== 効いた例外」の節を要約に写す。
- 成果物: tools/release/label.sh:173
- 根拠: 表に期限内の例外が 5 行あり、番号 0.4.1 の配る物に当たるのは 1 行だけ。要約には 5 行全部が出るので、承認者は 1 行だけが効いたことを判断できないまま承認する。（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D17
- 判定: ADDRESSED（re-review 1 @15eee4a0f4721a05a9e6cb572337609de14f021b）
- 判定: ADDRESSED（re-review 2 @cdc5a532632a938f75b6fa964d67bffe5ff2e330）
- 判定: ADDRESSED（re-review 3 @9f2a264162009b32ab86250c3df119f05d950944）
- 判定: ADDRESSED（re-review 4 @78aaf2982e1d3ba10dbe0a7e2e15a17d56a0e2e8）

## R11. apply の local 宣言で `release_tag="v$1"` と書いているが、$1 は番号でなくラベル（official・beta）。直後に `release_tag="v$number"` で上書きしているので今は害が無い。ただ、間に release_tag を使う行が入ると `vofficial` というタグを読むことになる。Fix: 宣言での初期化をやめる（`release_tag=` だけにする）。
- 成果物: tools/release/label.sh:292
- 根拠: 宣言と再代入の間に release_tag を使う確かめを足すと、存在しない vofficial を読み、リリースが無いと判定される。（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D17
- 判定: ADDRESSED（re-review 1 @15eee4a0f4721a05a9e6cb572337609de14f021b）
- 判定: ADDRESSED（re-review 2 @cdc5a532632a938f75b6fa964d67bffe5ff2e330）
- 判定: ADDRESSED（re-review 3 @9f2a264162009b32ab86250c3df119f05d950944）
- 判定: ADDRESSED（re-review 4 @78aaf2982e1d3ba10dbe0a7e2e15a17d56a0e2e8）

## final review（cea2252..2352410）

見た: SDD の final reviewer（requesting-code-review の code-reviewer.md）。差分をファイルごとに読み、`label.sh --self-test`・`number.sh --self-test`・`check-guards.sh --self-test` を走らせた（3 本とも rc=0、作業木は変わらず）。check-contract-version.sh・check-artifacts.sh・version.sh・notices.sh は流し読み。結論は With fixes（Critical 0・Important 1・Minor 6）。R1〜R11 の処置は妥当と判断。申し送り（docs/handoff/ST62.md）は開始時から増えていない

## R12. ラベルの workflow に `concurrency` が無く、承認を続けて押すとラベルの操作が並んで走り、配布元のラベルの行が食い違う
- 成果物: `.github/workflows/label.yml` / `tools/release/check-guards.sh`（`label_workflow`）
- 根拠: `grep -n concurrency .github/workflows/label.yml` は 0 行。apply の手順 4 は説明文を読み → 書き換え → `gh release edit --notes`（`tools/release/label.sh` の `edit_label_line`）で、その後に `numbers_of_label` で他の番号からラベルを外す。承認待ちの run が 2 本あり続けて承認すると並んで走る。`move official 0.4.1` と `move official 0.4.2` が並ぶと互いに相手からラベルを外し official が 0 本になりうる。`move official`（D11 で beta も動く）と `move beta` が並ぶと同じ説明文を両方が書き、片方の書き換えが消える。`retract` と同じ番号への `move` が並ぶとラベルを付けたリリースが下書きへ戻りうる。`verify_labels` は最後に落ちるが書き込みは済んでいる。spec・design はこの点に触れていない（計画の抜け）。code-verify の「見ていない範囲」にも挙がっていた
- kind: technical
- 提案: workflow か apply の job に `concurrency: { group: label, cancel-in-progress: false }` を置く。`check-guards.sh` の `label_workflow` でこの形を見て、消した形を落とす自己試験を足す
- 処置: fixed D4
- 判定: ADDRESSED（re-review 2 @cdc5a532632a938f75b6fa964d67bffe5ff2e330）
- 判定: ADDRESSED（re-review 3 @9f2a264162009b32ab86250c3df119f05d950944）

## R13. `docs/release.md` の verify-labels の説明が実装と違う（記録のタグとの突き合わせはしていない）
- 成果物: `docs/release.md`
- 根拠: `docs/release.md:138` は「公開リリースの説明文の行 `ashiato-labels:` と記録のタグ `v<番号>` が合うことを見る」と書く。`tools/release/label.sh` の `verify_labels`（277〜299 行）は数（official は 0 か 1・beta は 1 つまで）だけを見て記録のタグを読まない。design の Risks も「数の食い違いだけを見る」。あわせて task-10 の F4（書いた後に手元で配布物を取り寄せて検査する手順が消えた）も同じ節
- kind: technical
- 提案: 文書を実装に合わせる（数の決まりだけを見る、と書く）
- 処置: fixed D4
- 判定: ADDRESSED（re-review 2 @cdc5a532632a938f75b6fa964d67bffe5ff2e330）
- 判定: ADDRESSED（re-review 3 @9f2a264162009b32ab86250c3df119f05d950944）

## R14. 取り下げ（retract）は承認の後に `ASHIATO_LABELS_OPEN` を見直さず、書いた後に `verify_labels` も走らせない。move と振る舞いが揃っていない
- 成果物: `tools/release/label.sh`
- 根拠: move は apply の中で `( plan move … )` を走らせ直すので変数を見直す。`retract`（`label.sh` 302〜321 行）は守りの確かめ 3 つの後すぐ書き、変数は承認の前の plan_retract でしか見ない。spec 322 行は「判定の段で」止めるとするので違反ではなく、取り下げは配る物を減らすだけなので害は小さい。apply の job では retract の step にも署名の secrets が env で渡る（使わない）
- kind: technical
- 提案: retract の書く前にも変数を見直し、書いた後に `verify_labels` を走らせる（か、揃えない理由を design に書く）
- 処置: fixed D14
- 判定: ADDRESSED（re-review 2 @cdc5a532632a938f75b6fa964d67bffe5ff2e330）
- 判定: ADDRESSED（re-review 3 @9f2a264162009b32ab86250c3df119f05d950944）
- 判定: ADDRESSED（re-review 4 @78aaf2982e1d3ba10dbe0a7e2e15a17d56a0e2e8）

## R15. 消す手順（prune）は読めない下書きを黙って飛ばす（task-3 F3 の残り）
- 成果物: `tools/release/number.sh`
- 根拠: `number.sh:178` の `view=$(gh release view …) || continue` と `number.sh:185` の `built=$(date …) || continue` は、読めない・日時を解せない下書きを数えずに飛ばす。D20 は落ちたことを注釈と要約に出すとしており、読めない状態が続くと誰も気づかない。消さない側に倒れているので害は小さい
- kind: technical
- 提案: 読めない下書きを `prune_failure` に回して注釈と要約に出す
- 処置: fixed D20
- 判定: ADDRESSED（re-review 2 @cdc5a532632a938f75b6fa964d67bffe5ff2e330）

## R16. 更新の確認の st62 試験に陽性の対照が無い（task-8 F1 の残り）
- 成果物: `crates/update-check/src/lib.rs`（st62 の試験）/ `St62UpdateCheckTest.kt`
- 根拠: `-build` の無い同じ形の名前なら `latest` が見つかる、という対照が無い。名前の形がずれてどの名前も版に読めなくなっても試験は緑のままで、「`-build` の名前を候補にしない」ことを確かめなくなる
- kind: technical
- 提案: 同じ組で `-build` を外した名前なら版が見つかることを確かめる対照を足す（Rust と Kotlin の両方）
- 処置: fixed 8.1
- 判定: ADDRESSED（re-review 2 @cdc5a532632a938f75b6fa964d67bffe5ff2e330）

## R17. `check-guards.sh` の `label_workflow` が許す if の行が広く、コマンド置換を通す（task-9 F1 の残り）
- 成果物: `tools/release/check-guards.sh`
- 根拠: `label_workflow` の if の行の許し方 `if \[\[ [^;&|]* \]\]; then` は `if [[ $(gh release create …) ]]; then` を通す。run の直書きを禁じる検査の抜け道になる
- kind: technical
- 提案: `"\$[A-Z_]+" == [a-z]+` 程度に狭め、コマンド置換を含む if を落とす自己試験を足す
- 処置: fixed 9.1
- 判定: ADDRESSED（re-review 2 @cdc5a532632a938f75b6fa964d67bffe5ff2e330）
- 判定: ADDRESSED（re-review 3 @9f2a264162009b32ab86250c3df119f05d950944）

## R18. 凍結と契約の候補の検査に、自己試験が通らない分岐がある（task-1 F2・F3 の残り）
- 成果物: `tools/check-released-migrations.sh` / `tools/check-contract-version.sh`
- 根拠: 候補の移行が新しい側に無い場合の分岐（`check-released-migrations.sh`）と、契約で記録のタグが候補より前にある場合の分岐（`check-contract-version.sh`）を、どの自己試験も通していない。code-verify は受け入れる向きの誤りが捕まることを確かめているので害は小さい
- kind: technical
- 提案: 2 つの分岐を通す Scenario と自己試験を足す
- 処置: fixed 1.1
- 判定: ADDRESSED（re-review 2 @cdc5a532632a938f75b6fa964d67bffe5ff2e330）

## final review（cea2252..2cc1291）

見た: SDD の final reviewer（requesting-code-review の code-reviewer.md）の 2 回目。直しの範囲（2352410..2cc1291、11 ファイル）は全部読み、ブランチ全体は 3 回に分けて読んだ（`check-vulns.py` の本体・`version.sh`・`check-vulns-wiring.sh`・`docs/handoff/*` は読んでいない）。`label.sh`・`number.sh`・`check-guards.sh`・`check-released-migrations.sh`・`check-contract-version.sh` の `--self-test` は rc=0。`cargo test -p ashiato-update-check st62` は 3 本・gradle `*St62UpdateCheckTest*` は tests=3 failures=0。作業木は変わらず。R12〜R18 の直しに回帰は見つからなかった。結論は With fixes（Critical 0・Important 3・Minor 4）。申し送り（docs/handoff/ST62.md）は開始時から増えていない

## R19. `check-guards.sh` の `label_workflow` は label.sh を呼ぶ行を前方一致でしか見ず、後ろに付けたコマンドとコマンド置換を通す（R17 の直しの残り）
- 成果物: `tools/release/check-guards.sh`
- 根拠: `tools/release/check-guards.sh:195` は `line.startswith("tools/release/label.sh ")` だけで許す。reviewer の実測（一時 dir に label.yml を写して書き換え、`CHECK_GUARDS_ROOT` を向けて `check-guards.sh workflows`）で、`tools/release/label.sh plan "$OP" "$LABEL" "$NUMBER"; gh release create v1` と `tools/release/label.sh retract "$(gh release create v1)"` がどちらも rc=0。判定の job は `contents: write` の token を持つ（R5）。R17 が塞いだ if の行と同じ抜け道が呼ぶ行に残る
- kind: technical
- 提案: 呼ぶ行を `re.fullmatch(r'tools/release/label\.sh (plan "\$OP" "\$LABEL" "\$NUMBER"|apply "\$LABEL" "\$NUMBER"|retract "\$NUMBER")', line)` 程度の完全一致で見る（実際の label.yml の行に合わせる）。後ろにコマンドを付けた写しとコマンド置換の写しを落とす変異試験を 2 つ足す
- 処置: fixed D4
- 判定: ADDRESSED（re-review 3 @9f2a264162009b32ab86250c3df119f05d950944）

## R20. `docs/release.md` の手順 5（R13 の直しで足した、公開した配布物を手元で確かめる手順）は、書いたとおりに走らせると必ず落ちる
- 成果物: `docs/release.md`
- 根拠: `docs/release.md:139-145` は `check-artifacts.sh "$dir" --channel <release|beta> …` を `--allow-debug-key` なしで示す。`tools/release/check-artifacts.sh:416-422` はこのとき `ASHIATO_EXPECT_CERT_SHA256` が空なら `die "APK の署名の指紋が期待値と違う"`、apksigner が無ければ `die "apksigner が無い"`。文書はどちらも渡していない・書いていない。文書どおりに確かめた人が、配布物が壊れていると誤解する
- kind: technical
- 提案: コード片に `ASHIATO_EXPECT_CERT_SHA256=<正式な鍵の指紋>` を付け、指紋の求め方（文書の既存の節を指す）と Android SDK（apksigner）が要ることを書く
- 処置: fixed 10.1
- 判定: ADDRESSED（re-review 3 @9f2a264162009b32ab86250c3df119f05d950944）

## R21. 配布元の下書きから配布物を消す `number.sh` の自己試験が CI で走らない
- 成果物: `.github/workflows/ci.yml`
- 根拠: `grep -n number.sh .github/workflows/ci.yml` は 0 行（base の cea2252 も 0 行で、ST61 からの抜け）。このブランチは `tools/release/number.sh` に prune（本物の配布元の下書きを消す）を足し、R2・R15 の試験もこの自己試験にしか無い。tasks.md 3.2・3.3 の検証コマンドとしてだけ走る。後の変更で壊れても CI が気づかない
- kind: technical
- 提案: ci.yml の `version.sh --self-test` の隣に `./tools/release/number.sh --self-test` を 1 行足す（jq・git だけで数秒）
- 処置: fixed 9.1
- 判定: ADDRESSED（re-review 3 @9f2a264162009b32ab86250c3df119f05d950944）

## R22. R12 で足した workflow 単位の `concurrency` の副作用（待ちは 1 本だけ・後から起こすと前の待ちが消える・未承認の run があると取り下げの判定も始まらない）がどこにも書かれていない
- 成果物: `.github/workflows/label.yml` / `docs/release.md` / `openspec/changes/st62-promote-labels/tasks.md`（11.x）
- 根拠: `.github/workflows/label.yml:24-28` は workflow 単位の `concurrency: group: label`。GitHub の concurrency は group ごとに走っている run 1 本と待ちの run 1 本しか持たず、新しい待ちは `cancel-in-progress: false` でも前の待ちを取り消す。承認待ちの apply が group を握る間は、急ぎの retract の plan も始まらない（reviewer は実測していない）。`.github/workflows/number.yml:15` のコメントは同じ教訓（workflow に置くと待ちの席を取る）を残している。`docs/release.md` §4 にこの振る舞いの記述が無い
- kind: technical
- 提案: `docs/release.md` に「未承認の run を却下してから次を起こす」「後から起こすと前の待ちが消える」を書き、人間の確認の項目で振る舞いを確かめる。apply の job 単位に置く案は、承認待ちとの絡みを確かめてから
- 処置: fixed D4
- 判定: ADDRESSED（re-review 3 @9f2a264162009b32ab86250c3df119f05d950944）

## R23. R12・R14 の処置が design・spec に写っていない
- 成果物: `openspec/changes/st62-promote-labels/design.md` / `openspec/changes/st62-promote-labels/specs/distribution/spec.md`
- 根拠: R12 の処置は「fixed D4」、R14 は「fixed D14」だが、2352410..2cc1291 は design.md と spec を変えていない。design.md に concurrency の記述は無く、`design.md:200` は「承認の後の `label.sh retract` は今のまま D13 → D14」のままで、書く前の変数の見直しと書いた後の `verify_labels` が無い。取り下げの自己試験の印は `==` で、spec の Scenario になっていない
- kind: technical
- 提案: D4 に concurrency と R22 の振る舞いを、D14 に変数の見直しと `verify_labels` を書き足し、取り下げの変数を 0 にすると何も書かない Scenario を spec に足す（自己試験に `// Scenario:` 相当の印）
- 処置: fixed D14
- 判定: ADDRESSED（re-review 3 @9f2a264162009b32ab86250c3df119f05d950944）

## R24. 取り下げの書き込みの step に、承認の job の署名の secrets が env で渡ったまま（R14 の根拠の残り）
- 成果物: `.github/workflows/label.yml`
- 根拠: `.github/workflows/label.yml:75-94` は move と retract を 1 つの step の `if [[ "$OP" == retract ]]` で分け、その step の env に署名の secrets（91〜94 行）を渡すので、retract のときも渡る。retract は署名しないので使わない。R14 の根拠が挙げたが処置されていない。害は無いが、鍵の露出面を必要な step に限るのが D13 の守りの向き
- kind: technical
- 提案: step を `if: inputs.op == 'retract'` と move の 2 つに分けて署名の secrets の env を move の step だけに置き、`check-guards.sh` で retract の step が secrets を読まないことを見る
- 処置: fixed D4
- 判定: ADDRESSED（re-review 3 @9f2a264162009b32ab86250c3df119f05d950944）

## R25. 日時を解せない下書きが 1 つあると、番号付けの run の prune が毎回赤くなるが、直し方が文書に無い
- 成果物: `docs/release.md` / `tools/release/number.sh`
- 根拠: R15 の直しで `tools/release/number.sh` の prune は読めない・日時を解せない下書きを `prune_failure` に回し、終了コードを 0 でなくする（workflow は `continue-on-error: true`）。意図どおりだが、原因の下書きを直すか消すまで毎回赤く出続け、その直し方（説明文の行 `ashiato-built-at:` を直す・下書きを消す）が `docs/release.md` に無い
- kind: technical
- 提案: `docs/release.md` の消す手順の節に、prune が落ちたときの読み方と直し方を 2〜3 行書く
- 処置: fixed D20
- 判定: ADDRESSED（re-review 3 @9f2a264162009b32ab86250c3df119f05d950944）
