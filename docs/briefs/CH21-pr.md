# CH21 —— 確認バッチの前に、その回で足した機能を使ってみる席（/tsukau）で確かめ、違和感を直すか人間に回す

change: `openspec/changes/ch21-trial-use-before-verify/`

## deep.md に積んだ未決（A）

なし

## 仮決め（B）と Ruling

design の（仮）:
- D1（仮）. 差し込み口は `tools/tsukau/` に置き、置き場を明示する
- D3（仮）. PC の相手は Sandbox を 1 つだけ起こし、自分の id だけを、中のログを写してから止める（review/deep.md R4）
- D5（仮）. PC の配る zip は、席を呼ぶ前に確認バッチの木から手元で組み、立てる時間に数えない（深掘り Q7・review/deep.md R11）
- D7（仮）. 画面の相手は録画の専用環境と同じ立て方にし、本物の合言葉と確認バッチの DB を席に渡さない（review/deep.md R2）
- D9（仮）. 席は使い捨ての作業ツリーで走らせる（review/deep.md R2）
- D37（仮）. 前の回で試した候補は、作り直した手順書にも件数と伏せた題を載せる（review/code.md R6）
- D38（仮）. 公開する候補 ID は `C` と 1〜4 桁の数字だけに丸める（review/code.md R51）
- D41（仮）. 確認バッチから席を呼ぶスイッチは、準備を走らせる利用者のホームの 1 つのファイルにし、既定は無い（呼ばない）（settle の第 2 回の Q-S1 の答えの細部）
- D22（仮）. 携帯の相手は、専用の AVD のエミュレータを 1 つだけ、画面を出さずまっさらに起こし、自分の serial だけを操作して止める（仕様への違和感）
- D30（仮）. 携帯の相手の APK は、配る APK でなく debug の組み立てを、その回のサーバ向けに up の中で組み、資格情報は -P で渡す（仕様への違和感。旧 D23。review/spec.md R32 で立て直した）
- D35（仮）. 起動の時から網を持たせない道は、利用者と網の名前空間を分けた箱（`unshare`）にし、エミュレータの網の引数には頼らない（Q-G2 の答えの細部）
- D26（仮）. 網の確かめは、塞ぐ前に届くことと塞いだ後に届かないことの対で見る（review/spec.md R22・R24）
- D29（仮）. Sandbox で通す外の範囲は、GitHub の番地の表から組み、自己試験で私設網と手元の網を含まないことを固定する（review/spec.md R23。2026-12-02 の本人の答えで GitHub だけにした）
- D36（仮）. `wsb` と `powershell.exe` は Windows 側のフォルダで呼び、`wsb list` が応えなければ立てない（2026-12-02 の実測）
- D33（仮）. 外した後も `adb` か `emulator` が名前で見つかれば、どの相手の席も呼ばない（IMP-13 の答えの細部）
- D34（仮）. 手で呼ぶ `/tsukau` の席の環境から外す口は、harness2 に差し込み口の鍵として依頼し、入ったら `tsukau.json` に足す（IMP-13 の答えの細部）

全 Task の ledger の `Ruling:`（逐語）:
- 全 Task の ledger に `Ruling:` の行は無い。

## Task

16 Task のうち、埋めた Task は 16 本。
残した項目は無い。

## 通した検証（`evidence.jsonl` の項目とコマンドごとの最新）

