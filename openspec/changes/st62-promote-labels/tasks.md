# ST62 実装タスク — 正式版とベータ版のラベルを、操作 1 つで番号へ動かして出す

読む順: `deep.md`（Q1〜Q9 と第 2 回の Q10・Q11）→ このファイル → `specs/distribution/spec.md`・`specs/record-envelope/spec.md`・`specs/dependency-vulnerability-scan/spec.md` → `design.md` → `premises.md` → `CLAUDE.md`。

**前提**: requires の ST61・ST53 は archive 済みで main にある。番号付け（`tools/release/{version,number}.sh`・`.github/workflows/number.yml`）・配る組み立て（`tools/release/{build,check-artifacts,notices,sign-apk,check-guards}.sh`）・
タグ `v*` の公開（`.github/workflows/release.yml`）・凍結と契約の検査（`tools/check-released-migrations.sh`・`tools/check-contract-version.sh`）・脆弱性の検査（`tools/check-vulns.sh`・`tools/check-vulns-wiring.sh`）・更新の確認（`crates/update-check`・携帯の `UpdateCheck.kt`）がそこにある。

検証は各タスクの本文に書いてある。「動いた」ではなくコマンドと終了コードで判定する。件数つきの検証は、試験を走らせた後に `-- --list` の本数が下限以上かを同じコマンドの中で見る（0 本でも rc=0 になるため）。一時ファイルは `$TMPDIR` に書く（`/tmp` の固定名を使わない）。

## Global Constraints

- **テストには `Scenario: <名前>` の印を置く。** Rust / Kotlin はコメント、bash は `echo "== Scenario: …"`。`scripts/check_scenarios.py` が spec の全 Scenario と突き合わせる。印の名前は spec の `#### Scenario:` と一字一句合わせる
- **この change の Scenario は 136 本**（`distribution` 123・`record-envelope` 5・`dependency-vulnerability-scan` 8）。新しい名前の Scenario（85 本）は下の Task が全部名指しする。残りは今のスクリプト・試験が印を持つ（REMOVED + ADDED で名前を変えずに移した Scenario は、今の印のまま）。
  REMOVED の Requirement にだけあった Scenario の印は消す（Task 9 が名指しする）
- **本人の決定（第 1 回は推奨で書いた。答えが違えば上流が写し直してから下流へ渡す）**: Q1 署名はラベルを付けるときに足す（D7（仮））/ Q2 ラベルの無い番号の下書きは 90 日で配布物を消す（本人の答え。推奨と違う側。D8・細部は D19・繋ぎ方は D20（仮））/ Q3 急ぎの直しは main で直して次の番号（D9（仮））/ Q4 前の番号へも動かせる（D10（仮））/ Q5 ベータ版も一緒に動く（D11（仮））/
  Q6 最初の本物の公開は ST63・ST64 の後（D12（仮））/ Q7 書く前に配布元の設定を確かめる（D13（仮））/ Q8 配る物に入る依存だけ・例外は main（D5（仮））/ Q9 取り下げを用意する（D14（仮））/ Q10 FR-136 の記しを足さない（D3。最初の公開は ST64 の後）/ Q11 90 日で消すのはこの change が入った時から（D19。消す手順は変数を見ない）。D19 の細部: 作った日時の行から数える・消した印・番号の job で走らせる・91 日の余白。仮: D1（記録のタグ `v<番号>`）・D2（古い番号の照らし合わせ）・D4（判定 → 承認 → 書く）・D6（公開リリースとラベルの行・配布物の名前 `<番号>-build`）・D20（組む条件は答えが `yes` でも `pruned` でもないとき・消す手順は `continue-on-error` で番号の組み立てを止めない）
- **名前は統一する**: ラベル `official` / `beta`・記録のタグ `v<番号>`（注釈 `ashiato-label: <ラベル> <日時>`）・ラベルの行 `ashiato-labels: <ラベル…>`・配布物の名前の版 `<番号>-build`（番号の下書きも公開リリースも。`ashiato-collector-<番号>-build.apk` など）・workflow `.github/workflows/label.yml`・スクリプト `tools/release/label.sh`（`plan` / `apply` / `retract` / `verify-labels` / `--self-test`・`--repo`）・
  リポジトリ変数 `ASHIATO_LABELS_OPEN`・候補の口 `--candidate <commit>`（凍結と契約の検査）・番号の口 `tools/check-vulns.sh --number <番号>`・`check-artifacts.sh --expect-commit <commit>`・`--asset-version <番号>-build`・`check-guards.sh owner`
