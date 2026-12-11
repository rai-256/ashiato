<!-- 処置の判定: re-review -->
# CH21 code-verify（2026-12-11。HEAD 8643f113e）

## 申告と実測

申告: tasks.md の `[x]` 17/17（1.1・1.2・2.1・3.1・4.1・4.2・4.3・5.1・6.1・7.1・8.1・9.1・10.1・11.1・11.2・11.3・13.1。Task 12 は 2026-12-11 本人の判断で外した）。

| 項目 | 検証コマンド（tasks.md） | 実測 | 一致 |
|---|---|---|---|
| 1.1 | `build-pc.sh "$TMPDIR/pc"` ほか | 未実行。1.1 自身の証跡 PASS（629824b1e、11-22）のあと `tools/release/` は 22 ファイル変わった（CH28 の取り込み）。ただし 8.1 の PASS（bb35060bc）は初めに `build-pc.sh` で組んでおり、そのあと `tools/release/`・`build-pc.sh` に差分は無い | 未実行（8.1 の証跡 PASS・以後の差分なし） |
| 1.2 | premises.md の grep | rc=0 | 一致 |
| 2.1 | `public-title.sh --self-test` / 印 ≥5 | rc=0（10 秒）/ 印 5 | 一致 |
| 3.1・4.1・4.2・5.1 | `verify-batch.sh --self-test` / 印 ≥8・41・44・48 / `bash -n tools/verify-prep.sh` | rc=0（57 秒）/ 印 48 / rc=0 | 一致 |
| 4.3 | `verify-batch.sh real-check-seat-path` / premises.md の grep | **今回、複製の木で本物の `claude -p` を起こして走らせた**: rc=0。`== Scenario: 本物の席の Bash で、adb と emulator が名前で見つからない` が出て、出力は `/usr/bin/git` だけ / grep rc=0 | 一致 |
| 6.1・7.1・9.1 | `env-hook.sh --self-test` / `tsukau.py check` / 印 ≥12・29・59 | rc=0（65 秒）/ rc=0（`targets: web, pc, android`）/ 印 66 | 一致 |
| 8.1 | `env-hook.sh real-check-pc` | 未実行（本物の Sandbox）。証跡 PASS（bb35060bc、12-03）。そのあとの `env-hook.sh` の差分は 3 つ: 携帯の相手、共有の頭（`emulator-start.sh` を読み込む。中身は関数の定義だけで、名前の衝突は無い）、画面の相手の関数の組み替え（`stack_up`・`cleanup_env`）。PC の関数・`tools/tsukau/pc/`・`pc.sh` は不変 | 未実行（証跡 PASS・PC の部分の差分なし） |
| 10.1 | `env-hook.sh real-check-android` / premises.md の 7 行 | 本物で rc=0（下の「10.1 の実測」）/ 7 行の grep rc=0 | 一致 |
| 11.1・11.2 | ci.yml と testing.md の grep | rc=0・rc=0 | 一致 |
| 11.3 | placed.json の形 | rc=0。ただし指している #332・#333 は CLOSED（R4） | 形は一致・中身はずれ |
| 13.1 | `check_scenarios.py` ほか 5 本 | `scenarios: OK` rc=0 / 自己試験 3 本 rc=0 / `tsukau.py check` rc=0 | 一致 |

10.1 の実測: **今回、複製の木で本物のエミュレータを使って走らせた**（`tools/tsukau/env-hook.sh real-check-android`）。rc=0、1170 秒。3 回とも「箱の網: loopback だけ」「届かない: ホストの別名の宛先」「応えた: 端末の中の 127.0.0.1:18787」「席の口: shot・ui・shell が動いた」が出て、2 つの `== Scenario:` の行が出た。→ **一致**

## 手 1: 固定値を独立に再計算する

