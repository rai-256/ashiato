# ST62 実装タスク — 正式版とベータ版のラベルを、操作 1 つで番号へ動かして出す

読む順: `deep.md`（Q1〜Q9。第 1 回は推奨で先に書いてある）→ このファイル → `specs/distribution/spec.md`・`specs/record-envelope/spec.md`・`specs/dependency-vulnerability-scan/spec.md` → `design.md` → `premises.md` → `CLAUDE.md`。

**前提**: requires の ST61・ST53 は archive 済みで main にある。番号付け（`tools/release/{version,number}.sh`・`.github/workflows/number.yml`）・配る組み立て（`tools/release/{build,check-artifacts,notices,sign-apk,check-guards}.sh`）・
タグ `v*` の公開（`.github/workflows/release.yml`）・凍結と契約の検査（`tools/check-released-migrations.sh`・`tools/check-contract-version.sh`）・脆弱性の検査（`tools/check-vulns.sh`・`tools/check-vulns-wiring.sh`）・更新の確認（`crates/update-check`・携帯の `UpdateCheck.kt`）がそこにある。

検証は各タスクの本文に書いてある。「動いた」ではなくコマンドと終了コードで判定する。件数つきの検証は、試験を走らせた後に `-- --list` の本数が下限以上かを同じコマンドの中で見る（0 本でも rc=0 になるため）。一時ファイルは `$TMPDIR` に書く（`/tmp` の固定名を使わない）。

## Global Constraints

- **テストには `Scenario: <名前>` の印を置く。** Rust / Kotlin はコメント、bash は `echo "== Scenario: …"`。`scripts/check_scenarios.py` が spec の全 Scenario と突き合わせる。印の名前は spec の `#### Scenario:` と一字一句合わせる
- **この change の Scenario は 88 本**（`distribution` 78・`record-envelope` 4・`dependency-vulnerability-scan` 6）。新しい名前の Scenario は下の Task が全部名指しする。残りは今の台本・試験が印を持つ（REMOVED + ADDED で名前を変えずに移した Scenario は、今の印のまま）。
  REMOVED の Requirement にだけあった Scenario の印は消す（Task 9 が名指しする）
- **本人の決定（第 1 回は推奨で書いた。答えが違えば上流が写し直してから下流へ渡す）**: Q1 署名はラベルを付けるときに足す（D7（仮））/ Q2 下書きは全部残す（D8（仮））/ Q3 急ぎの直しは main で直して次の番号（D9（仮））/ Q4 前の番号へも動かせる（D10（仮））/ Q5 ベータ版も一緒に動く（D11（仮））/
  Q6 最初の本物の公開は ST63・ST64 の後（D12（仮））/ Q7 書く前に配布元の設定を確かめる（D13（仮））/ Q8 配る物に入る依存だけ・例外は main（D5（仮））/ Q9 取り下げを用意する（D14（仮））。仮: D1（記録のタグ `v<番号>`）・D2（古い番号の照らし合わせ）・D3（FR-136 の記しを足さない）・D4（判定 → 承認 → 書く）・D6（公開リリースとラベルの行）
- **名前は統一する**: ラベル `official` / `beta`・記録のタグ `v<番号>`（注釈 `ashiato-label: <ラベル> <日時>`）・ラベルの行 `ashiato-labels: <ラベル…>`・ベータ版の配布物の名前の版 `<番号>-beta`・workflow `.github/workflows/label.yml`・台本 `tools/release/label.sh`（`plan` / `apply` / `retract` / `verify-labels` / `--self-test`）・
  リポジトリ変数 `ASHIATO_LABELS_OPEN`・候補の口 `--candidate <commit>`（凍結と契約の検査）・番号の口 `tools/check-vulns.sh --number <番号>`・`check-artifacts.sh --expect-commit <commit>`