- **workflow の YAML に判定の論理を書かない**（ST52 D8 の型）。判定と書き込みは `tools/release/label.sh` に置き、`--self-test` が使い捨ての bare の git と偽の `gh`（`PATH` の先に置くスクリプト。受けた要求を記録する）で確かめる。workflow の形は `tools/release/check-guards.sh workflows` が読む
- **下流の実装の中では本物の配布元（`rai-256/ashiato`）に何も書かない**: タグ `v*`・`build-*` を push しない・リリースを作らない・リポジトリ変数と設定を変えない。配布元での確かめは末尾の「人間の確認待ち」で、使い捨てのリポジトリに向けて行う
- **組み直さない**: `label.sh` は `build.sh`・`cargo`・`gradlew` を呼ばない。配布物は下書きから取り寄せる
- **ST63・ST64 の範囲に触れない**: 更新の確認の選び方（`crates/update-check/src/lib.rs` の `choose`・`UpdateCheck.kt` の `choose`）・系統の決め方・`version-check-table.tsv` の `-beta.N`・`nightly.yml`・`draft.sh` は変えない（Task 8 は試験を足すだけ。名前の `<番号>-build` は今の選び方が新しい版に数えないことを使う）
- **新しい Rust・Android・npm の依存を足さない**
- **長いコマンドは `scripts/quiet-run`**（cargo test・gradle）。Rust の試験の名前の接頭辞は `st62_`、Kotlin の試験のクラスは `St62…Test`

## Task 1: 凍結と送信契約の検査に、候補の番号を受ける `--candidate` を足す（D1・D2）

- [x] 1.1 `tools/check-released-migrations.sh --candidate <commit>` を足す（D2）。候補の commit をラベル付きとみなし、記録のタグ `v[0-9]*` のある全番号と HEAD のそれぞれと、移行の名前と中身（`.down.sql` を除く）を比べる。候補より前の番号（タグ `build-<番号>` の番号の順）の記録のタグにある移行が候補に無ければ落とす。
  食い違えば移行の名前と相手（タグの名前か `HEAD`）を出す。候補の commit を取り出せない・浅い木は今と同じく落とす。引数なしの使い方は変えない。
  `--self-test` に印: `中身の違う移行を持つ古い番号には、ラベルを付けない`・`main の HEAD と移行が食い違う番号には、ラベルを付けない`・`移行がそろっている古い番号には、ラベルを付けられる`・`記録のタグは、配った移行の検査が配ったリリースとして数える`（注釈つきの `v0.2.5` で、今の引数なしの検査が落ちる）
  検証: `tools/check-released-migrations.sh --self-test` rc=0 / `tools/check-released-migrations.sh` rc=0
- [x] 1.2 `tools/check-contract-version.sh --candidate <commit>` を足す（record-envelope の ADDED）。候補の封筒の形の写しと送信契約の版を、記録のタグのある全番号と HEAD のそれぞれと比べ、番号の順で新しい側（HEAD は全番号より新しい）の版が、欄が変わったときに大きくなければ落とす。
  `--self-test` に印: `版を上げずに欄を変えた古い番号には、ラベルを付けない`・`main の HEAD と比べて版を上げずに欄が違う番号には、ラベルを付けない`・`欄も版もそろっている番号は、候補の検査を通る`・`候補の番号の写しを取り出せなければ、通さない`・`最初に記録のタグを打った番号で、送信契約の版 1 が閉じる`・`記録のタグは、送信契約の版の検査が配ったリリースとして数える`
  検証: `tools/check-contract-version.sh --self-test` rc=0 / `tools/check-contract-version.sh` rc=0
- [x] 1.3 `tools/check-satellite-contract.sh --self-test` に、注釈つきの記録のタグの注釈の日付を「最初に配った日」として読む試験を足す（本体は変えない。読み方が commit の日なら本体を直す）。印: `衛星の API の検査は、記録のタグの注釈の日付を最初に配った日として読む`
  検証: `tools/check-satellite-contract.sh --self-test` rc=0

## Task 2: 配る物に入る依存だけの脆弱性の検査（D5）

- [x] 2.1 `tools/check-vulns.sh --number <番号> --artifacts <置き場> --tree <番号の commit を取り出した木>` を足す（D5）。置き場の 4 つの配布物の `THIRD-PARTY-NOTICES.txt` の見出し `== <名前> <版>` を集め、木のロックファイルのうち名前と版が一致する項だけを残した写しを作って osv-scanner に当てる。見出しのうちロックファイルの項に当たらないもの（`rust-std` と `(gms の中の第三者)` を除く）があれば rc=2 で「検査できなかった」と見出しを出す。
  例外は今の木（main の HEAD）の `osv-scanner.toml` を読み、期限の切れた行は効かせない。効いた行は `== 効いた例外` の節に `<勧告の ID>\t<依存>\t<期限>` で出す。問い合わせられなければ今と同じく「検査できなかった」で rc=2。判定は `tools/check-vulns.py` に置く。
  `--self-test` に印: `配る物に入る依存に勧告があれば、ラベルの操作は何も置かない`・`配る物に入らない開発用の依存の勧告では、ラベルの操作は止まらない`・`例外は main の表から読み、効いた行を一覧で出す`・`期限の切れた例外は効かない`・`許諾の一覧の見出しがロックファイルに当たらなければ、検査できなかったで落ちる`
  検証: `tools/check-vulns.sh --self-test` rc=0

