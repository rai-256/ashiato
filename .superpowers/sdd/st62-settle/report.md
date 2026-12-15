# ST62 settle の fix report

## 回 1（2026-12-04）R1〜R11

### R1・R6 取り下げが付けるときの判定で止まる → fixed D21 仮
- `tools/release/label.sh`: `plan` は変数の確かめの直後に `op=retract` を `plan_retract` へ分ける。見るのは番号の形・`ASHIATO_LABELS_OPEN`・公開リリース `v<番号>` があること・ラベルの行が空なことだけ。配布物・凍結と契約・脆弱性の検査は呼ばない。要約は取り下げる番号・公開中か下書きか・タグと下書きを残すことを出す
- design D21（仮）を足し（Q9 と同じ向き。`provisional.py add --follows Q9 --source review/code.md#R1`）、D4・D17 の表を直した。spec の取り下げの Requirement に 1 文と Scenario「依存の脆弱性の検査に落ちる番号も、取り下げの判定は通る」を足した。`docs/release.md` §4 の取り下げに追記
- R1 の kind を `premise` → `conflict` に直した。崩れた前提は AI の設計 D17（「plan は op に依らず D16・D2・D5」。（仮）でも本人の答えでもない）で、本人の答え Q9（取り下げを用意する）と食い違っていた。直しは Q9 と同じ向きで、外した検査は配る物が正しいかを見るもので取り下げでは守る物が無い（承認と D13 の守りの確かめは残る）。失う側が無いので人間に返さず、B の仮（D21）で閉じた。同じ問題は R6 が `technical` で挙げている
- 自己試験: 「依存の脆弱性の検査に落ちる番号も、取り下げの判定は通る」（4 つの検査をそれぞれ落としても rc=0、検査の stub は呼ばれない・取り寄せも書き込みも無い）と「取り下げの判定は、ラベルを持つ公開リリースと、無い公開リリースを断る」（変数が閉じていれば断るも）
- 変異: `plan_retract` への分岐を消すと `label.sh --self-test` が rc=1（`== Scenario: 依存の脆弱性の検査に落ちる番号も、取り下げの判定は通る` で `NG: 番号 0.2.5 は配布物を消した番号`）

### R2 90 日・91 日が試験で固定されていない → fixed D19
- `tools/release/number.sh` の自己試験: 余白の Scenario の日時を `ago '90 days - 12 hours'`（= 2026-09-04T12:00:00Z、90.5 日前。`date -u -d "2026-12-04T00:00:00Z - 90 days - 12 hours"` で実測）にした
- `tools/release/label.sh` の自己試験: 「ラベルの無い 90 日を過ぎた番号にはラベルを付けない」を 91 日前 → 90 日と 12 時間前に、「90 日を過ぎていない（89 日と 12 時間前の）番号にはラベルを付けられる」を足した。spec の Scenario の GIVEN も 90 日と 12 時間前に直した
- 変異（どれも写しの木で走らせ、元は触っていない）: `PRUNE_AFTER_SECONDS` 91→90 日で `number.sh --self-test` rc=1（`余白の間は消さない` で落ちる）。`EXPIRE_SECONDS` 90→30 日で `label.sh --self-test` rc=1（`89 日と 12 時間前…付けられる` で落ちる）、90→91 日で rc=1（`ラベルの無い 90 日を過ぎた番号…` で落ちる）

### R3・R9 `--repo` が git の宛先を変えない → fixed D22 仮
- `tools/release/label.sh`: `check_remote_matches_repo` を足した。`GH_REPO` があれば、`remote.<REMOTE>.url`（設定の生の値）から GitHub の owner/repo を取り出して比べ、違えば何も書かずに止まる。`plan move`（変数の直後）と `apply`（守りの確かめの前）で呼ぶ。`--repo` から URL を作り直す形は取らない（判定が `refs/remotes/<remote>/main` を読むので）
- design D22（仮）を足し（`provisional.py add --source review/code.md#R3`）、D17 から指した。spec に 1 文と Scenario「git の配布元が渡したリポジトリと違えば、ラベルの操作は何もしない」、Scenario「渡したリポジトリにだけ要求を出す」に push の宛先を足した。tasks 11.1 に「main と印 `build-<番号>` を使い捨てへ入れ、その clone から走らせる」、`docs/release.md` §4 に `--repo` と git の配布元を書いた
- R3 の kind=irreversible は直しの側に失うものが無い（止まる側は何も書かない）ので、台帳に載せた仮で閉じた
- 自己試験: 作業木の origin を `https://github.com/o/throwaway.git`（`url.<bare>.insteadOf` で使い捨ての bare へ書き換え）にし、判定の run は `GITHUB_REPOSITORY=o/throwaway` で走らせる。「渡したリポジトリにだけ要求を出す」で記録のタグの push が出たことと origin の URL を見る。新しい Scenario で `--repo o/other` の apply と `GITHUB_REPOSITORY=o/other` の plan が rc≠0・`git の配布元` を示し・書き込みが無い
- 変異: 確かめを `return 0` にすると rc=1（新しい Scenario で、守りの確かめまで進んで落ちる）