- 打ち切りの秒数: harness2 の `.harness2/scripts/tsukau.py:55-56,250`（`ready_timeout_s` の既定 900・`down_timeout_s` の既定 300）と `tools/tsukau/tsukau.json`（`ready_timeout_s: 900`）から足し直した。900+600（10 分）+300+60=1860＝`TERM_S`。1860+360=2220。2400+3×2220+300=9360＝`TOTAL_LIMIT_S`＝`tools/verify-prep.sh:154` の既定。`KILL_S` 360 は `down_timeout_s` 300 より長い。**一致**
- `--print-net-rules`: 外から来る GitHub の番地の表に、私用の範囲を含む広い範囲を混ぜて渡すと、その範囲を通した（R5）
- `public-title.sh` の本体（自己試験ではない）に、自分で組んだ題 12 行を流した: 利用者名（大文字）・ホスト名・`.env` の 12 字の値・`C:\dev\x`・ts.net の名前は伏せた。7 字の値は通した（spec どおり）。`~/.local/state/…/RESULT.md`・`$HOME/.local/state/…`・私設網の IPv6・リンクローカルの IPv6 は通した（R1）

## 手 2・手 4: ガードと本人の決定をわざと壊す

`git worktree add --detach /tmp/cv21/wt HEAD` で複製を作った。壊す前の複製で 3 本とも rc=0 を確かめた。壊すたびに `git diff --stat` が空でないことを見て、走らせた後に戻した。

| 壊したもの | 自己試験 | 落ちた試験の要点 |
|---|---|---|
| V1 `seat_path` が PATH をそのまま返す | verify-batch rc=1 | 「どの回も PATH は…」 |
| V2 外にも adb があっても止めない（D33） | rc=1 | 「席の台本は呼ばれない」 |
| V3 題を `public-title.sh` に通さない | rc=1 | 「出力に /home/someone は無い」 |
| V4 試した記録の突き合わせから head を外す（Q11） | rc=1 | 「席の台本が 1 回で --scope に ST12」 |
| V6〜V9 `SEAT_MINUTES` 10→9・`SEAT_TOKENS` 200000→190000・`RECHECK_*` 5→4・100000→90000（Q10・D27） | 4 つとも rc=1 | 「web 10 200000 verify-t1」「5 100000」 |
| V10〜V12 `TERM_S`・`KILL_S`・`BUILD_LIMIT_S` | 3 つとも rc=1 | `--print-limits` の期待値は字面で持つ |
| V13 `verify-prep.sh` の 9360→9000 | rc=1 | 「既定の上限 = total_s」 |
| V15 `tsukau.json` の `ready_timeout_s` 900→600（Q10 の立てる上限 15 分） | env-hook rc=1（`tsukau.py check` は rc=0） | 「…ready_timeout_s は 900…」（`env-hook.sh:928`） |
| P1 形の検査を止める・P2 検査が走らなければ全部伏せる、を外す・P3 `@` を替えない | public-title 3 つとも rc=1 | — |
| E1 塞いだ後に届いても全部塞ぐに進まない・E2 全部塞いでも届けば断る、を外す | env-hook 2 つとも rc=1 | — |
| E3 `svc wifi disable` を飛ばす・E4 切った後に届けば断る、を外す・E8 切る前に届かなくても続ける | 3 つとも rc=1 | — |
| E5 install で `-s` を落とす・E6 箱に lo のほかの網があっても通す・E7 `wsb stop` の `--id` を落とす・E9 メモリ 4096→2048 | 4 つとも rc=1 | — |
| H1 箱が無いとき `phone.sh` がホストの adb へ落ちる・H2b `ANDROID_SERIAL` を受ける・H3 最初の引数を `shell` 扱いにする | 3 つとも rc=1 | — |
| V5 落ちた回も試した記録へ足す | **rc=0** | 振る舞いが変わらない壊し方だった: 読む側の `filter-tried`（`verify-batch.sh:266-267`）も `stop in OK` を見る。指摘にしない |
| V14 確かめ直しでも試した記録で外す | **rc=0** | 振る舞いが変わらない壊し方だった: 確かめ直しの行は head が空で ID が `C<n>`（`verify-batch.sh:477`）なので、試した記録の行と一致しない。指摘にしない |

(H2 の初めの壊し方は別名の変数を読ませる誤りで、rc=0 になった。正しく壊し直したのが H2b。)

本人の決定のうち値を持つもの（Q10 の 10 分・20 万、立てる上限 15 分＝900、D27 の 5 分・10 万、Q11 の組（相手・ID・PR の head））は、どれも書き換えると落ちる。Q3（3 件・1 回）と Q13（処置まで実地で通す）は harness2 の処置の側の値で、2026-12-11 に Task 12 ごと外された。この repo に固定するテストは無い（`grep -rn '3 件\|MAX_FIX\|1 回まで' tools/tsukau/` で 0 件）。

