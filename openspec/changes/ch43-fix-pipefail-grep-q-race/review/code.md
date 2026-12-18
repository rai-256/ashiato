<!-- 処置の判定: re-review -->
# CH43 code-verify（HEAD 76276b16a・base ab25d0f69 = origin/main）

## 申告と実測

申告: tasks の `[x]` 10/11（1.1〜4.2。5.1 は人間の確認待ち）。検証コマンドは tasks.md の各項目の `検証:` のとおり。

| 項目 | 申告 | 実測（この席で走らせた rc） | 一致 |
|---|---|---|---|
| 1.1 `scan-grep-q.sh --self-test` の 17 の場合 | PASS | rc=0 | 一致 |
| 1.2 直す前の木で 230 行以上・名指しの行を拾う | PASS（4a7c7c050 の時点） | **rc=1**（182 行・52 本。`install-check.sh:568:` も拾わない） | **不一致（R4）** |
| 2.1 `install-check.sh --self-test` / `check_scenarios.py` / 照合が grep を直に呼ばない | PASS | rc=0 / rc=0（`scenarios: OK`）/ rc=0 | 一致 |
| 2.2 照合を `grep -Fxq` に戻した写しが落ちる | PASS | rc=0（写しは `NG: 大きな一覧の照合が失敗した`） | 一致 |
| 3.1 `tools/release/` に残りが無い | PASS | rc=0 | 一致。ただし洗い出しの盲点で緑になっている（R1・R2） |
| 3.2 洗い出しが 0 行 | PASS | rc=0 | 一致。同上（R1・R2） |
| 3.3 `--check-diff` / `bash -n` | PASS | rc=0 / rc=0 | 一致 |
| 3.4 `--self-tests` | PASS（evidence: 784a5cbe5 で FAIL の後に PASS、1868 秒） | 1 回目は 10 分の上限で止められた。2 回目は rc=0（`== OK`） | 一致 |
| 4.1 範囲 | PASS | rc=0 | 一致 |
| 4.2 洗い出しと `--check-diff` をやり直す | PASS | rc=0 | 一致。ただし R1 の盲点のまま |

## R1. 洗い出し（scan-grep-q.sh）に盲点が 3 つあり、3.1・3.2・4.2 の「0 行」は残っている行を見ていない
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/scan-grep-q.sh（`target()`・`scan()` のヒアドキュメントの扱い）
- 根拠:
  - (a) `"$(… | head -n 1)"` の形を拾わない。`target()` は二重引用符の中の `|` を `\x03` に替えてから `|` で分けるので、引用符で包んだコマンド置換の中のパイプが見えない。
    偽の木 `tools/t.sh`（`set -euo pipefail`）に `a="$(seq 1 200000 | head -n 1)"`・`c=$(seq 1 200000 | head -n 1)`・`seq 1 200000 | head -n 1` を置いて `--root` を走らせると、3 行目（引用符つき）だけを拾わない。
    別の worktree で `tools/android-backup-roundtrip.sh` に `y="$(seq 1 9 | head -n 1)"` を足すと `scan rc=0`。同じ行で引用符を外すと rc=1
  - (b) `awk -F ':' '…exit…'` を拾わない。awk のプログラムを取り出す正規表現 `\bawk(?:\s+[^']+)?\s+'([^']*)'` が、`-F ':'` の `':'` をプログラムだと読む。
    偽の木の `b() { seq 1 200000 | awk -F ':' '{ print; exit }'; }` を拾わない（`-F :` のように引用符を付けないと拾う）
  - (c) ヒアドキュメントの追跡を誤ると、ファイルの残りを全部読み飛ばす。仕組みは 2 つある。
    (c1) `scan()` は、引用符の中や引数の中の `<<-"EOF"`・`<<EOF` も開きとみなす。`tools/release/check-ng-observations.sh:511`（`mkcopy 'cat <<-"EOF" …'`）から末尾の 795 行まで、`tools/check-db-version-stop.sh:51`（`sed -n '/…<<EOF/,…/p'`）から末尾の 103 行までを読まない。
    (c2) 終わりの語を、`joined()` で行をつないだ後の行で探す。`tools/check-satellite-contract.sh:690` の `<<'MD'` は本物のヒアドキュメントだが、終わりの `MD` の直前の行が `|` で終わる（Markdown の表の行）ので、`MD` が前の行につながり、末尾の 1251 行まで閉じない。
    scan-grep-q.sh の写しでヒアドキュメントの追跡だけを外して走らせると、`tools/release/check-ng-observations.sh:690: awk '/^ng_try\(\)/,/^}/' "$part" | grep -q '…' || fail …` が出る（`ng_self_test` は 790 行の `set -euo pipefail` の下で走る）。
    check-db-version-stop.sh と check-satellite-contract.sh の読み飛ばされた範囲に、対象の行は無かった
  - (d) 除外の「ヒアドキュメントの中身で、シェルのパイプではない」（`<<` を含む行と、ヒアドキュメントの中身を全部）が、pipefail で走る偽スクリプトの中身まで外す。
    `tools/test-android-emulator.sh:156`（`… | grep -q 'emulator-5554:device'`）は、142 行の `<<'ADB'`〜184 行の `ADB` で作る偽の adb の中にある。その偽物は 144 行の `set -euo pipefail` の下で、このパイプを実際に走らせる。
    D3 の除外は「パイプとして実行されないもの」なので、この行は対象に入る（入力は 1 行の `printf` で、実害の見込みは低い。このファイルは change が 623 行を書き換えている）。
    `check-vulns.sh:456`・`label.sh:568` も偽スクリプトの中だが、作られる偽物に pipefail の行が無いので対象の外
  - `--self-test` の 17 の場合（`head` は `printf x | head -1` などの素の形だけ）は、(a)〜(d) のどれも踏まない。そのため 1.1 は緑のまま