### R4 更新の確認の試験の名前 → fixed 8.1
- `crates/update-check/src/lib.rs` の `st62_build_assets` と `St62UpdateCheckTest.kt` の名前を `label.sh` の `public_names`（4 つ。linux の tar.gz を含み setup の exe を持たない）にし、(b) は `number.sh` の `expected_names` の 5 つ（+ `ashiato-collector-0.2.1-build-unsigned.apk`）にした
- `cargo test -p ashiato-update-check st62_`: 2 passed（`-- --list` で 2 本）。gradle `:app:testDebugUnitTest --tests '*St62UpdateCheckTest*'`: BUILD SUCCESSFUL

### R5 判定の job が任意の枝のコードを書く権限の token で走らせる → fixed D4
- `.github/workflows/label.yml` の `plan` に `if: github.ref == 'refs/heads/main'`。`check-guards.sh` の `label_workflow` がこの条件を見る（`${{ }}` と空白を除いて比べる）。変異 `plan-any-ref`（行を消す）・`plan-other-ref`（`github.ref != ''`）を自己試験に足した。design D4・spec の Requirement と Scenario「判定の job は、Environment も鍵も持たず、承認の job の前にある」の THEN、`docs/release.md` §4 に書いた
- `check-guards.sh workflows` rc=0、`check-guards.sh --self-test` rc=0

### R7 `ashiato-built-at:` の行が無いと 90 日の確かめを飛ばす → fixed D19
- 記録のタグが無く行も無い下書きの番号は、判定で断る（`created_at` は commit の日時を表す（P19）ので代わりに使わない。D19 の既存の判断と同じ）。本物の配布元に `build-*` は 0 個（`git ls-remote origin 'refs/tags/build-*' | wc -l` = 0）なので、断って困る番号は無い
- spec に 1 文と Scenario「作った日時の行の無い下書きの番号には、記録のタグが無ければラベルを付けない」（記録のタグがあれば通るも）。design D19 に追記
- 変異: 行が無いとき今の日時で埋めると rc=1（その Scenario で落ちる）

### R8 前の番号の一覧の読み込みの失敗を握りつぶす → fixed D17
- apply の手順 4 を `held_list=$(numbers_of_label "$name") || die …` にし、空でなければ `mapfile` で配列にした
- 自己試験: 偽の gh に「ラベルの行を書いた後から `release list` が 502 で落ちる」（`LABEL_FAKE_LIST_FAIL_AFTER_NOTES`）を足し、`前の番号から外せていない` で止まり、前の番号の行を書き換える要求が出ないことを見る
- 変異: `|| true` で握りつぶすと rc=1（`NG: リリースの一覧を読めない` は verify_labels のもの。新しい確かめで落ちる）

### R10 要約の例外が表の全行 → fixed D17
- `plan` は `check-vulns.sh --number` の出力を受け、`== 効いた例外` の節（`ID<TAB>依存 版<TAB>期限`）だけを要約に写す（`used_exceptions`）。`effective_exceptions`（表の期限内の全行）は消した。要約の見出しは「効いた例外（この番号の依存の脆弱性の検査で使った行）」
- 自己試験: 例外の表を 2 行（`GHSA-test-aaaa-bbbb`・`GHSA-test-cccc-dddd`）にし、偽の脆弱性の検査は `aaaa` だけを効いた例外として出す。要約に `aaaa` と期限が出て `cccc` が出ないことを見る。spec の Scenario の GIVEN/THEN と Requirement の文を直した
- 変異: 表の 2 行を出すようにすると rc=1

### R11 `release_tag="v$1"` → fixed D17
- 宣言での初期化をやめた（`local … release_tag`）。変異: `release_tag="v$label"` にすると rc=1