## Task 3: 配布物の名前と検査を、ラベルの形に合わせる（D6・D8・D15・D18・D19・D20）

- [x] 3.1 `tools/release/check-artifacts.sh`: `--channel release|beta` の `SOURCE.txt` の決まりを「組み立ての印と同じ 40 桁の commit」に変え、`--expect-commit <commit>` を渡されたらそれとも比べる。`--asset-version <名前の版>` を足し（既定は `--expect-version`）、名前の版の所をそれで探し、組み立ての印の版番号は `--expect-version` と比べる。
  `--channel release|beta` で携帯の APK が debug の鍵なら落とす（今のまま）。署名した APK と署名していない APK の、署名のファイル以外の項目の名前と CRC を比べる `apk-same <署名した APK> <署名していない APK>` を足す（D18）。
  `tools/release/notices.sh` から `ASHIATO_SOURCE_REF`（`SOURCE.txt` に印を書くオプション）を外し、`check-artifacts.sh` の自己試験のうちそれを使う所（今の `check-artifacts.sh:773-774`）を commit の形に書き換える。印 `正式版の配布物のソースの場所は、その版の印`・`印が版番号と違う公開の組み立ては、配布物を作らずに落ちる` を消す（REMOVED の Requirement にだけあった Scenario）。
  `--self-test` に印: `ラベルを付けた配布物のソースの場所は、その番号を組んだ commit`・`番号の組み立ての名前の 4 つは、ラベルを付けるときの配布物の検査を通る`（`--asset-version 0.2.5-build`）、中身を変えた `ソースの場所がチャンネルの決まりと合わない配布物は、公開しない`（タグ `v0.2.5` と、期待する commit と違う commit の 2 つ）。`apk-same` の自己試験（署名のファイル以外を 1 つ変えた APK で落ちる）を足す
  検証: `tools/release/check-artifacts.sh --self-test` rc=0 / `tools/release/notices.sh --self-test` rc=0 / `bash -c '! grep -n "ASHIATO_SOURCE_REF" tools/release/*.sh'` rc=0（workflow の側は 9.1 で `release.yml` を消した後に見る）
- [x] 3.2 番号の下書きの配布物の名前を `<番号>-build` にする（D6）。`tools/release/build.sh` は名前の版を `ASHIATO_ASSET_VERSION`（無ければ `ASHIATO_BUILD_VERSION`）から取り、組み立ての印の版番号は `ASHIATO_BUILD_VERSION` のまま。`.github/workflows/number.yml` は `ASHIATO_ASSET_VERSION=<番号>-build` で組み、`tools/release/number.sh` の `expected_names` と配布物の検査（`--asset-version`）を `<番号>-build` の 5 つにする。
  中身を変えた印: `番号を付けると、下書き 1 つに配布物を置く要求だけを出す`（`number.sh --self-test`）・`署名していない APK は、debug の鍵の APK と同じ組み立て`（今の印の置き場のまま、名前を `0.2.1-build` に）。PR と main への push と開発版の名前は変えない
  検証: `tools/release/number.sh --self-test` rc=0 / `tools/release/build.sh --self-test` rc=0 / `bash -c 'grep -q "ASHIATO_ASSET_VERSION" .github/workflows/number.yml'` rc=0