- kind: technical
- 提案: `target()` は、引用符の中でも `$(` から `)` までの中身はパイプとして見る。awk のプログラムは、引数を字句に分けたうえで、最後の単引用符の引数として取り出す。
  ヒアドキュメントは、引用符の外の `<<` だけを開きとみなし、終わりの語は行をつなぐ前の生の行で探す。偽スクリプトの中身は、その中に pipefail があれば見る。(a)〜(d) を `--self-test` の場合に足し、直した洗い出しを直す前の木と HEAD でやり直す
- 処置: fixed D3
- 判定: ADDRESSED（re-review 1 @06417d052b9a7d3de7808b41d7beff26e17fd6cd）
- 判定: ADDRESSED（re-review 2 @0a3d21a5713f7484c6eaca136043bf62e5d46270）

## R2. 本人の答え Q2 と proposal の Impact が名指しした行が、書き換えられていない（`awk` の `exit` は 8 行のうち 1 行だけ）
- 成果物: tools/release/install-check.sh / tools/release/update-check-install.sh / tools/release/update-apply-install.sh / tools/release/backup-install.sh / tools/release/pgsql-prev-lock.sh / tools/release/check-guards.sh
- 根拠: HEAD で、D3 の対象（pipefail の下・パイプの右・先に読み終える命令）なのに書き換わっていない行（R1 の盲点で洗い出しが拾わない）:
  - `awk` の `exit`: `install-check.sh:572`・`update-check-install.sh:61`・`update-apply-install.sh:183`・`backup-install.sh:323`・`backup-install.sh:866`（proposal.md:61 が名指しした 5 行）・`pgsql-prev-lock.sh:66-67`・`check-guards.sh:487`
  - `"$(… | head -n N)"`: `install-check.sh:543`・`:747-749`・`:964`・`:1220`・`:1388`
  - `grep -q`: `check-ng-observations.sh:690`（R1 (c)）

  `git diff ab25d0f69 -- tools` の追加行のうち `_done` を含む書き換えは `tools/usage-volume.sh:134` の `adb devices | awk …` の 1 行だけで、残りの 2 行は自己試験の中の行（design は 8 行と数えている。proposal.md:17）。
  再現: `bash -c 'set -euo pipefail; a="$({ echo "PID : 7"; seq 1 200000; } | tr -d "\r" | awk -F ":" '\''toupper($1) ~ /PID/ { gsub(/ /, "", $2); print $2; exit }'\'')"'` を 5 回走らせると 5 回とも rc=141。`a="$(seq 1 200000 | head -n 1)"` も 3 回とも rc=141。
  実際の `sc.exe query` の出力は小さいので、いま偽の赤になる見込みは低い。それでも完了の判定 3（「直した後の木では 0 行」）と、Q2 の「同じ change で直す」は満たしていない