- **workflow の YAML に判定の論理を書かない**（ST52 D8 の型）。判定と書き込みは `tools/release/label.sh` に置き、`--self-test` が使い捨ての bare の git と偽の `gh`（`PATH` の先に置く台本。受けた要求を記録する）で確かめる。workflow の形は `tools/release/check-guards.sh workflows` が読む
- **下流の実装の中では本物の配布元（`rai-256/ashiato`）に何も書かない**: タグ `v*`・`build-*` を push しない・リリースを作らない・リポジトリ変数と設定を変えない。配布元での確かめは末尾の「人間の確認待ち」で、使い捨てのリポジトリに向けて行う
- **組み直さない**: `label.sh` は `build.sh`・`cargo`・`gradlew` を呼ばない。配布物は下書きから取り寄せる
- **ST63・ST64 の範囲に触れない**: 更新の確認の選び方（`crates/update-check/src/lib.rs` の `choose`・`UpdateCheck.kt` の `choose`）・系統の決め方・`version-check-table.tsv` の `-beta.N`・`nightly.yml`・`draft.sh` は変えない（Task 8 は試験を足すだけ）
- **新しい Rust・Android・npm の依存を足さない**
- **長いコマンドは `scripts/quiet-run`**（cargo test・gradle）。Rust の試験の名前の接頭辞は `st62_`、Kotlin の試験のクラスは `St62…Test`

## Task 1: 凍結と送信契約の検査に、候補の番号を受ける口を足す（D2）

- [ ] 1.1 `tools/check-released-migrations.sh --candidate <commit>` を足す（D2）。候補の commit をラベル付きとみなし、記録のタグ `v[0-9]*` のある全番号と HEAD のそれぞれと、移行の名前と中身（`.down.sql` を除く）を比べる。候補より前の番号（タグ `build-<番号>` の番号の順）の記録のタグにある移行が候補に無ければ落とす。
  食い違えば移行の名前と相手（タグの名前か `HEAD`）を出す。候補の commit を取り出せない・浅い木は今と同じく落とす。引数なしの口は変えない。
  `--self-test` に印: `中身の違う移行を持つ古い番号には、ラベルを付けない`・`main の HEAD と移行が食い違う番号には、ラベルを付けない`・`移行がそろっている古い番号には、ラベルを付けられる`・`記録のタグは、配った移行の検査が配った印として数える`（注釈つきの `v0.2.5` で、今の引数なしの口が落ちる）
  検証: `tools/check-released-migrations.sh --self-test` rc=0 / `tools/check-released-migrations.sh` rc=0
- [ ] 1.2 `tools/check-contract-version.sh --candidate <commit>` を足す（record-envelope の ADDED）。候補の封筒の形の写しと送信契約の版を、記録のタグのある全番号と HEAD のそれぞれと比べ、番号の順で新しい側（HEAD は全番号より新しい）の版が、欄が変わったときに大きくなければ落とす。
  `--self-test` に印: `版を上げずに欄を変えた古い番号には、ラベルを付けない`・`main の HEAD と比べて版を上げずに欄が違う番号には、ラベルを付けない`・`欄も版もそろっている番号は、候補の検査を通る`・`候補の番号の写しを取り出せなければ、通さない`
  検証: `tools/check-contract-version.sh --self-test` rc=0 / `tools/check-contract-version.sh` rc=0

## Task 2: 配る物に入る依存だけの脆弱性の検査（D5）

- [ ] 2.1 `tools/check-vulns.sh --number <番号> --artifacts <置き場> --tree <番号の commit を取り出した木>` を足す（D5）。置き場の 4 つの配布物の `THIRD-PARTY-NOTICES.txt` の見出し `== <名前> <版>` を集め、木のロックファイルのうち名前と版が一致する項だけを残した写しを作って osv-scanner に当てる。例外は今の木（main の HEAD）の `osv-scanner.toml` を読み、期限の切れた行は効かせない。
  効いた行は `== 効いた例外` の節に `<勧告の ID>\t<依存>\t<期限>` で出す。問い合わせられなければ今と同じく「検査できなかった」で rc=2。判定は `tools/check-vulns.py` に置く。
  `--self-test` に印: `配る物に入る依存に勧告があれば、ラベルの操作は何も置かない`・`配る物に入らない開発用の依存の勧告では、ラベルの操作は止まらない`・`例外は main の表から読み、効いた行を一覧で出す`・`期限の切れた例外は効かない`
  検証: `tools/check-vulns.sh --self-test` rc=0

## Task 3: 配布物の検査を、ラベルの形に合わせる（D6・D15・D18）