- [x] 3.3 ラベルの無い番号の下書きを 90 日で消す（D8・D19・D20（仮））。`tools/release/number.sh`: `place` が下書きを作るときに説明文へ `ashiato-built-at: <UTC の日時>` の行を書く。`complete` は説明文に `ashiato-pruned:` の行があれば `complete=pruned` を出す。`place` はその行を見れば何も書かずに止まる。
  新しい `prune`（変数 `ASHIATO_LABELS_OPEN` を見ない。Q11）: 配布元の記録のタグ `v*` を読む（読めなければ何もしない）→ 下書きの一覧から `build-*` を拾い、`ashiato-built-at:` から 91 日を過ぎ・記録のタグ `v<番号>` が無いものに、先に `ashiato-pruned:` の行を足してから配布物を 1 つずつ消す（`ashiato-pruned:` の行があって配布物が残るものは、残りを消す）。下書きのリリースとタグ `build-*` を消さない。今の日時は `ASHIATO_NOW`（自己試験だけが渡す）で差し替えられる。
  `.github/workflows/number.yml`: `number` の job の最後の手順で `tools/release/number.sh prune` を走らせる（`continue-on-error: true`・`GH_TOKEN` を渡し、変数 `ASHIATO_LABELS_OPEN` は渡さない。`prune` は落ちたとき `::error::` の注釈と `$GITHUB_STEP_SUMMARY` に何が落ちたかを書く。D20）。組み立てと置く job の条件の `complete != 'yes'` を、`complete != 'yes' && complete != 'pruned'` にする（`complete` の手順は `reuse == 'yes'` のときだけ走り、新しい番号では答えが空なので、`complete == 'no'` にしない。D20）。
  `number.sh --self-test` に印: `下書きを作るときに、作った日時の行を書く`・`ラベルを一度も付けていない番号の下書きは、91 日を過ぎると配布物だけを消す`・`記録のタグのある番号の下書きは、91 日を過ぎても消さない`・`90 日を過ぎていない番号の下書きは消さない`・`90 日を過ぎて 91 日を過ぎていない番号の下書きは、余白の間は消さない`・`作った日時の行の無い下書きは消さない`・`記録のタグを読めなければ、下書きを消さない`・`変数が開いていなくても、ラベルの無い 91 日を過ぎた下書きを消す`・`消し始めた後に落ちた下書きは、走らせ直すと残りの配布物を消す`・`消す手順が落ちると、注釈と要約に何が落ちたかを書く`（偽の `gh` が配布物を消す要求に失敗を返し、`GITHUB_STEP_SUMMARY` を `$TMPDIR` のファイルに向ける。標準出力に `::error::` の行・要約のファイルに番号と落ちた要求・終了コードが 0 でないことを見る）・`消した番号は、番号付けを走らせ直しても組み直さない`。どれも偽の `gh` が受けた要求で見る。
  `check-guards.sh workflows` と `--self-test` に印: `番号付けの workflow は、番号の job の最後に下書きを消す手順を走らせる`・`番号付けの workflow は、消した番号を組まない`
  検証: `tools/release/number.sh --self-test` rc=0 / `bash -c 'out=$(tools/release/number.sh --self-test 2>&1); test "$(grep -c "^== Scenario: " <<<"$out")" -ge 20'` rc=0 / `tools/release/check-guards.sh --self-test` rc=0 / `tools/release/check-guards.sh workflows` rc=0

## Task 4: 配布元の守りの確かめを直す（D13）

- [x] 4.1 `tools/release/check-guards.sh`: `rules` を D13 にする（tag を対象にした有効なルールセットの規則を合わせて、`refs/tags/v*` と `refs/tags/build-*` の両方に `deletion`・`update`（か `non_fast_forward`）・`creation`。`refs/tags/nightly` は求めない。例外の一覧は workflow の token で返らないので `rules` では見ない。足りないものごとに何が無いかを出す）。`environments` の `release` の期待を枝 `main` にする。
  `--self-test` に印: `番号の印 build-* を守る規則が無ければ、公開しない`・`印の作成を拒まない規則では、公開しない`・`鍵の置き場は、どちらも枝 main にだけ開いている`、中身を変えた `印の規則が入っていれば、公開の前の確かめを通る`（`v*` と `build-*` の作成も拒む偽の配布元）。
  旧い印 `鍵の置き場は、印と main のそれぞれにだけ開いている` は消す
  検証: `tools/release/check-guards.sh --self-test` rc=0
- [x] 4.2 `check-guards.sh owner` を足す（本人が管理者の資格情報で走らせる）: `v*`・`build-*` の規則の例外が GitHub Actions（`actor_type: Integration` で GitHub Actions のアプリ）だけ。違えば何がいるかを出して落ちる。
  `--self-test` に印: `例外に GitHub Actions 以外がいる規則では、本人の確かめが落ちる`・`例外が GitHub Actions だけなら、本人の確かめを通る`
  検証: `tools/release/check-guards.sh --self-test` rc=0

## Task 5: ラベルの判定 `label.sh plan`（D4・D10・D11・D12・D16・D19）