- kind: technical
- 提案: R1 の盲点を直した洗い出しで残りを拾い、D4 の表のとおり書き換えて `--check-diff`・`--self-tests` をやり直す。`-F ':'` つきの 5 行は `_done { next }` の形でよい（D8（仮））
- 処置: fixed 3.1
- 判定: ADDRESSED（re-review 1 @06417d052b9a7d3de7808b41d7beff26e17fd6cd）
- 判定: ADDRESSED（re-review 2 @0a3d21a5713f7484c6eaca136043bf62e5d46270）
- 判定: ADDRESSED（re-review 3 @23ff8f1924b4ab08e6a952d412a1e1d449682447）
- 判定: ADDRESSED（re-review 4 @e6c838637a1cf64e25426889095af5d399037527）

## R3. tasks 5.1 と完了の判定 6 の「install-windows で、書き換えた awk の exit の行が同じ値を返すと確かめる」は、前提の書き換えが無いので何も確かめない
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/tasks.md（5.1） / docs/changes/CH43.md（完了の判定 6）
- 根拠: 5.1 が名指しする `sc.exe query`・`queryex` の状態と PID を読む関数の `awk` は、HEAD で 5 行とも `exit` のまま（R2。`grep -n "print \$2; exit\|print a\[1\]; exit" tools/release/*.sh` の 8 件のうち、パイプの右の awk は 5 件。残りの 3 件はファイルを読む awk で対象外）。
  このまま `install-windows` が緑になっても、それは書き換える前の行が通っただけで、5.1 が確かめるはずの「書き換えた形が Windows でも同じ値を返す」は観測されない
- kind: premise
- 提案: R2 を直してから 5.1 を確かめる。直さないと決めるなら、5.1 と完了の判定 6 から awk の行の確かめを外し、Q2 の範囲を本人と合わせ直す
- 処置: rejected: 前提の書き換えが無いのは R2 を直す前の木のこと。R2 の処置（c7c2b81ab）で 5.1 が名指しする `sc.exe query`・`queryex` の状態と PID を読む 5 行（`install-check.sh:572`・`update-check-install.sh:61`・`update-apply-install.sh:183`・`backup-install.sh:323`・`:866`）は `awk -F ':' '_done { next } … _done = 1; next }'` に書き換わり、`grep -n "print \$2; exit\|print a\[1\]; exit" tools/release/*.sh` はパイプの右の awk を 0 件しか返さない。R3 の提案の前半（R2 を直してから 5.1 を確かめる）のとおり、5.1 と完了の判定 6 は文面を変えずに成立する（判定 6 には書き換えた 5 つの関数の名前を書き足した）。5.1 は人間の確認待ちで、この PR の CI の install-windows で確かめる
- 判定: ADDRESSED（re-review 1 @06417d052b9a7d3de7808b41d7beff26e17fd6cd）
- 判定: ADDRESSED（re-review 3 @23ff8f1924b4ab08e6a952d412a1e1d449682447）

## R4. tasks 1.2 は `[x]` だが HEAD では rc=1。CH43.md の「236 行・59 本」は最後の洗い出しでは再現しない
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/tasks.md（1.2） / docs/changes/CH43.md（完了の判定 3） / scan-grep-q.sh
- 根拠: tasks 1.2 の検証コマンドをそのまま走らせると rc=1（`lines=182 files=52`。230 に届かず、`^tools/release/install-check.sh:568:` も拾わない）。
  直す前の木（ab25d0f69 の `tools/`）を、scan-grep-q.sh の版ごとに洗い出した数: b44e9967e=230・4a7c7c050=236・2b62066e1=236・bf1f3fe93=153・784a5cbe5（HEAD）=182。
  2b62066e1 の版は 59 本。evidence.jsonl の 1.2 の最後の PASS は 4a7c7c050 で、そのあと洗い出しは 2 回変わったが、1.2 は走らせ直していない。
  2b62066e1 の版が拾い HEAD の版が落とした 54 行のうち 53 行は R1 (a)(b) の形で、1 行（`check-verify-env-reset.sh:61`）はコメント行。旧版の誤検出を HEAD が正しく落としたもの。53 行の形（`"$(… | head …)"`・`awk -F ':'`）