### 走らせたもの（最後の木で）
- `tools/release/label.sh --self-test`: rc=0（`scripts/quiet-run label`。48 秒）
- `tools/release/number.sh --self-test`: rc=0
- `tools/release/check-guards.sh --self-test`: rc=0、`check-guards.sh workflows`: rc=0
- `python3 scripts/check_scenarios.py . st62-promote-labels`: `scenarios: OK`
- `python3 scripts/review_triage.py . st62-promote-labels --no-verdict`: `triage: OK`
- `scripts/verify-run` 3.2・3.3・4.1・5.1・6.1・7.1・8.1・9.1・10.1: どれも最後の回が PASS（evidence.jsonl）。3.2 と 8.1 は 9.1 と並べた回が `verify-env.sh` rc=1 の BLOCKED_INFRA（準備の取り合い）で、単独で走らせ直して PASS

## settle（R12〜R18）2026-12-04

- R12: `.github/workflows/label.yml` に workflow の単位で `concurrency: { group: label, cancel-in-progress: false }` を置いた。`check-guards.sh` の `label_workflow` が group=label・cancel-in-progress=false を要求する。自己試験に偽の label.yml 3 つ（concurrency を消す・cancel-in-progress: true・group を番号ごとにする）を足し、どれも `workflows` が落とす。
- R13: `docs/release.md` §4 の 4 を実装に合わせた（verify-labels は数の決まりだけを見る・記録のタグとは突き合わせない、apply が書いた後に走らせる）。task-10 F4 の分として、5 に記録のタグを checkout した手元で取り寄せて `check-artifacts.sh`（apply と同じ `--asset-version <番号>-build --expect-commit`）で検査する手順を戻した。
- R14: `label.sh retract` が承認の後にも `ASHIATO_LABELS_OPEN` を見直し（閉じていれば何も書かない）、書いた後（既に下書きのときも）`verify_labels` を走らせる。自己試験: 取り下げの Scenario で読み直しの出力を見る・変数を 0 にした取り下げが落ちて何も書かないことを見る。
- R15: `number.sh prune` で下書きを読めないとき・`ashiato-built-at:` の日時を解せないときは `prune_failure`（注釈と要約）に回し、終了コードを 0 でなくする（消さない側は変わらない。行が無い下書きは D19 のとおり黙って消さない）。偽の gh に `NUMBER_FAKE_FAIL_VIEW` を足し、2 つの場合の試験を足した。
- R16: Rust `st62_same_names_without_build_are_updates`・Kotlin `同じ組で -build を外した名前なら版が見つかる` を足した（同じ組から `-build` を外すと 3 部品とも 0.2.6 が見つかり更新あり）。
- R17: `label_workflow` の if の行の許しを `if [[ "$[A-Z_]+" == [a-z]+ ]]; then` に狭めた。自己試験に `if [[ $(gh release create v1) ]]; then` と `&&` 付きの if の偽の label.yml を足した（前の正規表現は前者を通すことを python で確かめた: old=True new=False、本物の行は new=True）。
- R18: `check-released-migrations.sh` に「候補にある移行が新しい側の番号（v0.2.20）に無ければ落ちる」、`check-contract-version.sh` に「前の番号の記録のタグ v0.2.5 より欄を足して版 1 のままなら落ち、版 2 なら通る」を足した。壊して確かめた: elif の分岐を `false` にすると移行の自己試験が rc=1（FAIL 3）、newer を常に yes にすると契約の自己試験が rc=1（版 2 の候補が落ちる）。どちらも戻した。

走らせたもの:
- `tools/release/check-guards.sh --self-test` rc=0 / `tools/release/check-guards.sh workflows` rc=0
- `tools/release/label.sh --self-test` rc=0（`==` 51 行）
- `tools/release/number.sh --self-test` rc=0（`==` 24 行）
- `tools/check-released-migrations.sh --self-test` rc=0 / `tools/check-contract-version.sh --self-test` rc=0
- `cargo test -p ashiato-update-check st62_` rc=0（3 passed）
- gradle `:app:testDebugUnitTest --tests '*St62UpdateCheckTest*'` rc=0（tests=3 failures=0）
- actionlint 1.7.7（docker）`label.yml` rc=0 / `python3 scripts/check_scenarios.py . st62-promote-labels` OK / `review_triage.py --no-verdict` OK

## settle（R19〜R25。final review 2 回目の指摘）