- [x] 5.1 `tools/release/label.sh plan <move|retract> <official|beta> <番号>` を作る（D17 の表）。書かず鍵も読まない。順: 変数（`ASHIATO_LABELS_OPEN` が `1` でなければ「変数が開いていない」で落ちる。D12）→ 浅い木なら「履歴が浅い」で落ちる → タグ `build-<番号>` が main の祖先 → 下書きの説明文の commit とタグの commit が同じ → 説明文に `ashiato-pruned:` の行が無く、記録のタグ `v<番号>` が無ければ `ashiato-built-at:` から 90 日を過ぎていない（D19。配布物を取り寄せる前に断る）→ 5 つの配布物を取り寄せて `check-artifacts.sh --allow-debug-key --expect-version <番号> --asset-version <番号>-build` →
  `check-released-migrations.sh --candidate`・`check-contract-version.sh --candidate`（その番号の commit で）→ `check-vulns.sh --number` → 今のラベルの行を読み、今の番号・次の番号・前へ戻すか（D10）・ベータ版も動くか（D11）。要約を `$GITHUB_STEP_SUMMARY`（無ければ標準出力）へ書く（ラベル・今の番号・次の番号・`前の番号へ戻す`・`ベータ版のラベルも <番号> へ動く`・効いた例外の一覧）。
  `--self-test`（使い捨ての bare の git と偽の `gh`）に印: `下書きに配布物が欠けた番号にはラベルを付けない`・`下書きの説明文の commit とタグの commit が違う番号にはラベルを付けない`・`番号の無い番号にはラベルを付けない`・`main の祖先でない commit の番号にはラベルを付けない`・`浅い木では、ラベルの判定は通らない`・
  `変数が開いていなければ、ラベルの操作は何も書かない`・`判定の要約は、ラベルと今の番号と次の番号と効いている例外を出す`・`判定の要約は、前の番号へ戻すことと今と次の番号を示す`・`判定の要約は、ベータ版のラベルも動くことを示す`・`判定の手順は、配布元へ書く要求を出さない`・`ベータ版を経ずに正式版のラベルを付けられる`・`消した番号にはラベルを付けない`・`ラベルの無い 90 日を過ぎた番号にはラベルを付けない`・`記録のタグのある番号には、90 日を過ぎても正式版のラベルを戻せる`（D19。説明文の `ashiato-pruned:` の行と `ashiato-built-at:` の日時と記録のタグを見る。今の日時は `ASHIATO_NOW` で固定する）。どれも偽の `gh` が書く要求（`POST`・`PATCH`・`DELETE`・`release create|edit|upload`・`git push`）を 1 つも受けていないことを見る
  検証: `tools/release/label.sh --self-test` rc=0 / `bash -c 'out=$(tools/release/label.sh --self-test 2>&1); test "$(grep -c "^== Scenario: " <<<"$out")" -ge 14'` rc=0

## Task 6: ラベルを動かす `label.sh apply`（D1・D6・D7・D13・D17・D18）

- [x] 6.1 `tools/release/label.sh apply <official|beta> <番号>` を作る（D17 の書く順）。`check-guards.sh rules`・`environments`・`approvals` → `plan` をもう一度 → 取り寄せ → 初めてのラベルなら `sign-apk.sh` で署名（D7）し `check-artifacts.sh apk-same` で確かめる。既にラベルのある番号なら配布物に触れない →
  `check-artifacts.sh --channel <release|beta> --expect-version <番号> --asset-version <番号>-build --expect-commit <commit>` → 公開リリース `v<番号>` を（無ければ）先行公開の下書きとして作り `<番号>-build` の名前の 4 つを置く（上書きしない。署名していない APK は置かない）→ 記録のタグ（無ければ注釈つきで打つ。別の commit なら止まる）→ 公開 → ラベルの行（先に足し、前の公開リリースから外す。正式版がベータ版を追い越せばベータ版も。D11）→ `official` なら通常のリリース → `verify-labels`。走らせ直すと揃っていない所から続ける。要求の宛先は `--repo`（既定は `GITHUB_REPOSITORY`）だけ。
  `--self-test` に印: `承認の後に、下書きの配布物を同じファイルのまま公開リリースへ置く`・`ラベルの操作は、組み立ての命令を呼ばない`（偽の `build.sh`・`cargo`・`gradlew` を `PATH` に置き、呼ばれたら落ちる）・`初めてのラベルで、署名していない APK に正式な鍵の署名を足す`・`2 つ目のラベルでは署名し直さず、配布物を置き直さない`・`公開リリースに debug の鍵の APK と署名していない APK を置かない`・`ラベルを付けても、番号の下書きとタグは消さない`・
  `書く途中で落ちた後に走らせ直すと、足りない所だけを足す`・`ラベルの操作のスクリプトは、渡したリポジトリにだけ要求を出す`・`初めてのラベルで、ラベルと日時を持つ注釈つきの記録のタグを打つ`・`2 つ目のラベルでは、記録のタグを打ち直さない`・`記録のタグが別の commit を指していれば、何も書かずに止まる`・`ラベルを別の番号へ動かした後も、前の番号の記録のタグは残り、検査が数える`（`check-released-migrations.sh` を呼ぶ）・
  `ラベルを動かすと、前の公開リリースの行から外し、先の行に足す`・`正式版のラベルを持ったことの無い公開リリースは先行公開`・`正式版のラベルを付けると、通常のリリースにする`・`正式版のラベルが去った公開リリースは、通常のリリースのまま`・`正式版のラベルを前の番号へ戻せる`・`正式版がベータ版を追い越すと、ベータ版のラベルも同じ番号へ動く`・`正式版がベータ版より前なら、ベータ版のラベルは動かない`・
  `ベータ版のラベルが無ければ、正式版を動かしてもベータ版は付かない`・`承認の後の守りの確かめが落ちれば、鍵を使わず何も書かない`、中身を変えた `鍵が置き場に無ければ、署名しない APK を公開しない`（`label.sh apply` で、公開リリースの作成も記録のタグも出ない。印は `sign-apk.sh` から `label.sh` へ移す）。使い捨ての正式な鍵は `tools/release/make-key.sh` で自己試験の中で作る
  検証: `tools/release/label.sh --self-test` rc=0 / `bash -c 'out=$(tools/release/label.sh --self-test 2>&1); test "$(grep -c "^== Scenario: " <<<"$out")" -ge 36'` rc=0 / `tools/release/sign-apk.sh --self-test` rc=0