- kind: technical
- 提案: R1 を直した洗い出しで 1.2 を走らせ直し、CH43.md の括弧の数をその出力に合わせる。`[x]` は走らせ直して通るまで外す
- 処置: fixed 1.2
- 判定: ADDRESSED（re-review 1 @06417d052b9a7d3de7808b41d7beff26e17fd6cd）
- 判定: ADDRESSED（re-review 2 @0a3d21a5713f7484c6eaca136043bf62e5d46270）
- 判定: ADDRESSED（re-review 3 @23ff8f1924b4ab08e6a952d412a1e1d449682447）

## R5. `--self-tests` は落ちたスクリプトの名前を出さない（D5 の表の「通らなかったものを出す」と違う）
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/scan-grep-q.sh（`main()` の `--self-tests`）
- 根拠: 一時の git の木で、変更した `tools/bad.sh`（`--self-test` で exit 1）に `--self-tests HEAD` を走らせると、rc=1 で何も出さない。
  対象も「`ci.yml` が `--self-test` で走らせるもの」（D5）ではなく、「本文に `--self-test` の文字列があるもの」。evidence の 3.4 は 1472〜1997 秒で、784a5cbe5 では同じ tree で FAIL の後に PASS している。
  FAIL のログ（`.superpowers/sdd/logs/20261216-001247-evidence-3.4-…log`）には、どのスクリプトが落ちたかが書かれていない。同じ tree の PASS のログ（`…20261216-002558-evidence-3.4-…log`）と `Compiling` の行を除いて diff を取ると、FAIL 側は `check-artifacts.sh` の自己試験が `== Scenario: .dirty の印を持つ配布物があれば公開しない` の後で、何も言わずに止まっている（PASS 側にある後ろの 14 の Scenario と `OK: 実物の release…` が無い）。落ちた理由は、どちらのログからも分からない。osv.dev の行は両方にあるので、外への問い合わせが原因ではない。3.4 が不安定なまま `[x]` になっている
- kind: daily
- 提案: 落ちたスクリプトの名前と rc を stderr に出す。対象を D5 のとおり `ci.yml` の `--self-test` の呼び出しに絞るか、design をいまの作りに合わせる
- 処置: fixed D9 仮
- 判定: ADDRESSED（re-review 1 @06417d052b9a7d3de7808b41d7beff26e17fd6cd）
- 判定: ADDRESSED（re-review 2 @0a3d21a5713f7484c6eaca136043bf62e5d46270）

## 手ごとの記録

- 手 1（固定値の再計算）: CH43.md の「236 行・59 本」を、直す前の木（`git archive ab25d0f69 tools`）で scan-grep-q.sh の版ごとに洗い出し直した。HEAD の版では 182/52 で、一致しない（R4）。
  自己試験の固定値（20 回・20,000 行・`exit 3`）は spec の Scenario の値と同じ。2.2 の写しが実際に落ちることで、20,000 行が 64KiB を超えて競合を起こすことも確かめた
- 手 2（ガードを壊す）: 別の worktree（`git worktree add --detach`。済んだら remove）で次を確かめた。
  `--check-diff` は、書き換えた行の左を変えたもの（`ls -t` → `ls -tr`）・D4 に対応しない追記（`echo hello`・`| head` の行）・左に `tail -f` を足したものを rc=1 で落とした。
  照合の関数を `grep -Fxq` に戻したものは `--check-diff` では rc=0 だが、D5 (a) の設計どおりで、`install-check.sh --self-test` が落とす（2.2 で確認）。
  `--root` は、引用符つきの `"$(… | head)"` と `awk -F ':' …exit` を足しても rc=0 だった（R1）。
  書き換えた行を含む文（行をまたぐものはつないで）の左に、終わらない命令（`tail -f`・`--follow`・`docker logs`・`-d` の無い `logcat`・`timeout`・`while`・`watch`）は無かった。見つかった `logcat` は全部 `-d`
- 手 3（Scenario と test）: `check_scenarios.py` は rc=0。CH43 の 9 Scenario は全部、`install-check.sh` の `self_test` の中の `# Scenario:` の直後の行が観測している（1875〜1925 行）。
  場合 6・7 は、repo の書き換えた行ではなく同じ形の式を試す。design D2 が明記している範囲で、主張の階層（「書き換えた形」）と合っている
