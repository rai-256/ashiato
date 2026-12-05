# ST62 —— 正式版とベータ版の札を、操作 1 つで番号へ動かして出す

change: `openspec/changes/st62-promote-labels/`

## deep.md に積んだ未決（A）

なし

## 仮決め（B）と Ruling

design の（仮）:
- D1（仮）. ラベルを付けた番号の記録は、注釈つきの Git タグ `v<番号>`（premises の C1。review/deep.md R7）
- D2（仮）. 付ける前に、移行と送信契約を、ラベルのある全番号と main の HEAD に照らす（premises の C6。review/deep.md R1）
- D4（仮）. ラベルの操作は手動実行 `label.yml`。読むだけの判定 → 承認 → 書く（premises の C5。review/deep.md R15・review/spec.md R5）
- D5（仮）. 脆弱性の検査は、配る物に入る依存だけ。版は番号の commit、例外は main（deep.md Q8）
- D6（仮）. 配布元での表し方: 番号ごとの公開リリース `v<番号>`・説明文の行 `ashiato-labels:`・配布物の名前 `<番号>-build`（premises の C2・P16〜P18。review/deep.md R4・R8、review/spec.md R4・R6・R7・R8）
- D7（仮）. 携帯の APK は、その番号に初めてラベルを付けるときに 1 回だけ正式な鍵で署名する（deep.md Q1。premises の C3・P3）
- D9（仮）. 急ぎの直しは main で直して次の番号へ正式版のラベルを動かす（deep.md Q3）
- D10（仮）. ラベルは前の番号へも動かせる（deep.md Q4）
- D11（仮）. 正式版がベータ版より新しい番号へ動いたら、ベータ版も同じ番号へ動く（deep.md Q5）
- D12（仮）. 最初の本物の公開は ST63・ST64 の後。リポジトリ変数 `ASHIATO_LABELS_OPEN` は誤って開かないための仕掛け（deep.md Q6。premises の P1・P8・P15）
- D13（仮）. 書く前に、配布元の守りの設定を機械が確かめる。読めない設定は本人が確かめる（deep.md Q7。premises の C4・P10・P11・P14・P16）
- D14（仮）. 取り下げは、ラベルの無い公開リリースを下書きへ戻す（deep.md Q9）
- D20（仮）. 消す手順を番号付けの workflow に繋ぐ形: 組む条件と、消す手順が落ちたとき（deep.md Q11 の答えを写すときに provisional-review.md D19 が見つけた 2 件）
- D21（仮）. 取り下げの判定は、変数と公開リリースのラベルの行だけを見る（deep.md Q9 と同じ向き。review/code.md R1・R6）
- D22（仮）. git の配布元が `--repo` と違えば、ラベルの操作は何もしない（review/code.md R3・R9）

全 Task の ledger に `Ruling:` の行は無い。

## Task

10 Task のうち、埋めた Task は 10 本。