- [ ] 3.1 `tools/release/check-artifacts.sh`: `--channel release|beta` の `SOURCE.txt` の決まりを「組み立ての印と同じ 40 桁の commit」に変え、`--expect-commit <commit>` を渡されたらそれとも比べる。`--channel beta` では名前の版の所を `<番号>-beta` で探し、組み立ての印の版番号は `<番号>` と比べる。
  `--channel release|beta` で携帯の APK が debug の鍵なら落とす（今のまま）。署名した APK と署名していない APK の、署名のファイル以外の項目の名前と CRC を比べる口 `apk-same <署名した APK> <署名していない APK>` を足す（D18）。
  `tools/release/notices.sh` から `ASHIATO_SOURCE_REF`（`SOURCE.txt` に印を書く口）を外し、印 `正式版の配布物のソースの場所は、その版の印`・`印が版番号と違う公開の組み立ては、配布物を作らずに落ちる` を消す（REMOVED の Requirement にだけあった Scenario）。
  `--self-test` に印: `ラベルを付けた配布物のソースの場所は、その番号を組んだ commit`・`ベータ版の名前の 4 つは、配布物の検査を通る`、中身を変えた `ソースの場所がチャンネルの決まりと合わない配布物は、公開しない`（タグ `v0.2.5` と、期待する commit と違う commit の 2 つ）。`apk-same` の自己試験（署名のファイル以外を 1 つ変えた APK で落ちる）を足す
  検証: `tools/release/check-artifacts.sh --self-test` rc=0 / `tools/release/notices.sh --self-test` rc=0 / `bash -c '! grep -n "ASHIATO_SOURCE_REF" tools/release/*.sh .github/workflows/*.yml'` rc=0

## Task 4: 配布元の守りの確かめを直す（D13）

- [ ] 4.1 `tools/release/check-guards.sh`: `rules` を D13 にする（`refs/tags/v*` と `refs/tags/build-*` の両方に `deletion`・`update`（か `non_fast_forward`）・`creation`。bypass は GitHub Actions のアプリだけ。足りないものごとに何が無いかを出す）。`environments` の `release` の期待を枝 `main` にする。
  `--self-test` に印: `番号の印 build-* を守る規則が無ければ、公開しない`・`印の作成を拒まない規則では、公開しない`・`鍵の置き場は、どちらも枝 main にだけ開いている`、中身を変えた `印の規則が入っていれば、公開の前の確かめを通る`（`build-*` と作成と bypass を足した偽の配布元）。
  旧い印 `鍵の置き場は、印と main のそれぞれにだけ開いている` は消す
  検証: `tools/release/check-guards.sh --self-test` rc=0

## Task 5: ラベルの判定 `label.sh plan`（D4・D10・D11・D12・D16）

- [ ] 5.1 `tools/release/label.sh plan <move|retract> <official|beta> <番号>` を作る（D17 の表）。書かず鍵も読まない。順: 変数（`ASHIATO_LABELS_OPEN` が `1` でなければ「変数が開いていない」で落ちる。D12）→ タグ `build-<番号>` が main の祖先 → 下書きの説明文の commit とタグの commit が同じ → 5 つの配布物を取り寄せて `check-artifacts.sh --allow-debug-key --expect-version <番号>` →
  `check-released-migrations.sh --candidate`・`check-contract-version.sh --candidate`（その番号の commit で）→ `check-vulns.sh --number` → 今のラベルの行を読み、今の番号・次の番号・前へ戻すか（D10）・ベータ版も動くか（D11）。要約を `$GITHUB_STEP_SUMMARY`（無ければ標準出力）へ書く（ラベル・今の番号・次の番号・`前の番号へ戻す`・`ベータ版のラベルも <番号> へ動く`・効いた例外の一覧）。
  `--self-test`（使い捨ての bare の git と偽の `gh`）に印: `下書きに配布物が欠けた番号にはラベルを付けない`・`下書きの説明文の commit とタグの commit が違う番号にはラベルを付けない`・`番号の無い番号にはラベルを付けない`・`main の祖先でない commit の番号にはラベルを付けない`・
  `変数が開いていなければ、ラベルの操作は何も書かない`・`判定の要約は、ラベルと今の番号と次の番号と効いている例外を出す`・`ベータ版を経ずに正式版のラベルを付けられる`。どれも偽の `gh` が書く要求（`POST`・`PATCH`・`DELETE`・`release create|edit|upload`・`git push`）を 1 つも受けていないことを見る
  検証: `tools/release/label.sh --self-test` rc=0 / `bash -c 'out=$(tools/release/label.sh --self-test 2>&1); test "$(grep -c "^== Scenario: " <<<"$out")" -ge 7'` rc=0

