# CH40 spec-review（ch40-windows-ci-unzip。軽い路 `same`・`skip_specs: true`）

レビューした日: 2026-12-11。ブランチ docs/ch40-upstream（作業ツリーの未 commit の proposal.md・design.md・tasks.md・CH40.md の差分を含む）。

## 機械の検査

| コマンド | 結果 |
|---|---|
| `openspec validate ch40-windows-ci-unzip --strict` | rc=0（`skip_specs is set … zero deltas accepted`） |
| `python3 scripts/check_chain.py .` | rc=0（chain: OK。warn 1 件 FR-109 はこの change と無関係） |
| `python3 scripts/check_scenarios.py . ch40-windows-ci-unzip` | rc=0（scenarios: OK。wait 2・warn はどれも既存で、この change と無関係） |
| `python3 scripts/review_triage.py . ch40-windows-ci-unzip` | rc=0（指摘 0 / 仮決め 0 / 要件へ戻すもの 0） |
| `python3 scripts/spec_overlap.py candidates . ch40-windows-ci-unzip` | rc=0、`[]` |
| `python3 scripts/wording.py design.md proposal.md tasks.md` | rc=0（出力なし） |
| `scripts/lanes.py` の `judge('same', 計画のパス)`（ci/number/nightly.yml・windows-unzip.sh・check-guards.sh・CH40.md）・`touches_rules` | 当たる（why が空）。`touches_rules` も空（`rule_paths` は lanes.json・check-openapi・check-contract-version・check-migrations・lane-shots だけ） |

tasks の検証コマンドを手元（Linux）で書いたまま走らせた結果:

- 2.1 の 2 本目（`check-guards.sh workflows && --self-test`）・2.2・2.4: いまの木で rc=0（基準として通る）
- 2.3: いまの木で `AssertionError: 用意の step が 0 個（4 個のはず）` rc=1（実装前なので期待どおり。構文と `git merge-base origin/main HEAD` は動く）
- 1.3: workflow の写しに chain の 1 行を足した木で rc=0
- 1.2: スクリプトが無いので `bash -n` の構文だけ確かめた（rc=0）。`$TMPDIR` が設定されている前提（R10）
- 2.3 の数え方は、写しの `package-windows` に `shell:` の無い step を置いても 4 と数えた（R4 の根拠）

---

## R1. 「`check-guards.sh` の規則は名前 1 つを足すだけ」が tasks の検証で固定されていない
- 成果物: openspec/changes/ch40-windows-ci-unzip/tasks.md
- 根拠: docs/changes/CH40.md:40（壊してはいけないもの「足すのは許可するコマンドの名前 1 つだけで、禁止の語・使ってよい action は変えない」）。tasks.md:46 の 2.4 は `tools/release/check-guards.sh` の変更を中身を問わず通す。tasks.md:39 の `check-guards.sh --self-test` は変異の木が落ちることしか見ないので、`FORBIDDEN`・`ALLOWED_USES`・`ALLOWED_STEP_KEYS` を緩めても、自己試験が当てていない部分なら緑のまま（tools/release/check-guards.sh:257-263）。`same` は「いまの振る舞いが残ることを固定する」のが本体で、`number.yml` の守りは risky に分類されるファイル
- kind: technical
- 提案: 2.1 に検証を 1 本足す。例: `bash -c 'b=$(git merge-base origin/main HEAD); d=$(git diff -U0 "$b" -- tools/release/check-guards.sh | grep -E "^[-+][^-+]"); test "$(grep -c "^-" <<<"$d")" -eq 1 && test "$(grep -c "^+" <<<"$d")" -eq 1 && grep -q "^-ALLOWED_CMDS = " <<<"$d" && grep -q "^+ALLOWED_CMDS = .*\"tools/release/windows-unzip.sh\"" <<<"$d"'` rc=0（足した行が消した行にこの名前を 1 つ足しただけか、までを見るとさらによい）
- 処置: fixed 2.1 —— 4 本目の検証に、`check-guards.sh` の `ALLOWED_CMDS` の外が base と同じで、集合が `tools/release/windows-unzip.sh` 1 つだけ増えたことを見る python を足した（いまの木で落ち、実装後の形を写した木で rc=0 を確かめた）