## Task 7: 取り下げと、ラベルの行の読み直し（D14・D6）

- [x] 7.1 `tools/release/label.sh retract <番号>`（`check-guards.sh` の 3 つ → 行が空でなければ「先にラベルを別の番号へ動かす」で落ちる → 公開リリースを下書きへ戻す要求だけ）と `verify-labels`（全部の公開リリースの行を読み、`official` は通常のリリースが 1 つも無ければ 0・あればちょうど 1 つ、`beta` は 1 つまで。食い違えば公開リリースの名前を出す）を足す。
  `--self-test` に印: `ラベルの無い公開リリースを下書きへ戻し、記録のタグを残す`・`ラベルの付いた公開リリースは取り下げない`・`ベータ版だけを付けた後の読み直しは通る`・`正式版のラベルが 2 つの公開リリースにあれば、読み直しで落ちる`・`正式版を付けた後に正式版のラベルがどこにも無ければ、読み直しで落ちる`
  検証: `tools/release/label.sh --self-test` rc=0 / `bash -c 'out=$(tools/release/label.sh --self-test 2>&1); test "$(grep -c "^== Scenario: " <<<"$out")" -ge 41'` rc=0

## Task 8: 今の更新の確認が `<番号>-build` の名前を新しい版に数えないことを固定する（D6）

- [x] 8.1 `crates/update-check/src/lib.rs` の `#[cfg(test)]` に `st62_` の試験を足す（本体は変えない）: (a) 先行公開の `v0.2.5` と通常のリリースの `v0.2.6`（どちらも `<番号>-build` の名前の 4 つ）の一覧、(b) `0.2.1-build` の名前の 5 つを持つリリースの一覧で、入っている版 `0.1.1` のサーバと PC の収集アプリの `choose` が、新しい版を見つけず `update_available` が false。
  (a) に `// Scenario: 今の更新の確認は、ラベルを付けた公開リリースを更新に数えない`、(b) に `// Scenario: 下書きの名前の配布物は、今の更新の確認の候補にならない`。
  携帯の `app/src/test/kotlin/dev/ashiato/collector/St62UpdateCheckTest.kt` に同じ 2 つの一覧で `UpdateCheck.choose("collector-android", "0.1.1", <JSON>)` と `server`・`collector-windows` を当てる試験を足し、同じ印を置く
  検証: `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-update-check st62_ && test "$(cargo test -p ashiato-update-check st62_ -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` rc=0 /
  `scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests '*St62UpdateCheckTest*'` rc=0

## Task 9: ラベルの workflow を入れ、タグ `v*` の公開を外す（D4・D15）