残した項目:
- 11.1（人間の確認待ち（確認バッチが持つ））: 11.1 **使い捨ての配布元での通し**（完了の判定 1 つ目・D12）: 本人が使い捨てのリポジトリを作り、使い捨ての正式な鍵と、番号 `0.2.x` の下書き（本物の下書きの配布物を写したもの）を置き、main と、その番号の commit を指す印 `build-0.2.x` を使い捨てのリポジトリへ push する（下書きの説明文の `ashiato-build:` の commit と同じ。`ashiato-built-at:` の行も書く）。使い捨てのリポジトリの clone（`origin` が使い捨てを指す。違えば `label.sh` は git の配布元が違うと止まる。review/code.md R3）から `tools/release/label.sh` を `--repo <使い捨て>` で `beta` → `official` の順に走らせる。公開リリースの配布物の SHA-256 が下書きと同じ（APK は `check-artifacts.sh apk-same`）・記録のタグの注釈・ラベルの行を見る
- 11.2（人間の確認待ち（確認バッチが持つ））: 11.2 **workflow の token での通し**（D4・D13。review/spec.md R5・R13）: 11.1 のリポジトリに main・`label.yml`・ルールセット（`v*`・`build-*`。例外は GitHub Actions）・Environment `release`・変数を入れ、`label.yml` を workflow_dispatch で起こす。判定の job が下書きを読めること、承認の後の job の `rules`・`environments`・`approvals` が workflow の token で通ること、`check-guards.sh owner` が本人の資格情報で通ることを見る。あわせて、main 以外の枝の workflow から `v*` のタグを作れないこと（GitHub Actions の例外の範囲。P14）と、ルールセットを入れた後も開発版の作り直し（`nightly.yml`）が通ることを見る。違えば上流へ返す。さらに、ラベルの操作の 1 本ずつ（`concurrency`。D4・review/code.md R12・R22）の振る舞いを見る: (a) 承認待ちの run があるときに `retract` を起こすと判定も始まらず待ちになり、承認待ちを却下すると始まる (b) 待ちがあるときにもう 1 本起こすと前の待ちが取り消される（取り消された run は何も書いていない）。`docs/release.md` §4 の記述と違えば、D4 の反転条件で上流へ返す
- 11.3（人間の確認待ち（確認バッチが持つ））: 11.3 **取り下げの GitHub の振る舞い**（D14・Risks）: 11.2 のリポジトリで取り下げを走らせ、公開リリースが下書きに戻り、タグ `v<番号>` が残り、認証なしの `releases?per_page=20` から消えることを見る。戻らなければ D14 の反転条件で上流へ返す
- 11.6（人間の確認待ち（確認バッチが持つ））: 11.6 **下書きの配布物を消す GitHub の振る舞い**（D8・D19・P19・Risks）: 11.2 のリポジトリで、ラベルの無い番号の下書きの説明文の `ashiato-built-at:` を 92 日前に書き換え、`tools/release/number.sh prune` を `--repo` 相当（`GH_REPO` と `ASHIATO_NUMBER_REMOTE`）で走らせる。下書きの配布物だけが消え、下書きのリリース・説明文・タグ `build-<番号>` が残ること、記録のタグのある番号は残ることを見る。下書きごと消えれば D19 の反転条件で上流へ返す
- 11.4（人間の確認待ち（確認バッチが持つ））: 11.4 **承認の画面**（D4・Risks）: 11.2 の run で、Environment の承認を待つ画面から判定の要約（今の番号・次の番号・効いた例外）が見えるかを見る。見えなければ上流へ返す。終わったら使い捨てのリポジトリを消す
- 11.5（人間の確認待ち（確認バッチが持つ））: 11.5 **本物の配布元はまだ開いていない**（D12・D13）: `tools/release/check-guards.sh rules --repo rai-256/ashiato` と `approvals` が、設定が入っていないことで落ちる（P11 のまま）ことと、リポジトリ変数 `ASHIATO_LABELS_OPEN` が無いことを見る。開けるのは ST63・ST64 の後の本人の操作

## 通した検証（`evidence.jsonl` の項目とコマンドごとの最新）