## R2. 「Git Bash の道具が今と同じ」が、どの検証でも確かめられていない
- 成果物: openspec/changes/ch40-windows-ci-unzip/tasks.md（・design.md D2/D3）
- 根拠: docs/changes/CH40.md:41（壊してはいけないもの）。design.md:29-30 は MSYS2 のフォルダを丸ごと足さない理由を述べるが、tasks.md:17 の Global Constraints（「丸ごと PATH に足さない」）に対応する検証が無い。3.1（tasks.md:50-52）も unzip の版と場所をログで見るだけ。写したフォルダに `unzip.exe` が読み込む MSYS2 の DLL のほかに道具が紛れても、どの検証も落ちない
- kind: technical
- 提案: スクリプトが `GITHUB_PATH` に書く前と後で `command -v sed grep find tar sha256sum` を比べ、変われば rc≠0 で止める（D3 に書き足す）。`--self-test` に、置くフォルダの中身が `unzip`・`zipinfo` と DLL（`*.dll`）だけであることを偽のフォルダで確かめる場合を足す。3.1 の終了条件にも「step のログに置いたフォルダの中身の一覧が出て、`*.exe` は `unzip.exe`・`zipinfo.exe` だけ」を足す
- 処置: fixed D3 —— 入れる前と後で `command -v sed grep find tar sha256sum base64` を比べて変われば止める確かめを D3 に、置くフォルダが `unzip.exe`・`zipinfo.exe`・`*.dll` だけであることを D2 に、その自己試験（`dir-ok`・`dir-extra-exe`）を D5 と 1.1 に、フォルダの中身の一覧を 3.1 の済みの条件と完了の判定 5 に足した

## R3. 「配布物の中身」を確かめる job が完了の判定に入っていない
- 成果物: docs/changes/CH40.md（完了の判定）・openspec/changes/ch40-windows-ci-unzip/tasks.md 3.1
- 根拠: docs/changes/CH40.md:37 は配布物の中身を壊してはいけないものにしているが、tools/release/build.sh:209 は同梱の PostgreSQL の zip を `unzip` で展開して配布物に入れるので、unzip の作りが替わると配布物に効きうる。配布物の形を見る `check-artifacts.sh` は `package-artifacts` の job（.github/workflows/ci.yml:853-870、ubuntu-24.04）で走るが、完了の判定 5（CH40.md:52）と 3.1 は `package-windows`・`install-windows` しか見ない
- kind: technical
- 提案: 完了の判定 5 と 3.1 の終了条件に `package-artifacts` が緑であることを足す（同じ run の jobs の conclusion を見る。R9 の形）
- 処置: fixed 3.1 —— 3.1・3.2 の済みの条件と CH40.md の完了の判定 5 に `package-artifacts` が緑であることを足した

## R4. 足す step の `shell: bash` を、どの検査も見ていない（ci.yml と nightly.yml は既定が pwsh）
- 成果物: openspec/changes/ch40-windows-ci-unzip/tasks.md 2.3・design.md D5
- 根拠: design.md:20 は `shell: bash` を step の形に含めるが、ci.yml・nightly.yml には workflow / job の `defaults.run.shell` が無い（`grep -n defaults .github/workflows/*.yml` は ci.yml:379,435 の working-directory だけ）ので、書き忘れると windows-latest の既定の pwsh で走る。`number.yml` は `check-guards.sh` が shell を見るが、ほか 2 つは見ない。写しの木で `package-windows` に `shell:` の無い step を置いても tasks.md:44 の数え方は 4 を返した。design.md:57-58 の `--check-workflows` も run の有無と位置しか見ない
- kind: technical
- 提案: D5 の `--check-workflows` に「その step の shell が bash（step か job か workflow の defaults）」を足し、`--self-test` に shell を消した写しが落ちる場合を足す。2.3 の数える式も `x.get("shell")=="bash"` を条件に入れる
- 処置: fixed D5 —— `--check-workflows` が step・job・workflow の defaults のどれかで shell が bash であることを見るようにし、自己試験に `shell-missing` を足した。2.3 も checkout の次の step の `shell: bash` を見る