- R19（fixed D4）: `tools/release/check-guards.sh` の `label_workflow` を、前方一致から (job, step の if) ごとの決まった 1 行の完全一致（`RUNS`）に替えた。同じ操作の run が 2 つ・決まった run が無い形も落とす。R17 で許していた `if [[ "$OP" == retract ]]` の行の扱いは、step を分けた（R24）ので外した。変異試験を足した: plan-trailing-command・retract-command-substitution・apply-trailing-command・retract-trailing-command・retract-if-swapped・retract-if-removed。reviewer の 2 つの再現（`…plan "$OP" "$LABEL" "$NUMBER"; gh release create v1`・`label.sh retract "$(gh release create v1)"`）を一時 dir で手で走らせ、どちらも `NG: label.yml の形が違う`・rc=1 を見た
- R24（fixed D4）: `.github/workflows/label.yml` の承認の job を `if: inputs.op == 'retract'` の step（`label.sh retract "$NUMBER"`。env は NUMBER・GH_TOKEN・ASHIATO_LABELS_OPEN・GIT_CONFIG_*。署名の secrets と指紋なし）と `if: inputs.op == 'move'` の step（従来の env 全部）に分けた。`label.sh retract` は署名も指紋も使わない（`retract()` と `verify_labels()` を読んで確かめた）。`label_workflow` が取り下げの step の `secrets.` を落とし、変異 retract-secret（既存の env の中に secrets を 1 行足す）を足した。ASHIATO_LABELS_OPEN の数の検査は 2 つの step に合わせて 1 → 2
- R21（fixed 9.1）: `.github/workflows/ci.yml` の `version.sh --self-test` の隣に `./tools/release/number.sh --self-test` を足した（手元 3 秒）。`check-guards.sh workflows` がこの行を見て、行を消した偽の ci.yml を落とす自己試験を足した
- R20（fixed 10.1）: `docs/release.md` §4 の手順 5 に、Android SDK（apksigner・aapt2・apkanalyzer。`ANDROID_HOME`）と `ASHIATO_EXPECT_CERT_SHA256` が要ることと、無いときの落ち方を書き、コード片に `ASHIATO_EXPECT_CERT_SHA256="$(gh variable get ASHIATO_CERT_SHA256 --env release)"` を付けた（§5 の計算も指す）
- R25（fixed D20）: `docs/release.md` の「番号が消えた・ラベルを付けられない」の節に、prune が落ちたときの出方（step が赤・注釈と要約）と直し方（`ashiato-built-at:` の形に直す・`gh release` の失敗の読み方・配布物を手で消す）を書いた
- R22（fixed D4）: `docs/release.md` §4 に concurrency の 3 つの振る舞い（承認待ちも group を握る→急ぎは却下してから・待ちは 1 本で前の待ちが消える・消えた run は何も書いていない）を書いた。design D4 に同じことと反転条件（apply の job の単位へ移す）を書き、tasks.md 11.2 に実地で (a)(b) を見る項目を足した（`[ ]` のまま）。apply の job 単位へ移すのは、承認待ちとの絡みを確かめていないので見送った
- R23（fixed D14）: design D4 に concurrency と step の分け方（R12・R22・R24）、D14 に承認の後の変数の見直しと `verify_labels`（R14）、D21 の「今のまま」を書き直した。spec（distribution）に要件の文 2 つ（取り下げの承認の後の見直しと読み直し・取り下げに署名の secrets を渡さない・ラベルの操作を 1 本ずつ）と Scenario 3 つ（「承認の後に変数が閉じていれば、取り下げは何も書かない」「ラベルの workflow は、ラベルの操作を 1 本ずつ走らせる」「取り下げの手順は、署名の鍵を受け取らない」）を足し、label.sh・check-guards.sh の自己試験の `==` の印を `== Scenario:` に替えた

走らせたもの（すべて手元）:
- `openspec validate st62-promote-labels --strict` → valid
- `tools/release/check-guards.sh --self-test` → rc=0（`== ` 40 本）/ `check-guards.sh workflows` → rc=0
- `tools/release/number.sh --self-test` → rc=0（24 本）
- `scripts/quiet-run label -- tools/release/label.sh --self-test` → rc=0（35 秒）
- actionlint `.github/workflows/label.yml`（docker `rhysd/actionlint:1.7.7`）→ rc=0
- `python3 scripts/review_triage.py . st62-promote-labels --no-verdict` → triage: OK
