# CH43 実装タスク — pipefail の下の `… | grep -q` と先に読み終える命令（`head`・`grep -m`・`awk` の `exit`）を、右が最後まで読む形に直す

読む順: `proposal.md` → `design.md` → `specs/test-timing/spec.md` → このファイル → `docs/changes/CH43.md`（依頼の逐語・壊してはいけないもの・完了の判定）。
仕組みと測った値は `premises.md`。

## Global Constraints

- **触ってよいのは** `tools/**/*.sh`（D3 の規則で見つかる行と、`tools/release/install-check.sh` の照合の関数と自己試験の足し分だけ）・`docs/changes/CH43.md`・
  `openspec/changes/ch43-fix-pipefail-grep-q-race/**`（洗い出しのスクリプト `scan-grep-q.sh` を含む）だけ（グラフが置く `docs/briefs/CH43*` と `.superpowers/` は数えない）
- 製品のコード（`crates/`・`web/`・`collector-android/`・`migrations/`）・`.github/workflows/`・`docs/testing.md`・`openspec/specs/` に触れない
- 書き換えは design D4 の規則だけ（`grep -q` は `q` を抜く・`--quiet`/`--silent`/`-m <数>`/`-l`/`-L` を消す・grep の引数の直後に ` >/dev/null`。
  先に読み終える命令は D4 の表のとおり `head` → `awk -v n=<X> 'NR<=n'`、`grep -m <N>` → `-m` を抜いて `| awk -v n=<N> 'NR<=n'`、`awk` の `exit` → 先頭に `_done { next } `・`exit` を `_done = 1; next`）。
  パイプの左・`!`・`||` 以降・ほかの選択肢と引数を変えない。プロセス置換（`< <(…)`）や変数に取る形に替えない（D1・D8（仮））
- D4 の表で機械的に当てられない行（`grep -m` と `-c`/`-o`/`-l`/`-L` の組み・`exit <数>`・`BEGIN`/`END` の中の `exit`）は書き換えず、行を添えて `escalated` で返す
- 間接の形（中で標準入力を `grep -q` で読む関数・スクリプトを右に置く形）は直さない（D7（仮））。見つけても触らない
- 書き換えた否定の形の判定が、CI で本物の違反として赤になったら、判定を戻さず・製品に触れず、赤の行と観測を添えて `escalated` で返す（D6）
- `update-check-install.sh:250`（状態の ACL に更新係がある）の赤は、本人の答え Q5（2026-12-16）で、別の change が直して main に入るまで待つと決まった。
  この change ではインストーラの ACL（`crates/installer/`）・正典の Scenario・その判定を直さず、問い直しもしない（D6）
- 一時ファイルは `mktemp -d` で作り、`trap` で消す（`tools/check-tmp-hygiene.sh` が見る）。`/tmp` の固定名に書かない
- 検証コマンドの中で、pipefail の下の `… | grep -q` を新しく書かない（`<<<` か、`grep … >/dev/null` で書く）

## Task 1: 洗い出しのスクリプトを置き、直す前の木で対象を数える