- 手 4（本人の決定）: Q1（`-q` を外して捨てる）は、2.2 の写し（関数を `-Fxq` に戻すと落ちる）で 1874 行の照合だけ固定されている。ほかの行は CI のどの試験も見ない（Q4 の常設しないの帰結）。
  追加行と削除行の `< <(`・`<<<` はどちらも 2 件で、プロセス置換への置き換えは無い。Q2 は満たしていない（R2）。
  Q3 は Windows の CI でだけ起きる経路で、この席では走らせていない。Q4 は `.github/` の差分が無く、`tools/` にも `.github/` にも scan-grep-q.sh への参照は無い
- 手 5（`[x]` と実体）: 上の表。1.2 が rc=1（R4）。ほかは rc=0
- 手 6（隙間）: `head -n "$count"` を `awk -v n="$count" 'NR<=n'` に替えた 3 行（`label.sh:626,636`・`number.sh:434`）は、`count` が空や数でないときの振る舞いが変わる
  （`head -n ''` は rc=1、awk は空の出力で rc=0。`abc` なら全部の行を返す）。呼び手は自己試験の中で、どれも数を渡している（`count="${5:-5}"`・`set_draft … 0 5`）ので、指摘にしない。
  記録が失われる経路は、この change（CI と開発の台本だけ）には無い
- 手 7: 該当なし（`plan_fix.py pending` が `[]`）

## 3.4 の再実行

2 回目の実行（このセッションから直に。`reset: testdb` は付けていない）は rc=0、末尾は `== OK`。落ちたスクリプトは無い。
ただし、このとき通ったのは書き換えた行だけで、R2 の残りの行が書き換わった後の自己試験は確かめていない。

## code-verify の結論
- 結論: 不一致（4 件。R1・R2・R3・R4。R5 は日々の運用の改善）
- 確かめた範囲: tasks 1.1〜4.2 の検証コマンドを全部走らせた。scan-grep-q.sh は版ごとに直す前の木で洗い出し直し、偽の木と別の worktree で `--root`・`--check-diff` を壊して確かめた。HEAD の `tools/` の残りの行は手で洗い、競合を rc=141 で再現した。`install-check.sh` の自己試験と 2.2 の写しも走らせた
- 見ていない範囲: Windows（`install-windows`・`package-windows` の job、Git for Windows の grep/awk）、この PR の CI（5.1）、Q3（否定の形が本物の違反で赤になる経路）

## security review（ab25d0f..b243a41）

