# CH46 —— 本番相当の実行時試験（まっさらな Windows・本物の量・異常終了と再起動）

change: `openspec/changes/ch46-production-like-runtime-tests/`

## deep.md に積んだ未決（A）

なし

## 仮決め（B）と Ruling

design の（仮）:
- D4（仮）. 本番の守りの見分け方
- D5（仮）. Sandbox は網を切って起こし、CH21 の部品で入れる【Q3】
- D6（仮）. 確認バッチでは、配る物を変えた PR ごとに、その PR の CI の zip で準備の中で走らせる【Q2】
- D7（仮）. 量の統計の取り方と置き場【Q4・Q5】
- D8（仮）. 量の決め方【Q6】
- D9（仮）. 時間のかかる場面は控えを古くして置く【Q7】
- D10（仮）. 異常終了の場面と、どこで走らせるか【Q12】
- D11（仮）. 夜間の workflow と、受け皿への置き方【Q9】
- D12（仮）. 戻した版の証跡の形【Q8】
- D13（仮）. xfail の印【Q10】
- D15（仮）. 前の版から更新する経路の前の版と、更新の仕方【Q13】
- D17（仮）. CH33 の戻した版の証跡は、今の版で起動が通る件数で取る【Q14 に伴う】
- D20（仮）. 携帯の本物の量の印は起動の不具合だけを受け、判定まで届く件数の試験を夜間に足す（2026-12-22。review/code.md R2）
- D22（仮）. 前の版から更新する経路の今の版は、試験の組み立てと試験の署名で入れる（2026-12-22。review/code.md R1）
- D23（仮）. 統計の使い捨ての DB は網に載せず、合言葉を推測できない値にする（2026-12-22。review/code.md R14）
- D24（仮）. 統計を強制終了した残りは、次の実行が消して知らせる（2026-12-22。review/code.md R15）

全 Task の ledger の `Ruling:`（逐語）:
- Ruling: 11.1 の Scenario の印は tools/runtime-tests/check-scope.sh に置いた（Global Constraints の名前の一覧に無い台本を 1 つ足した）。check_scenarios.py は .md を読まず、tasks.md の echo は数えないため。11.1 の検証コマンドは今も通るので変えていない（plan_fix.py は旧コマンドの FAIL が要る）。実際の比較は CH46 のブランチ専用で、CI は --self-test だけを走らせる — review 1 F1
- Ruling: 量は PC=c02-*、携帯=c01-* で数え s01-stay は除く。p50/p95 は日の件数の最大で重み付き平均、最大は最大、有効数字 2 桁 — D8 が複数ソースのまとめ方を決めていない — design D19 / D8
- Ruling: volume_backlog の送信の打ち切りを固定 200 回から「件数/200 + 200」にし、volume-pc.sh は例を release で組む — 固定の上限では本物の量の 4 万件で止まり、debug では夜間の job の時間に収まらない。合否の条件は変えていない — design D8・tasks 6.1

## Task

13 Task のうち、埋めた Task は 13 本。

残した項目:
- 14.1（人間の確認待ち（確認バッチが持つ））: 14.1 この change の PR の CI で、`ci`（`chain` の自己試験を含む）と、`pull_request` で起きた `runtime-nightly.yml` の `volume-pc`・`volume-android`・`crash-restart` が緑になり、`issues` の job は走らない（skipped）。AI が CI の記録で確かめる。済みの条件:
- 14.2（人間の確認待ち（確認バッチが持つ））: 14.2 merge の後の最初の夜に、`runtime-nightly.yml` が予定で走り、3 つの試験が緑か、落ちたなら受け皿に `実行時試験` の issue が開いている。AI が CI の記録で確かめる。済みの条件:
- 14.3（人間の確認待ち（確認バッチが持つ））: 14.3 merge の後、配る物を変えた PR が入った最初の確認バッチで、`dist/verify-<tag>/manifest.md` の冒頭にまっさらな Windows の試験の PR ごとの結果の行（新しく入れる経路と前の版から更新する経路の 2 つの結果）があり、落ちた・走らなかったなら受け皿に issue がある。AI が置き場と issue で確かめる。

## 通した検証（`evidence.jsonl` の項目とコマンドごとの最新）