## R5. 2.1 の「直す前の木では 4 つの job の名前を出して落ちる」が検証になっていない
- 成果物: openspec/changes/ch40-windows-ci-unzip/tasks.md 1.1・2.1
- 根拠: tasks.md:37 は赤の側を文で述べるだけで、コマンドが無い。1.1 の検証（tasks.md:26）は `--self-test` の rc=0 だけで、自己試験が空でも通る（観点 4。「テストで確かめる」だけでは 0 本でもチェックできる）
- kind: technical
- 提案: 2.1 に、base の 3 つの workflow を `mktemp -d` の根に写して `--check-workflows <root>` が rc=1 で 4 つの job の名前（`package-windows`・`install-windows`・`build-windows`）を出すことを見る検証を足す。例: `bash -c 'b=$(git merge-base origin/main HEAD); d=$(mktemp -d); trap "rm -rf $d" EXIT; mkdir -p $d/.github/workflows; for f in ci number nightly; do git show $b:.github/workflows/$f.yml >$d/.github/workflows/$f.yml; done; out=$(tools/release/windows-unzip.sh --check-workflows $d 2>&1); test $? -eq 1 && for j in package-windows install-windows build-windows; do grep -q $j <<<"$out" || exit 1; done'` rc=0。1.1 には、自己試験の出力に変異ごとの行（消した・後ろへ動かした・偽の unzip の 2 つの分岐）が出ることを grep で見る条件を足す
- 処置: fixed 2.1 —— 1 本目の検証に、base の 3 つの workflow を `mktemp -d` の根に写して `--check-workflows` が rc=1 で job の名前を出すことを見るコマンドを置いた。1.1 は自己試験の 8 つの場合の `self-test: <名前> ok` の行を grep で見る

## R6. D2（仮）の反転条件が、起きうる失敗の一部しか名指さず、反転先 (2) は tasks の制約と食い違う
- 成果物: openspec/changes/ch40-windows-ci-unzip/design.md D2
- 根拠: design.md:35-37。反転の引き金は「写したフォルダの unzip が Git Bash から起動できない（DLL が見つからない・実行時ライブラリの食い違い）」だけで、次を覆わない:
  (a) `pacman -S --noconfirm --needed unzip`（design.md:27）が入れられない場合（実行環境の MSYS2 の包みの一覧が古く鏡に無い・署名の鍵・取得の失敗）。この場合は反転先 (1)(2) のどちらに行くかが決まっていない。
  (b) 起動はするが、Git Bash の `/tmp/…` を別の場所として読む場合。design.md:10-11 は unzip が Git Bash の形の場所をそのまま読めることを前提にするが、MSYS2 の実行時ライブラリは、自分の DLL が置かれたフォルダから根（`/`）を決め、`/tmp` の割り当ては `etc/fstab` から読む。DLL を `$RUNNER_TEMP/windows-unzip/bin` に写すと（design.md:27-28）、根も `/tmp` も Git Bash と別になりうる（推定。手元では確かめられない。D3 の入れた後の確かめが `/tmp` の形の場所を使えばここで落ちるが、反転条件がこの症状を名指さないので、(1) へ進むべきかが読めない）。
  (c) 反転先 (2)「Git for Windows の前の版の `unzip.exe` を取る」は取得の手段が要るが、tasks.md:18 はスクリプトが `curl`・`wget`・`git`・`gh` を呼ぶのを禁じ、`number.yml` から呼ばれる（check-guards の守りの外で外から物を取る）。取る元と指紋の固定も書かれていない