- [x] 1.1 `openspec/changes/ch43-fix-pipefail-grep-q-race/scan-grep-q.sh` を置く（実行権限つき。冒頭に使い方）。design D3 の規則で行を拾い、D5 の表の
  `--root`・`--check-diff`・`--self-tests`・`--self-test` を持つ。除外の一覧（ファイル・行の中身・理由）はスクリプトの中に書き、2026-12-15 の時点では
  `tools/release/check-guards.sh` の自己試験がわざと作る偽の `ci.yml` の置換文（`has) sed "s#grep -qE …` の行）と、`tools/check-api-token-reads.sh` のヒアドキュメントの中の Python の正規表現（`get|head|post…`）を入れる。
  `--self-test` は場合ごとに `self-test: <名前> ok` を出す。場合の名前は `one-line`（1 行のパイプを拾う）・`multi-line`（行末の `|` で続くパイプを拾う）・
  `sourced`（pipefail のスクリプトが `.` で読む節を拾う）・`no-pipefail`（pipefail の無い単体のスクリプトを拾わない）・`excluded`（除外の一覧の行を拾わない）・
  `quiet-long`（`--quiet` を拾う）・`not-or`（`||` の直後の grep を拾わない）・`diff-ok`（`-Fxq` → `-Fx … >/dev/null` と `-m1 -q` → `>/dev/null` の書き換えを通す）・
  `diff-bad`（パイプの左を変えた行・プロセス置換に替えた行を落とす）・`diff-install-check`（`install-check.sh` では design D5 の (a)〜(c) の足し分だけを通し、`self_test()` の外に足した行を落とす）・
  `endless-left`（書き換えた行を含む文の左に `tail -f` があれば、行をまたぐパイプでも落とす）・
  `head`（`head -1`・`head -n1`・`head -n "$count"`・引数なしの `head` を拾い、`head -c`・`head -n -3` を拾わない）・`grep-m`（`-q` の無い `grep -m1` を拾う）・`awk-exit`（`exit` のある `awk` を拾い、`exit` の無い `awk` を拾わない）・
  `diff-sibling-ok`（D4 の表の 3 つの書き換えを通す）・`diff-sibling-bad`（`head` を `sed -n 1p` に替えた行・`awk` の `exit` を消しただけの行を落とす）・
  `diff-combined`（1 行に `grep -q` と `head` の書き換えが両方ある行（`install-check.sh:1392` の形）を通し、片方だけが規則の外の行を落とす）。
  検証: `bash -c 'out=$(bash openspec/changes/ch43-fix-pipefail-grep-q-race/scan-grep-q.sh --self-test 2>&1) || { printf "%s\n" "$out"; exit 1; }; for c in one-line multi-line sourced no-pipefail excluded quiet-long not-or diff-ok diff-bad diff-install-check endless-left head grep-m awk-exit diff-sibling-ok diff-sibling-bad diff-combined; do grep -qxF "self-test: $c ok" <<<"$out" || { echo "自己試験の場合が無い: $c"; exit 1; }; done'` rc=0
- [x] 1.2 直す前の木（main との分岐点の `tools/`）を洗い出し、230 行以上（`grep -q` が約 160 行・先に読み終える命令が約 100 行）を拾い、依頼の行・`.` で読まれる節・行をまたぐ否定の形・`head` の行・`awk` の `exit` の行を含み、
  除外の行と pipefail の無い `tools/load-repeat.sh`・`awk` の外の `exit` しか無い `tools/check-satellite-boundary.sh:42` を含まないことを確かめる。
  拾った行の数と本数を `docs/changes/CH43.md` の「完了の判定」の 3. の括弧に書き足す。
  検証: `bash -c 'b=$(git merge-base origin/main HEAD) || exit 1; d=$(mktemp -d) || exit 1; trap "rm -rf \"$d\"" EXIT; git archive "$b" tools | tar -x -C "$d" || exit 1; out=$(bash openspec/changes/ch43-fix-pipefail-grep-q-race/scan-grep-q.sh --root "$d"); rc=$?; printf "%s\n" "$out" | tail -n 5; test "$rc" -eq 1 || exit 1; test "$(grep -c . <<<"$out")" -ge 230 || exit 1; for p in "^tools/release/install-check.sh:1874:" "^tools/check-immutable.d/202610241210_st29-satellite-credentials.sh:" "^tools/release/install-check.sh:133[78]:" "^tools/release/label.sh:626:" "^tools/release/install-check.sh:568:"; do grep -qE "$p" <<<"$out" || { echo "拾っていない: $p"; exit 1; }; done; if grep -E "^tools/load-repeat.sh:|^tools/release/check-guards.sh:[0-9]+: +has\) sed|^tools/check-api-token-reads.sh:|^tools/check-satellite-boundary.sh:42:" <<<"$out"; then echo "拾ってはいけない行を拾った"; exit 1; fi'` rc=0

## Task 2: `--list` の名前の照合を関数にまとめ、競合の再現の試験を自己試験に足す