## Task 6: ラベルを動かす `label.sh apply`（D1・D6・D7・D13・D18）

- [ ] 6.1 `tools/release/label.sh apply <official|beta> <番号>` を作る（D17 の書く順）。`check-guards.sh rules`・`environments`・`approvals` → `plan` をもう一度 → 取り寄せ → 初めてのラベルなら `sign-apk.sh` で署名（D7）し `check-artifacts.sh apk-same` で確かめる。既にラベルのある番号なら公開リリースの APK を取り寄せて使う →
  `check-artifacts.sh --channel <release|beta> --expect-version <番号> --expect-commit <commit>` → 公開リリース `v<番号>` を（無ければ）先行公開の下書きとして作り配布物を置く（ベータ版の名前・正式版の名前。上書きしない）→ 記録のタグ（無ければ注釈つきで打つ。別の commit なら止まる）→ 公開 → ラベルの行（先に足し、前の公開リリースから外す。正式版がベータ版を追い越せばベータ版も。D11）→ `official` なら通常のリリース → `verify-labels`。走らせ直すと揃っていない所から続ける。
  `--self-test` に印: `承認の後に、下書きの配布物を組み直さずに公開リリースへ置く`（偽の `build.sh`・`cargo`・`gradlew` を `PATH` に置き、呼ばれたら落ちる）・`初めてのラベルで、署名していない APK に正式な鍵の署名を足す`・`2 つ目のラベルでは署名し直さず、同じ APK を使う`・`公開リリースに debug の鍵の APK を置かない`・`ラベルを付けても、番号の下書きとタグは消さない`・
  `初めてのラベルで、ラベルと日時を持つ注釈つきの記録のタグを打つ`・`2 つ目のラベルでは、記録のタグを打ち直さない`・`記録のタグが別の commit を指していれば、何も書かずに止まる`・`ラベルを動かすと、前の公開リリースの行から外し、先の行に足す`・`ベータ版のラベルだけの番号は、先行公開で、正式版の候補に数えない名前で置く`・
  `正式版のラベルを付けると、同じ中身を正式版の名前でも置き、通常のリリースにする`・`正式版のラベルを前の番号へ戻せる`・`正式版がベータ版を追い越すと、ベータ版のラベルも同じ番号へ動く`・`正式版がベータ版より前なら、ベータ版のラベルは動かない`・`承認の後の守りの確かめが落ちれば、鍵を使わず何も書かない`、
  中身を変えた `鍵が置き場に無ければ、署名しない APK を公開しない`（`label.sh apply` で、公開リリースの作成も記録のタグも出ない。印は `sign-apk.sh` から `label.sh` へ移す）。使い捨ての正式な鍵は `tools/release/make-key.sh` で自己試験の中で作る
  検証: `tools/release/label.sh --self-test` rc=0 / `bash -c 'out=$(tools/release/label.sh --self-test 2>&1); test "$(grep -c "^== Scenario: " <<<"$out")" -ge 23'` rc=0 / `tools/release/sign-apk.sh --self-test` rc=0

## Task 7: 取り下げと、ラベルの行の読み直し（D14・D6）

- [ ] 7.1 `tools/release/label.sh retract <番号>`（`check-guards.sh` の 3 つ → 行が空でなければ「先にラベルを別の番号へ動かす」で落ちる → 公開リリースを下書きへ戻す要求だけ）と `verify-labels`（全部の公開リリースの行を読み、`official` がちょうど 1 つ（公開リリースが 1 つも無ければ 0）・`beta` が 1 つまで。食い違えば公開リリースの名前を出す）を足す。
  `--self-test` に印: `ラベルの無い公開リリースを下書きへ戻し、記録のタグを残す`・`ラベルの付いた公開リリースは取り下げない`・`正式版のラベルが 2 つの公開リリースにあれば、読み直しで落ちる`
  検証: `tools/release/label.sh --self-test` rc=0 / `bash -c 'out=$(tools/release/label.sh --self-test 2>&1); test "$(grep -c "^== Scenario: " <<<"$out")" -ge 26'` rc=0