- kind: technical
- 提案: 反転条件を症状ごとに書く: 「pacman が入れられない → (1) か (2)」「起動できない（DLL・実行時ライブラリ）→ (1)」「起動するが D3 の `/tmp` の形の確かめで落ちる → (1)（Git の実行時ライブラリで動かす）」。(2) は取る元の URL・sha256 の固定と、Global Constraints の「curl を呼ばない」の例外にするか（するなら check-guards・security-review に何を見せるか）を書く。できないなら (2) を外す
- 処置: fixed D2 仮 —— 反転条件を症状ごと（起動できない・`/tmp` の確かめで落ちる・pacman で入れられない）に書き直した。外から取る (2) は `number.yml` の守りの禁止と食い違うので外し、(1) でも通らなければ人間へ返すとした

## R7. D3 の「小さな zip」の作り方と、`GITHUB_PATH` に書く場所の形が決まっていない
- 成果物: openspec/changes/ch40-windows-ci-unzip/design.md D1・D3
- 根拠: design.md:42-43 は「小さな zip を Git Bash の形の場所で展開・一覧」するが、Windows の実行環境には `zip` が無い（tools/release/install-check.sh:1780「GitHub Actions の Windows runner には zip が無い」）。Windows の python に `/tmp/…` を渡すと開けない（install-check.sh:386-387、CI run 42834307188）。作り方を誤ると、この step が D2 の失敗に見える形で落ちる。また design.md:21 は「`$GITHUB_PATH` に書き、その step の中では自分で `PATH` に足して確かめる」が、step の中で足す形（Git Bash の `/d/a/…`）と `GITHUB_PATH` に書く形が違うと、step の中の確かめは通っても後の step で `command not found` になる（D3 の「後の step より前に原因を出す」が成り立たない）
- kind: technical
- 提案: D3 に zip の出所を書く（例: スクリプトの中に base64 で持った数十バイトの zip を `base64 -d` で `mktemp -d` の中に書く。Git Bash にも Linux にもある）。D1 に `GITHUB_PATH` へは Windows の形（`cygpath -w`）で書くこと、step の中の確かめも同じ文字列から組んだ `PATH` で行うことを書く
- 処置: fixed D3 —— 確かめの zip はスクリプトに base64 で持ち `base64 -d` で `mktemp -d` に書く（zip も Windows の python も使わない）ことを D3 に、`GITHUB_PATH` へは `cygpath -w` の形で書き、step の中の確かめも同じ文字列を `cygpath -u` で戻して行うことを D1 に書いた

## R8. design の前提が、Windows で `unzip` を呼ぶ所の一部を落としている（正典の Requirement も unzip を前提にしている）
- 成果物: openspec/changes/ch40-windows-ci-unzip/design.md（前提）・proposal.md
- 根拠: design.md:7-9 は build.sh:209・install-check.sh:716,846・backup-install.sh:386 だけを挙げるが、`install-windows`・`package-windows` で走るスクリプトに次もある: tools/release/update-check-install.sh:186、update-apply-install.sh:236、soak-install.sh:392,547、pgsql-prev-lock.sh:64（`check-zips`。ci.yml:709,760 の package-windows で走る）。どれも名前で `unzip` を呼び、`MSYS_NO_PATHCONV=1` の下で走るもの（soak-install.sh:11、update-check-install.sh:213）がある。直し方は job 全体の PATH なので覆うが、D2・D3 の「Git Bash の形の場所を読める」の前提を当てる範囲と、3.1 の確かめの範囲が読み違えられる。また正典 openspec/specs/distribution/spec.md:3719 は「この判定と確かめを Windows の runner の bash（bash・git・unzip・sha256sum）で動かし」と書いており、この change はその前提を戻すもの
- kind: technical
- 提案: 前提の一覧に上の 5 か所を足す。proposal の「仕様を持たない」理由に、正典 distribution:3719 が既に unzip を前提にしており、この change はそれを戻すだけ（正典を変えない）ことを 1 行添える（`same`・`skip_specs` の根拠が読み手に見える）
- 処置: fixed design.md —— 前提に update-check-install.sh:186・update-apply-install.sh:236・soak-install.sh:392,547・pgsql-prev-lock.sh:64 を足し（行番号を確かめた）、proposal に正典 distribution が既に unzip を前提にしていることを添えた