- 1.1 `bash -c 'tools/tsukau/build-pc.sh "$TMPDIR/pc" && test "$(ls "$TMPDIR"/pc/ashiato-server-*-windows-x86_64.zip | wc -l)" -eq 1 && test "$(ls "$TMPDIR"/pc/ashiato-collector-windows-*.zip | wc -l)" -eq 1 && test ! -e /mnt/c/dev/ashiato2-tsukau-build/src/.env && test ! -e /mnt/c/dev/ashiato2-tsukau-build/src/dist'` → rc=0（PASS・head 629824b）
- 1.2 `bash -c 'grep -Eq "build-pc: 冷えた [0-9]+ 秒・温まった [0-9]+ 秒" openspec/changes/ch21-trial-use-before-verify/premises.md'` → rc=0（PASS・head 629824b）
- 2.1 `tools/tsukau/public-title.sh --self-test` → rc=0（PASS・head 022f1f1）
- 2.1 `bash -c 'test "$(grep -c "^ *# Scenario: " tools/tsukau/public-title.sh)" -ge 5'` → rc=0（PASS・head 022f1f1）
- 3.1 `tools/tsukau/verify-batch.sh --self-test` → rc=0（PASS・head e019f73）
- 3.1 `bash -c 'test "$(grep -c "^ *# Scenario: " tools/tsukau/verify-batch.sh)" -ge 8'` → rc=0（PASS・head e019f73）
- 4.1 `tools/tsukau/verify-batch.sh --self-test` → rc=0（PASS・head 7cb01d9）
- 4.1 `bash -c 'test "$(grep -c "^ *# Scenario: " tools/tsukau/verify-batch.sh)" -ge 41'` → rc=0（PASS・head 7cb01d9）
- 4.2 `tools/tsukau/verify-batch.sh --self-test` → rc=0（PASS・head 7cb01d9）
- 4.2 `bash -c 'test "$(grep -c "^ *# Scenario: " tools/tsukau/verify-batch.sh)" -ge 44'` → rc=0（PASS・head 7cb01d9）
- 4.3 `bash -c 'out="$(tools/tsukau/verify-batch.sh real-check-seat-path)" && printf "%s\n" "$out" | grep -q "== Scenario: 本物の席の Bash で、adb と emulator が名前で見つからない"'` → rc=0（PASS・head 7cb01d9）
- 4.3 `bash -c 'grep -E "^\| この PC で \`adb\` と \`emulator\`" openspec/changes/ch21-trial-use-before-verify/premises.md | grep -q "real-check-seat-path"'` → rc=0（PASS・head 7cb01d9）
- 5.1 `tools/tsukau/verify-batch.sh --self-test` → rc=0（PASS・head fa3e514）
- 5.1 `bash -n tools/verify-prep.sh` → rc=0（PASS・head fa3e514）
- 5.1 `bash -c 'test "$(grep -c "^ *# Scenario: " tools/tsukau/verify-batch.sh)" -ge 48'` → rc=0（PASS・head fa3e514）
- 6.1 `tools/tsukau/env-hook.sh --self-test` → rc=0（PASS・head bc0be7b）
- 6.1 `python3 scripts/tsukau.py check` → rc=0（PASS・head bc0be7b）
- 6.1 `bash -c 'test "$(grep -c "^ *# Scenario: " tools/tsukau/env-hook.sh)" -ge 12'` → rc=0（PASS・head bc0be7b）
- 7.1 `tools/tsukau/env-hook.sh --self-test` → rc=0（PASS・head 9744248）
- 7.1 `bash -c 'test "$(grep -c "^ *# Scenario: " tools/tsukau/env-hook.sh)" -ge 29'` → rc=0（PASS・head 9744248）
- 8.1 `bash -c 'out="$(tools/tsukau/env-hook.sh real-check-pc)" && printf "%s\n" "$out" | grep -q "== Scenario: 本物の Sandbox で、私設網と手元の網を塞いだまま配る形が入り、片付けで残らない"'` → rc=0（PASS・head b80a119）
- 9.1 `tools/tsukau/env-hook.sh --self-test` → rc=0（PASS・head fa3e514）
- 9.1 `bash -c 'test "$(grep -c "^ *# Scenario: " tools/tsukau/env-hook.sh)" -ge 59'` → rc=0（PASS・head fa3e514）
- 10.1 `bash -c 'out="$(tools/tsukau/env-hook.sh real-check-android)" && printf "%s\n" "$out" | grep -q "== Scenario: 本物のエミュレータで、網を切ったまま APK が入ってサーバに届き、片付けで残らない" && printf "%s\n" "$out" | grep -q "== Scenario: 本物のエミュレータで、席の口で端末を操作できる"'` → rc=0（PASS・head 649c042）
- 10.1 `bash -c 'test "$(grep -E "^\| (網を切ったエミュレータで|\`svc wifi disable\`|携帯の相手は、その回の環境|画面を出さない|網を持たない箱の中で、adb reverse|この PC の WSL で、利用者と網の名前空間|箱の中の loopback の port から)" openspec/changes/ch21-trial-use-before-verify/premises.md | grep "real-check-android" | grep -c "| 5 |$")" -eq 7'` → rc=0（PASS・head 649c042）
- 11.1 `bash -c 'grep -A3 "tools/check-private.sh --self-test" .github/workflows/ci.yml | grep -q "tools/tsukau/public-title.sh --self-test" && grep -q "tools/tsukau/verify-batch.sh --self-test" .github/workflows/ci.yml && grep -q "tools/tsukau/env-hook.sh --self-test" .github/workflows/ci.yml'` → rc=0（PASS・head f2eb44a）
- 11.2 `bash -c 'grep -q "tools/tsukau" docs/testing.md && grep -q "build-pc.sh" docs/testing.md && grep -q "public-title.sh" docs/testing.md && grep -q "ashiato-tsukau-api35" docs/testing.md && grep -q "phone.sh" docs/testing.md'` → rc=0（PASS・head f2eb44a）
- 11.3 `bash -c 'for f in harness2-request harness2-request-seat-path; do python3 -c "import json,sys; d=json.load(open(sys.argv[1])); assert isinstance(d[\"number\"], int) and d[\"url\"].rstrip(\"/\").endswith(\"/issues/%d\" % d[\"number\"])" openspec/changes/ch21-trial-use-before-verify/$f.placed.json || exit 1; done'` → rc=0（PASS・head f2eb44a）
- 12.1 `tools/tsukau/real-run.sh` → rc=127（BLOCKED_INFRA・head 2fd7c32）
- 12.2 `bash -c 'out="$(tools/tsukau/check-seat-hide.sh)" && printf "%s\n" "$out" | grep -q "== Scenario: harness2 の鍵が入った後は、差し込み口は席から adb と emulator を隠すよう名指す"'` → rc=127（BLOCKED_INFRA・head 2fd7c32）
- 13.1 `python3 scripts/check_scenarios.py . ch21-trial-use-before-verify` → rc=0（PASS・head fa3e514）
- 13.1 `tools/tsukau/public-title.sh --self-test` → rc=0（PASS・head fa3e514）
- 13.1 `tools/tsukau/verify-batch.sh --self-test` → rc=0（PASS・head fa3e514）
- 13.1 `tools/tsukau/env-hook.sh --self-test` → rc=0（PASS・head fa3e514）
- 13.1 `python3 scripts/tsukau.py check` → rc=0（PASS・head fa3e514）
- 14.1 `bash -c 'out="$(tools/tsukau/env-hook.sh real-check-android)" && printf "%s\n" "$out" | grep -q "== Scenario: 本物のエミュレータで、網を切ったまま APK が入ってサーバに届き、片付けで残らない" && printf "%s\n" "$out" | grep -q "== Scenario: 本物のエミュレータで、席の口で端末を操作できる"'` → rc=0（PASS・head d720202）
- 14.1 `tools/tsukau/env-hook.sh --self-test` → rc=0（PASS・head d720202）
- 14.1 `bash -c 'test "$(grep -E "^\| (網を切ったエミュレータで|\`svc wifi disable\`|携帯の相手は、その回の環境|画面を出さない|網を持たない箱の中で、adb reverse|この PC の WSL で、利用者と網の名前空間|箱の中の loopback の port から)" openspec/changes/ch21-trial-use-before-verify/premises.md | grep "real-check-android" | grep "box.ns" | grep -c "| 5 |$")" -eq 7'` → rc=0（PASS・head d720202）
- 14.1 `python3 scripts/evidence.py check openspec/changes/ch21-trial-use-before-verify --story` → rc=1（FAIL・head d720202）
- 15.1 `tools/tsukau/verify-batch.sh --self-test` → rc=0（PASS・head c237af2）
- 15.1 `bash -n tools/verify-prep.sh` → rc=0（PASS・head c237af2）
- 15.1 `bash -c 'test "$(grep -c "^ *# Scenario: " tools/tsukau/verify-batch.sh)" -ge 52'` → rc=0（PASS・head c237af2）
- 15.1 `bash -c 'test "$(sed -n "/^# ---- 使ってみる席（CH21）/,/^# ---- 使ってみる席の終わり/p" tools/verify-prep.sh | grep -c "verify-batch.on")" -ge 1'` → rc=0（PASS・head c237af2）
- 15.2 `bash -c 'sec="$(awk "/^#+ .*使ってみる席/{f=1;print;next} f&&/^#+ /{exit} f" docs/testing.md)"; printf "%s\n" "$sec" | grep -q "touch ~/.local/state/ashiato2/tsukau/verify-batch.on" && printf "%s\n" "$sec" | grep -q "rm ~/.local/state/ashiato2/tsukau/verify-batch.on" && printf "%s\n" "$sec" | grep -q "既定では確認バッチから席を呼ばない" && grep -q "verify-batch.on" docs/changes/CH21.md'` → rc=0（PASS・head c237af2）
- 15.2 `python3 scripts/check_scenarios.py . ch21-trial-use-before-verify` → rc=0（PASS・head c237af2）
- 16.1 `bash -c 'sec="$(awk "/^#+ .*使ってみる席/{f=1;print;next} f&&/^#+ /{exit} f" docs/testing.md)"; printf "%s\n" "$sec" | grep -q "symlink は切として扱う" && printf "%s\n" "$sec" | grep -q "PR のコード" && printf "%s\n" "$sec" | grep -q "切っていても席が回りうる" && printf "%s\n" "$sec" | grep -q "既定では確認バッチから席を呼ばない"'` → rc=0（PASS・head baa227f）
- 16.1 `python3 scripts/check_scenarios.py . ch21-trial-use-before-verify` → rc=0（PASS・head baa227f）

## レビュー（`review/code.md`）

- 指摘 90 件（escalated 3・fixed 86・rejected 1）
- 処置の re-review: 20 回。最後の判定が NOT ADDRESSED のもの: なし

## 未処置の申し送り

なし