## Task 8: 今の更新の確認が、ベータ版の名前を正式版の更新に数えないことを固定する（D6）

- [ ] 8.1 `crates/update-check/src/lib.rs` の `#[cfg(test)]` に `st62_` の試験を足す（本体は変えない）: 先行公開の `v0.2.5` にベータ版の名前の 4 つだけを持つ一覧で、入っている版 `0.1.1` のサーバと PC の収集アプリと携帯の `choose` が、新しい版を見つけず `update_available` が false。`// Scenario: 今の更新の確認は、ベータ版のラベルだけの番号を正式版の更新に数えない`。
  携帯の `app/src/test/kotlin/dev/ashiato/collector/St62UpdateCheckTest.kt` に同じ一覧で `UpdateCheck.choose("collector-android", "0.1.1", <JSON>)` と `server`・`collector-windows` を当てる試験を足し、同じ印を置く
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-update-check st62_ && test "$(cargo test -p ashiato-update-check st62_ -- --list 2>/dev/null | grep -c ": test$")" -ge 1'` rc=0 /
  `scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests '*St62UpdateCheckTest*'` rc=0

## Task 9: ラベルの workflow を入れ、タグ `v*` の公開を外す（D4・D15）

- [ ] 9.1 `.github/workflows/label.yml` を足す: `workflow_dispatch`（入力 `op`: `move|retract`・`label`: `official|beta`・`number`）。`run-name` に入力を出す。job `plan`（`contents: read`・Environment なし・secrets なし。`label.sh plan` と、その中で呼ぶ `check-vulns.sh --number`）→ job `apply`（`needs: plan`・`environment: release`・`contents: write`・`actions: read`・正式な鍵の secrets と `vars.ASHIATO_CERT_SHA256`・`vars.ASHIATO_LABELS_OPEN`。`label.sh apply` か `retract`）。checkout は `fetch-depth: 0`・`persist-credentials: false`（`apply` で書くのは `GH_TOKEN` と台本の中の push だけ）。
  `.github/workflows/release.yml` を消し、`tools/release/version.sh` から `plan` の口と、その自己試験の印（`浅い木では、印の判定は通らない`・`正式版の印は、通常のリリースと判定される`・`ベータ版の印で、先行公開のリリースになる`・`印の版とその commit の番号が違えば公開しない`・`番号の無い commit の印は公開しない`・`main の祖先でない commit の印は公開しない`・`修正の枝の印も、main の祖先でなければ公開しない`・`決めた形でない印は、どのチャンネルにも配らない`）を消す。
  `check-artifacts.sh` の `配布物が 1 つでも欠ければ公開しない` の印と、`tools/check-vulns-wiring.sh` の `印の組み立ての job は脆弱性の検査を待つ` の印も消す（REMOVED の Requirement にだけあった Scenario）。
  `check-guards.sh workflows` と `--self-test` に印: `ラベルの workflow は、書く job を承認の Environment に置き、論理を台本に置く`・`判定の job は、書かず鍵も読まずに要約を出す`・中身を変えた `ラベルの操作の job は、署名と書き込みの前に承認者を確かめる`（`label.sh` の中で `check-guards.sh approvals` が `sign-apk.sh` と書く要求より前）と、`on.push.tags` を持つ workflow が無いこと。旧い印 `公開の job は、署名の前に承認者を確かめる` は消す。
  `tools/check-vulns-wiring.sh` と `--self-test` に印 `ラベルの workflow は、判定と承認の後の両方で脆弱性の検査を呼ぶ`（`label.sh` の `plan` と `apply` の両方で `check-vulns.sh --number`）。`開発版の組み立てと公開は脆弱性の検査を待たない` は今の印のまま。
  `ci.yml` で `tools/release/label.sh --self-test` を走らせる（`check-guards.sh workflows` がそれを見る）
  検証: `tools/release/check-guards.sh --self-test` rc=0 / `tools/release/check-guards.sh workflows` rc=0 / `tools/check-vulns-wiring.sh --self-test` rc=0 / `tools/check-vulns-wiring.sh` rc=0 / `tools/release/version.sh --self-test` rc=0 /
  `bash -c 'test ! -e .github/workflows/release.yml && ! grep -rn "tags: \[.v\*" .github/workflows/'` rc=0 / `bash -c 'f="$1"; actionlint "$f" || docker run --rm -v "$PWD:/repo" -w /repo rhysd/actionlint:1.7.7 "$f"' _ .github/workflows/label.yml` rc=0