## 手 3: Scenario と test

- `python3 scripts/check_scenarios.py . ch21-trial-use-before-verify`: `scenarios: OK` rc=0。CH21 の spec の Scenario 134 件のうち 123 件が `tools/tsukau/` の 3 本に印を持つ（残りは distribution の既存の Scenario で、ほかの Story の試験に印がある）
- 3 本の印（5・48・66）のそれぞれに、次の印までに確かめ（`check`・`chk`・`ok`・`ng`・`ordered`・`no_leak`）が 1 つ以上ある（機械で数えて 0 件のものは無い）
- 階層: 「箱の中で動く」「塞がれている」は、自己試験では偽の `unshare`・`nsenter`・`wsb`・`adb` が決めた答えで、呼び出しの順と引数を見ている。本物の担保は `real-check-*` の 4 つの echo の印だけで、CI は走らせない（`grep -n 'tsukau\|real-check' .github/workflows/*.yml` で出るのは `ci.yml:231-233` の `--self-test` の 3 行だけ）。tasks の Global Constraints に書かれた分担どおりで、ずれとはしない。ずれは R5（範囲の試験は私用の範囲そのものしか渡さない）

## 手 5: tasks の `[x]` と実体

上の表のとおり。テスト名・コマンドは全部実在し、走らせたものは rc=0。`cargo test --test` 型の検証は無い。

## 手 6: 隙間

R1〜R4・R6。範囲の制約: `git diff --name-only $(git merge-base origin/main HEAD) HEAD` のうち許された置き場の外は `.superpowers/sdd/ch21-task-2/task-2-report.md` だけ（ほかの change も同じ置き場に報告を置いているので指摘にしない）。

## 手 7: 該当なし

`python3 scripts/plan_fix.py pending openspec/changes/ch21-trial-use-before-verify` → `[]`（確かめた範囲: 機械が承認した検証コマンドの訂正は 0 件）。

---