見た経路:
- 書き換えた `… | grep …`（`-q` を外したもの）→ 標準出力 → `/dev/null`。照合した行（私的な語・logcat・ログの中身）が CI のログや端末に出ないか。差分の全ての hunk を対にして機械で洗い、どれも最後の grep の出力を捨てている（4）
- 行末の `>/dev/null\` の 19 か所 → 次の行が空白で始まるか（始まらないと `/dev/null<語>` という名前のファイルに照合した行を書く）。全部空白で始まる（4）
- `check-private.sh --self-test`（私的な語の検査）→ 差し込んだ語で落ち、語は出力に出ない。rc=0（4）
- `release/check-guards.sh workflows` → 置く job の `persist-credentials`（書く権限の token を作業木に残さない）と開発版の指紋の検査。偽の木（`CHECK_GUARDS_ROOT`）で壊すと落ちる（4）
- `check-no-push-relay.sh` / `check-satellite-boundary.sh` の自己試験 → 書き換えた照合で、外の中継・禁止部品を見つける。rc=0（4）
- `install-check.sh --self-test` の追加 → `$work`（`mktemp -d`、終わりに消す。`install-check.sh:1662-1663`）の中で写しを作って source する。外への送信・新しい待ち受けは無い（2）
- 依存・`.github/`・サーバ・画面・収集アプリのコード → 差分なし（`git diff --stat` で 0 件）（4）
安全の決め手: 「書き換えは `grep -q X` を `grep X >/dev/null` に置き換えただけで、終了コードの意味は同じまま（違うのは、左が書き込みで落ちる競合が消えることだけ）。照合した中身はどこにも出ない」—— 確かさ 4。
  偽の木で `number.yml` の place job を `persist-credentials: true` にすると rc=1「NG: 置く job が書く権限の token を作業木に残す（persist-credentials: false でない）」。
  false を残したまま true の行を足すと rc=1「NG: 置く job が書く権限の token を作業木に残す」（否定の形の `if … | grep 'persist-credentials: true' >/dev/null` が効く）。
  `nightly.yml` の `ASHIATO_EXPECT_DEV_CERT_SHA256` を壊すと rc=1「NG: nightly の開発版指紋が Environment 変数から渡らない」。HEAD の木では rc=0 で、出力は 0 バイト。
  否定の形（`! 左 | grep 悪いもの >/dev/null || die`）は、左の命令自身が失敗すると違反を見逃すが、書き換える前も同じ（前は競合で左が SIGPIPE になったときにも見逃した）。この差分で見逃しが増える経路は無い（3）
見ていない範囲: Windows の実地（`install-windows` の job、Git for Windows の grep/awk）で書き換えた行が同じ判定になるか。`openspec/…/scan-grep-q.sh` は開発の道具で、CI からは呼ばれない（`tools/`・`.github/` からの参照は 0。code-verify の手 4）ので、中身は読み流しただけ

指摘なし

## /code-review（ab25d0f..b6a823b）

見た: Claude Code の組み込みの `/code-review`（0 件）。写しは scripts/code_review_record.py

指摘なし

## final review（ab25d0f..6271f89）

見た: SDD の final reviewer（`requesting-code-review` の `code-reviewer.md`）。review package は `.superpowers/sdd/tasks/review-ab25d0f69..6271f8982.diff`。
結論: merge してよい（条件は、残りの関門 5.1 がこの PR の CI で通ること）。Critical と Important は無い。残りは Minor だけで、どれも merge を止めない。

確かめたこと（HEAD 6271f8982）:
- 洗い出し: `scan-grep-q.sh --self-test` は rc=0。HEAD の木では 0 行。`--check-diff ab25d0f69` は rc=0。直す前の木では 262 行・61 本で、CH43.md の完了の判定 3 と一致した
- 自己試験: `install-check.sh --self-test` は rc=0。`grep -Fxq` の形は 200 回中 200 回失敗した
- `--self-tests` の対象の外で変わったスクリプト 5 本（`build.sh --self-test-zip-extraction`・`check-no-push-relay.sh`・`test-usage-volume.sh`・`check-source-intervals.sh`・`check-android-backup-rules.sh`）を走らせた。どれも rc=0
- `_done` に書き換えた awk 10 か所: 全部読み、取り出す値が変わらないことを確かめた
- 洗い出しの盲点: 別の書き方で洗い直し、新しい取りこぼしは無かった

Task の指摘の振り分け:
- Task 1 の F9 は一部が残る（R11）。F10・F11 は対応しない（設計どおり・使い捨ての道具）。F12・F15 と ⚠️（数の測り直し）は解消した
- Task 2 の F1〜F4 は残る（R7〜R10）。⚠️（CI の chain で場合 4 が赤にならないか）は 5.1 で決着する
- Task 3 の F4 は残る（R6）。⚠️（3.4 の要約に出る `install failed`）は解消した。出所は `tools/verify-prep-device.sh:49` の偽の命令で、ログの末尾は `== OK`

## R6. 書き換えた行の空白が乱れている（Minor。Task 3 F4 が残っている）
- 成果物: tools/android-backup-roundtrip.sh / tools/android-emulator.sh / tools/android-media-fixtures.sh / tools/android-side-by-side.sh / tools/android-st58-replace.sh / tools/backup-roundtrip.sh / tools/check-adr.sh / tools/check-android-backup-rules.sh / tools/check-apk-cleartext.sh / tools/check-build-stamp.sh / tools/check-contract-version.sh / tools/check-exposure.sh / tools/check-immutable.d/202610241210_st29-satellite-credentials.sh / tools/check-immutable.sh / tools/check-nightly-migrations.sh / tools/check-no-push-relay.sh / tools/check-private.sh / tools/check-released-migrations.sh / tools/check-satellite-boundary.sh / tools/check-shared-appends.sh / tools/check-verify-env-reset.sh / tools/record-env.sh / tools/release/build.sh / tools/release/check-artifacts.sh / tools/release/check-guards.sh / tools/release/label.sh / tools/release/number.sh / tools/release/pgsql-prev-lock.sh / tools/release/soak-install.sh / tools/release/update-apply-install.sh / tools/release/update-check-install.sh / tools/smoke.sh / tools/stack.sh / tools/test-android-emulator.sh / tools/test-usage-volume.sh / tools/tmp-leak-check.sh / tools/usage-volume.sh / tools/verify-prep-device.sh
- 根拠: `tools/android-backup-roundtrip.sh:8` の `grep  'Selected transport'  >/dev/null`、`tools/release/check-guards.sh:469-481`、`tools/release/pgsql-prev-lock.sh:422,441`。足した行（`git diff -U0 ab25d0f69 HEAD -- tools` の `+` の行）を数えると、次の形がある。成果物は、これらの形を足した行を持つファイル全部（同じ diff から機械で出した 38 本）。
  - `grep  '…'`（空白が 2 つ）: 65 行
  - `  >/dev/null`（空白が 2 つ）: 86 行
  - `>/dev/null\`（`\` の前に空白が無い）: 13 行
  - `>/dev/null ;`: 28 行

  構文と意味は正しい。`--check-diff` も空白を無視して照合する。ただ、D4 の書き換えの字面から外れていて読みにくい
- kind: technical
- 提案: 空白だけを整える commit を分けて置き、`--check-diff ab25d0f69` と `bash -n` を走らせ直す
- 処置: fixed D4
- 判定: ADDRESSED（re-review 2 @0a3d21a5713f7484c6eaca136043bf62e5d46270）
- 判定: ADDRESSED（re-review 4 @e6c838637a1cf64e25426889095af5d399037527）

## R7. 自己試験の `rc` が `local` でなく、self_test の外へ漏れる（Minor。Task 2 F1 が残っている）
- 成果物: tools/release/install-check.sh
- 根拠: `tools/release/install-check.sh:1885`（`rc=0`）が、宣言しないまま global の `rc` に書く。`self_test()`（1660 行〜）の中に `local … rc` は無い。`:1902` は 1898 行の `( … )` の中なので漏れない。self_test はスクリプトの最後に走るので、いまは害が無い
- kind: technical
- 提案: `self_test()` の中で `local rc` を宣言する
- 処置: fixed 2.2
- 判定: ADDRESSED（re-review 2 @0a3d21a5713f7484c6eaca136043bf62e5d46270）
- 判定: ADDRESSED（re-review 3 @23ff8f1924b4ab08e6a952d412a1e1d449682447）

## R8. `# shellcheck source=/dev/null` が二重になっていて、片方は要らない（Minor。Task 2 F3 が残っている）
- 成果物: tools/release/install-check.sh
- 根拠: `tools/release/install-check.sh:1897`（`if ! (` の前）と `:1899`（`source` の前）。1897 の指示は続く複合コマンドの中身全体に効くので、どちらか 1 つで足りる
- kind: technical
- 提案: どちらか 1 つを消す
- 処置: fixed 2.2
- 判定: ADDRESSED（re-review 2 @0a3d21a5713f7484c6eaca136043bf62e5d46270）
- 判定: ADDRESSED（re-review 3 @23ff8f1924b4ab08e6a952d412a1e1d449682447）