## Task 10: 配る手順の文書と申し送り

- [ ] 10.1 `docs/release.md` のタグ `v*` の節を、ラベルの節に書き直す: ラベルの操作（`label.yml` を起こす・判定の要約を見る・承認する。D4）・前の番号へ戻す（D10）・ベータ版が付いて動く（D11）・取り下げ（D14）・急ぎの直し（main で直して次の番号。D9）・
  最初の公開の前に本人が入れる設定と順（「エージェントの資格情報の切り替え → ルールセット（`v*`・`build-*` の作成・削除・付け替え。例外は GitHub Actions）と Environment `release`（承認者は本人・管理者が飛ばせない・配る対象は枝 `main`）→ 鍵 → 変数 `ASHIATO_LABELS_OPEN`」。D12・D13）と、最初の公開を ST63・ST64 の後にすること・job の中の確かめが守りの本体でないこと。
  `docs/release.md` を読む試験を `check-guards.sh --self-test` に足し、印 `配る手順の文書は、最初の公開の前の設定と順を持つ` を置く（4 つの語がこの順に出ることを見る）。
  `docs/handoff/ST63.md`・`docs/handoff/ST64.md` の `## st62-promote-labels` の節は上流が書いた。実装で名前（ラベルの行・ベータ版の名前・台本の口）が変わったら、その節を直す
  検証: `tools/release/check-guards.sh --self-test` rc=0 / `bash -c 'grep -q "## st62-promote-labels" docs/handoff/ST63.md && grep -q "## st62-promote-labels" docs/handoff/ST64.md && grep -q "ASHIATO_LABELS_OPEN" docs/release.md'` rc=0 / `python3 scripts/check_scenarios.py . st62-promote-labels` rc=0

## 人間の確認待ち（確認バッチ。PR が main に入った後）

下流の実装の中では本物の配布元に書かないので、配布元での確かめはここで行う。Scenario ではない —— 前提の確かさを上げる確かめと、完了の判定を使い捨ての配布元で確かめるもの（Q6 の推奨）。

- [ ] 11.1 **使い捨ての配布元での通し**（完了の判定 1 つ目・D12）: 本人が使い捨てのリポジトリを作り、使い捨ての正式な鍵と、番号 `0.2.x` の下書き（本物の下書きの配布物を写したもの）を置き、手元から `tools/release/label.sh` を `--repo <使い捨て>` で `beta` → `official` の順に走らせる。公開リリースの配布物の SHA-256 が下書きと同じ（APK は `check-artifacts.sh apk-same`）・記録のタグの注釈・ラベルの行を見る。終わったらリポジトリを消す
- [ ] 11.2 **取り下げの GitHub の振る舞い**（D14・Risks）: 11.1 の使い捨てのリポジトリで `label.sh retract` を走らせ、公開リリースが下書きに戻り、タグ `v<番号>` が残り、認証なしの `releases?per_page=20` から消えることを見る。戻らなければ D14 の反転条件で上流へ返す
- [ ] 11.3 **承認の画面**（D4・Risks）: 使い捨てのリポジトリで `label.yml` を起こし、Environment の承認を待つ画面から判定の要約（今の番号・次の番号・効いた例外）が見えるかを見る。見えなければ上流へ返す
- [ ] 11.4 **本物の配布元はまだ開いていない**（D12・D13）: `tools/release/check-guards.sh rules --repo rai-256/ashiato` と `approvals` が、設定が入っていないことで落ちる（P11 のまま）ことと、リポジトリ変数 `ASHIATO_LABELS_OPEN` が無いことを見る。開けるのは ST63・ST64 の後の本人の操作