- [x] 9.1 `.github/workflows/label.yml` を足す: `workflow_dispatch`（入力 `op`: `move|retract`・`label`: `official|beta`・`number`）。`run-name` に入力を出す。job `plan`（Environment なし・鍵の secrets なし・下書きを読むため `contents: write`。`label.sh plan` と、その中で呼ぶ `check-vulns.sh --number`）→ job `apply`（`needs: plan`・`environment: release`・`contents: write`・`actions: read`・正式な鍵の secrets と `vars.ASHIATO_CERT_SHA256`・`vars.ASHIATO_LABELS_OPEN`。`label.sh apply` か `retract`）。checkout は `fetch-depth: 0`・`persist-credentials: false`（`apply` で書くのは `GH_TOKEN` とスクリプトの中の push だけ）。
  `.github/workflows/release.yml` を消し、`tools/release/version.sh` から `plan` と、その自己試験の印（`浅い木では、印の判定は通らない`・`正式版の印は、通常のリリースと判定される`・`ベータ版の印で、先行公開のリリースになる`・`印の版とその commit の番号が違えば公開しない`・`番号の無い commit の印は公開しない`・`main の祖先でない commit の印は公開しない`・`修正の枝の印も、main の祖先でなければ公開しない`・`決めた形でない印は、どのチャンネルにも配らない`）を消す。
  `check-artifacts.sh` の `配布物が 1 つでも欠ければ公開しない` の印と、`tools/check-vulns-wiring.sh` の `印の組み立ての job は脆弱性の検査を待つ` の印も消す（REMOVED の Requirement にだけあった Scenario）。
  `check-guards.sh workflows` と `--self-test` に印: `ラベルの workflow は、書く job を承認の Environment に置き、論理をスクリプトに置く`・`判定の job は、Environment も鍵も持たず、承認の job の前にある`・`Git タグの push で起きる workflow は無い`（`on.push.tags` を持つ workflow と `release.yml` が無い）・中身を変えた `ラベルの操作の job は、署名と書き込みの前に承認者を確かめる`（`label.sh` の中で `check-guards.sh approvals` が `sign-apk.sh` と書く要求より前）。旧い印 `公開の job は、署名の前に承認者を確かめる` は消す。
  `tools/check-vulns-wiring.sh` と `--self-test` に印 `ラベルの workflow は、判定と承認の後の両方で脆弱性の検査を呼ぶ`（`label.sh` の `plan` と `apply` の両方で `check-vulns.sh --number`）・`ラベルの workflow は、PostgreSQL の minor の遅れの検査を呼ばない`。`開発版の組み立てと公開は脆弱性の検査を待たない` は今の印のまま。
  `ci.yml` で `tools/release/label.sh --self-test` を走らせる（`check-guards.sh workflows` がそれを見る）
  検証: `tools/release/check-guards.sh --self-test` rc=0 / `tools/release/check-guards.sh workflows` rc=0 / `tools/check-vulns-wiring.sh --self-test` rc=0 / `tools/check-vulns-wiring.sh` rc=0 / `tools/release/version.sh --self-test` rc=0 /
  `bash -c 'test ! -e .github/workflows/release.yml && ! grep -rn "tags: \[.v\*" .github/workflows/ && ! grep -rn "ASHIATO_SOURCE_REF" .github/workflows/'` rc=0 / `bash -c 'f="$1"; actionlint "$f" || docker run --rm -v "$PWD:/repo" -w /repo rhysd/actionlint:1.7.7 "$f"' _ .github/workflows/label.yml` rc=0

## Task 10: 配る手順の文書と申し送り

- [x] 10.1 `docs/release.md` のタグ `v*` の節を、ラベルの節に書き直す: ラベルの操作（`label.yml` を起こす・判定の要約を見る・承認する。D4）・前の番号へ戻す（D10）・ベータ版が付いて動く（D11）・取り下げ（D14）・急ぎの直し（main で直して次の番号。D9）・
  最初の公開の前に本人が入れる設定と順（「エージェントの資格情報の切り替え → ルールセット（`v*`・`build-*` の作成・削除・付け替え。例外は GitHub Actions）と Environment `release`（承認者は本人・管理者が飛ばせない・配る対象は枝 `main`）→ `check-guards.sh owner` → 鍵 → 変数 `ASHIATO_LABELS_OPEN`」。D12・D13）と、最初の公開を ST63・ST64 の後にすること・変数と job の中の確かめが守りの本体でないこと。
  §0 の番号の節の 2 行も Q2 の答えに合わせて書き直す（「下書きのリリースに全部残す…消さない」を「正式版かベータ版のラベルを一度も付けていない番号の下書きの配布物は、作った日時から 91 日を過ぎると番号付けが消す（`number.sh prune`。この change が入った時から消し、変数 `ASHIATO_LABELS_OPEN` は見ない）。ラベルを付けた番号の下書きとタグ `build-*` は消さない」に、「走らせ直せば欠けた配布物だけを足す」に「消した番号（`ashiato-pruned:` の行）には何も足さない」を添える。D8・D19・Q11。docs/audit/2026-12-03-st62-fr135-consistency.md の C2）。
  `docs/release.md` を読む試験を `check-guards.sh --self-test` に足し、印 `配る手順の文書は、最初の公開の前の設定と順を持つ` を置く（spec の THEN の語がこの順に出ることと、急ぎの直しの節があることを見る）。
  `docs/handoff/ST63.md`・`docs/handoff/ST64.md` の `## st62-promote-labels` の節は上流が書いた。実装で名前（ラベルの行・配布物の名前・スクリプトのオプション）が変わったら、その節を直す
  検証: `tools/release/check-guards.sh --self-test` rc=0 / `bash -c 'grep -q "## st62-promote-labels" docs/handoff/ST63.md && grep -q "## st62-promote-labels" docs/handoff/ST64.md && grep -q "ASHIATO_LABELS_OPEN" docs/release.md'` rc=0 / `bash -c '! grep -q "下書きのリリースに全部残す" docs/release.md && grep -q "ashiato-pruned" docs/release.md && grep -q "number.sh prune" docs/release.md'` rc=0 / `python3 scripts/check_scenarios.py . st62-promote-labels` rc=0