## R9. 足した場合 1〜7 に節の見出しが無い（Minor。Task 2 F4 が残っている）
- 成果物: tools/release/install-check.sh
- 根拠: CH43 で `self_test()` に足した場合（HEAD の `tools/release/install-check.sh:1873〜1931`。`# Scenario:` の行は 1873・1877・1881・1889・1910・1916・1920・1923・1928）は、1680 行の `# (1) 確かめの部品` の節の末尾に続けて置かれていて、1933 行の `# (2)` までの間に `# (n)` の見出しが無い
- kind: technical
- 提案: CH43 の場合の前に、節の見出しを 1 行置く
- 処置: fixed 2.1
- 判定: ADDRESSED（re-review 2 @0a3d21a5713f7484c6eaca136043bf62e5d46270）
- 判定: ADDRESSED（re-review 3 @23ff8f1924b4ab08e6a952d412a1e1d449682447）

## R10. 写しの検証が差の行数だけを見ていて、変わった行が照合の関数の中かを見ない（Minor。Task 2 F2 が残っている）
- 成果物: tools/release/install-check.sh
- 根拠: `tools/release/install-check.sh:1893` は `diff … | grep -c '^[<>]'` が 2 であることだけを確かめる。sed がほかの行を書き換えても、差が 2 行なら通る。
  照合の関数に当たらない書き換えなら、写しの照合は落ちず、1908 行の `die 'grep -q に戻した写しの照合が一度も失敗しない'` で止まる（安全側）。ただ、この文言は「写しの書き換えが関数に当たらなかった」という原因を指さない