- 1.1 `scripts/quiet-run stats -- tools/runtime-tests/stats.sh --self-test` → rc=0（PASS・head 0cc8a41）
- 1.2 `tools/runtime-tests/stats.sh --check-volumes tools/runtime-tests/volumes.env` → rc=0（PASS・head 0cc8a41）
- 2.1 `tools/runtime-tests/guard.sh --self-test` → rc=0（PASS・head 60c7a99）
- 2.1 `tools/release/install-check.sh --self-test` → rc=0（PASS・head 60c7a99）
- 2.1 `bash -c 'echo "== Scenario: 既にある試験のスクリプトは、本番の守りを読み込む行のほかに差分が無い"; b=$(git merge-base origin/main HEAD) || exit 1; d=$(git diff -U0 "$b" -- tools/release/install-check.sh tools/release/soak-install.sh | grep -E "^[-+][^-+]") || exit 1; ! printf "%s\n" "$d" | grep -E "^-" && ! printf "%s\n" "$d" | grep -vE "runtime-tests/guard\.sh|runtime_guard"'` → rc=0（PASS・head 60c7a99）
- 2.1 `tools/release/soak-install.sh --self-test` → rc=0（PASS・head 60c7a99）
- 3.1 `tools/runtime-tests/report.sh --self-test` → rc=0（PASS・head 60c7a99）
- 3.2 `tools/runtime-tests/xfail.sh --self-test` → rc=0（PASS・head 60c7a99）
- 3.2 `tools/runtime-tests/xfail.sh --check` → rc=0（PASS・head 60c7a99）
- 3.3 `tools/runtime-tests/xfail.sh --self-test` → rc=0（PASS・head 60c7a99）
- 3.3 `tools/runtime-tests/xfail.sh --check` → rc=0（PASS・head 60c7a99）
- 4.1 `bash -c 'python3 -c "import json,sys; d=json.load(open(\"tools/workbox.json\")); sys.exit(0 if any(\"runtime-tests/(sandbox-install\" in x for x in d[\"host_only\"]) else 1)"'` → rc=0（PASS・head a7f8b3f）
- 4.1 `bash -c 'grep -n "網を切った Sandbox" openspec/changes/ch46-production-like-runtime-tests/premises.md | grep -q "| 5 |"'` → rc=0（PASS・head a7f8b3f）
- 4.2 `tools/runtime-tests/sandbox-install.sh --self-test` → rc=0（PASS・head 56bf588）
- 4.2 `bash -c 'z="$TMPDIR/ch46-zips"; scripts/quiet-run buildpc -- tools/tsukau/build-pc.sh "$z" && scripts/quiet-run sandbox -- tools/runtime-tests/sandbox-install.sh --no-report --path fresh --zips "$z"'` → rc=0（PASS・head a7f8b3f）
- 4.3 `tools/runtime-tests/sandbox-install.sh --self-test` → rc=0（PASS・head 56bf588）
- 4.3 `bash -c 'z="$TMPDIR/ch46-zips"; scripts/quiet-run buildpc -- tools/tsukau/build-pc.sh "$z" && scripts/quiet-run sandbox -- tools/runtime-tests/sandbox-install.sh --no-report --path upgrade --zips "$z" --commit "$(git rev-parse HEAD)"'` → rc=2（FAIL・head fb28f62）
- 4.3 `tools/runtime-tests/sandbox-upgrade-local.sh` → rc=0（PASS・head fb28f62）
- 5.1 `tools/runtime-tests/sandbox-prs.sh --self-test` → rc=0（PASS・head 1ed965b）
- 6.1 `tools/runtime-tests/volume-pc.sh --self-test` → rc=0（PASS・head 60c7a99）
- 6.1 `scripts/quiet-run volume -- tools/runtime-tests/volume-pc.sh` → rc=0（PASS・head 60c7a99）
- 7.1 `scripts/quiet-run emu -- tools/runtime-tests/volume-android.sh` → rc=0（PASS・head ae6d628）
- 7.1 `bash -c 'grep -q "Ch46VolumeInstrumentedTest" .github/workflows/ci.yml && grep -q "Ch46VolumeInstrumentedTest" tools/android-emulator.sh'` → rc=0（PASS・head 56bf588）
- 7.1 `tools/runtime-tests/volume-android.sh --self-test` → rc=0（PASS・head 56bf588）
- 7.1 `bash -c 'echo "== Scenario: 携帯の量の試験は、利用者と同じ起動の画面を開いて起こし、送信のサービスを直に起こさない"; f=collector-android/app/src/androidTest/kotlin/dev/ashiato/collector/Ch46VolumeInstrumentedTest.kt; grep -q "launchMainSkippingSetup" "$f" && ! grep -nE "start(Foreground)?Service\\(" "$f"'` → rc=0（PASS・head 56bf588）
- 7.1 `bash -c 'f="$TMPDIR/xfail.txt"; printf "volume-android\t#1\nvolume-pc\t#1\ncrash-restart\t#1\n" >"$f"; export RUNTIME_TESTS_XFAIL_FILE="$f"; tools/runtime-tests/volume-android.sh --self-test && tools/runtime-tests/volume-pc.sh --self-test && tools/runtime-tests/crash-restart.sh --self-test'` → rc=0（PASS・head 56bf588）
- 7.2 `scripts/quiet-run emu -- tools/runtime-tests/volume-android.sh` → rc=0（PASS・head 76842db）
- 7.2 `tools/runtime-tests/xfail.sh --check` → rc=0（PASS・head 76842db）
- 7.2 `bash -c 'tools/runtime-tests/volume-android.sh --self-test && tools/runtime-tests/volume-pc.sh --self-test && tools/runtime-tests/crash-restart.sh --self-test'` → rc=0（PASS・head 76842db）
- 8.1 `tools/runtime-tests/crash-restart.sh --self-test` → rc=0（PASS・head 60c7a99）
- 9.1 `tools/runtime-tests/check-workflow.sh --self-test` → rc=0（PASS・head 60c7a99）
- 9.1 `tools/runtime-tests/check-workflow.sh .github/workflows/runtime-nightly.yml` → rc=0（PASS・head 60c7a99）
- 10.1 `tools/runtime-tests/check-reverted.sh --self-test` → rc=0（PASS・head 89e16d5）
- 10.2 `tools/runtime-tests/check-reverted.sh openspec/changes/ch46-production-like-runtime-tests/evidence/reverted.md` → rc=0（PASS・head 553241a）
- 10.2 `bash -c 'test -z "$(git ls-remote --heads origin "runtime-check/*")"'` → rc=0（PASS・head 553241a）
- 10.3 `tools/runtime-tests/self-test-all.sh` → rc=0（PASS・head 60c7a99）
- 11.1 `bash -c 'echo "== Scenario: この change の差分に、製品のコードが無い"; base=$(git merge-base origin/main HEAD) || exit 1; out=$(git diff --name-only "$base" -- crates collector-android/app/src/main web/src migrations | grep -vE "^crates/[^/]+/(examples|tests)/|_tests\.rs$" || true); [ -z "$out" ] || { echo "製品のコードに差分: $out"; exit 1; }'` → rc=0（PASS・head 60c7a99）
- 11.1 `bash -c 'base=$(git merge-base origin/main HEAD) || exit 1; files=$( { git diff --name-only "$base" -- . && git ls-files -o --exclude-standard; } ) || exit 1; if printf "%s\n" "$files" | grep -vE "^(tools/runtime-tests/|tools/release/(install-check|soak-install)\.sh|tools/verify-prep\.sh|tools/workbox\.json|tools/android-emulator\.sh|tools/tsukau/|\.github/workflows/(runtime-nightly|ci)\.yml|crates/collector-windows/examples/|collector-android/app/src/androidTest/|docs/testing\.md|docs/changes/CH46\.md|openspec/changes/ch46-production-like-runtime-tests/|docs/briefs/CH46|\.superpowers/|$)"; then echo "範囲の外に触れた"; exit 1; fi'` → rc=0（PASS・head 60c7a99）
- 12.1 `scripts/quiet-run stats -- tools/runtime-tests/stats.sh --self-test` → rc=0（PASS・head cb15e56）
- 12.1 `bash -c 'grep -A2 "pg_restore" tools/runtime-tests/stats.sh | grep -q -- "--no-acl"'` → rc=0（PASS・head cb15e56）
- 13.1 `tools/runtime-tests/stats.sh --check-volumes tools/runtime-tests/volumes.env` → rc=0（PASS・head 4b26b93）
- 13.1 `bash -c 'grep -n "本番の DB の手動の写し" openspec/changes/ch46-production-like-runtime-tests/premises.md | grep -q "| 4 |"'` → rc=0（PASS・head 4b26b93）
- 13.1 `scripts/quiet-run volume -- tools/runtime-tests/volume-pc.sh` → rc=0（PASS・head 4b26b93）

## レビュー（`review/code.md`）

- 指摘 36 件（fixed 36）
- 処置の re-review: 6 回。最後の判定が NOT ADDRESSED のもの: なし

## 未処置の申し送り

なし