- [x] 2.1 `tools/release/install-check.sh` の `list_scenarios | grep -Fxq -- "$name"` を、標準入力の一覧に名前の行があるかを見る関数（中は `grep -Fx -- "$1" >/dev/null`）にまとめ、
  `list_scenarios | <関数> "$name"` で呼ぶ（design D2）。`self_test` に D2 の場合 1〜7 を足し、各場合の前に、spec の Scenario の名前で `# Scenario: <名前>` のコメントを置く
  （`echo '== Scenario:'` の形は自己試験の側に置けない。`install-check.sh:1876` が落とす）。
  場合 4 は自分自身（`$0`）の写しを `mktemp -d` の中に作り、関数の中の 1 行だけを `grep -Fxq` に戻し、写しと元の差がその 1 行だけであることを確かめてから、
  写しの関数を読み込んで 20 回照合し、1 回以上落ちることを見る（`set -e` に頼らず `|| rc=$?` で受ける）。
  検証: `tools/release/install-check.sh --self-test` rc=0
  検証: `python3 scripts/check_scenarios.py . ch43-fix-pipefail-grep-q-race` rc=0
  検証: `bash -c 'if grep -nE "list_scenarios[[:space:]]*\|[[:space:]]*grep" tools/release/install-check.sh; then echo "照合がまだ grep を直に呼んでいる"; exit 1; fi'` rc=0
- [x] 2.2 場合 4 が本当に「直す前の形」を捕まえることを、本物のスクリプトの照合の関数を `grep -Fxq` に戻した使い捨ての写しで確かめる: 写しの `--self-test` は場合 1 で落ちる。
  写しは `tools/` を丸ごと `mktemp -d` の中に写して作る（自己試験は `tools/release/check-ng-observations.sh` と `tools/fixtures/` を読む。`tools/release/` だけだと、戻していない写しでも別の理由で落ちる。review/spec.md R1）。
  戻す前の写しの `--self-test` が通ることを先に確かめ、落ちる理由が戻した 1 行だけであることを示す。関数の中の行は、2.1 のとおり `grep -Fx -- "$1" >/dev/null` と書く（この検証はその字面の最初の 1 か所を戻す）。
  検証: `bash -c 'd=$(mktemp -d) || exit 1; trap "rm -rf \"$d\"" EXIT; cp -a tools "$d/" || exit 1; f="$d/tools/release/install-check.sh"; (cd "$d" && tools/release/install-check.sh --self-test) >"$d/pre" 2>&1 || { tail -n 3 "$d/pre"; echo "戻す前の写しの自己試験が通らない"; exit 1; }; cp "$f" "$d/orig"; sed -i -E "0,/grep -Fx -- \"\\\$1\" >\/dev\/null/s##grep -Fxq -- \"\\\$1\"#" "$f"; test "$(diff "$d/orig" "$f" | grep -c "^[<>]")" -eq 2 || { echo "照合の関数の 1 行だけを戻せていない"; exit 1; }; if (cd "$d" && tools/release/install-check.sh --self-test) >"$d/out" 2>&1; then echo "戻した写しの自己試験が通った"; exit 1; fi; tail -n 3 "$d/out"'` rc=0

## Task 3: 残りの行を書き換える

- [x] 3.1 `tools/release/` の下の、洗い出しが拾った行を design D4 の規則（`head`・`grep -m`・`awk` の `exit` は D4 の表）で書き換える（否定の形を含む）。書き換える行の左に、終わらない命令（`tail -f`・`-d` の無い `logcat`・`yes`・`/dev/urandom`・`/dev/zero`）が無いことを書き換えのときに見る。
  検証: `bash -c 'out=$(bash openspec/changes/ch43-fix-pipefail-grep-q-race/scan-grep-q.sh); rc=$?; if grep -E "^tools/release/" <<<"$out"; then exit 1; fi; test "$rc" -le 1'` rc=0
- [x] 3.2 `tools/` のそれ以外（`.` で読まれる `tools/*.d/` の節を含む）の、洗い出しが拾った行を同じ規則で書き換える。
  検証: `bash openspec/changes/ch43-fix-pipefail-grep-q-race/scan-grep-q.sh` rc=0