- kind: technical
- 提案: 抜き出した `$copied_function` に `grep -Fxq` があることを確かめ、無ければ「写しの書き換えが照合の関数に当たらなかった」で die する
- 処置: fixed 2.2
- 判定: ADDRESSED（re-review 2 @0a3d21a5713f7484c6eaca136043bf62e5d46270）
- 判定: ADDRESSED（re-review 3 @23ff8f1924b4ab08e6a952d412a1e1d449682447）

## R11. 洗い出しの `-q` の判定が grep の最初の引数しか見ない（Minor。Task 1 F9 の残り半分）
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/scan-grep-q.sh
- 根拠: `scan-grep-q.sh:120` の `\bgrep\s+(?:-[^\s]*q[^\s]*|--(?:quiet|silent))` は、grep の直後の 1 語だけを見る。
  そのため `grep -F -q x` のように 2 つ目以降にある `-q` を拾わない。逆に、`q` を含む最初の引数（`--include=*.sql` など）は誤って拾いうる。
  いまの木では該当が 0 件。この道具は merge の後に使わない（Q4）
- kind: technical
- 提案: 直すなら、`-m` の判定と同じく `(?:[^\s]+\s+)*?` を挟んで、オプションを全部見る。直さないなら、この限界を処置に書くだけでよい
- 処置: fixed 1.1
- 判定: ADDRESSED（re-review 2 @0a3d21a5713f7484c6eaca136043bf62e5d46270）

## R12. 洗い出しが 0 行のときにも空の行を 1 つ出す（Minor）
- 成果物: openspec/changes/ch43-fix-pipefail-grep-q-race/scan-grep-q.sh
- 根拠: `scan-grep-q.sh:331` の `print('\n'.join(h))` は、`h` が空でも改行を 1 つ出す。1.2 の検証は `grep -c .` で数えるので影響は無い
- kind: technical
- 提案: `if h: print('\n'.join(h))` にする
- 処置: fixed 1.1
- 判定: ADDRESSED（re-review 2 @0a3d21a5713f7484c6eaca136043bf62e5d46270）

## final review（ab25d0f..cf6e26d）: 指摘なし

見た: SDD の final reviewer（`requesting-code-review` の `code-reviewer.md`）。2 回目（settle の R6 の直しが 38 本に触れたため）。review package は `.superpowers/sdd/tasks/review-ab25d0f69..cf6e26d2d.diff`。
結論: merge してよい（条件は前回と同じく、残りの関門 5.1 がこの PR の CI の install-windows で通ること）。Critical・Important・Minor は無い。R1〜R12 の直りに不足は無い。

確かめたこと（HEAD cf6e26d2d）:
- settle の差分（6271f8982..0a3d21a57）の `tools/` の 119 行を対にして照合した。117 行は空白を除くと同じで、shlex の字句の並びも同じ。字下げ・実行ビット・行末の `\` の前の空白も崩れていない。`>/dev/null<語>`・`>/dev/null&&`・`>/dev/null||` は 0 件。残りの 2 行は R7・R8 の意図した変更
- R6 の 4 つの形は、ブランチ全体の追加行で 0 件
- tasks.md の検証（3.4 の `--self-tests` を除く）は HEAD で全部 rc=0。3.4 は、evidence の tree（0b88c4f81）の `tools` が HEAD と同じで、そこで rc=0
- 直す前の木（ab25d0f69 の `tools`）は、洗い出しの新旧どちらの版でも 262 行・61 本。出力は同じだった
- `_done { next }` に書き換えた awk 10 か所は、取り出す値が変わらない

Task の指摘の振り分け: Task 1 の F9 は R11 で、Task 2 の F1〜F4 は R7〜R10 で、Task 3 の F4 は R6 で直った。Task 2 の ⚠️（CI の chain で場合 4 が赤にならないか）は 5.1 で決着する