## R9. 3.1・3.2 に、確かめるコマンドと終了条件が無い
- 成果物: openspec/changes/ch40-windows-ci-unzip/tasks.md 3.1・3.2
- 根拠: tasks.md:50-55 は「AI が `gh run view` で確かめる」だけで、どの run の何がどうなれば済みかがコマンドで書かれていない
- kind: technical
- 提案: 例: `gh run view <run> --json jobs --jq '[.jobs[]|select(.name=="package-windows" or .name=="install-windows" or .name=="package-artifacts")|.conclusion]|all(.=="success") and length==3'` が `true`、かつ `gh run view <run> --log --job <package-windows の id> | grep -E 'unzip.*(UnZip|Info-ZIP)'` が 1 行以上。3.2 は main の push の run と、続く `number.yml` の run の `build-windows` について同じ形で書き、下書きのリリースは `gh release list` で番号を見る
- 処置: fixed 3.1 —— 3.1・3.2 に `gh run view --json jobs --jq` の済みの条件、ログの grep、`gh run list --workflow number.yml`・`gh release list` を書いた

## R10. 1.2 の検証が `$TMPDIR` の設定に頼り、固定の名前のファイルを残しうる
- 成果物: openspec/changes/ch40-windows-ci-unzip/tasks.md 1.2
- 根拠: tasks.md:28 の `GITHUB_PATH="$TMPDIR/gp"`。`TMPDIR` が無ければ `/gp` になる。スクリプトが誤って書けば `$TMPDIR/gp` が残る（tasks.md:19 の「`/tmp` の固定名に書かない」「`mktemp -d` と `trap`」と同じ規律から外れる）。`zipinfo` が見つかったことは見ていない（D3 は両方を確かめる）
- kind: technical
- 提案: `d=$(mktemp -d); trap 'rm -rf "$d"' EXIT; GITHUB_PATH="$d/gp" …` の形にし、出力に `$(command -v zipinfo)` があることも条件に足す
- 処置: fixed 1.2 —— `mktemp -d` と `trap` の形にし、`zipinfo` の場所が出ることも条件に足した

## R11. 2.3 は `jobs` しか比べず、workflow の上の段の変更を通す。「checkout の直後」も見ていない
- 成果物: openspec/changes/ch40-windows-ci-unzip/tasks.md 2.3
- 根拠: tasks.md:44 の `norm` は `d["jobs"]` だけを比べるので、`on`・`env`・`permissions`・`concurrency`・`defaults` を変えても通る（tasks.md:15-16 は「足すのは step と chain の 1 行だけ」）。完了の判定 2（CH40.md:47-48）は「checkout の直後」だが、2.3 は数だけ、`--check-workflows` は「最初の `tools/release/` の step より前」だけを見る
- kind: technical
- 提案: `norm` を「`jobs` を整えた後の文書全体」を比べる形にする。数える式を、4 つの job の名前ごとに「最初の `actions/checkout` の step の次の step が `tools/release/windows-unzip.sh`（shell bash）」を見る形に替える（R4 と合わせる）
- 処置: fixed 2.3 —— 比べる対象を `jobs` だけから文書全体（step を除いた後）に広げ、4 つの job それぞれで最初の checkout の次の step が `shell: bash` の用意の step であることを見るようにした（実装後の形を写した木で rc=0 を確かめた）