- [x] 3.3 書き換えが D4 の規則どおりで（`--check-diff` は、行をまたぐパイプをつないだ文の左に終わらない命令が無いことも見る。design D5）、書き換えたスクリプトが構文として読めることを確かめる。
  検証: `bash -c 'b=$(git merge-base origin/main HEAD) || exit 1; bash openspec/changes/ch43-fix-pipefail-grep-q-race/scan-grep-q.sh --check-diff "$b"'` rc=0
  検証: `bash -c 'b=$(git merge-base origin/main HEAD) || exit 1; git diff --name-only "$b" -- tools > "$TMPDIR/changed" || exit 1; test -s "$TMPDIR/changed" || exit 1; while IFS= read -r f; do bash -n "$f" || exit 1; done < "$TMPDIR/changed"'` rc=0
- [x] 3.4 書き換えたスクリプトのうち、CI が `--self-test` で走らせているものが、書き換えの後も通ることを確かめる（自己試験がスクリプトの文面を `sed` で書き換えて試す所が、書き換えた行を的にしていないかも、ここで分かる）。
  検証: `bash -c 'b=$(git merge-base origin/main HEAD) || exit 1; bash openspec/changes/ch43-fix-pipefail-grep-q-race/scan-grep-q.sh --self-tests "$b"'` rc=0
  絞った検証: `tools/release/install-check.sh --self-test` rc=0

## Task 4: 範囲の確かめ

- [x] 4.1 触ったファイルが Global Constraints の中だけであることを確かめる（作業ツリーの変更と未追跡のファイルも見る）。
  検証: `bash -c 'base=$(git merge-base origin/main HEAD) || exit 1; files=$( { git diff --name-only "$base" -- . && git ls-files -o --exclude-standard; } ) || exit 1; if printf "%s\n" "$files" | grep -vE "^(tools/.*\.sh|docs/changes/CH43\.md|openspec/changes/ch43-fix-pipefail-grep-q-race/|docs/briefs/CH43|\.superpowers/|$)"; then echo "範囲の外に触れた"; exit 1; fi'` rc=0
- [x] 4.2 merge の前に、main に rebase した木で洗い出しと書き換えの照合をやり直す。rebase の後に走らせ直したときだけ、先に merge された change が足した同じ形も拾える（design D5）。
  検証: `bash -c 'b=$(git merge-base origin/main HEAD) || exit 1; bash openspec/changes/ch43-fix-pipefail-grep-q-race/scan-grep-q.sh && bash openspec/changes/ch43-fix-pipefail-grep-q-race/scan-grep-q.sh --check-diff "$b"'` rc=0

## 人間の確認待ち

- [ ] 5.1 この change の PR の CI（`gh pr checks` で run の番号を引く）で、`chain`（`install-check.sh --self-test` を含む）・`package-windows`・`install-windows` が緑になる。
  `install-windows` が、書き換えた否定の形の判定（proposal の Impact に挙げた `install-check.sh` と `update-check-install.sh` の行）で「違反がある」と赤になったら、design D6 のとおり止めて本人に聞く。
  ただし `update-check-install.sh:250` の「状態の ACL に更新係がある」（状態の置き場の下の `update` に更新係の読み。run 49616288008 で観測）は本人の答え Q5 で決着済み:
  別の change がこの違反を直して main に入るまで待ち、入った後に main に rebase した木で CI を回し直す。この項目は、その回し直した run で済みの条件が `true` になったときに `[x]` にする。
  `install-windows` は、書き換えた `awk` の `exit` の行（`sc.exe query`・`queryex` の状態と PID を読む関数。proposal の Impact）が同じ値を返すことの確かめも兼ねる。
  AI が CI の記録で確かめる。済みの条件:
  `gh run view <run> --json jobs --jq '[.jobs[]|select(.name=="chain" or .name=="package-windows" or .name=="install-windows")|.conclusion]|(length==3 and all(.=="success"))'` が `true`。
  > 物理: deploy