## R1. 公開の手順書に出る題から、`~` や `$HOME` で書いた実行のフォルダのパスと私設網の IPv6 が伏せられずに出る
- 成果物: tools/tsukau/public-title.sh / tools/tsukau/verify-batch.sh / openspec/changes/ch21-trial-use-before-verify/specs/verify-environment/spec.md
- 根拠: `.env` を置いた一時の置き場で、題 12 行を `tools/tsukau/public-title.sh` に流した（rc=0）。「結果は ~/.local/state/ashiato2/tsukau/run-1/RESULT.md にある」「置き場 $HOME/.local/state/ashiato2/tsukau」「私設網 fd7a:115c:a1e0::2a に届いた」「リンクローカル fe80::1」は、そのまま出た。パスの形は `public-title.sh` の flag_by_form の `/home/`・`/mnt/`・`/Users/`・`X:\`・`\\` だけを見る。IPv4 の形だけを見て IPv6 を見ない。`tools/check-private.sh --staged` も止めない。段落は `verify-prep.sh` から `manifest.md` に入り、harness2 の `verify_batch.sh:215-241` が `docs/verify` の commit と PR の本文に写す（公開の repo）。tasks の Global Constraints「手順書の段落に…実行のフォルダのパスを書かない」に反し、自己試験の `no_leak` も `.local/state` と `RESULT.md` を見るが、題にそれを含む場面は無い。題を書くのは席（AI）なので、パスを題に書くことはありうる
- kind: irreversible
- 提案: 形の検査に `~/`・`$HOME`・`.local/state`・`RESULT.md` と私設網の IPv6 の範囲（`fd7a:115c:a1e0::/48`。数から組む）を足し、spec の列挙を合わせる。自己試験に、その題が伏せられる場面を足す

## R2. 手で呼ぶ `/tsukau` の席には `adb` が見えるのに、CH21.md と携帯の案内は「席の PATH に adb は無い」と書いたまま
- 成果物: docs/changes/CH21.md / tools/tsukau/env-hook.sh / tools/tsukau/tsukau.json / docs/testing.md
- 根拠: この環境で `command -v adb` → `$ANDROID_HOME/platform-tools/adb`（見つかる）。harness2 の `tsukau.py:448,494` は席と差し込み口に `{**os.environ, …}` をそのまま渡し、`tsukau.json` に `seat_hide` は無い（Task 12 を外したため）。`adb` を外すのは `verify-batch.sh` から呼ぶ道（4.3 で本物の席で確かめた）だけ。それでも `docs/changes/CH21.md:59`（壊してはいけないもの）は「手で呼ぶ席の環境から adb を外すこと（IMP-13）だけは手で呼ぶときにも当てる」と書いたまま。携帯の案内（`env-hook.sh:754`）は、手で呼んだ席にも「この席の PATH に adb は無い」と言う。`docs/testing.md:179` も同じ。spec の冒頭（`specs/verify-environment/spec.md:7`）は、手で呼ぶ道では足さないと書いていて、文書どうしが食い違う。手で呼んだ席が `adb` を名前で呼ぶと、ホストの adb のサーバ（本人の実機）に届きうる（IMP-13 の本人の答えが守ろうとしたもの）
- kind: conflict
- 提案: 本人の 12/11 の判断（`seat_hide` を足さない）に CH21.md の「壊してはいけないもの」と docs/testing.md を合わせ、手で呼んだときは `adb` が見えると書く。案内の文は、確認バッチから呼んだときだけに限る。手で呼ぶ席の IMP-13 の残りを受け入れるかは、本人に聞き直す

## R3. 処置を外した後も、docs/testing.md は無い処置（harness2 の確認バッチ）を指し、手順書の段落は候補を人間がどう扱うかを言わない
- 成果物: docs/testing.md / tools/tsukau/verify-batch.sh
- 根拠: `docs/testing.md:177` に「候補の処置（直す・本人に聞く・違和感の issue）は harness2 の確認バッチが担う」とある。しかし `ls .harness2/scripts/verify_tsukau.py` → No such file。処置の依頼 #338 は `gh issue view` で OPEN・ラベル「寝かせ中」。proposal.md:51 は「処置は人間が手順書で行う」に変えた。段落の実際の形（自己試験の期待。V3 の出力に出た）は「画面: 席が自分で終えた。違和感の候補 2 件（C1 （題は手元の結果に）／C2 並びがおかしい）」だけで、どこを見てどう処置するか（`dist/verify-<tag>/tsukau.json` の `run`・直すなら手順書で「通らなかった」と答える、など）は手順書にも docs にも無い。依頼の要（違和感を直すか人間に回す）は、いまは本人の手に残っている
- kind: daily
- 提案: docs/testing.md §4.6 の処置の行を、12/11 の判断（人間が手で処置する）に書き直す。手で処置する入口（目録の場所と、直す・問いにする・issue にするときの道）を 2〜3 行足す。段落に固定の 1 行（「候補の本文は手元の目録から」）を足すかは本人に任せる

## R4. 11.3 の placed.json は閉じた依頼（#332・#333）を指し、12/11 の追記は生きている依頼の番号を逆に書いている
- 成果物: openspec/changes/ch21-trial-use-before-verify/harness2-request.placed.json / harness2-request-seat-path.placed.json / docs/changes/CH21.md / tasks.md / proposal.md / design.md
- 根拠: `gh issue view -R rai-256/harness2` の結果: #332（処置）CLOSED、#333（命令を隠す）CLOSED、#337「使ってみる席の環境から、差し込み口が名指した命令を隠す」OPEN・寝かせ中、#338「確認バッチで、使ってみる席の違和感の候補を選別し…」OPEN・寝かせ中。placed.json は 332・333 のまま（11.3 の検証は番号と URL の形しか見ないので rc=0）。CH21.md:63・tasks.md:286・proposal.md:51・design.md:214,359 は「確認バッチの処置 #337・席の PATH の口 `seat_hide` #338」と書くが、実際は逆（#337 が隠す口、#338 が処置）。見直すときに、条件と前の実装案を辿る先を取り違える
- kind: technical
- 提案: 5 か所の番号を入れ替え、placed.json に出し直した依頼（#337・#338）を足すか、置き換えを書く

## R5. Sandbox の外へ通す範囲の組み立ては、私用の範囲を含む広い範囲を落とさない
- 成果物: tools/tsukau/env-hook.sh（net_rules）
- 根拠: `{"web":["0.0.0.0/0","160.0.0.0/3","64.0.0.0/2","140.82.112.0/20",…],"api":["192.0.0.0/2"]}` を `TSUKAU_TEST_GITHUB_META` で渡して `env-hook.sh --print-net-rules` を走らせると、rc=0 で `160.0.0.0/3`・`140.82.112.0/20`・`2000::/3`・`192.0.0.0/2` を出した。python の `ipaddress` では、`160.0.0.0/3` が RFC1918 の 172.16/12 の網とリンクローカル（169.254/16）に、`192.0.0.0/2` が RFC1918 の 192.168/16 の網に重なる。net_rules は `is_private`（範囲の両端だけを見る）と私設網との重なりだけで判定し、私用の範囲との重なりを見ない（`env-hook.sh:244-270`）。自己試験の見本（`env-hook.sh:1016`）は私用の範囲そのもの（`v4 172 16 0 0` で組む RFC1918 の 172.16/12 の網）しか渡さない。いまの GitHub の表にこういう範囲は無く、塞いだ後の確かめ（この PC の私設網と手元の網の口に届けば全部塞ぐ。E1・E2 で効くことを確かめた）が裏の網になる。ただし確かめが見るのは、この PC の口だけ
- kind: technical
- 提案: 判定に、私用・CGNAT・リンクローカル・fc00::/7・fe80::/10 との `overlaps` を足す（数から組む）。自己試験の見本に、広い範囲を 1 つ足す

## R6. 作り直した確認バッチの手順書には、前の回の候補が「前の回で試した: <ID>（<tag>）」としか出ず、本人が見るバッチから候補が消える
- 成果物: tools/tsukau/verify-batch.sh（cmd_render）
- 根拠: `verify-batch.sh:380` は、前の回で試したものについて ID と tag だけを書き、件数も題も書かない。自己試験の期待（`verify-batch.sh:1265`。rc=0 なので実際の出力と同じ）は「画面: 回さなかった（この回に新しく入った画面のものが無い）。前の回で試した: ST12（t1）」。harness2 の `verify_batch.sh:58` は作り直すたびに tag を新しくする（`date +%Y%m%d-%H%M`）。`:313` は前の PR を `gh pr close` で閉じる。Story が gate を通るたびに作り直すので（`verify_batch.sh:13`）、本人が開くいちばん新しい手順書に、前の回の候補の件数も題も無い。処置は 12/11 に人間の手に戻ったので（R3）、候補は閉じた PR か手元の目録（`earlier` の `run`）を辿らなければ見えない。手元の結果は残るので、戻せないわけではない
- kind: daily
- 提案: 前の回で試したものについて、その回の止まり方・件数・伏せた題を目録の `earlier` から引いて、段落に写す（呼び直さずに写すだけ）。または、確かめ直しや処置を人間が手でするまでは、作り直しても前の回の段落を持ち越す

## code-verify の結論
- 結論: 申告と実測が不一致（6 件。R1〜R6。tasks の `[x]` 17 件の検証コマンドは、走らせたものが全部 rc=0。ずれは 4 つ: 公開に出す題の形（R1）、12/11 に Task 12 を外したときの文書と番号の追随（R2〜R4）、外へ通す範囲の判定（R5）、作り直した回の手順書に前の回の候補が出ないこと（R6））
- 確かめた範囲: 自己試験 3 本・check_scenarios・tsukau.py check・plan_fix pending・tasks の軽い検証 15 本を実行した。本物の `claude -p` で 4.3 を、本物のエミュレータで 10.1 を複製で走らせた。複製でガードと定数を 30 通り壊した。時間の上限を harness2 の既定から再計算した。public-title の本体と net_rules に手で組んだ入力を流した。手で呼ぶ席の env、harness2 の依頼の状態（gh）、範囲の制約の差分も見た
- 見ていない範囲: 本物の Sandbox（8.1）と Windows 側の組み立て（1.1）は今回走らせていない（証跡と、そのあとの差分が無いことだけ見た）。確認バッチの準備（`tools/verify-prep.sh`）を本物の席で通した回、PC を変えた Story と一緒の回の Sandbox の窓（人間の確認待ち）も見ていない。locale の無い環境（`env -i`）では自己試験が 2 本落ちる。`LANG=C.UTF-8` を足すと、verify-batch も public-title も rc=0 になる。public-title の側は、試験が期待値を bash の `${long:0:80}`（C の locale ではバイトで切る）で作るためで、試験の側の都合。verify-batch の「3 つの回さなかった」（実際の出力が空）は、本番も C の locale で同じになるかを見ていない