## 人間の確認待ち（確認バッチ。PR が main に入った後）

下流の実装の中では本物の配布元に書かないので、配布元での確かめはここで行う。Scenario ではない —— 前提の確かさを上げる確かめと、完了の判定を使い捨ての配布元で確かめるもの（Q6 の推奨）。

- [ ] 11.1 **使い捨ての配布元での通し**（完了の判定 1 つ目・D12）: 本人が使い捨てのリポジトリを作り、使い捨ての正式な鍵と、番号 `0.2.x` の下書き（本物の下書きの配布物を写したもの）を置き、main と、その番号の commit を指す印 `build-0.2.x` を使い捨てのリポジトリへ push する（下書きの説明文の `ashiato-build:` の commit と同じ。`ashiato-built-at:` の行も書く）。使い捨てのリポジトリの clone（`origin` が使い捨てを指す。違えば `label.sh` は git の配布元が違うと止まる。review/code.md R3）から `tools/release/label.sh` を `--repo <使い捨て>` で `beta` → `official` の順に走らせる。公開リリースの配布物の SHA-256 が下書きと同じ（APK は `check-artifacts.sh apk-same`）・記録のタグの注釈・ラベルの行を見る
- [ ] 11.2 **workflow の token での通し**（D4・D13。review/spec.md R5・R13）: 11.1 のリポジトリに main・`label.yml`・ルールセット（`v*`・`build-*`。例外は GitHub Actions）・Environment `release`・変数を入れ、`label.yml` を workflow_dispatch で起こす。判定の job が下書きを読めること、承認の後の job の `rules`・`environments`・`approvals` が workflow の token で通ること、`check-guards.sh owner` が本人の資格情報で通ることを見る。あわせて、main 以外の枝の workflow から `v*` のタグを作れないこと（GitHub Actions の例外の範囲。P14）と、ルールセットを入れた後も開発版の作り直し（`nightly.yml`）が通ることを見る。違えば上流へ返す。さらに、ラベルの操作の 1 本ずつ（`concurrency`。D4・review/code.md R12・R22）の振る舞いを見る: (a) 承認待ちの run があるときに `retract` を起こすと判定も始まらず待ちになり、承認待ちを却下すると始まる (b) 待ちがあるときにもう 1 本起こすと前の待ちが取り消される（取り消された run は何も書いていない）。`docs/release.md` §4 の記述と違えば、D4 の反転条件で上流へ返す
- [ ] 11.3 **取り下げの GitHub の振る舞い**（D14・Risks）: 11.2 のリポジトリで取り下げを走らせ、公開リリースが下書きに戻り、タグ `v<番号>` が残り、認証なしの `releases?per_page=20` から消えることを見る。戻らなければ D14 の反転条件で上流へ返す
- [ ] 11.6 **下書きの配布物を消す GitHub の振る舞い**（D8・D19・P19・Risks）: 11.2 のリポジトリで、ラベルの無い番号の下書きの説明文の `ashiato-built-at:` を 92 日前に書き換え、`tools/release/number.sh prune` を `--repo` 相当（`GH_REPO` と `ASHIATO_NUMBER_REMOTE`）で走らせる。下書きの配布物だけが消え、下書きのリリース・説明文・タグ `build-<番号>` が残ること、記録のタグのある番号は残ることを見る。下書きごと消えれば D19 の反転条件で上流へ返す
- [ ] 11.4 **承認の画面**（D4・Risks）: 11.2 の run で、Environment の承認を待つ画面から判定の要約（今の番号・次の番号・効いた例外）が見えるかを見る。見えなければ上流へ返す。終わったら使い捨てのリポジトリを消す
- [ ] 11.5 **本物の配布元はまだ開いていない**（D12・D13）: `tools/release/check-guards.sh rules --repo rai-256/ashiato` と `approvals` が、設定が入っていないことで落ちる（P11 のまま）ことと、リポジトリ変数 `ASHIATO_LABELS_OPEN` が無いことを見る。開けるのは ST63・ST64 の後の本人の操作