## R12. 申告（deep.md・lane.json）の「tools/release の台本を変えない」と計画が食い違う
- 成果物: openspec/changes/ch40-windows-ci-unzip/deep.md・lane.json
- 根拠: deep.md:7・lane.json:3 は「tools/release の台本・製品のコード・配布物の中身は変えない」「`.github/actions/**`」と申告したが、計画は `tools/release/windows-unzip.sh` を足し、`number.yml` の守り `tools/release/check-guards.sh` の許可リストを広げる（proposal.md:18-22、design.md D4）。proposal.md:43-48 が経緯を書き、`lanes.py judge` は計画のパスでも当たるので軽い路の判定は崩れない。ただし申告を読んだ人には、守りを緩めることが見えない
- kind: technical
- 提案: 申告は判定の後に変えられない（`lanes.py gate` が落とす）ので lane.json は触らない。PR 本文と security-review に渡る要約に「`number.yml` の守りの許可リストに 1 語足し、その中身は守りの外で PR のレビューが見る」ことを書く（design D4 の要旨を 1 行）
- 処置: fixed D6 —— 申告と計画の違い（`tools/release/` に触れ、守りの許可リストに 1 語足す）を design D6 に書き、PR 本文にも書いた。lane.json は触らない

---

観点 1: 該当なし（確かめた範囲: deep.md は軽い路の申告だけで「本人の答え」「効く先」「要件へ戻すもの」が無い。正典に写すべき決定は無い。申告と計画の食い違いは R12）。

観点 2: 該当なし（確かめた範囲: `skip_specs: true` で `specs/` が無く、Scenario が 0 本。`openspec validate --strict` は rc=0）。

観点 3: 該当なし（確かめた範囲: design の D1〜D5 は CI の道具の置き方で、製品の観測できる振る舞いを述べない。`specs/` は無い。proposal の Capabilities は新規・変更ともなし で、CH40.md の `capability: []` と一致する）。
`skip_specs` と `same` の規則の関係: 製品・配布物・確かめのスクリプトの判定を変えず、正典 distribution:3719 が既に unzip を前提にしているので、正典を変えないことは `same` と食い違わない。ただし `same` の本体である「いまの振る舞いが残ることの固定」は、壊してはいけないもの 6 項のうち 3 項（check-guards の規則・Git Bash の道具・配布物の中身）が tasks の検証に無い（R1・R2・R3）。

観点 4: R1・R2・R3・R4・R5・R9・R10・R11。依存順は Task 1（スクリプトと chain の 1 行）→ Task 2（step・許可リスト）で正しい（1.3 で chain が `--check-workflows` を走らせ、2.1 で緑にする）。人間の確認待ち 3.1・3.2 は `> 物理: deploy` で書かれている。

観点 5: 該当なし（確かめた範囲: change なので観点 8 は無い。CH40.md の「完了の判定」は 6 項が書かれ、design・tasks の番号と対応する。「壊してはいけないもの」の Scenario 化に当たる tasks の検証の欠けは R1〜R3。依頼（CH40.md:31-33）の範囲: number.yml・nightly.yml への追加と `--check-workflows` は依頼の「main の CI を緑に戻す」「番号付きの組み立てが作られない」の同じ原因の直しで、範囲を越えない。製品のコードと配布物の中身を変えないことも保たれる）。

観点 6: 対象外（`spec --answers` でない）。

観点 7: 該当なし（spec_overlap.py candidates が 0 件）。

観点 8: 該当なし（確かめた範囲: wording.py rc=0。design・proposal・tasks を読み、日常語への言い換えやハーネス内部の呼び名は見当たらない。「守り」「鍵」はこの repo の既存の文書の呼び名をそのまま使っている）。

観点 9: 対象外（`same` なので explain.md を書かない規則。ファイルも無い）。