- 1.1 `tools/check-released-migrations.sh --self-test` → rc=0（PASS・head cea2252）
- 1.1 `tools/check-released-migrations.sh` → rc=0（PASS・head cea2252）
- 1.2 `tools/check-contract-version.sh --self-test` → rc=0（PASS・head cea2252）
- 1.2 `tools/check-contract-version.sh` → rc=0（PASS・head cea2252）
- 1.3 `tools/check-satellite-contract.sh --self-test` → rc=0（PASS・head cea2252）
- 2.1 `tools/check-vulns.sh --self-test` → rc=0（PASS・head 3637350）
- 3.1 `tools/release/check-artifacts.sh --self-test` → rc=0（PASS・head a0d57bf）
- 3.1 `tools/release/notices.sh --self-test` → rc=0（PASS・head a0d57bf）
- 3.1 `bash -c '! grep -n "ASHIATO_SOURCE_REF" tools/release/*.sh'` → rc=0（PASS・head a0d57bf）
- 3.2 `tools/release/number.sh --self-test` → rc=0（PASS・head 312f90c）
- 3.2 `tools/release/build.sh --self-test` → rc=0（PASS・head 312f90c）
- 3.2 `bash -c 'grep -q "ASHIATO_ASSET_VERSION" .github/workflows/number.yml'` → rc=0（PASS・head 312f90c）
- 3.3 `tools/release/number.sh --self-test` → rc=0（PASS・head 312f90c）
- 3.3 `bash -c 'out=$(tools/release/number.sh --self-test 2>&1); test "$(grep -c "^== Scenario: " <<<"$out")" -ge 20'` → rc=0（PASS・head 312f90c）
- 3.3 `tools/release/check-guards.sh --self-test` → rc=0（PASS・head 312f90c）
- 3.3 `tools/release/check-guards.sh workflows` → rc=0（PASS・head 312f90c）
- 4.1 `tools/release/check-guards.sh --self-test` → rc=0（PASS・head 312f90c）
- 4.2 `tools/release/check-guards.sh --self-test` → rc=0（PASS・head 6b8839e）
- 5.1 `tools/release/label.sh --self-test` → rc=0（PASS・head 312f90c）
- 5.1 `bash -c 'out=$(tools/release/label.sh --self-test 2>&1); test "$(grep -c "^== Scenario: " <<<"$out")" -ge 14'` → rc=0（PASS・head 312f90c）
- 6.1 `tools/release/label.sh --self-test` → rc=0（PASS・head 312f90c）
- 6.1 `bash -c 'out=$(tools/release/label.sh --self-test 2>&1); test "$(grep -c "^== Scenario: " <<<"$out")" -ge 36'` → rc=0（PASS・head 312f90c）
- 6.1 `tools/release/sign-apk.sh --self-test` → rc=0（PASS・head 312f90c）
- 7.1 `tools/release/label.sh --self-test` → rc=0（PASS・head 312f90c）
- 7.1 `bash -c 'out=$(tools/release/label.sh --self-test 2>&1); test "$(grep -c "^== Scenario: " <<<"$out")" -ge 41'` → rc=0（PASS・head 312f90c）
- 8.1 `bash -c 'scripts/quiet-run ct -- cargo test -p ashiato-update-check st62_ && test "$(cargo test -p ashiato-update-check st62_ -- --list 2>/dev/null | grep -c ": test$")" -ge 2'` → rc=0（PASS・head 312f90c）
- 8.1 `scripts/quiet-run unit -- ./collector-android/gradlew -p collector-android :app:testDebugUnitTest --tests '*St62UpdateCheckTest*'` → rc=0（PASS・head 312f90c）
- 9.1 `tools/release/check-guards.sh --self-test` → rc=0（PASS・head 312f90c）
- 9.1 `tools/release/check-guards.sh workflows` → rc=0（PASS・head 312f90c）
- 9.1 `tools/check-vulns-wiring.sh --self-test` → rc=0（PASS・head 312f90c）
- 9.1 `tools/check-vulns-wiring.sh` → rc=0（PASS・head 312f90c）
- 9.1 `tools/release/version.sh --self-test` → rc=0（PASS・head 312f90c）
- 9.1 `bash -c 'test ! -e .github/workflows/release.yml && ! grep -rn "tags: \[.v\*" .github/workflows/ && ! grep -rn "ASHIATO_SOURCE_REF" .github/workflows/'` → rc=0（PASS・head 312f90c）
- 9.1 `bash -c 'f="$1"; actionlint "$f" || docker run --rm -v "$PWD:/repo" -w /repo rhysd/actionlint:1.7.7 "$f"' _ .github/workflows/label.yml` → rc=0（PASS・head 312f90c）
- 10.1 `tools/release/check-guards.sh --self-test` → rc=0（PASS・head 312f90c）
- 10.1 `bash -c 'grep -q "## st62-promote-labels" docs/handoff/ST63.md && grep -q "## st62-promote-labels" docs/handoff/ST64.md && grep -q "ASHIATO_LABELS_OPEN" docs/release.md'` → rc=0（PASS・head 312f90c）
- 10.1 `bash -c '! grep -q "下書きのリリースに全部残す" docs/release.md && grep -q "ashiato-pruned" docs/release.md && grep -q "number.sh prune" docs/release.md'` → rc=0（PASS・head 312f90c）
- 10.1 `python3 scripts/check_scenarios.py . st62-promote-labels` → rc=0（PASS・head 312f90c）

## レビュー（`review/code.md`）

- 指摘 25 件（fixed 25）
- 処置の re-review: 3 回。最後の判定が NOT ADDRESSED のもの: なし

## 未処置の申し送り

- st61-auto-version-bump R3 — 番号の組み立ての消し方と、番号の印 build-* の守り（`docs/handoff/ST62.md`。review/code.md で触れていない）
- st61-auto-version-bump R12 — 急ぎの直しの未決は開いたまま（`docs/handoff/ST62.md`。review/code.md で触れていない）
