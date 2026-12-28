# CH43 の前提

外の形式に依る決定は無い。依るのは bash と GNU grep の振る舞いだけで、どれも手元の bash 5.3.9・GNU grep 3.12（`bash -c` の中の `/usr/bin/grep`）で走らせて確かめた（2026-12-15）。CI の ubuntu-24.04 と windows-latest の Git Bash での振る舞いは P9・P10。

| # | 前提 | 何が依るか | 確かめ方 | 結果 | 出所 | 確かさ |
|---|---|---|---|---|---|---|
| P1 | `set -o pipefail` の下で、`printf '%s\n' "${a[@]}" \| grep -Fxq -- hit` は、先頭で一致して grep が先に終わると、左の printf が書き込みで失敗し、パイプ全体が失敗になる | 直す理由そのもの | `a=(hit $(seq 1 20000))` で 200 回走らせる | 200 回中 200 回失敗。依頼の CI の失敗（run 49418691204）と同じ形 | 実物 | 4 |
| P2 | `grep -q` を外して標準出力を `/dev/null` へ捨てる形（`… \| grep -Fx -- hit >/dev/null`）は、入力を最後まで読むので左が書き込みで落ちない | 直し方の案 1 | P1 と同じ入力で 200 回 | 失敗 0 回。ただし `-m`・`-l`・`-L` を残すと直らない（`grep -m1 -Fx hit >/dev/null` は 100 回中 100 回失敗。GNU grep の NEWS（2.27）にも「早く抜ける指定が無ければ標準入力を最後まで読む」とある） | 実物 | 4 |
| P3 | プロセス置換の形（`grep -Fxq -- hit < <(…)`）も左が落ちない | 直し方の案 2（依頼の例） | P1 と同じ入力で 200 回 | 失敗 0 回 | 実物 | 4 |
| P4 | 案 1 は左の命令の失敗を pipefail で拾い続け、案 2 は拾わない | 直し方の選び方（Q1） | `(printf 'x\n'; exit 3) \| grep -x x >/dev/null` と `grep -qx x < <(printf 'x\n'; exit 3)` の終了コード | 案 1 は 3、案 2 は 0 | 実物 | 4 |
| P5 | 否定の形 `! … \| grep -q 悪いもの \|\| die` は、競合が起きると「悪いものがあるのに通る」 | 否定の形も直す範囲に入れる理由 | `! { echo bad; seq 1 200000; } \| grep -q bad` を 200 回 | 200 回とも真（見逃し） | 実物 | 4 |
| P6 | `\| head -n1`・`\| grep -m1`・`\| awk '…{exit}'` も、同じく先に読み終えて左を落とす | 兄弟の型の扱い（Q2） | P1 と同じ入力で 100 回ずつ。repo には同じ原因の直しが既に 6 か所ある（`tools/release/version.sh:194`・`:208`・`:292`、`tools/release/check-dll-imports.sh:27`、`tools/check-adr.sh:681`、`.github/workflows/ci.yml:82`） | 3 つとも 100 回中 100 回失敗 | 実物 | 4 |
| P7 | GitHub Actions の `run:` は `shell: bash` を書いた段だけ `bash --noprofile --norc -eo pipefail` で走り、書かない段は `bash -e` で pipefail が無い。Android エミュレータの action の `script:` は 1 行ずつ `sh -c` で走る | workflow は直さなくてよいか | GitHub Actions の文書の `jobs.<job_id>.steps[*].shell`。repo の `.github/workflows/ci.yml:82` の注記が同じ事故を書いている | 文書どおり。ci.yml:513 の `grep -qx` はエミュレータの action の中なので pipefail が無い。ci.yml:740 の `head -5` は `echo` の引数の中のコマンド置換で段を落とさない（deep-review が走らせて確かめた）。vulns-nightly.yml:73 は `shell: bash` が無い。workflow に直す行は無い | 公式文書 | 2 |
| P8 | 左に終わらない命令（`tail -f`・`logcat` の流しっぱなし など）を置いた `… \| grep -q` は無い（あれば `-q` を外すと止まらなくなる） | 案 1 を全体に当ててよいか | `tools` と `.github` を grep で洗う | `adb logcat -d`（出し切って終わる）の 4 か所だけ | 実物 | 3 |
| P9 | CI の ubuntu-24.04 の GNU grep（3.11）も P2 と同じく、早く抜ける指定が無ければ最後まで読む | 直し方の案 A を CI で当ててよいか | GNU grep の NEWS（2.27 から） | 文書どおり。CI では走らせていない | 公式文書 | 2 |
| P10 | windows-latest の Git Bash で、左がネイティブの .exe（`sc.exe`・`icacls`・`netstat.exe` など）のときも同じ競合が起きる | 否定の形を直した後の Windows の job（Q3） | 測っていない（手元に Windows が無い） | 未確認。spec の段で、直した枝で windows-latest の job を一度走らせて確かめる | 知識 | 1 |
