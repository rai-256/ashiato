<!-- 処置の判定: re-review -->
# CH21 code-verify（2026-12-11 第 2 回。HEAD dcf245ddf）

前回（HEAD 8643f113e）の後の差分は `review/code.md` だけ（`git diff 8643f113e HEAD --stat` → 1 file）。コードは前回と同じ。
この回は前回の記録を写さず、下のものを**この回に走らせ直した**。本物の席・本物のエミュレータ・本物の Sandbox は、この回は走らせていない（「見ていない範囲」）。
前回の R1〜R6 は全部再現した。R1〜R6 の節は commit 済みの文面のまま残し（`review_triage.py` は commit した R の `成果物`・`根拠` の書き換えを FAIL にする）、この回の再現の記録は下の「前回の指摘の再現」に置く。新しく 1 件（R7）。

## 申告と実測

申告: tasks.md の `[x]` 17/17（1.1・1.2・2.1・3.1・4.1・4.2・4.3・5.1・6.1・7.1・8.1・9.1・10.1・11.1・11.2・11.3・13.1。Task 12 は 2026-12-11 本人の判断で外した）。

| 項目 | 検証コマンド（tasks.md） | この回の実測 | 一致 |
|---|---|---|---|
| 1.1 | `build-pc.sh "$TMPDIR/pc"` ほか | 未実行（Windows 側の組み立て。前回の記録: 8.1 の PASS の後に `tools/release/`・`build-pc.sh` の差分なし） | 未実行 |
| 1.2 | premises.md の grep | rc=0 | 一致 |
| 2.1 | `public-title.sh --self-test` / 印 ≥5 | rc=0 / 印 5 | 一致 |
| 3.1・4.1・4.2・5.1 | `verify-batch.sh --self-test` / 印 ≥8・41・44・48 / `bash -n tools/verify-prep.sh` | rc=0 / 印 48 / rc=0 | 一致（ただし 5.1 の Scenario の 1 つは R7） |
| 4.3 | `verify-batch.sh real-check-seat-path` / premises.md の grep | 本物の `claude -p` は未実行 / grep rc=0 | grep は一致・本体は未実行 |
| 6.1・7.1・9.1 | `env-hook.sh --self-test` / `tsukau.py check` / 印 ≥12・29・59 | rc=0 / rc=0（`targets: web, pc, android`）/ 印 66 | 一致 |
| 8.1 | `env-hook.sh real-check-pc` | 未実行（本物の Sandbox） | 未実行 |
| 10.1 | `env-hook.sh real-check-android` / premises.md の 7 行 | 本物のエミュレータは未実行 / 7 行の grep rc=0 | grep は一致・本体は未実行 |
| 11.1・11.2 | ci.yml と testing.md の grep | rc=0・rc=0 | 一致 |
| 11.3 | placed.json の形 | rc=0。指している #332・#333 は CLOSED（R4） | 形は一致・中身はずれ |
| 13.1 | `check_scenarios.py` ほか 5 本 | `scenarios: OK` rc=0（`tools/tsukau/` を指す「spec に無い Scenario」の警告は 0 件）/ 自己試験 3 本 rc=0 / `tsukau.py check` rc=0 | 一致 |

## 手 1: 固定値を独立に再計算する

- 打ち切りの秒数: harness2 の `.harness2/scripts/tsukau.py:250`（`ready_timeout_s` 既定 900・`down_timeout_s` 既定 300）から python で足し直した。900+600+300+60=1860、1860+360=2220、2400+3×2220+300=9360。`verify-batch.sh --print-limits` の `term_s=1860`・`kill_s=360`・`build_s=2400`・`total_s=9360`、`tools/verify-prep.sh:154` の既定 9360 と**一致**
- `public-title.sh` の本体（自己試験でなく）に、偽の `.env`（12 字の値）と題 7 行を流した（rc=0）。`/home/x/y` と 12 字の値は伏せた。`~/.local/state/…/RESULT.md`・`$HOME/.local/state/…`・私設網の IPv6（数から組んだ）・リンクローカルの IPv6 は、そのまま出た（R1）
- `--print-net-rules` に、実行時に組んだ広い範囲（/3 と /2）を渡すと通した（R5）

## 手 2・手 4: ガードと本人の決定をわざと壊す

`git worktree add --detach /tmp/cv21b/wt HEAD` で複製を作った。壊す前に 3 本とも rc=0 を確かめた。1 つずつ壊し、`git diff --stat` が 1 file になったことを見てから走らせ、`git checkout` で戻して `git status --porcelain` が空なのを毎回確かめた（台本は一時の置き場に置き、終わりに複製ごと消した）。

| 壊したもの（本人の決定・ガード） | 走らせた自己試験 | rc | 落ちた試験の要点 |
|---|---|---|---|
| M1 `SEAT_MINUTES` 10→9（Q10） | verify-batch | 1 | 「引数 --target・--minutes・--tokens・--label」 |
| M2 `SEAT_TOKENS` 200000→190000（Q10） | verify-batch | 1 | 同上 |
| M3 `RECHECK_MINUTES` 5→4（D27） | verify-batch | 1 | 「5 分と 10 万」 |
| M4 `RECHECK_TOKENS` 100000→90000（D27） | verify-batch | 1 | 同上 |
| M5 `tsukau.json` の `ready_timeout_s` 900→600（Q10 の立てる上限 15 分） | env-hook | 1 | 「…ready_timeout_s は 900…」 |
| M6 試した記録の突き合わせから PR の head を外す（Q11） | verify-batch | 1 | 「席の台本が 1 回で --scope に ST12」 |
| M7 止まり方の文言 `crashed` を変える（Q12） | verify-batch | 1 | 「crashed の文言と残り」 |
| M8 `verify-prep.sh` の「呼べなかった」の受けを `exit 1` に（準備を止めない） | verify-batch | 1 | 「rc=0」「呼べなかった段落が足される」 |
| **M9 `verify-prep.sh` の `timeout -k 60 …` を外す（準備を止めない）** | verify-batch | **0（1056 秒）** | **落ちない**（R7） |
| M10 `seat_path` が PATH をそのまま返す（IMP-13） | verify-batch | 1 | 「3 回呼ばれた」「どの回も PATH は…」 |
| M11 `net_rules` の私設網との重なりの判定を外す（Q8） | env-hook | **0** | 落ちない。見本と同じく数から組んだ私設網の IPv4 の /10 と IPv6 の /48 を python の `ipaddress` に渡すと、どちらも `is_global` が False で、重なりの判定より先に落ちる。重なりの判定は見本では効いていない（R5 の補い。下の「前回の指摘の再現」） |
| M12 `net_rules` の `is_global`・`is_private` を外す（Q8） | env-hook | 1 | 「見本のうち表の web と api の外の宛先だけが…」 |
| M13 伏せた題の文言「（題は手元の結果に）」を変える（Q4） | public-title / verify-batch | 0 / 1 | public-title の試験は変数を写して比べるので落ちない。verify-batch の「題は伏せたものと整えたもの」が落ちる（CI は両方走らせるので指摘にしない） |
| M14 `MAX_CHARS` 80→200（D12） | public-title | 1 | 「整形の出力が違う」 |
| G1 箱に loopback のほかの網があっても通す（Q-G2） | env-hook | 1 | 「箱の中の網の一覧に eth0 があれば、ready に UNAVAILABLE= があり…」 |
| G2 `svc wifi disable` を飛ばす（Q-G2） | env-hook | 1 | 「切る前の確かめ・svc wifi disable・…の順に呼ばれ…」 |
| G3 切った後に届いても続ける（Q-G2） | env-hook | 1 | 同上 |
| G4 `install` で `-s <serial>` を落とす | env-hook | 1 | 「偽の adb の devices 以外の呼び出しはどれも -s emulator-5600 から始まり…」 |
| G5 `wsb stop` の `--id` を落とす（D3） | env-hook | 1 | 「…exec --id sb-1 が stop --id sb-1 より先に呼ばれ…」 |
| G6 Sandbox で全部塞いでも届けば断る、を外す（Q8） | env-hook | 1 | 「ready に UNAVAILABLE= があり、サーバのインストールも connect も呼ばれない」 |
| G7 `phone.sh` が、箱が無ければホストの adb へ落ちる（IMP-13） | env-hook | 1 | 「…2 通りとも rc≠0 で、偽の adb は呼ばれない」 |

本人の決定のうち、この repo に値があるもの（Q10 の 10 分・20 万・立てる上限 900、D27 の 5 分・10 万、Q11 の組、Q12 の文言、Q8 の外は GitHub だけ、Q4 の伏せ方、IMP-13 の PATH、Q-G2 の箱と網を切ること、serial と Sandbox の id）は、M9・M11 を除き書き換えると落ちる。G1〜G7 は別の複製（同じ HEAD）で回し、同じく 1 つずつ戻して `git status --porcelain` が空なのを確かめた。
Q3（3 件・1 回）と Q13（処置まで実地で通す）は harness2 の処置の側の値で、2026-12-11 に Task 12 ごと外された。`grep -rn '3 件\|MAX_FIX\|1 回まで' tools/tsukau/` は 0 件で、この repo に固定する試験は無い。Q5（手で呼ぶときは結果を残すだけ）と Q9（窓を開く）は、この回は壊していない。

## 手 3: Scenario と test

- `python3 scripts/check_scenarios.py . ch21-trial-use-before-verify` → `scenarios: OK` rc=0。出力の警告のうち `tools/tsukau/` を指すものは `grep -c` で 0 件
- 印の数: public-title 5・verify-batch 48・env-hook 66（tasks の下限 5・48・59 を満たす）
- 階層のずれ: Scenario「席の呼び出しが終わらなくても、上限で打ち切って準備を続ける」（`verify-batch.sh` の `test_prep`）は、打ち切りを観測していない（R7）
- 「箱の中で動く」「塞がれている」は自己試験では偽の命令の呼び出しの順と引数で、本物の担保は `real-check-*` の echo の印だけ（CI は `ci.yml` の `--self-test` の 3 行だけを走らせる）。tasks の Global Constraints の分担どおりで、ずれとはしない

## 手 5: tasks の `[x]` と実体

上の表のとおり。挙がったコマンドと台本は全部実在し、この回に走らせたものは全部 rc=0。`cargo test --test` 型の検証は無い。範囲の制約: `git diff --name-only $(git merge-base origin/main HEAD) HEAD` のうち許された置き場の外は `.superpowers/sdd/ch21-task-2/task-2-report.md` だけ（ほかの change も同じ置き場に報告を置くので指摘にしない）。

## 手 6: 隙間

R1〜R4・R6 を走らせ直して再現した（下の「前回の指摘の再現」）。前回「見ていない」とした C の locale: `env -i HOME=… PATH=/usr/bin:/bin tools/tsukau/verify-batch.sh --self-test` は rc=1（「3 つの回さなかった」だけ NG）。複製で `VB_OUT` を出させると、本番の段落は C の locale でも 3 つの「回さなかった（この回に…）」を正しく出していた。落ちるのは試験の側の取り出し（`grep -o` を `$(…)` の中で走らせるところ）で、本番の段落の欠けではない。指摘にしない。

## 手 7: 該当なし

`python3 scripts/plan_fix.py pending openspec/changes/ch21-trial-use-before-verify` → `[]`（確かめた範囲: 機械が承認した検証コマンドの訂正は 0 件）。

## 前回の指摘の再現（R1〜R6 の節は commit 済みの文面のまま。この回に走らせたもの）

| R | この回に走らせたもの | 結果 |
|---|---|---|
| R1 | 偽の `.env`（12 字の値）の一時の置き場で `tools/tsukau/public-title.sh --env <偽の .env>` に 7 行を流した | rc=0。`~/.local/state/…/RESULT.md`・`$HOME/.local/state/…`・数から組んだ私設網の IPv6・`fe80::1` の 4 行はそのまま出た。`/home/x/y` と 12 字の値の 2 行は伏せた。**再現** |
| R2 | `command -v adb`・`grep -c seat_hide tools/tsukau/tsukau.json`・`grep -n os.environ .harness2/scripts/tsukau.py`・CH21.md:59・`env-hook.sh:754`・testing.md:179・spec.md:7 を読んだ | `$ANDROID_HOME/platform-tools/adb` が見つかる・0 件・448 と 494 行で env をそのまま渡す・文書は「無い」のまま。**再現**（前回の根拠の `env-hook.sh:754` は今も同じ行） |
| R3 | `ls .harness2/scripts/verify_tsukau.py`・testing.md:177・`gh issue view 338` | No such file・「harness2 の確認バッチが担う」のまま・OPEN（寝かせ中）。**再現** |
| R4 | `gh issue view 332/333/337/338 -R rai-256/harness2`・placed.json・5 か所の grep | 332・333 CLOSED、337（隠す口）・338（処置）OPEN・寝かせ中。placed.json は 333・332 のまま。5 か所は「処置 #337・`seat_hide` #338」のまま。**再現** |
| R5 | 数から組んだ /3・/2 と GitHub の /20・`2000::/3` を `TSUKAU_TEST_GITHUB_META` で渡して `--print-net-rules` | rc=0 で 4 つとも出した。/3 は RFC1918 の /12 とリンクローカルの /16 に、/2 は RFC1918 の /16 に重なる。**再現**。補い: 複製で私設網との重なりの判定を消しても `env-hook.sh --self-test` は rc=0（M11） |
| R6 | `verify-batch.sh:380` と自己試験の期待（1264-1265）、harness2 の `verify_batch.sh:58,313` を読んだ | ID と tag だけを書く・tag は作り直すたびに新しく、前の PR を閉じる。**再現** |

---

## R1. 公開の手順書に出る題から、`~` や `$HOME` で書いた実行のフォルダのパスと私設網の IPv6 が伏せられずに出る
- 成果物: tools/tsukau/public-title.sh / tools/tsukau/verify-batch.sh / openspec/changes/ch21-trial-use-before-verify/specs/verify-environment/spec.md
- 根拠: `.env` を置いた一時の置き場で、題 12 行を `tools/tsukau/public-title.sh` に流した（rc=0）。「結果は ~/.local/state/ashiato2/tsukau/run-1/RESULT.md にある」「置き場 $HOME/.local/state/ashiato2/tsukau」「私設網 fd7a:115c:a1e0::2a に届いた」「リンクローカル fe80::1」は、そのまま出た。パスの形は `public-title.sh` の flag_by_form の `/home/`・`/mnt/`・`/Users/`・`X:\`・`\\` だけを見る。IPv4 の形だけを見て IPv6 を見ない。`tools/check-private.sh --staged` も止めない。段落は `verify-prep.sh` から `manifest.md` に入り、harness2 の `verify_batch.sh:215-241` が `docs/verify` の commit と PR の本文に写す（公開の repo）。tasks の Global Constraints「手順書の段落に…実行のフォルダのパスを書かない」に反し、自己試験の `no_leak` も `.local/state` と `RESULT.md` を見るが、題にそれを含む場面は無い。題を書くのは席（AI）なので、パスを題に書くことはありうる
- kind: technical
- 提案: 形の検査に `~/`・`$HOME`・`.local/state`・`RESULT.md` と私設網の IPv6 の範囲（`fd7a:115c:a1e0::/48`。数から組む）を足し、spec の列挙を合わせる。自己試験に、その題が伏せられる場面を足す

- 処置: fixed D12 —— `public-title.sh` は `~/`・`$HOME`・`.local/state`・`RESULT.md` と IPv6 の形を伏せ、自己試験で確認する。公開題の Requirement も同じ形に合わせた。
- 判定: ADDRESSED（re-review 1 @9bb937edd9854645123dd19bffae0ba5f5c73b61）
- 判定: ADDRESSED（re-review 2 @98355ef85f6b221904e8ad21094a17d57b8eb43b）
- 判定: NOT ADDRESSED（re-review 3 @948c903fff6bb339db51c364fbb298f3d2faa830）: tools/tsukau/public-title.sh:63-65 の IPv6 の形は `::` を必須にしたので、省略の無い私設網の IPv6（fd7a:115c:a1e0:ab12:4843:cd96:6258:1234）が伏せられずに出る（実行で確認、rc=0）。パスの形は伏せる
- 判定: ADDRESSED（re-review 4 @9413e8cf35bcca73f5b94c2d9d165c924028fd24）
- 判定: ADDRESSED（re-review 5 @a6476032c5948381d7cc36f64053789a0ff0af2b）
- 判定: ADDRESSED（re-review 6 @a7423960e62e35020a9eb72ce51bd6a9626a2b06）
- 判定: ADDRESSED（re-review 7 @8c307df63e2715862600a795c3f0f3c880a54c9c）
- 判定: ADDRESSED（re-review 8 @f994f800c142c5bc48a20bef403cf413ed48dbad）
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）

## R2. 手で呼ぶ `/tsukau` の席には `adb` が見えるのに、CH21.md と携帯の案内は「席の PATH に adb は無い」と書いたまま
- 成果物: docs/changes/CH21.md / tools/tsukau/env-hook.sh / tools/tsukau/tsukau.json / docs/testing.md
- 根拠: この環境で `command -v adb` → `$ANDROID_HOME/platform-tools/adb`（見つかる）。harness2 の `tsukau.py:448,494` は席と差し込み口に `{**os.environ, …}` をそのまま渡し、`tsukau.json` に `seat_hide` は無い（Task 12 を外したため）。`adb` を外すのは `verify-batch.sh` から呼ぶ道（4.3 で本物の席で確かめた）だけ。それでも `docs/changes/CH21.md:59`（壊してはいけないもの）は「手で呼ぶ席の環境から adb を外すこと（IMP-13）だけは手で呼ぶときにも当てる」と書いたまま。携帯の案内（`env-hook.sh:754`）は、手で呼んだ席にも「この席の PATH に adb は無い」と言う。`docs/testing.md:179` も同じ。spec の冒頭（`specs/verify-environment/spec.md:7`）は、手で呼ぶ道では足さないと書いていて、文書どうしが食い違う。手で呼んだ席が `adb` を名前で呼ぶと、ホストの adb のサーバ（本人の実機）に届きうる（IMP-13 の本人の答えが守ろうとしたもの）
- kind: technical
- 提案: 本人の 12/11 の判断（`seat_hide` を足さない）に CH21.md の「壊してはいけないもの」と docs/testing.md を合わせ、手で呼んだときは `adb` が見えると書く。案内の文は、確認バッチから呼んだときだけに限る。手で呼ぶ席の IMP-13 の残りを受け入れるかは、本人に聞き直す

- 処置: fixed D32 —— 手で呼ぶ席では CH21 が `adb` を隠さず端末を触らないことを、CH21.md・testing.md・携帯の案内に明記した。確認バッチから呼ぶ席だけが `phone.sh` を使う。
- 判定: ADDRESSED（re-review 1 @9bb937edd9854645123dd19bffae0ba5f5c73b61）
- 判定: ADDRESSED（re-review 2 @98355ef85f6b221904e8ad21094a17d57b8eb43b）
- 判定: ADDRESSED（re-review 3 @948c903fff6bb339db51c364fbb298f3d2faa830）
- 判定: ADDRESSED（re-review 7 @8c307df63e2715862600a795c3f0f3c880a54c9c）
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 11 @b3308a392f62560f17fee1fe5491321a5902856e）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R3. 処置を外した後も、docs/testing.md は無い処置（harness2 の確認バッチ）を指し、手順書の段落は候補を人間がどう扱うかを言わない
- 成果物: docs/testing.md / tools/tsukau/verify-batch.sh
- 根拠: `docs/testing.md:177` に「候補の処置（直す・本人に聞く・違和感の issue）は harness2 の確認バッチが担う」とある。しかし `ls .harness2/scripts/verify_tsukau.py` → No such file。処置の依頼 #338 は `gh issue view` で OPEN・ラベル「寝かせ中」。proposal.md:51 は「処置は人間が手順書で行う」に変えた。段落の実際の形（自己試験の期待。V3 の出力に出た）は「画面: 席が自分で終えた。違和感の候補 2 件（C1 （題は手元の結果に）／C2 並びがおかしい）」だけで、どこを見てどう処置するか（`dist/verify-<tag>/tsukau.json` の `run`・直すなら手順書で「通らなかった」と答える、など）は手順書にも docs にも無い。依頼の要（違和感を直すか人間に回す）は、いまは本人の手に残っている
- kind: technical
- 提案: docs/testing.md §4.6 の処置の行を、12/11 の判断（人間が手で処置する）に書き直す。手で処置する入口（目録の場所と、直す・問いにする・issue にするときの道）を 2〜3 行足す。段落に固定の 1 行（「候補の本文は手元の目録から」）を足すかは本人に任せる

- 処置: fixed D11 —— docs/testing.md は人間が手元の目録で候補を確認して直す・本人に聞く・違和感の issue にする手順へ直し、候補がある手順書の段落にも同じ案内を足した。自己試験で段落を確認した。
- 判定: ADDRESSED（re-review 1 @9bb937edd9854645123dd19bffae0ba5f5c73b61）
- 判定: ADDRESSED（re-review 2 @98355ef85f6b221904e8ad21094a17d57b8eb43b）
- 判定: ADDRESSED（re-review 3 @948c903fff6bb339db51c364fbb298f3d2faa830）
- 判定: ADDRESSED（re-review 5 @a6476032c5948381d7cc36f64053789a0ff0af2b）
- 判定: ADDRESSED（re-review 6 @a7423960e62e35020a9eb72ce51bd6a9626a2b06）
- 判定: ADDRESSED（re-review 7 @8c307df63e2715862600a795c3f0f3c880a54c9c）
- 判定: ADDRESSED（re-review 8 @f994f800c142c5bc48a20bef403cf413ed48dbad）
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）

## R4. 11.3 の placed.json は閉じた依頼（#332・#333）を指し、12/11 の追記は生きている依頼の番号を逆に書いている
- 成果物: openspec/changes/ch21-trial-use-before-verify/harness2-request.placed.json / harness2-request-seat-path.placed.json / docs/changes/CH21.md / tasks.md / proposal.md / design.md
- 根拠: `gh issue view -R rai-256/harness2` の結果: #332（処置）CLOSED、#333（命令を隠す）CLOSED、#337「使ってみる席の環境から、差し込み口が名指した命令を隠す」OPEN・寝かせ中、#338「確認バッチで、使ってみる席の違和感の候補を選別し…」OPEN・寝かせ中。placed.json は 332・333 のまま（11.3 の検証は番号と URL の形しか見ないので rc=0）。CH21.md:63・tasks.md:286・proposal.md:51・design.md:214,359 は「確認バッチの処置 #337・席の PATH の口 `seat_hide` #338」と書くが、実際は逆（#337 が隠す口、#338 が処置）。見直すときに、条件と前の実装案を辿る先を取り違える
- kind: technical
- 提案: 5 か所の番号を入れ替え、placed.json に出し直した依頼（#337・#338）を足すか、置き換えを書く

- 処置: fixed 11.3 —— placed.json を処置 #338 と `seat_hide` #337 に更新し、tasks.md・proposal.md・design.md・CH21.md の 12/11 追記も同じ対応に直した。
- 判定: ADDRESSED（re-review 1 @9bb937edd9854645123dd19bffae0ba5f5c73b61）
- 判定: ADDRESSED（re-review 3 @948c903fff6bb339db51c364fbb298f3d2faa830）
- 判定: ADDRESSED（re-review 6 @a7423960e62e35020a9eb72ce51bd6a9626a2b06）
- 判定: ADDRESSED（re-review 7 @8c307df63e2715862600a795c3f0f3c880a54c9c）
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 18 @37f5b6580581e61353ae32117f614c7ad3a79ed2）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 21 @cf156ec6f8eb4522b24bbcc626a82dd02de1a8b4）

## R5. Sandbox の外へ通す範囲の組み立ては、私用の範囲を含む広い範囲を落とさない
- 成果物: tools/tsukau/env-hook.sh（net_rules）
- 根拠: `{"web":["0.0.0.0/0","160.0.0.0/3","64.0.0.0/2","140.82.112.0/20",…],"api":["192.0.0.0/2"]}` を `TSUKAU_TEST_GITHUB_META` で渡して `env-hook.sh --print-net-rules` を走らせると、rc=0 で `160.0.0.0/3`・`140.82.112.0/20`・`2000::/3`・`192.0.0.0/2` を出した。python の `ipaddress` では、`160.0.0.0/3` が RFC1918 の 172.16/12 の網とリンクローカル（169.254/16）に、`192.0.0.0/2` が RFC1918 の 192.168/16 の網に重なる。net_rules は `is_private`（範囲の両端だけを見る）と私設網との重なりだけで判定し、私用の範囲との重なりを見ない（`env-hook.sh:244-270`）。自己試験の見本（`env-hook.sh:1016`）は私用の範囲そのもの（`v4 172 16 0 0` で組む RFC1918 の 172.16/12 の網）しか渡さない。いまの GitHub の表にこういう範囲は無く、塞いだ後の確かめ（この PC の私設網と手元の網の口に届けば全部塞ぐ。E1・E2 で効くことを確かめた）が裏の網になる。ただし確かめが見るのは、この PC の口だけ
- kind: technical
- 提案: 判定に、私用・CGNAT・リンクローカル・fc00::/7・fe80::/10 との `overlaps` を足す（数から組む）。自己試験の見本に、広い範囲を 1 つ足す

- 処置: fixed D29 —— net_rules は私用・CGNAT・リンクローカル・私設網との重なりを CIDR 全体で除外し、広い IPv4 / IPv6 の CIDR を自己試験の偽の表に加えた。
- 判定: ADDRESSED（re-review 1 @9bb937edd9854645123dd19bffae0ba5f5c73b61）
- 判定: ADDRESSED（re-review 2 @98355ef85f6b221904e8ad21094a17d57b8eb43b）
- 判定: ADDRESSED（re-review 3 @948c903fff6bb339db51c364fbb298f3d2faa830）
- 判定: ADDRESSED（re-review 7 @8c307df63e2715862600a795c3f0f3c880a54c9c）
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 11 @b3308a392f62560f17fee1fe5491321a5902856e）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R6. 作り直した確認バッチの手順書には、前の回の候補が「前の回で試した: <ID>（<tag>）」としか出ず、本人が見るバッチから候補が消える
- 成果物: tools/tsukau/verify-batch.sh（cmd_render）
- 根拠: `verify-batch.sh:380` は、前の回で試したものについて ID と tag だけを書き、件数も題も書かない。自己試験の期待（`verify-batch.sh:1265`。rc=0 なので実際の出力と同じ）は「画面: 回さなかった（この回に新しく入った画面のものが無い）。前の回で試した: ST12（t1）」。harness2 の `verify_batch.sh:58` は作り直すたびに tag を新しくする（`date +%Y%m%d-%H%M`）。`:313` は前の PR を `gh pr close` で閉じる。Story が gate を通るたびに作り直すので（`verify_batch.sh:13`）、本人が開くいちばん新しい手順書に、前の回の候補の件数も題も無い。処置は 12/11 に人間の手に戻ったので（R3）、候補は閉じた PR か手元の目録（`earlier` の `run`）を辿らなければ見えない。手元の結果は残るので、戻せないわけではない
- kind: daily
- 提案: 前の回で試したものについて、その回の止まり方・件数・伏せた題を目録の `earlier` から引いて、段落に写す（呼び直さずに写すだけ）。または、確かめ直しや処置を人間が手でするまでは、作り直しても前の回の段落を持ち越す
- 処置: fixed D37 仮（`earlier` の実行結果から候補の件数と ID を読み、自由文は常に「（題は手元の結果に）」として段落に残す）
- 判定: ADDRESSED（re-review 1 @9bb937edd9854645123dd19bffae0ba5f5c73b61）
- 判定: ADDRESSED（re-review 2 @98355ef85f6b221904e8ad21094a17d57b8eb43b）
- 判定: ADDRESSED（re-review 3 @948c903fff6bb339db51c364fbb298f3d2faa830）
- 判定: ADDRESSED（re-review 5 @a6476032c5948381d7cc36f64053789a0ff0af2b）
- 判定: ADDRESSED（re-review 6 @a7423960e62e35020a9eb72ce51bd6a9626a2b06）
- 判定: ADDRESSED（re-review 7 @8c307df63e2715862600a795c3f0f3c880a54c9c）
- 判定: ADDRESSED（re-review 8 @f994f800c142c5bc48a20bef403cf413ed48dbad）
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）


## R7. 「席が終わらなくても上限で打ち切る」の試験は、準備の `timeout` を外しても通る
- 成果物: tools/verify-prep.sh / tools/tsukau/verify-batch.sh
- 根拠: 複製で `tools/verify-prep.sh:154` の `timeout -k 60 "${TSUKAU_TEST_PREP_LIMIT_S:-9360}" tools/tsukau/verify-batch.sh` を `env TSUKAU_X="…" tools/tsukau/verify-batch.sh`（打ち切りなし）に替え、`verify-batch.sh --self-test` を走らせた → **rc=0・1056 秒**（壊す前は約 60 秒。M9）。Scenario「席の呼び出しが終わらなくても、上限で打ち切って準備を続ける」の試験（`verify-batch.sh:1356-1359`）は、偽の台本を `exec sleep 1000`、上限を 2 秒にして、rc=0 と「呼べなかった」の段落だけを見る。打ち切りが無くても、1000 秒後に偽の台本が何も出さずに終わって同じ段落になるので、打ち切ったことを観測していない。CI の `rust` の job（`.github/workflows/ci.yml:136`）には `timeout-minutes` が無い（GitHub の既定は 360 分）ので、17 分ほど延びるだけで緑のまま。いまの `verify-prep.sh:154` には `timeout` があり、振る舞いの欠陥ではない。打ち切りが外れても試験が気づかない、という試験の欠陥
- kind: technical
- 提案: 偽の台本を終わらない形（`exec sleep infinity` など）にするか、`run_part` の経過秒を測って上限＋猶予（2+60 秒）より短いことを確かめる
- 処置: fixed 5.1 —— 無限待ちする偽台本が timeout の TERM を受けた印を検査する
- 判定: ADDRESSED（re-review 1 @9bb937edd9854645123dd19bffae0ba5f5c73b61）
- 判定: ADDRESSED（re-review 2 @98355ef85f6b221904e8ad21094a17d57b8eb43b）
- 判定: ADDRESSED（re-review 3 @948c903fff6bb339db51c364fbb298f3d2faa830）
- 判定: ADDRESSED（re-review 5 @a6476032c5948381d7cc36f64053789a0ff0af2b）
- 判定: ADDRESSED（re-review 6 @a7423960e62e35020a9eb72ce51bd6a9626a2b06）
- 判定: ADDRESSED（re-review 7 @8c307df63e2715862600a795c3f0f3c880a54c9c）
- 判定: ADDRESSED（re-review 8 @f994f800c142c5bc48a20bef403cf413ed48dbad）
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）

## code-verify の結論
- 結論: 申告と実測が不一致（7 件。R1〜R7。tasks の `[x]` 17 件のうち、この回に走らせた検証コマンドは全部 rc=0。ずれは、公開に出す題の形（R1）、12/11 に Task 12 を外したときの文書と番号の追随（R2〜R4）、外へ通す範囲の判定と試験（R5）、作り直した回に前の回の候補が出ないこと（R6）、準備の打ち切りを観測しない試験（R7）。R1〜R6 は前回の指摘で、コードは変わっておらず、この回に全部再現した）
- 確かめた範囲: 自己試験 3 本・check_scenarios・tsukau.py check・plan_fix pending・tasks の軽い検証 10 本を走らせた。打ち切りの秒数を harness2 の既定から再計算した。複製で本人の決定とガードを 21 通り（M1〜M14・G1〜G7。M13 は 2 本で）壊した。public-title の本体と net_rules に手で組んだ入力を流した。gh で harness2 の依頼 4 件の状態を見た。手で呼ぶ席の env、範囲の制約の差分、C の locale での本番の段落も見た
- 見ていない範囲: この回は本物の `claude -p`（4.3）・本物のエミュレータ（10.1）・本物の Sandbox（8.1）・Windows 側の組み立て（1.1）を走らせていない（コードは前回の検証から変わっていない。前回 8643f113e の記録では、4.3・10.1 は本物で rc=0、8.1・1.1 は証跡と以後の差分なしを見ただけ）。確認バッチの準備（`tools/verify-prep.sh`）を本物の席で通した回、PC を変えた Story と一緒の回の Sandbox の窓（人間の確認待ち）も見ていない。Q5（手で呼ぶときは結果を残すだけ）・Q9（窓を開く）の決定と、前回壊した残りのガード（E8 切る前に届かなくても続ける・E9 メモリ・H2b `ANDROID_SERIAL` を受ける・H3 最初の引数を shell 扱い・P1〜P3 の形の検査）は、この回は壊していない

## security review（5ebfc81..014a370）

見た経路:
- 席の候補の題（`result.json` の `candidates[].title`。AI が書く）→ `verify-batch.sh:551-556` の `public_titles`（`public-title.sh`。落ちるか行数が違えば全部「（題は手元の結果に）」）→ `cmd_render` の段落 → `verify-prep.sh:154-160` で `manifest.md` → harness2 `verify_batch.sh:241` で公開の PR 本文。段落に出る自由文はこの題だけで、範囲の題（`scope`）・`run` のパス・止まり方の理由は `dist/verify-<tag>/tsukau.json`（`.gitignore:37` の `dist/`）にだけ書く（4）
- `public-title.sh` が突き合わせる `.env` は cwd（確認バッチの木）の `.env` = `verify-prep.sh:26-30` が main から写した本人の合言葉（3）
- 画面・携帯の相手の専用の環境: `env-hook.sh:75-101` で `.env` を umask 077・乱数で作り、`BIND=127.0.0.1`・DB は `127.0.0.1:$db` の override、`stack.sh:146` の vite も `--host 127.0.0.1`。呼び出し元の合言葉は `env-hook.sh:133-135` で unset してから木の `.env` だけを読む（3）
- 携帯の相手: エミュレータは `unshare --user --net` の箱（loopback だけ）、橋は `bridge.sock`（mode=600）と箱の中の `127.0.0.1` の socat、`phone.sh` は箱に入れなければ adb を呼ばない（`phone.sh:36`）。APK の資格情報は `-P` で渡すその回の乱数（3）
- PC の相手の一時の口: WSL 側は私設網の宛先に、Windows 側は手元の網のアドレスとリンクローカルに、最大 300 秒待ち受け、受けたら何も読まずに閉じる（`env-hook.sh:301-313`・`pc/listen.ps1:27-31`）。届いた者が得るのは「つながった」ことだけ（3）
- 本人の Windows（ホスト）が、Sandbox から書ける共有のフォルダの `pc/listen.ps1` を実行する（`env-hook.sh:343`）。呼ぶのは `up_pc` の中の 1 回だけ（`:450`。`:1624` は自己試験）で、Sandbox を起こした直後・何も入れていない時点。席が `pc.sh exec` で中を触れるようになった後は、ホストは共有のフォルダから何も実行しない（片付けは `collect-logs.ps1` を Sandbox の中で走らせ、`cp -a` で写すだけ）（3）
- Sandbox の合言葉: 共有のフォルダの `in/pw.txt` → `install-server.ps1` が読んで消す → 標準入力のファイルで `ashiato-setup.exe` に渡し `finally` で消す。値はその回の乱数で、窓の中の loopback のサーバのもの（3）
- 席の PATH: `verify-batch.sh:582-588` で Android の道具の置き場を外し、外した後も名前で見つかればその回は席を呼ばない（自己試験で 4。手で呼ぶ道は R2 のとおり外れない）

安全の決め手: 公開の repo に届く自由文は、席の候補の題だけで、それは必ず `public_titles` を通る（台本が落ちても全部伏せる）—— 確かさ 4。`tools/tsukau/` を一時の置き場に写し、`verify-batch.sh:555` の `public_titles … >"$WORK/$t.pub"` を `cp "$WORK/$t.titles" "$WORK/$t.pub"` に替えて `verify-batch.sh --self-test` を走らせた → `NG: 題は伏せたものと整えたもの`・`NG: 出力に /home/someone は無い`・rc=1。壊す前は同じ自己試験が rc=0（56 秒）。伏せる形そのものの穴（`~`・`$HOME`・私設網の IPv6）は R1 で既に挙がっている
見ていない範囲: 本物の Windows Sandbox の中の既定の外向きの許可規則（`Container: allow outbound` 以外の、プログラムを名指す組み込みの規則）が私設網へ通すか、harness2 の `tsukau.py` が席（`claude -p`）に渡す環境とファイルの届く範囲（差分の外）、`TSUKAU_TEST_*` の差し込みは本人の環境を握れる者しか使えないので辿っていない

指摘なし

## /code-review（5ebfc81..510ffdb）

見た: Claude Code の組み込みの `/code-review`（7 件）。写しは scripts/code_review_record.py

## R8. snap() runs `wsb list` from the verify worktree, which is a WSL folder. It does not go through the Windows-side folder (`WIN_CWD`=/mnt/c) that env-hook.sh and pc.sh use. env-hook.sh's own comment (design D36) says calling wsb from a WSL folder makes WindowsSandboxServer recurse and crash after about 14 minutes. Also, this wsb_bin skips the `/mnt/c/Users/*/.../wsb.exe` fallback that env-hook.sh and pc.sh use, so when wsb is not on PATH the Sandbox is never part of the leftover snapshot. Fix: call `wsb list` from /mnt/c, and use the same wsb lookup as env-hook.sh.
- 成果物: tools/tsukau/verify-batch.sh:197
- 根拠: snap runs before every target. With wsb on PATH, it calls `wsb list` from the WSL cwd before the web target, so WindowsSandboxServer stops responding and the next pc target hits UNAVAILABLE (or the server crashes later). With wsb only at the WindowsApps path, a Sandbox left behind after the pc seat timed out never gets into `before`/`after`, `leftover` stays 0, and the paragraph does not say 「片付けに残りがある」.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D36 —— `snap` を Windows 側の cwd から実行し、`env-hook.sh` と同じ `wsb.exe` の fallback を使う
- 判定: ADDRESSED（re-review 1 @9bb937edd9854645123dd19bffae0ba5f5c73b61）
- 判定: ADDRESSED（re-review 2 @98355ef85f6b221904e8ad21094a17d57b8eb43b）
- 判定: ADDRESSED（re-review 3 @948c903fff6bb339db51c364fbb298f3d2faa830）
- 判定: ADDRESSED（re-review 5 @a6476032c5948381d7cc36f64053789a0ff0af2b）
- 判定: ADDRESSED（re-review 6 @a7423960e62e35020a9eb72ce51bd6a9626a2b06）
- 判定: ADDRESSED（re-review 7 @8c307df63e2715862600a795c3f0f3c880a54c9c）
- 判定: ADDRESSED（re-review 8 @f994f800c142c5bc48a20bef403cf413ed48dbad）
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）

## R9. The ready loop waits until both the web screen and the API `/healthz` respond. The check after the loop only looks at the web screen. If the API never becomes healthy within READY_WAIT_S, ready is still written and the seat starts. Fix: after the loop, also require `curl -sf http://127.0.0.1:$api/healthz`, and fail (stop_stack; exit 1) if it does not answer.
- 成果物: tools/tsukau/env-hook.sh:154
- 根拠: The vite preview starts but the server stays unhealthy for 600 s (for example a migration hangs or DB auth keeps failing). The loop runs out without break, the web-only check passes, GUIDE is placed, and the AI seat spends its 10 minutes on an environment whose API does not work. The run is recorded as 'done' with misleading candidates and no env_failed.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D7 —— ready を置く前に web と API `/healthz` の両方を再確認し、API 不健康の自己試験を追加する
- 判定: ADDRESSED（re-review 1 @9bb937edd9854645123dd19bffae0ba5f5c73b61）
- 判定: ADDRESSED（re-review 2 @98355ef85f6b221904e8ad21094a17d57b8eb43b）
- 判定: ADDRESSED（re-review 3 @948c903fff6bb339db51c364fbb298f3d2faa830）
- 判定: ADDRESSED（re-review 7 @8c307df63e2715862600a795c3f0f3c880a54c9c）
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 11 @b3308a392f62560f17fee1fe5491321a5902856e）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R10. This script disables only 'Container: allow outbound' and then sets DefaultOutboundAction Block. Windows' built-in outbound Allow rules (Core Networking DNS/IPHTTPS/DHCP etc., any remote address) stay enabled. In Windows Firewall an explicit Allow rule beats the default action, so 'all' mode does not block all outbound traffic, and 'allow-external' allows more than GitHub. Fix: disable or remove every enabled outbound Allow rule that is not in the tsukau group, then check that none is left (as already done for the Container rule).
- 成果物: tools/tsukau/pc/block.ps1:13
- 根拠: The probe tests only TCP to the temporary listener ports, so it reports blocked/timeout. Traffic that matches a built-in rule (for example svchost DNS to any address on port 53, or IPHTTPS) still leaves the Sandbox to the tailnet or the LAN, while the guide says the private and local networks are blocked (「私設網と手元の網は塞いである」).（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D6 —— tsukau 以外の有効な外向き Allow 規則を全て無効化し、残存時は失敗する
- 判定: ADDRESSED（re-review 1 @9bb937edd9854645123dd19bffae0ba5f5c73b61）

## R11. The outer prep limit (9360 s) is exactly the sum of the inner limits (build 2400 + 3×2220 + 300). The worktree add, init.py, snap, gitleaks in public-title.sh and npm ci in env-hook are not included in that sum. When the outer timeout sends TERM, verify-batch's `trap 'exit 143'` is deferred while bash waits on the foreground inner `timeout` (in its own process group). The `-k 60` KILL then ends verify-batch without running batch_cleanup. Fix: leave real headroom in the outer limit, or have verify-batch track its own deadline instead of relying on a deferred trap.
- 成果物: tools/verify-prep.sh:154
- 根拠: A slow build-pc plus three seats that each run close to their 2220 s cap pushes the total over 9360 s. verify-batch is SIGKILLed: the WORK tmp dir and the detached `git worktree` in /tmp leak (no `git worktree prune`), tsukau.json is not written, and the inner tsukau.py and Sandbox/emulator keep running unattended until their own timer fires.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 5.1 — 外側の上限を inner total 9,360 秒より 600 秒長くし、作業ツリー・初期化・cleanup の余白を確保した。
- 判定: ADDRESSED（re-review 1 @9bb937edd9854645123dd19bffae0ba5f5c73b61）
- 判定: ADDRESSED（re-review 2 @98355ef85f6b221904e8ad21094a17d57b8eb43b）
- 判定: NOT ADDRESSED（re-review 3 @948c903fff6bb339db51c364fbb298f3d2faa830）: tools/verify-prep.sh:152 の上限が 9960 から 9360（total_s と同じ）に戻り、余白が無い。setsid は内側の timeout のプロセス群に届かず、tools/tsukau/verify-batch.sh:560 は前面実行なので trap が遅れたまま KILL される
- 判定: NOT ADDRESSED（re-review 4 @9413e8cf35bcca73f5b94c2d9d165c924028fd24）: tools/verify-prep.sh:157 の上限は 9360 のままで、tools/tsukau/verify-batch.sh:147 の TOTAL_LIMIT_S（内側の合計）と同じで余白が無い。この直しはどちらのファイルにも触れておらず、処置の「600 秒長くし」は今のコードと合わない
- 判定: ADDRESSED（re-review 5 @a6476032c5948381d7cc36f64053789a0ff0af2b）
- 判定: ADDRESSED（re-review 6 @a7423960e62e35020a9eb72ce51bd6a9626a2b06）
- 判定: ADDRESSED（re-review 7 @8c307df63e2715862600a795c3f0f3c880a54c9c）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）

## R12. When the id cannot be read from the `wsb start` output, up_pc falls back to the first line of `wsb list`. The 'no other Sandbox running' check happened earlier, so a Sandbox someone else starts in between can be taken as this run's Sandbox. Fix: compare the list taken before and after start and take only the new id, or fail when the id cannot be parsed.
- 成果物: tools/tsukau/env-hook.sh:382
- 根拠: The user or a recording starts a Sandbox between the wsb_running check and `wsb start`, and the start output has no 'Id:' line. sandbox-id gets the user's Sandbox: block.ps1 and install-server run inside it, and down_pc later `wsb stop`s the user's Sandbox.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 7.1 — start 前後の `wsb list` を比較し、新規 id がちょうど 1 件の場合だけ採用する。0 件または複数件なら何も操作せず UNAVAILABLE にする。
- 判定: ADDRESSED（re-review 1 @9bb937edd9854645123dd19bffae0ba5f5c73b61）
- 判定: ADDRESSED（re-review 2 @98355ef85f6b221904e8ad21094a17d57b8eb43b）
- 判定: ADDRESSED（re-review 3 @948c903fff6bb339db51c364fbb298f3d2faa830）
- 判定: ADDRESSED（re-review 7 @8c307df63e2715862600a795c3f0f3c880a54c9c）
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 11 @b3308a392f62560f17fee1fe5491321a5902856e）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R13. When the inner script throws, `$text` is replaced with only the exception, so all output printed before the throw is lost. The `$text = & ... | Out-String` assignment never completes. Fix: collect output in a variable or file as it streams (for example via `Tee-Object` or `try { ... } catch` that appends), then add the error after it.
- 成果物: tools/tsukau/pc/wrap.ps1:13
- 根拠: ashiato-setup.exe prints a detailed failure and install-server.ps1 throws 'インストーラが rc=1 で終わった'. $STATE/install.out holds only the wrap-error line, not the installer's output, so the cause of UNAVAILABLE (「サーバを入れられない」) cannot be diagnosed.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 7.1 — `Tee-Object -Variable` を、throw 前の出力も逐次配列へ足す `ForEach-Object { $captured += $_ }` に替え、catch の wrap-error を既存の捕捉出力へ追記してから出力ファイルへ書く。
- 判定: NOT ADDRESSED（re-review 1 @9bb937edd9854645123dd19bffae0ba5f5c73b61）: tools/tsukau/pc/wrap.ps1:12 の Tee-Object -Variable は throw すると変数を入れない。Windows PowerShell 5.1.26100 で同じ形を走らせると出力は wrap-error だけで、throw 前の行は消えた。ForEach-Object { $captured += $_ } なら残る。自己試験は文字列の grep なので通る
- 判定: ADDRESSED（re-review 2 @98355ef85f6b221904e8ad21094a17d57b8eb43b）

## R14. run_ps puts `$*` unquoted into the single `-c` command line given to `wsb exec`. Any argument with spaces or PowerShell metacharacters is split or reinterpreted when wrap.ps1 receives it as positional parameters. Fix: quote each argument for PowerShell, or pass arguments through a file in the share like `exec` already does.
- 成果物: tools/tsukau/pc.sh:47
- 根拠: `pc.sh run System probe.ps1 pre 'x=a b:1'` (or any future script argument that contains a space, `;` or `$`) reaches the script as several separate tokens, or runs as extra PowerShell, so the probe or script reports wrong states.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 7.1 — `run_ps` は引数を共有フォルダ内の UTF-8 BOM 付きファイルへ 1 行ずつ書き、wrap.ps1 が `ReadAllLines` で復元する。`wsb exec -c` には生成済みの安全なファイル名だけを渡す。
- 判定: ADDRESSED（re-review 1 @9bb937edd9854645123dd19bffae0ba5f5c73b61）
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）

## settle_review（re-review 1 @9bb937e）: 処置の直しが新しく壊したもの

## R15. `check_scenarios.py . ch21-trial-use-before-verify` が rc=1（担保の無い Scenario が 2 件: :304 と :431）。R10 と R11 の直しが試験の Scenario 名を変え、spec を変えなかった。spec は今も上限 9360 と `container=off`・`Container: allow outbound` を求めている（:306、:379、:431-434）。design.md:83 も同じ。
- 成果物: openspec/changes/ch21-trial-use-before-verify/specs/verify-environment/spec.md
- 根拠: openspec/changes/ch21-trial-use-before-verify/specs/verify-environment/spec.md:304（re-review 1 の New Breakage。Important）
- kind: technical

- 処置: fixed D6 —— 印と理由を実装に合わせて spec を直した。spec.md の Requirement（:379）は「`Container: allow outbound` を含め、`tsukau` の組のほかの有効な外向きの許可の規則を全部切る」「印は `outbound-allow=off`」「断る理由に `Container: allow outbound` と `outbound-allow=off`」に、Scenario（:432-434）の GIVEN は `outbound-allow=off` を返さない偽の台本に、THEN は理由に両方の語があることにした。design.md:83（D6）も `outbound-allow=off` に揃えた。実装側では `tools/tsukau/env-hook.sh` の断る理由（2 か所）に `Container: allow outbound` を足し、偽の台本で断る試験（pc14）にこの Scenario の印を付け直して、理由に両方の語があることを見るようにした。`container=off` は spec・design・実装のどこにも残っていない（tasks.md:194 の 2026-12-02 の経緯の記述だけ）。
- 判定: ADDRESSED（re-review 2 @98355ef85f6b221904e8ad21094a17d57b8eb43b）
- 判定: NOT ADDRESSED（re-review 6 @a7423960e62e35020a9eb72ce51bd6a9626a2b06）: check_scenarios は rc=0 になったが、spec.md:379,:432-434 はまだ container=off と理由の Container: allow outbound を求める。実装の印は outbound-allow=off（tools/tsukau/pc/block.ps1:32）で、断る理由（tools/tsukau/env-hook.sh:483,490）に Container: allow outbound は無い
- 判定: ADDRESSED（re-review 7 @8c307df63e2715862600a795c3f0f3c880a54c9c）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）

## R16. R6 の直しで段落は「ST12（t1、候補 1 件（…））」になった。spec は「（ID と tag だけ）」（:210、:215）と言い、Scenario（:324、:334）は「前の回で試した: ST12（t1）」を求めるので、どちらにも反する。試験だけを `ST12（t1、` に緩めてある。
- 成果物: openspec/changes/ch21-trial-use-before-verify/specs/verify-environment/spec.md
- 根拠: openspec/changes/ch21-trial-use-before-verify/specs/verify-environment/spec.md:215（re-review 1 の New Breakage。Important）
- kind: technical

- 処置: fixed D37 仮 —— design D37 の「前の回の候補件数と番号を残す」決定を spec の Requirement と Scenario に写し、題は常に固定の伏せ文言にすることを明記した。
- 判定: ADDRESSED（re-review 2 @98355ef85f6b221904e8ad21094a17d57b8eb43b）
- 判定: ADDRESSED（re-review 6 @a7423960e62e35020a9eb72ce51bd6a9626a2b06）
- 判定: ADDRESSED（re-review 7 @8c307df63e2715862600a795c3f0f3c880a54c9c）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）

## R17. IPv6 の形が広すぎ、「12:34」「16:9」「std::fs」を含む題も伏せる。逆に `${HOME}/x` と、後ろに `/` の無い `$HOME` は通る（spec は `$HOME` を伏せると言う）。
- 成果物: tools/tsukau/public-title.sh
- 根拠: tools/tsukau/public-title.sh:63（re-review 1 の New Breakage。Minor）
- kind: technical

- 処置: fixed D12 —— IPv6 は 2 個以上のコロンを持つ形だけを伏せ、時刻と Rust の名前空間を通す一方、`${HOME}` と末尾の `$HOME` を伏せる自己試験を足した。
- 判定: ADDRESSED（re-review 2 @98355ef85f6b221904e8ad21094a17d57b8eb43b）
- 判定: ADDRESSED（re-review 3 @948c903fff6bb339db51c364fbb298f3d2faa830）
- 判定: ADDRESSED（re-review 4 @9413e8cf35bcca73f5b94c2d9d165c924028fd24）
- 判定: ADDRESSED（re-review 5 @a6476032c5948381d7cc36f64053789a0ff0af2b）
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）

## R18. 候補の扱い方の案内はこの回に呼んだ段落にしか付かない。前の回の候補だけを載せる段落に付かず、spec.md:216 を満たさない。
- 成果物: tools/tsukau/verify-batch.sh
- 根拠: tools/tsukau/verify-batch.sh:401（re-review 1 の New Breakage。Minor）
- kind: technical

- 処置: fixed D11 —— 前の回の候補だけを載せる段落にも、人間が手元の目録で直す・本人に聞く・違和感の issue にする案内を付け、自己試験で確認する。
- 判定: ADDRESSED（re-review 2 @98355ef85f6b221904e8ad21094a17d57b8eb43b）
- 判定: ADDRESSED（re-review 3 @948c903fff6bb339db51c364fbb298f3d2faa830）
- 判定: ADDRESSED（re-review 5 @a6476032c5948381d7cc36f64053789a0ff0af2b）
- 判定: ADDRESSED（re-review 6 @a7423960e62e35020a9eb72ce51bd6a9626a2b06）
- 判定: ADDRESSED（re-review 7 @8c307df63e2715862600a795c3f0f3c880a54c9c）
- 判定: ADDRESSED（re-review 8 @f994f800c142c5bc48a20bef403cf413ed48dbad）
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）

## R19. 手で呼ぶ席に「端末を触らない」と言うが、同じ節は phone.sh で触れと案内している。手で呼んだ携帯の席が phone.sh まで使わずに終わりうる。
- 成果物: tools/tsukau/env-hook.sh
- 根拠: tools/tsukau/env-hook.sh:778（re-review 1 の New Breakage。Minor）
- kind: technical

- 処置: fixed D32 —— 手で呼ぶ席でも端末を操作する場合は、その回の端末を名指す `phone.sh` だけを使うよう案内を矛盾なく直した。
- 判定: ADDRESSED（re-review 2 @98355ef85f6b221904e8ad21094a17d57b8eb43b）
- 判定: ADDRESSED（re-review 3 @948c903fff6bb339db51c364fbb298f3d2faa830）
- 判定: ADDRESSED（re-review 7 @8c307df63e2715862600a795c3f0f3c880a54c9c）
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 11 @b3308a392f62560f17fee1fe5491321a5902856e）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R20. R13・R14 の新しい chk は台本の文字列を grep するだけで、振る舞いを見ていない。R13 が直っていないのに通り、R14 の「空白とメタ文字が保たれる」も確かめていない。
- 成果物: tools/tsukau/env-hook.sh
- 根拠: tools/tsukau/env-hook.sh（re-review 1 の New Breakage。Minor）
- kind: technical

- 処置: fixed 7.1 —— R14 は偽の `wsb` を通した実行記録で、空白と `;`・`$` を含む引数が 1 引数のまま `probe.ps1` に届くことを検査する。R13 は Windows PowerShell 5.1 で throw 前の出力を失わない逐次捕捉へ替え、`Tee-Object -Variable` を使わないことを自己試験で固定する。
- 判定: NOT ADDRESSED（re-review 2 @98355ef85f6b221904e8ad21094a17d57b8eb43b）: tools/tsukau/env-hook.sh の args=x=a b; $env:TEST の grep は、偽の wsb が args=$* と空白でつないで記録するので、引数が割れても通る。複製の pc.sh を $*（引用なし）に替えると引数ファイルは 3 行に割れたが、記録は正しい版と同一だった。R13 の試験も文字列の grep のまま
- 判定: ADDRESSED（re-review 3 @948c903fff6bb339db51c364fbb298f3d2faa830）
- 判定: ADDRESSED（re-review 7 @8c307df63e2715862600a795c3f0f3c880a54c9c）
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 11 @b3308a392f62560f17fee1fe5491321a5902856e）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## settle（2026-12-12）

### R15

- 処置: fixed 5.1 —— `verify-prep.sh` の既定の上限を `verify-batch.sh --print-limits` と同じ 9360 秒に戻し、自己試験の Scenario 名・値を仕様どおりに戻した。Sandbox の許可規則の Scenario 名も正典に合わせ、既存の外向き Allow 規則を全て無効化する検査は残した。

### R16

- 処置: fixed D37 仮 —— design D37 の「前の回の候補件数と番号を残す」決定を spec の Requirement と Scenario に写し、題は常に固定の伏せ文言にすることを明記した。

### R17

- 処置: fixed D12 —— IPv6 は 2 個以上のコロンを持つ形だけを伏せ、時刻と Rust の名前空間を通す一方、`${HOME}` と末尾の `$HOME` を伏せる自己試験を足した。

### R18

- 処置: fixed D11 —— 前の回の候補だけを載せる段落にも、人間が手元の目録で直す・本人に聞く・違和感の issue にする案内を付け、自己試験で確認する。

### R19

- 処置: fixed D32 —— 手で呼ぶ席でも端末を操作する場合は、その回の端末を名指す `phone.sh` だけを使うよう案内を矛盾なく直した。

## settle_review（re-review 2 @98355ef）: 処置の直しが新しく壊したもの

## R21. 準備の外側の上限が打ち切らなくなった。内側の timeout は別のプロセス群なので TERM が届かず、verify-batch.sh の trap は遅れる。-k 60 の KILL も別 session の verify-batch.sh に届かず、$(...) が待ち続ける。再現では上限 2 秒に対して、準備は内側の 20 秒・75 秒の後にやっと進んだ。その後は exit 143 で tsukau.json も段落も出ない。試験の偽の台本は内側の timeout を持たないので通る
- 成果物: tools/verify-prep.sh
- 根拠: tools/verify-prep.sh:156（re-review 2 の New Breakage。Important）
- kind: technical

- 処置: fixed 5.1 —— 外側の `timeout` を新しい session の先頭に置き、上限時に `verify-batch.sh` と内側の timeout の子が同じ process group で TERM を受けるようにした。自己試験は内側に timeout を持つ台本で両方の TERM 到達を確認する。
- 判定: NOT ADDRESSED（re-review 3 @948c903fff6bb339db51c364fbb298f3d2faa830）: tools/verify-prep.sh:156。setsid の有無で再現の結果は同じで、内側の timeout の子は外側の上限で TERM を受けず、verify-batch の trap も走らない。自己試験（tools/tsukau/verify-batch.sh:1389,1393）は & wait の形で、inner-term は内側の 20 秒の期限切れで書かれるので欠陥を検出しない
- 判定: NOT ADDRESSED（re-review 4 @9413e8cf35bcca73f5b94c2d9d165c924028fd24）: tools/verify-prep.sh:157 と tools/tsukau/verify-batch.sh:536,560（前面の内側 timeout）は変わっていない。同じ形の再現で外側の上限 2 秒に対し rc=124 elapsed=8 となり、trap は内側の期限切れまで遅れた。自己試験 verify-batch.sh:1389 は & wait の形なので検出しない
- 判定: ADDRESSED（re-review 5 @a6476032c5948381d7cc36f64053789a0ff0af2b）
- 判定: ADDRESSED（re-review 6 @a7423960e62e35020a9eb72ce51bd6a9626a2b06）
- 判定: ADDRESSED（re-review 7 @8c307df63e2715862600a795c3f0f3c880a54c9c）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）

## R22. 新しい IPv6 の形では、「addr:fe80::1」（英字のラベルの直後）と末尾が「::」の「fe80::」が伏せられずに公開の題に出る（前の形は伏せた）。「IPv6:fd7a:115c:a1e0::2」も出る
- 成果物: tools/tsukau/public-title.sh
- 根拠: tools/tsukau/public-title.sh:65（re-review 2 の New Breakage。Minor）
- kind: technical

- 処置: fixed D12 —— IPv6 の前に付くラベルのコロンと圧縮された末尾 `::` を認識し、時刻と Rust の名前空間を伏せない条件を保った。自己試験に 3 つの漏洩例を加えた。
- 判定: ADDRESSED（re-review 3 @948c903fff6bb339db51c364fbb298f3d2faa830）
- 判定: ADDRESSED（re-review 4 @9413e8cf35bcca73f5b94c2d9d165c924028fd24）
- 判定: ADDRESSED（re-review 5 @a6476032c5948381d7cc36f64053789a0ff0af2b）
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）

## R23. 携帯の案内は手で呼ぶ席でも phone.sh で端末を操作してよいと書くが、docs/changes/CH21.md:54 と docs/testing.md:179 は「端末を触らない」のままで食い違う
- 成果物: tools/tsukau/env-hook.sh
- 根拠: tools/tsukau/env-hook.sh:778（re-review 2 の New Breakage。Minor）
- kind: technical

- 処置: rejected: 成果物の `tools/tsukau/env-hook.sh:778`（携帯の案内）は design D32 のとおりで、変えるべき所が無い。食い違っていたのは文書の側で、commit 05541afdf が `docs/changes/CH21.md:54` と `docs/testing.md:179` を案内に合わせた。再現: `grep -n "端末を触らない" docs/changes/CH21.md docs/testing.md tools/tsukau/env-hook.sh` は 0 件（rc=1）、3 か所とも「手で呼ぶ席は adb を隠さないが、端末を操作するときはその回を名指す `tools/tsukau/phone.sh` だけを使う」で一致する。成果物は直さずに済むため `fixed` でなく `rejected` とする。
- 判定: ADDRESSED（re-review 3 @948c903fff6bb339db51c364fbb298f3d2faa830）
- 判定: ADDRESSED（re-review 7 @8c307df63e2715862600a795c3f0f3c880a54c9c）
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 11 @b3308a392f62560f17fee1fe5491321a5902856e）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## settle（2026-12-12, re-review 2）

### R20

- 処置: fixed 7.1 —— 偽の `wsb` が受けた復元後の各引数を 1 行ずつ別ファイルに記録し、空白・`;`・`$` を含む 3 引数と完全一致することを `cmp` で検査する。空白結合の表示ログは診断用に残すだけにした。`wrap.ps1` の検査も、throw 前のパイプライン出力を逐次捕捉し、catch 側に `wrap-error` を足し、実行文に `Tee-Object -Variable` が無いという契約を確認する。

## settle_review（re-review 3 @948c903）: 処置の直しが新しく壊したもの

## R24. R22 の直しで `(?=[0-9a-f:]*::)` が必須になり、省略の無い IPv6 が公開の題に出る（直前の形は伏せた）。2001:db8:1:2:3:4:5:6、fd7a:115c:a1e0:ab12:4843:cd96:6258:1234、addr:2001:db8:aa:1:211:22ff:fe33:4455 は 3 つとも素通しだった。自己試験の見本は :: を含む形だけ
- 成果物: tools/tsukau/public-title.sh
- 根拠: tools/tsukau/public-title.sh:63（re-review 3 の New Breakage。Important）
- kind: technical
- 処置: fixed 2.1 —— `::` を必須にする先読みを外し、圧縮形と展開形の IPv6 を同じ境界規則で伏せる。3 つの展開形漏洩例を `--self-test` に追加し、時刻と Rust の名前空間を伏せない既存試験も維持する。
- 判定: ADDRESSED（re-review 4 @9413e8cf35bcca73f5b94c2d9d165c924028fd24）
- 判定: ADDRESSED（re-review 5 @a6476032c5948381d7cc36f64053789a0ff0af2b）
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）

## settle_review（re-review 4 @9413e8c）: 処置の直しが新しく壊したもの

## R25. `::` の条件を外したので、コロンを 2 個持つ時刻の `12:34:56 に失敗する` が IPv6 と見なされて伏せられる。直前の版では通っていた。伏せすぎる側なので漏れは無い。コメントは「時刻（12:34）…は除く」と書くが、除けるのはコロン 1 個の形だけ。
- 成果物: tools/tsukau/public-title.sh
- 根拠: tools/tsukau/public-title.sh:65（re-review 4 の New Breakage。Minor）
- kind: technical
- 処置: fixed D12 —— IPv6 は圧縮形なら `::`、展開形なら少なくとも 3 個の区切りを必須にして、`12:34:56` は公開の題として残す自己試験を加えた。
- 判定: ADDRESSED（re-review 5 @a6476032c5948381d7cc36f64053789a0ff0af2b）
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）

## settle（2026-12-12, re-review 4）

### R11

- 処置: fixed 5.1 —— 外側の上限を内側の合計 9,360 秒より cleanup 用の 600 秒だけ長い 9,960 秒にし、`--print-limits` と自己試験でその差を固定した。

### R21

- 処置: fixed 5.1 —— 外側の timeout は Python の監督役を通し、新しい session の batch process group へ TERM を渡す。内側の `timeout --foreground` は同じ group に残すため、前面の timeout を待たず batch の cleanup が走ることを実測する自己試験を追加した。

### R25

- 処置: fixed D12 —— IPv6 は圧縮形なら `::`、展開形なら少なくとも 3 個の区切りを必須にして、`12:34:56` は公開の題として残す自己試験を加えた。

## settle_review（re-review 5 @a647603）: 処置の直しが新しく壊したもの

## R26. 準備の上限を 9960 に変えたが spec を直していない。specs/verify-environment/spec.md:304-306 は「既定の上限は 9360 で --print-limits の全体の値と同じ」のまま。試験の # Scenario の名前も書き換えた (tools/tsukau/verify-batch.sh:1403) ので担保の印が無くなり、python3 scripts/check_scenarios.py . ch21-trial-use-before-verify が rc=1 (担保の無い Scenario: 準備の席の部分の上限は、席の呼び出しの全体の上限と同じ) になる。tasks.md:131,136 も旧い値と名前のまま
- 成果物: tools/verify-prep.sh
- 根拠: tools/verify-prep.sh:158（re-review 5 の New Breakage。Important）
- kind: technical

- 処置: fixed 5.1 —— 外側の既定 9960 秒（内側 9360 秒 + cleanup 600 秒）を spec と Task 5.1 の記述・Scenario 名に合わせ、Scenario 突合を回復した。
- 判定: ADDRESSED（re-review 6 @a7423960e62e35020a9eb72ce51bd6a9626a2b06）
- 判定: ADDRESSED（re-review 7 @8c307df63e2715862600a795c3f0f3c880a54c9c）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）

## R27. 監督役が killpg(SIGTERM) の直後に子を待たず sys.exit するので、timeout -k 60 の KILL が batch のプロセス群に届かない。TERM を無視する偽の台本と timeout -k 1 2 で rc=124 elapsed=15 となり、$(...) は子が自分で終わるまで待った
- 成果物: tools/verify-prep.sh
- 根拠: tools/verify-prep.sh:166（re-review 5 の New Breakage。Minor）
- kind: technical

- 処置: fixed 5.1 —— 監督役は TERM 後に cleanup の猶予を待ち、期限を過ぎれば batch の process group へ KILL を送って回収する。監督役自身が外側の KILL で死ぬ場合も、親終了時に batch を強制終了する。TERM を無視する内側 timeout を上限 2 秒・KILL 猶予 1 秒で再現し、5 秒以内の片付けを自己試験に固定した。
- 判定: ADDRESSED（re-review 6 @a7423960e62e35020a9eb72ce51bd6a9626a2b06）
- 判定: ADDRESSED（re-review 7 @8c307df63e2715862600a795c3f0f3c880a54c9c）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）

## settle_review（re-review 6 @a742396）: 処置の直しが新しく壊したもの

## R28. 監督役が TERM の経路で必ずデッドロックする。stop_child は主処理の child.wait() が非再入の _waitpid_lock を持ったまま呼ばれるので、ハンドラ内の wait(timeout) は子が終わっていても回収できず猶予を使い切り（本番の既定で 55 秒）、続く child.wait()（:189）は戻らない。上限 2 秒・猶予 20 秒の再現で、TERM ですぐ終わる子でも rc=137 elapsed=22。終われるのは外側の timeout -k の KILL のためで、-k を伴わない TERM・HUP・INT が直接届くと戻らない。自己試験（verify-batch.sh:1397-1399）は elapsed<=5 だけを見るので、この欠陥を隠して通る。ハンドラ内で wait を呼ばず主処理に戻して待ち、group への KILL は残すのがよい
- 成果物: tools/verify-prep.sh
- 根拠: tools/verify-prep.sh:183-189（re-review 6 の New Breakage。Important）
- kind: technical
- 処置: fixed 5.1 —— 再現した（上限 2 秒・猶予 20 秒・TERM ですぐ終わる子で rc=0 のまま elapsed=22）。ハンドラは最初の信号でだけ batch の process group に TERM を送り、KILL の期限を残して戻るだけにした（wait しない）。主処理は `child.wait(timeout=0.2)` を回し（期限つきの wait は lock を取れなければ待たずに戻る）、期限を過ぎたら group に KILL を送って回収する。直した後は同じ再現で elapsed=2、`timeout` を通さず監督役に TERM を直に送っても rc=143 で 0 秒。自己試験に「TERM で終わる子は、外側の KILL（上限 2 + 猶予 20 秒）を待たずに片付く」（elapsed<=8）を足し、直す前の verify-prep.sh ではこの検査が NG になることを確かめた。
- 判定: ADDRESSED（re-review 7 @8c307df63e2715862600a795c3f0f3c880a54c9c）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）

## settle_review（re-review 7 @8c307df）: 処置の直しが新しく壊したもの

## R29. この diff は「上限で verify-batch と内側の子に TERM が届く」2 つの検査を外し、経過秒だけを見る形にした。監督役の TERM を KILL に替えても prep2 と prep2b は通る（コードを読んだ判断で、走らせていない）。上限で打ち切っても batch_cleanup が走ることを観測する試験が無くなった。いまのコードは TERM を送るので、振る舞いの欠陥ではない。
- 成果物: tools/tsukau/verify-batch.sh
- 根拠: tools/tsukau/verify-batch.sh:1393（re-review 7 の New Breakage。Minor）
- kind: technical
- 処置: fixed 5.1 —— 再現した（監督役の `os.killpg(child.pid, signal.SIGTERM)` を SIGKILL に替えても、直す前の自己試験は prep2・prep2b とも ok のままだった）。自己試験に prep2c を足した: 上限 2 秒・猶予 20 秒で、verify-batch の偽の台本が TERM の trap で `batch-term` を書き（片付けの代わり）、前面の `timeout --foreground` の内側の子が TERM の trap で `inner-term` を書く。両方の印が書かれることと rc=0 を見る。いまの verify-prep.sh で `verify-batch --self-test: ok`、SIGTERM を SIGKILL に替えた版では `NG: 上限で verify-batch へ TERM が届く（片付けが走る）` と `NG: 上限で内側の timeout の子へも TERM が届く` で落ちることを確かめ、元に戻した。
- 判定: ADDRESSED（re-review 8 @f994f800c142c5bc48a20bef403cf413ed48dbad）
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）

## final review（5ebfc81..99ef961）

final reviewer（`code-reviewer.md`。全 84 commit。自己試験 3 本と `check_scenarios.py` は一時の worktree で rc=0）。Critical なし。前の席の R1〜R29 と重ねない。各 Task の Minor と ⚠️ のうち HEAD でまだ当てはまるものは R35〜R39 にまとめた（T2 の `.env` の既定・T6 の hook の出力先・T3 の `--scopes` の失敗は、この回に解けたので書かない）。

## R30. 本物の Sandbox の確かめ（8.1）が、settle で変えた PC 側の台本で走っていない。8.1 の最後の PASS は 2026-12-03（evidence.jsonl:39、head bb35060）で、その後 d181b17（R10: `pc/block.ps1` が tsukau 以外の外向き Allow 規則を DNS・DHCP の組み込みも含め全部切る）・9bb937e・98355ef（R13・R14: `pc/wrap.ps1` の出力の捕まえ方と `pc.sh` の `run_ps` の引数の渡し方）が Sandbox の中の振る舞いを変えた。自己試験は偽の `wsb` しか通らないので、完了の判定「本物の Sandbox で、私設網と手元の網を塞いだまま配る形が入り、片付けで残らない（Task 8）」はいまのコードで確かめられていない。とくに R10 の後も `wsb exec` の道・GitHub への DNS・Sandbox の DHCP が保たれるかは実機でしか分からない。`scripts/verify-run 8.1` を走らせ直す（Important）
- 成果物: tools/tsukau/pc/block.ps1, tools/tsukau/pc/wrap.ps1, tools/tsukau/pc.sh
- 根拠: openspec/changes/ch21-trial-use-before-verify/evidence.jsonl:39、docs/changes/CH21.md（完了の判定の Task 8 の行）
- kind: technical
- 処置: fixed 8.1 —— 再現した（いまのコードで本物の Sandbox の 8.1 は走っていなかった）。走らせ直した 1 回目（HEAD a75bf39f6）は FAIL: 塞ぐ前は 4 つの口に届き、塞いだ後は tail4・tail6・lan・ll が blocked で ext（GitHub）は reach、サーバのインストールも server=ok まで通ったが、connect の後の決め打ち 5 秒では利用者のセッションがまだ無く、ExistingLogin の exec が台本を走らせずに空で返って収集アプリを起こせなかった（R13 の wrap.ps1 は throw しても必ず出力を書くので、空の出力は wrap.ps1 が起きていない印）。手で立て直した回は通ったので毎回ではない。env-hook.sh を、副作用の無い `pc/session.ps1` が `session=ready` を返すまで待ってから収集アプリを起こすように直した（既定 30 回・約 2 分。応えなければ断る。自己試験に「3 回目に応えたら起こす」「応えないままなら起こさず断る」を足した。本物の Sandbox で session.ps1 が session=ready を返すことも確かめた）。直した後の `scripts/verify-run 8.1` は PASS（HEAD fa3e51465。R10 の後の block.ps1 でも GitHub の DNS と HTTPS・wsb exec の道が保たれ、片付けで Sandbox が残らない）。13.1・5.1・9.1 も同じ HEAD で PASS
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）

## R31. IMP-05 の「リリースの前に判断し直す」の材料が無くなった。agreement.json:10-18 の IMP-05 は `release: recheck` で、判断し直すのは「CH21 の merge の前（下流の実地の 1 回 real-run の journal を見たとき）」（deep.md:96,114,163 も同じ）。12/11 に Task 12 と `tools/tsukau/real-run.sh` を外した（tasks.md:284-286）ので、見る journal は出ない。残るリスク（agreement の residual: merge すると次の確認バッチから席が呼ばれ、切り替える口が無い。席がホストで `.env` や確認バッチの DB を読みうる）は変わらない。journal 無しで判断し直すことを merge の判断材料として本人に示し、recheck の材料を替えたことを deep.md か agreement.json に記録する（Important。計画の側の問題）
- 成果物: openspec/changes/ch21-trial-use-before-verify/deep.md, openspec/changes/ch21-trial-use-before-verify/agreement.json
- 根拠: openspec/changes/ch21-trial-use-before-verify/agreement.json:10-18、openspec/changes/ch21-trial-use-before-verify/tasks.md:284-286、openspec/changes/ch21-trial-use-before-verify/deep.md:96,114,163
- kind: premise
- 処置: escalated —— A（loss: exported）として本人に返した。deep.md の「settle（final review の後）」Q-S1（(未回答)）・`deep-questions-r2.json`・`docs/briefs/CH21-deep-r2.html`。案は (1) merge の前に手で 1 回席を回して journal を見る（推奨）・(2) journal 無しで受け入れる・(3) 席を呼ぶかのスイッチを足し既定は呼ばない。答えが入ったら、recheck の材料の差し替えを agreement.json と deep.md に写す

## R32. `check_scenarios.py . ch21-trial-use-before-verify` が `tools/tsukau/env-hook.sh` に「spec に無い Scenario を指す印」の警告を 2 件出す（R20 の直しで足した自己試験の印:「Sandboxの中の台本の引数は、空白とPowerShellのメタ文字を含んでも共有ファイルでそのまま渡す」「Sandboxの台本がthrowしても、throw前の出力とwrap-errorを同じ出力へ残す」）。code-verify の第 2 回では警告 0 件だった。spec に Scenario を足すか、`# Scenario:` でない普通の注釈にする（Minor）
- 成果物: tools/tsukau/env-hook.sh
- 根拠: tools/tsukau/env-hook.sh（R13・R14 の自己試験の `# Scenario:` の印）、openspec/changes/ch21-trial-use-before-verify/specs/verify-environment/spec.md
- kind: technical
- 処置: fixed 13.1 —— 再現した（`check_scenarios.py` が env-hook.sh に spec に無い Scenario を指す印の警告を出す。R20 の 2 件のほか、同じ形の 2 件（API の起動待ち・起動結果に id が無い）も出ていた）。4 か所の `# Scenario:` を `# 試験（spec の Scenario ではない）:` の注釈にした。`check_scenarios.py` は env-hook.sh の警告 0 件・`scenarios: OK`、`grep -c "^ *# Scenario: " tools/tsukau/env-hook.sh` は 69（Task 9 の下限 59 以上）
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 11 @b3308a392f62560f17fee1fe5491321a5902856e）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R33. PC の組み立て（verify-batch.sh:537）は `--foreground` の無い素の `timeout` で呼ぶ。素の `timeout` は自分の process group を作るので、監督役の TERM は組み立てに届かず、bash の trap は組み立てが終わるまで遅れ、猶予の後の KILL で batch だけが死ぬ。`build-pc.sh` と Windows 側の cargo、`$WORK` が残る。外側の上限がこの区間に落ちることは無く、外から TERM・HUP・INT が来たときだけ起きる。席の呼び出しと同じく `--foreground` にそろえる（Minor。R21 の補足）
- 成果物: tools/tsukau/verify-batch.sh
- 根拠: tools/tsukau/verify-batch.sh:537
- kind: technical
- 処置: fixed 5.1 —— verify-batch.sh の PC の組み立ての `timeout` を `timeout --foreground` にした。組み立てが前面にいる間も監督役の TERM が build-pc.sh に届き、build-pc.sh は（R35 の直しで）背景で待つので trap がすぐ走り、Windows 側のプロセスを止めて終わる
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）

## R34. Task 12 を外した後も古い記述が残る: design.md:172「それまで main に入らない。その間、確認バッチで席は回らない」、design.md:217,223 の `real-run.sh`（もう無い）、tasks.md の Global Constraints の「準備の全体の上限 9,360 秒」（いまは外側 9960・内側 9360）。docs/briefs/CH21-issue.md の完了の判定も `tools/tsukau/real-run.sh` と Task 12.2 の `seat_hide` を挙げたまま（Minor）
- 成果物: openspec/changes/ch21-trial-use-before-verify/design.md, openspec/changes/ch21-trial-use-before-verify/tasks.md
- 根拠: openspec/changes/ch21-trial-use-before-verify/design.md:172,217,223、openspec/changes/ch21-trial-use-before-verify/tasks.md（`## Global Constraints`）、docs/briefs/CH21-issue.md（完了の判定）
- kind: technical
- 処置: fixed D18 —— design.md:172 に「Task 12 を外したのでこの制約はもう無い」を、D18 の実地の段落（real-run.sh）の前に「外す前の計画の記録。台本は消した」を足した。design.md:110・391 と tasks.md の Global Constraints の上限を「席の部分 9,360 秒・外側の監督役 9,960 秒（片付けの猶予 600 秒）」に直した。docs/briefs/CH21-issue.md は `issue_body.py CH21` で作り直し、real-run.sh と Task 12.2 の行が消えた（docs/briefs は git が無視する生成物で、merge_gate も貼り直す）
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 18 @37f5b6580581e61353ae32117f614c7ad3a79ed2）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）

## R35. build-pc.sh に Task 1 の Minor が残る: (1) rsync が git の無視する追跡外のファイル（`.claude/settings.local.json` など。`.env` は除外済み）も `C:\dev\ashiato2-tsukau-build\src` に写す（:35。`--filter=':- .gitignore'` か `git ls-files` で絞る）、(2) `timeout` は WSL 側の cmd.exe しか殺さず、同時の 2 回を防ぐ錠も無い（:63）、(3) 環境変数の `RUSTFLAGS` が `.cargo/config.toml` の target の rustflags を上書きする（:59。いまは同じ値で害は無い）（Minor。T1 F1〜F3）
- 成果物: tools/tsukau/build-pc.sh
- 根拠: tools/tsukau/build-pc.sh:35,59,63、.superpowers/sdd/ch21-task-1/task-1-findings.md
- kind: technical
- 処置: fixed 1.1 —— (1) rsync に `--filter=':- .gitignore'`・`--delete-excluded`（写し側の .git は `P` で守る）と `.claude/settings.local.json`・`.superpowers/` の除外を足した。手元の木で同じ rsync を空の置き場へ走らせ、`.superpowers` と `docs/briefs` が写らず写し側の `.git` が残ることを確かめた。(2) WSL 側の `/tmp/ashiato2-tsukau-build.lock` の flock で同時の 2 回を止め、組み立ては背景で走らせて wait で待ち、上限（rc=124）と TERM・INT・HUP で、命令行に `ashiato2-tsukau-build` を持つ Windows のプロセスを `taskkill /T /F` で木ごと止める。(3) `RUSTFLAGS` を空にし、`.cargo/config.toml` の target の rustflags（crt-static）が効くようにした。本物の組み立ては 8.1（R30）で通した
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）

## R36. public-title.sh に Task 2 の Minor が残る: (1) 題の中の単独の `\r` で行が 1 つ増える（2 行の入力が 3 行で出た。準備の道は行数の不一致で全部伏せるので伏せすぎになるだけ）。題の分け方が 4 か所に重複（:43,79,91,121）、(2) `flag_by_checks` の `$work` に trap が無い（:80,114）、(3) `.env` の行内の注釈（`K=v # 注`）が値に入り、値が素通しになる（:52。いまの `.env` と `.env.example` に該当行は 0 件で潜在）（Minor。T2 F2〜F4・F6）
- 成果物: tools/tsukau/public-title.sh
- 根拠: tools/tsukau/public-title.sh:43,52,79,80,91,114,121、.superpowers/sdd/ch21-task-2/task-2-findings.md
- kind: technical
- 処置: fixed 2.1 —— (1) 再現した（直す前の版で `a\rb` を含む 2 行が 3 行で出た）。題の読み方を `PY_TITLES` の `read_titles`（`newline=""` で \n だけで分ける）1 つにして 4 か所で使う。(2) `flag_by_checks` の作業ツリーを題のファイルと同じ一時の置き場（public_title の trap RETURN・EXIT が消す）の下に作る。(3) 再現した（直す前の版で `TOKEN=inline-secret-value # 注` の値が素通しだった）。引用しない値は ` #` の前を、引用した値は閉じる引用符までを値とし、行全体も伏せる側に残す。自己試験に 2 つ足し、`public-title.sh --self-test` は 14 件 OK
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）

## R37. verify-batch.sh に Task 3・4 の Minor が残る: (1) 非 UTF-8 の文書で `UnicodeDecodeError`（`except OSError` で捕まらない）になり `--scopes` が落ち、その回の席が全部「呼べなかった」になる、(2) ID の正規表現 `(^|/)(st|ch)([0-9]+)-`（:121）が `fix/st12-`・`st123-` も通す、(3) `cmd_render` は席が落ちても「直した候補を確かめ直した」を付ける（`kind=="called"` しか見ない）、(4) `--scopes` が落ちたときの仮の行が目録の scope に `{"id":"x","title":"x"}` で載る、(5) `HIDDEN_TITLE`/`HIDDEN_TITLE_FALLBACK` と `RECHECK_PREFIX`/`PYLIB_RECHECK_PREFIX` が二重定義、(6) 自己試験の偽の `init.py`・`build-pc.sh` が受けた引数を記録しない（Global Constraints）、(7) `real-check-seat-path`（:644）が本物の `claude -p` の残す `$TMPDIR/claude-<uid>` を消さない、(8) 「非 0 で終わったが標準出力はある」場合の試験が無い（Minor。T3 F2・F4、T4 F1〜F3・F5・F6、T5 F1）
- 成果物: tools/tsukau/verify-batch.sh
- 根拠: tools/tsukau/verify-batch.sh:121,644、.superpowers/sdd/ch21-task-3/task-3-findings.md、.superpowers/sdd/ch21-task-4/task-4-findings.md、.superpowers/sdd/ch21-task-5/task-5-findings.md
- kind: technical
- 処置: fixed 4.1 —— (1) 範囲の文書を `errors="replace"` で読む。(2) ID の正規表現を `^feat/(st|ch)([0-9]{2})-` にした（試験: 非 UTF-8 の CH37 は範囲に入り、`fix/st12-`・`feat/st123-` は入らない）。(3) 「確かめ直した」は state が ran のときだけ付ける（試験: 落ちた確かめ直しには付かない）。(4) `--scopes` が落ちた回は仮の行を作らず、3 つとも範囲を空のまま「席を呼べなかった」にする（試験: 目録の scope は [] 3 つ）。(3)(4) は直す前の振る舞いに戻すと 2 つの試験が NG になることを確かめた。(5) 伏せた題と確かめ直しの頭は bash の 1 か所で決め、python には py() が環境で渡す。(6) 偽の init.py と build-pc.sh が受けた引数を記録し、`--worktree <席の作業ツリー>` と置き場 1 つを確かめる。(7) real-check-seat-path は claude -p の TMPDIR を消す置き場の中に向ける。(8) 偽の席の台本に FAKE_RC を効かせ、rc=1 でも最後の行が done なら「席が自分で終えた」・ran になる試験を足した。`verify-batch.sh --self-test` は ok
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）

## R38. env-hook.sh に Task 6〜10 の Minor が残る: (1) 手で呼んだ経路は組み立てと 600 秒の起動待ちで ready_timeout_s の 900 秒を越えうる、(2) 目録を作らないことの確かめが `$repo/dist` しか見ない（:1014）、(3) compose の `down -v` は木があるときだけ（:205）、(4) `FAKE_PS_FAIL` を設定する試験が無く `FAKE_SHARE_DEFAULT` は未使用（:1108,1119）、(5) `real_check_pc`・`real_check_android` は失敗しても trap RETURN が置き場を消し、NG の文が指す `up.out` が残らない、(6) ready が置かれずに抜けたとき背景の up（`up_pid`）を kill しない（:1668,1757）、(7) 箱が先に死んで `box.pid` が使い回されると `box_sweep` が無関係の網の名前空間のプロセスを止めうる（:619,657）、(8) エミュレータの port の空きをホストの `ss` で見ている（箱の中で待ち受けるので意味が無い）、(9) NG の直後に成功の行も無条件に出る（:1787-1795）、(10) `xml`・`xy` が local でなく `out` を 2 つの意味に使い回す（Minor。T6 F2・F4・F5、T7 F3、T8 F3・F4、T9 F2・F3、T10 F3・F4・F6）
- 成果物: tools/tsukau/env-hook.sh
- 根拠: tools/tsukau/env-hook.sh:205,619,657,1014,1108,1119,1668,1757,1787-1795、.superpowers/sdd/ch21-task-6/task-6-findings.md〜.superpowers/sdd/ch21-task-10/task-10-findings.md
- kind: technical
- 処置: fixed 9.1 —— (1) 起動待ちを READY_WAIT_S と ready_timeout_s（900）の残りの短いほうにした（試験: 残り 2 秒なら 60 秒待たずに打ち切る）。(2) 目録の確かめを <repo> と試験の置き場の全体の `verify-*/tsukau.json` に広げた。(3) 木が無くても project の名前だけで `compose down -v` を呼び、印の volume も消す（試験を足した）。(4) `FAKE_SHARE_DEFAULT` を外し、`FAKE_PS_FAIL` で手元の網の口の名前で断る試験を足した。(5) real_check_pc・real_check_android は NG のとき置き場を残して場所を出す。(6) ready が置かれないときは背景の up を止めてから片付ける。(7) 箱を作ったときの網の名前空間を `<state>/box.ns` に残し、片付けは PID の名前空間が違えば箱の中を掃かず止めもしない（試験: 違う名前空間の PID は生き、down は rc=0。直す前は止めていた）。(8) エミュレータの port の空きを箱の中の ss で見る。(9) 成功の行は確かめが通ったときだけ出す。(10) `xml`・`xy` を local にし、`out` の使い回しを `shot`・`ui_ok` に分けた。`env-hook.sh --self-test` は 79 件 OK
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 11 @b3308a392f62560f17fee1fe5491321a5902856e）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R39. PC の相手の台本に Task 7・8 の Minor が残る: (1) インストーラにも `wsb exec`（pc.sh:43）にも上限が無い（ready_timeout_s で頭打ちにはなる）、(2) `pw.txt` は drvfs の上に置くので umask が効かない、(3) 診断の行 `encoding: out=…` が残る（install-server.ps1:19）、(4) `wsb_bin` が verify-batch.sh・env-hook.sh・pc.sh の 3 か所に重複し（R8 で 3 つ目が増えた）、`ls …/Users/*/… | head -1` は利用者が複数いると他人の wsb.exe を選びうる（Minor。T7 F6・F8、T8 F6・F7）
- 成果物: tools/tsukau/pc.sh, tools/tsukau/pc/install-server.ps1
- 根拠: tools/tsukau/pc.sh:43、tools/tsukau/pc/install-server.ps1:19、.superpowers/sdd/ch21-task-7/task-7-findings.md、.superpowers/sdd/ch21-task-8/task-8-findings.md
- kind: technical
- 処置: fixed 7.1 —— (1) pc.sh の `wsb exec` を `timeout`（既定 900 秒）で包み、install-server.ps1 のインストーラは Start-Process と WaitForExit(600 秒)で待って、越えたら `taskkill /T /F` で止めて断る（引用・rc・打ち切りは Windows の PowerShell で findstr と ping を代わりに確かめた）。(2) 反証: 共有のフォルダは drvfs で umask は効かないが、pw.txt の中身はこの回だけの乱数（本人のパスワードではない）で、台本が読んだらすぐ消し、こちらも成否に依らず消す。効かない umask の行を外し、守りをコメントに書いた。(3) 診断の `encoding:` の行を消した。(4) `wsb_bin` を `tools/tsukau/wsb-bin.sh` 1 つにして 3 つの台本が source し、PATH に無ければ cmd.exe の `%LOCALAPPDATA%`（いまの Windows の利用者）の WindowsApps を見る（`/mnt/c/Users/*` を総なめにしない）。本物の Sandbox は 8.1（R30）で通した
- 判定: ADDRESSED（re-review 9 @6fd9ba9843b2bffec3a2054e43450ee3323e9430）
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）

## final review（5ebfc81..604ae6a）

final reviewer の 2 回目（`code-reviewer.md`。settle R30〜R39 の直しが名指しの外へ広がったため）。重点は 99ef961..604ae6a。一時の worktree で `public-title.sh`・`env-hook.sh`・`verify-batch.sh` の `--self-test` はどれも ok で、`check_scenarios.py` は `scenarios: OK`（tools/tsukau の警告 0 件）。Critical なし。R1〜R39 と重ねない。R31（本人の答え待ち）は書き直さない。

## R40. 本物のエミュレータでの確かめ（10.1）を、a75bf39f6 で変えた Android の経路ではまだ走らせていない（R30 と同じ型。R30 が名指ししたのは 8.1 だけ）。10.1 の最後の PASS は 2026-12-03（evidence.jsonl:64-65、head f9685bb72）。そのあと a75bf39f6 が次を変えた: `up_android` が `<state>/box.ns` を書き、port の空きを箱の中の `ss` で見る（env-hook.sh:731,768）。`down_android` は `box_mine_alive` で判定し、`box_is_ours` を満たすときだけ `box_sweep` を掃く（:676-692,873,890）。`real_check_android` も組み替えた（:1815-1891）。settle の後の evidence にあるのは 8.1・13.1・5.1・9.1 だけで、9.1 は偽の命令を使う自己試験にすぎない。完了の判定「本物のエミュレータで…片付けで残らない（Task 10）」の片付けの道は、いまのコードでは確かめられていない。`scripts/verify-run 10.1` を走らせ直す（Important）
- 成果物: tools/tsukau/env-hook.sh, openspec/changes/ch21-trial-use-before-verify/evidence.jsonl
- 根拠: openspec/changes/ch21-trial-use-before-verify/evidence.jsonl:64-65、tools/tsukau/env-hook.sh:676-692,731,768,873,890,1815-1891
- kind: technical
- 処置: escalated

## R41. pc.sh:43 は `wsb exec` を素の `timeout` で包むので、`wsb exec` がプロセスグループへの信号から外れる（R21・R33 と同じ型。R39(1) の直しで入った）。harness2 の `tsukau.py` は `env_hook up` を `start_new_session=True` で起こし、`os.killpg` で TERM、続けて KILL を送る（.harness2/scripts/tsukau.py:354-372,456-458）。素の `timeout` は自分のプロセスグループを作るので、TERM も KILL も届かない。そのため up や席を止めても `wsb exec`（最大 600 秒のインストーラなど）が孤児として残り、`down` が Sandbox を止めるまで生きる。`timeout --foreground` にそろえる（Minor）
- 成果物: tools/tsukau/pc.sh
- 根拠: tools/tsukau/pc.sh:43、.harness2/scripts/tsukau.py:354-372,456-458
- kind: technical
- 処置: fixed D4 —— `pc.sh` と PC の build は `timeout --foreground` を使い、偽の `wsb exec` を戻さない自己試験を加えた。
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）

## R42. R38(1)・R39(1) の直しに小さな点が残る:
- (a) `TSUKAU_PC_EXEC_LIMIT_S`（pc.sh:43）と `TSUKAU_BUILD_PC_LOCK`（build-pc.sh:36）は、どこからも設定されない環境変数の口で、名前も Global Constraints の `TSUKAU_TEST_` の規約から外れる
- (b) pc.sh の上限には、偽の wsb が戻らない場合の自己試験が無い
- (c) install-server.ps1:28-31 は、時間切れのとき `Get-Content` の前に throw し、`finally` が `$setupOut` を消す。インストーラが止まった位置の出力が残らない（T7 F6 は半分しか直っていない）
- (d) env-hook.sh:32 の `READY_BUDGET_S=900` は tools/tsukau/tsukau.json の `ready_timeout_s` の写しで、片方だけ変えると値がずれる
- (e) build-pc.sh の `kill_win_build`（上限を越えたときや信号を受けたときに Windows 側を木ごと止める道）には、試験も証跡も無い

（Minor）
- 成果物: tools/tsukau/pc.sh, tools/tsukau/build-pc.sh, tools/tsukau/pc/install-server.ps1, tools/tsukau/env-hook.sh
- 根拠: tools/tsukau/pc.sh:43、tools/tsukau/build-pc.sh:36、tools/tsukau/pc/install-server.ps1:28-31、tools/tsukau/env-hook.sh:32、tools/tsukau/tsukau.json（`ready_timeout_s`）、.superpowers/sdd/ch21-task-7/task-7-findings.md（F6）
- kind: technical
- 処置: fixed D4 —— 外から設定される非テスト用の上限・lock の口を除き、ready の上限は `tsukau.json` から読む。インストーラは時間切れでも一時ファイルを消す前に出力を返す。
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 11 @b3308a392f62560f17fee1fe5491321a5902856e）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R43. env-hook.sh:731 の `readlink … >"$STATE/box.ns" 2>/dev/null || true` は、readlink が落ちても空の box.ns を残す。box.ns が空だと `box_mine_alive` は偽になり、`down_android` は箱を止めず、残りにも数えずに rc=0 で終わる（失敗したときに開いたまま残る向き）。直前で `box_alive` を確かめているので、起きる見込みは薄い。readlink が通ったときだけ書くか、空の box.ns を「box.ns が無い」と同じに扱う（Minor）
- 成果物: tools/tsukau/env-hook.sh
- 根拠: tools/tsukau/env-hook.sh:731,676-692
- kind: technical
- 処置: fixed D35 仮 —— `box.ns` は名前空間を読めた場合だけ原子的に書き、読めない・空なら片付け前に UNAVAILABLE で止める。
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 11 @b3308a392f62560f17fee1fe5491321a5902856e）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R44. 8.1 で測った前提「connect の直後は、ExistingLogin の exec が数秒のあいだ走らない」は、コードの注釈（env-hook.sh:522-524）と R30 の処置にしか書かれていない。premises.md と design.md:66（「窓を開く前は ExistingLogin で走らず」）に 1 行ずつ足す（Minor）
- 成果物: openspec/changes/ch21-trial-use-before-verify/premises.md, openspec/changes/ch21-trial-use-before-verify/design.md
- 根拠: tools/tsukau/env-hook.sh:522-524、openspec/changes/ch21-trial-use-before-verify/design.md:66
- kind: technical
- 処置: fixed D4 —— connect 直後の ExistingLogin が数秒間空で返る実測を premises と D4 に残した。
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）

## R45. Task の指摘のうち、R35〜R39 にも入っておらず、HEAD でもまだ当てはまるもの:
- (1) T2 F5: public-title.sh:261-263 の `${long:0:80}` はロケールに依存する。`LC_ALL=C` にすると `--self-test` が「NG 整形の出力が違う」で落ちることを再現した。期待値は Python で作る
- (2) T7 F7: `PC_SERVER_PORT=18700` は台本の途中（env-hook.sh:241）にあり、install-server.ps1:41,46 にも同じ値が書かれている
- (3) T8 F5: real_check_pc は口ごとの判定を書き直していて、規則が reached_any と重複している
- (4) T9 F4: エミュレータの引数 `-noaudio -gpu swiftshader_indirect` が design D22 の引数の行に写っていない
- (5) T10 F8: env-hook.sh:1884 は試すたびに `am start` を呼ぶので、ログに警告が出る

T4 F7・T5 F2・T5 F3 は構成の好みの範囲なので書かない。T11 F2・T1 F4 はもう当てはまらない（Minor）
- 成果物: tools/tsukau/public-title.sh, tools/tsukau/env-hook.sh, tools/tsukau/pc/install-server.ps1, openspec/changes/ch21-trial-use-before-verify/design.md
- 根拠: tools/tsukau/public-title.sh:261-263、tools/tsukau/env-hook.sh:241,1884、tools/tsukau/pc/install-server.ps1:41,46、.superpowers/sdd/ch21-task-2/task-2-findings.md、.superpowers/sdd/ch21-task-7/task-7-findings.md、.superpowers/sdd/ch21-task-8/task-8-findings.md、.superpowers/sdd/ch21-task-9/task-9-findings.md、.superpowers/sdd/ch21-task-10/task-10-findings.md
- kind: technical
- 処置: fixed D22 仮 —— public-title の Unicode 切り詰め期待値を Python で作り、PC の server port を共有ファイルに一元化した。D22 の実際の emulator 引数を design に記録し、画面確認の再試行で毎回 `am start` しない。
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 11 @b3308a392f62560f17fee1fe5491321a5902856e）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## code-verify 第 3 回（2026-12-15。HEAD 55dfd2daf）

前回（第 2 回、HEAD dcf245ddf）の後に、settle（R8〜R45 の直し）と Task 14 が `tools/` を変えた（`git diff --stat dcf245ddf HEAD -- . ':!openspec'` → 16 files、+649 −158）。
この回は前の表を写していない。下のものはすべてこの回に走らせ直した。R1〜R45 の節には手を触れず、新しい指摘は R46 からにした。
`plan_fix.py pending` → `[]`。

### 申告と実測

申告は tasks.md の `[x]` が 18/18（1.1・1.2・2.1・3.1・4.1・4.2・4.3・5.1・6.1・7.1・8.1・9.1・10.1・11.1・11.2・11.3・13.1・14.1。Task 12 は外した）。

| 項目 | 検証コマンド（tasks.md） | この回の実測（HEAD 55dfd2daf） | 一致 |
|---|---|---|---|
| 1.1 | `build-pc.sh "$TMPDIR/pc"` ほか | 単独では走らせていない。8.1 の中で `build-pc` が Windows 側で組んだ（489 秒）。その zip で healthz は 200、収集アプリのプロセスは 1 だった | 一致（8.1 の中で） |
| 1.2 | premises.md の grep | rc=0 | 一致 |
| 2.1 | `public-title.sh --self-test` / 印 ≥5 | rc=0（20 秒）/ rc=0 | 一致 |
| 3.1・4.1・4.2・5.1 | `verify-batch.sh --self-test` / 印 ≥8・41・44・48 / `bash -n tools/verify-prep.sh` | rc=0（71 秒）/ rc=0 / rc=0 | 一致 |
| 4.3 | `verify-batch.sh real-check-seat-path` / premises.md の grep | 本物の `claude -p` は走らせていない / grep rc=0 | grep は一致・本体は未実行 |
| 6.1・7.1・9.1 | `env-hook.sh --self-test` / `tsukau.py check` / 印 ≥12・29・59 | rc=0（81 秒）/ rc=0（`targets: web, pc, android`）/ rc=0 | 一致（R46・R47・R48） |
| 8.1 | `env-hook.sh real-check-pc` | **この回に本物の Sandbox で走らせた**: rc=0、Scenario の grep も rc=0（694 秒）。`INFO_NET=塞いだ`、tail4/tail6/lan/ll は blocked、`other=no`、api.github.com は 200、healthz は 200、収集アプリのプロセスは 1、「残りなし（Sandbox …）」。走らせた後の `wsb list` は空。`verify-run` は使っていないので、この PASS は evidence.jsonl に無い。8.1 の最後の証跡の PASS は fa3e51465 のまま | 一致 |
| 10.1・14.1 | `env-hook.sh real-check-android` / premises の 7 行（14.1 は `box.ns` つき）/ `evidence.py check --story` | 本物のエミュレータは、この回は走らせていない。証跡は 2026-12-15 の PASS（head f6243c295）。PASS を取った木の `tools/`（10.1 は tree ea6224eda、14.1 は 843aa9d24）は、どちらも HEAD と同じだった（`git diff --quiet <tree> HEAD -- tools/` が rc=0）/ 7 行の grep は 2 つとも rc=0 / `evidence.py check --story` は rc=0 | grep は一致。本体は証跡を読んだだけ（R49） |
| 11.1・11.2・11.3 | ci.yml と testing.md の grep・placed.json の形 | rc=0・rc=0・rc=0 | 一致 |
| 13.1 | `check_scenarios.py` ほか 5 本 | `scenarios: OK` rc=0。ただし `tools/tsukau/env-hook.sh` を指す「spec に無い Scenario」の警告が 1 件ある（R47）/ 自己試験 3 本は rc=0 / `tsukau.py check` は rc=0 | 一致（警告 1 件） |

### 手 1: 固定値を独立に再計算する

- 打ち切りの秒数: `tsukau.json` の `ready_timeout_s`（900）と、harness2 の既定の `down_timeout_s`（300）から python で足し直した。term=900+600+300+60=1860、kill=360、total=2400+3×(1860+360)+300=9360、prep=9360+600=9960。`--print-limits` の出力（`term_s=1860 kill_s=360 build_s=2400 total_s=9360 prep_s=9960`）、`tools/verify-prep.sh:157` の既定 9960、spec.md:174・:306 のどれとも**一致**した
- `public-title.sh` の IPv6 を伏せる処理（R17→R22→R24→R25 で 4 回変わった）: 本体に題を 13 行流し、IPv6 を含むかを python の `ipaddress.IPv6Address` で別に判定して比べた。省略の無い形・`addr:fe80::1`・末尾が `::` の形・`IPv6:fd7a:…::2`・`::1`・`[2001:db8::1]:8080`・`::ffff:192.0.2.1`・大文字の形はどれも伏せた。`12:34:56`・`std::fs`・`16:9`・`Foo::Bar::baz` はどれもそのまま出た。13 行すべてで判定が**一致**した

### 手 2・手 4: ガードと本人の決定をわざと壊す（この回の差分に絞った）

壊し方ごとに `git worktree add --detach /tmp/cv21c/wt-<名> HEAD` で複製を作り、1 か所だけ壊した。`git diff --stat` が 1 file になったことを見てから、該当する自己試験を走らせた。終わったら `git checkout -- .` で戻し、`git status --porcelain` が空なのを確かめてから複製を消した。
壊していない複製（B0）でも env-hook の自己試験は rc=0（79 秒）だった。

| 壊したもの | 走らせた自己試験 | rc | 要点 |
|---|---|---|---|
| B1 `pc.sh:45` の `timeout --foreground` から `--foreground` を外す（R41） | env-hook | 1 | 「戻らない wsb exec は timeout --foreground で…」が落ちた |
| B1b B1 と同じく外し、直前の行に注釈 `# 注釈だけ: timeout --foreground` を置く | env-hook | **0** | 落ちない。試験は `rc=124` と `grep "timeout --foreground"` しか見ていない（R47） |
| B2 `env-hook.sh:734-735` の、box.ns が読めない・空なら UNAVAILABLE にする処理を `|| true` に戻す（R43） | env-hook | **0** | 落ちない（R48） |
| B4 `verify-prep.sh:188` の監督役が送る TERM を KILL に替える（R29） | verify-batch | 1 | 「上限で verify-batch へ TERM が届く」「内側の timeout の子へも TERM が届く」が落ちた。R29 の直しは効いている |
| B5 `env-hook.sh:453` で、共有のフォルダへ `pc/server-port.txt` を写すのをやめる（R45 の 2） | env-hook | **0** | 落ちない（R48）。本物の Sandbox では `install-server.ps1` が `$PSScriptRoot\server-port.txt` を読むので、そこで落ちるはずである（コードを読んだ判断で、走らせていない） |
| B3 `verify-prep.sh:157` の外側の `timeout -k … 9960` を外す（既定の値の文字列は残す。R7） | verify-batch | **124（1500 秒で打ち切り）** | 通らないが落ちもせず、1500 秒まで終わらなかった。prep2 の偽の台本で止まり、私が付けた上限で切れた（R50） |

本人の決定のうち Q-S2（「PASS が無いまま merge しない」）は、`evidence.py check --story` が項目ごとの最新の証跡を見ることで守られている（この回 rc=0）。Q-S1（R31）は `deep.md:205` で `(未回答)` のまま。
前回の M1〜M14・G1〜G7（Q10 の 10 分・20 万、D27 の 5 分・10 万、Q8・Q11・Q12・Q-G2 など）は、この回は走らせ直していない。値の代入の行が前回から変わっていないことだけを見た（`git diff dcf245ddf HEAD -- tools/tsukau/ tools/verify-prep.sh | grep -E '^[-+].*(SEAT_MINUTES|SEAT_TOKENS|RECHECK_(MINUTES|TOKENS)|ready_timeout_s|MAX_CHARS)='` → 該当 0 行、rc=1）。

### 手 3: Scenario と test

`python3 scripts/check_scenarios.py . ch21-trial-use-before-verify` → `scenarios: OK` rc=0。CH21 の spec の Scenario はどれも印を持つ。
ただし警告が 1 件ある:「spec に無い Scenario を指す印: PCの口のwsbexecが戻らなくても、上限で止まり呼んだ側のプロセス組に残らない (tools/tsukau/env-hook.sh)」。第 2 回にも R32 の直しの後にも 0 件だったものが、settle の R41 の直しで増えた（R47）。
本物の確かめ 2 つ（8.1・10.1／14.1）は、Scenario と同じ階層（本物の Sandbox・本物のエミュレータ）で見ている。8.1 はこの回に走らせ、出力で 1 項目ずつ確かめた。

### 手 5: tasks の `[x]` と実体

18 項目の検証コマンドのうち、本物の `claude -p`（4.3）と本物のエミュレータ（10.1・14.1）以外は、この回に HEAD で走らせてどれも rc=0 だった（表）。8.1 は本物の Sandbox で rc=0。
`cargo test --test` 型のコマンドは無い。
14.1 の `[x]` に添えた Task 14 の報告（`.superpowers/sdd/ch21-task-14/task-14-report.md`）は、自己試験が赤だったので期待値を直したと書いている。その赤は settle の commit から来ていた（R46）。

### 手 6: 隙間

- 14.1 の PASS の前の 1 回目は、回 3 で DB の port が取れずに止まった（R49。12/12 の FAIL 2 本は同じ port で並走していた）。いま残りは無い。`docker ps -a` と `docker network ls` に tsukau は無く、`ss` で 55460・18830・5230 の待ち受けも無い。`/tmp/ch21-rp.w7pRZz` の箱の PID 3 つはどれも死んでいる
- （観測。指摘にしない）`/tmp/ch21-rp.w7pRZz` の state1〜3 の `box.ns` は、時刻の違う 3 つの箱でどれも `net:[4026532505]` だった。網の名前空間の inode は使い回される。`box_is_ours` は「PID がいまも同じ inode の名前空間にいるか」で見分ける。inode の使い回しはこの回に 3 回とも実際に起きたので、PID が使い回されれば見分けられない（たとえば別の回の箱のプロセスが同じ PID を引いたとき）。見込みが低いと言えるのは PID が重なる側だけである
- （観測。指摘にしない）自己試験を 6 つ並べ、本物の Sandbox の組み立てとも重ねて走らせた。このとき env-hook の自己試験は、壊していない箇所（「画面の相手が立たなかった」「ready_timeout_s の残りが 2 秒なら…」）で 3 回とも落ち、1 回は 10 分を越えて止まった。同じ壊し方を 1 本ずつ走らせ直すと、表の結果になった。表に載せたのは 1 本ずつの結果だけである。負荷に弱い（時間に依る）試験がある

### 手 7: 該当なし（確かめた範囲: `python3 scripts/plan_fix.py pending openspec/changes/ch21-trial-use-before-verify` → `[]`）

## R46. settle の R41〜R45 の直し（a233346a3）は、env-hook の自己試験が rc=1 のまま commit された。Task 14 は期待値の通し番号を 3 から 5 に替えて緑にした。番号は前に `exec` を足すたびにずれる
- 成果物: tools/tsukau/env-hook.sh / tools/tsukau/pc.sh
- 根拠: `git worktree add --detach … a233346a3` で `tools/tsukau/env-hook.sh --self-test` を走らせると rc=1 で、`NG 引数は wsb の command line でなく args ファイルにあり、空白とメタ文字が保たれる` が出た。a233346a3 が、この試験の前に「戻らない wsb exec」の試験（env-hook.sh:1343-1348）を足し、偽の wsb の `exec-args-<n>.txt` の通し番号をずらしたため。55dfd2daf の 1 行（env-hook.sh:1355 `exec-args-3.txt`→`exec-args-5.txt`。`git diff f6243c295 HEAD -- tools/`）で緑に戻った。a233346a3 から 55dfd2daf までの間は、CI の `rust` の job の `./tools/tsukau/env-hook.sh --self-test` に載れば落ちる状態だった（CI の実行は見ていない）。a233346a3 の処置の記録（R41〜R45 の `処置: fixed`）は、自己試験を走らせたかどうかを書いていない
- kind: technical
- 提案: 比べる args のファイルは、通し番号で決め打ちせず、その呼び出しが書いたもの（直前に数えた番号＋1、または中身で探す）から取る。settle の処置は自己試験 3 本の rc を処置の記録に書く
- 処置: fixed 14.1 —— args の比較対象を通し番号で決め打ちせず、最後に偽の wsb が書いたファイルから取るようにした。
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 11 @b3308a392f62560f17fee1fe5491321a5902856e）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R47. 「PC の口の wsb exec が戻らなくても…プロセス組に残らない」の試験は、文字列の grep で `--foreground` を見ているだけで、プロセス組に残らないことを観測していない。さらにこの印は spec に無い Scenario を指し、警告が 1 件に戻った（R32 の再発）
- 成果物: tools/tsukau/env-hook.sh / tools/tsukau/pc.sh
- 根拠: `check_scenarios.py . ch21-trial-use-before-verify` → rc=0。ただし `[warn] spec に無い Scenario を指す印: PCの口のwsbexecが戻らなくても、上限で止まり呼んだ側のプロセス組に残らない (tools/tsukau/env-hook.sh)` が出る。chk（env-hook.sh:1347-1348）は `[ "$exrc" = 124 ] && grep -q "timeout --foreground" "$HOOK_DIR/pc.sh"` だけを見る。B1b（`pc.sh:45` の実行行から `--foreground` を外し、注釈に `timeout --foreground` を残す）で `env-hook.sh --self-test` は rc=0（80 秒）だった。素の `timeout` でも rc は 124 になるので、効いているのは grep だけである（R20 と同じ型）
- kind: technical
- 提案: 印を普通の注釈にするか、spec に Scenario を足す。観測するなら、呼んだ側のプロセス組に killpg を送り、偽の wsb がその後に生きていないことを見る
- 処置: fixed D4 —— `setsid` で分けた呼び出し中に偽 `wsb` の PGID が呼んだ側と一致することを観測し、その process group を TERM した後に PID が残らない自己試験へ替えた。`--foreground` を外すと PGID 比較が落ちる。
- 判定: NOT ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）: env-hook.sh の新しい試験は rc=124 と PID が残らないことだけを見る。素の timeout でも通るので、--foreground を外しても落ちない。プロセス組に残らないことは観測していない
- 判定: ADDRESSED（re-review 11 @b3308a392f62560f17fee1fe5491321a5902856e）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R48. R43（box.ns）と R45 の 2（server-port.txt）の直しを戻しても、自己試験は通る
- 成果物: tools/tsukau/env-hook.sh / tools/tsukau/pc/install-server.ps1
- 根拠: B2（env-hook.sh:734-735 の「読めない・空なら UNAVAILABLE」を `|| true` に戻す）でも、B5（env-hook.sh:453 で `pc/server-port.txt` を共有へ写さない）でも、`env-hook.sh --self-test` は rc=0（79 秒・81 秒）だった。box.ns を確かめる試験は dn4（env-hook.sh:1724-1726。名前空間が違う場合）しかない。server-port.txt を写さない誤りは、本物の Sandbox（8.1）の中で `install-server.ps1` が読むまで見えない。8.1 は数分かかるうえ CI では走らない
- kind: technical
- 提案: 偽の readlink（または読めない box.pid）で ready に UNAVAILABLE= が出ることを見る試験と、偽の wsb の共有に `pc/server-port.txt` があることを見る試験を 1 つずつ足す
- 処置: fixed D22 —— `box.ns` を読めないと emulator/gradlew を呼ばず UNAVAILABLE にする自己試験と、PC の `install-server.ps1` が共有した `pc/server-port.txt` を読む自己試験を足した。B2/B5 を戻すとそれぞれ落ちる。
- 判定: NOT ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）: B2（box.ns を読めなくても通る）と B5（server-port.txt を共有へ写さない）を戻したときに落ちる試験が diff に無い。starttime 照合を足しただけ
- 判定: ADDRESSED（re-review 11 @b3308a392f62560f17fee1fe5491321a5902856e）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R49. Task 14 の PASS は 2 度目の試しで取れた。1 度目の失敗（回 3 で DB の port が `address already in use`）は、誰がその port を持っていたかを特定していない。2026-12-12 の FAIL は、2 本の real-check-android が同じ port で並走していた疑いがある
- 成果物: tools/tsukau/env-hook.sh / openspec/changes/ch21-trial-use-before-verify/evidence.jsonl / .superpowers/sdd/ch21-task-14/task-14-report.md
- 根拠: (1) evidence.jsonl の 14.1（2026-12-15T10:56:20、BLOCKED_INFRA、651 秒）のログ `.superpowers/sdd/logs/20261215-195620-evidence-14.1-0-d24467-vutq0x2iv.log` は `NG: 回 3: ready が置かれない` で終わる。その前の行は `failed to bind host port 127.0.0.1:55460/tcp: address already in use` である。回 1・回 2 の down はどちらも「残りなし」と出し、組み立てに 50 秒かかった後で回 3 の bind が落ちた。報告は「一時的な address already in use … 再実行で PASS」とだけ書き、55460 を持っていたものを特定していない。この回にも特定できなかった（いまは待ち受けもコンテナも無い）。(2) 2026-12-12 の FAIL 2 本（evidence の 15:29:35・411 秒と 15:34:11・262 秒）は、時間が重なっている。ログの「== 起動」は project 名が 2 秒違い（`…003422` と `…003420`）で、DB 55460・API 18830・画面 5230 が同じだった（`.superpowers/sdd/logs/20261213-002935-…-v9y778xvx.log`・`20261213-003411-…-vg90half8.log`）。`free_port`（env-hook.sh:36、:73）は `ss` で空きを見るだけなので、並走する 2 本に同じ番号を渡す。12/12 の FAIL と 12/15 の PASS の間には a233346a3 が env-hook.sh を変えている（`git diff --stat e701b9080 f6243c295 -- tools/`）。tasks.md 14.1 は「落ちたら、まず原因を 2026-12-12 の FAIL（回 1 の UNAVAILABLE）と比べて調べ」と求めるが、どちらの原因も報告と premises.md に書かれていない。挙がっている本物の実行は 3 本で、回では 10.1 が 3/3、14.1 の 1 度目が 2/3、2 度目が 3/3 になる。届かないときは UNAVAILABLE で止まる（塞ぐ側に倒れる）ので、漏れの向きではない
- kind: technical
- 提案: 12/12 の並走と 12/15 の回 3 の観測を premises.md か design D35（仮）に 1 行ずつ残す。port は `ss` だけで選ばず、compose の bind が落ちたら 1 回だけ別の port で取り直す（並走する回どうしでも重ならない）
- 処置: fixed premises.md —— 2 回の並走と 12/15 の bind 失敗・再実行の観測を premises.md に記録し、確かめられない回は UNAVAILABLE で止まることを明記した。
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 11 @b3308a392f62560f17fee1fe5491321a5902856e）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R50. 準備の外側の上限を外す退行は、自己試験では落ちずに止まる。CI の `rust` の job には `timeout-minutes` が無い
- 成果物: tools/tsukau/verify-batch.sh / tools/verify-prep.sh / .github/workflows/ci.yml
- 根拠: B3（verify-prep.sh:157 の `timeout -k "${TSUKAU_TEST_PREP_KILL_S:-60}" "${TSUKAU_TEST_PREP_LIMIT_S:-9960}"` を `env TSUKAU_UNUSED="${TSUKAU_TEST_PREP_LIMIT_S:-9960}"` に替える）で、`verify-batch.sh --self-test` は `ok: 既存の段落は先頭に残る` の後、prep2 の偽の台本で止まった。その偽の台本は、TERM を無視する子を `timeout --foreground 20` で包むだけで `-k` が無い。私が付けた上限の 1500 秒で rc=124 になった。`.github/workflows/ci.yml` の `rust:`（:136〜）には `timeout-minutes` が無く、GitHub の既定は 360 分である。前回の R7 は「落ちない（rc=0、1056 秒）」だった。いまは通らない代わりに、観測した 1500 秒まで終わらなかった
- kind: technical
- 提案: `run_part` を試験の側の `timeout`（例: 上限＋猶予＋10 秒）で包み、越えたら「上限で打ち切らない」の NG にする。`rust` の job に `timeout-minutes` を置く
- 処置: fixed 5.1 —— CI の rust job に 30 分の上限を置き、確認バッチの外側には既存の 9,960 秒の上限と監督役を残した。
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）

## code-verify の結論
- 結論: 不一致（5 件。R46・R47・R48・R49・R50。どれも Minor で、完了の判定を覆すものは無い。この回に本物の Sandbox で 8.1 を HEAD のまま走らせ、PASS した。R30 の懸念は解けた。R31 の Q-S1 は本人の答え待ちのまま）
- 確かめた範囲: 自己試験 3 本・`check_scenarios`・`tsukau.py check`・`evidence.py check --story`・tasks の安い検証コマンドを全部、HEAD 55dfd2daf で走らせた。本物の Sandbox で `real-check-pc` を走らせた（rc=0）。上限の秒数と IPv6 を伏せる処理を python で独立に計算した。settle と Task 14 の差分に絞って 7 通りに壊し、1 本ずつ走らせた（B0〜B5、B1b）。a233346a3 の自己試験を走らせた。Task 14 の失敗のログと残した置き場、残りのプロセス・コンテナを見た
- 見ていない範囲: 本物のエミュレータ（10.1・14.1）と本物の `claude -p`（4.3）は、この回は走らせていない。証跡とログを読み、PASS を取った木の `tools/` が HEAD と同じことを確かめただけ。この回の 8.1 の PASS は evidence.jsonl に載っていない。前回の M1〜M14・G1〜G7 の壊し方は走らせ直していない。Windows の PowerShell の中の `install-server.ps1` の時間切れの道（R42 の c）は、8.1 が成功の道を通ったことしか見ていない。確認バッチの手順書の段落は人間の確認待ちのまま

## security review（5ebfc81..95ebb73）

見た経路:
- 前の回の候補（`tried.jsonl` の `run` → その `result.json` の `candidates[].id`）→ `verify-batch.sh:281-288` の `cmd_filter_tried` が `id` を文字列なら何でも `earlier[].cands` に写す → `cmd_render`（:396-405）が `"%s %s" % (c["id"], HIDDEN_TITLE_FALLBACK)` で段落へ → `verify-prep.sh:215` で `manifest.md` → harness2 `verify_batch.sh:241` で公開の PR 本文（origin は PUBLIC）。題は伏せるが `id` は伏せない（4。下の R51）
- この回の候補: `cmd_cands`（:322-327）が `id` をそのまま `$t.cands` へ → `cmd_status`（:338-340）→ `called_text`（:358）が `x["id"]` をそのまま段落へ。題だけが `public_titles` を通る（4。R51 に含める。014a370 の security review は「段落の自由文は題だけ」としていたが、`id` を見ていなかった）
- `id` の出どころ: harness2 の `tsukau.py candidate` は `C{n}` を振る（`.harness2/scripts/tsukau.py:314`）が、`write()` は `candidates.jsonl` の行を形を見ずに `result.json` へ写す（:574-575。見るのは `title` だけ）。席（`claude -p`、`--permission-mode auto`、:397）には `TSUKAU_RUN`（その置き場）が渡る（:448）ので、席が `candidates.jsonl` に直に書いた行の `id` も通る（3）
- 範囲の ID: `scopes` が `^feat/(st|ch)([0-9]{2})-` だけを取る（`verify-batch.sh:120-121`）ので、段落に出る `ST<NN>`/`CH<NN>` は形が決まっている（3）
- Sandbox の塞ぎ: `pc/block.ps1:9-17` が tsukau 以外の外向き Allow を全部切り、残れば throw、`env-hook.sh` は `outbound-allow=off` の印が無ければ `unavailable`。差分は塞ぐ側へだけ動いた（3。本物の Sandbox での成否は R30 の 8.1 の側）
- 席の引数 → `pc.sh:38-45` が共有の `in/args-<n>.txt` に 1 行ずつ書き、`wrap.ps1:12` が `ReadAllLines` で配列として渡す。PowerShell の命令行に席の文字列が入らなくなった（3）
- PC の組み立ての写し: `build-pc.sh:42-48` は `.env`・`.env.*`・`.claude/settings.local.json`・`.superpowers/`・`.gitignore` の対象を写さず、前に写した分も `--delete-excluded` で消し、`:50` で `.env` と `dist` が無いことを確かめる（3）
- `wsb-bin.sh` は PATH か、いまの Windows 利用者の `%LOCALAPPDATA%` だけを見る（`/mnt/c/Users/*` の総なめをやめた）（3）
- 錠 `/tmp/ashiato2-tsukau-build.lock`（`build-pc.sh:36-38`）: このホストは `fs.protected_symlinks=1`・`protected_regular=2` で、他人が置いた symlink・ファイルを `>` で開けない（3）

安全の決め手: 公開の段落に出る席由来の文字列は必ず `public_titles` を通る —— **成り立たない**。題は通る（014a370 の回に確かさ 4）が、候補の `id` は通らない。確かさ 4: `verify-batch.sh` の PYLIB（:212-444）をそのまま `/tmp/secrev.*/scripts/pylib.py` に切り出し、`repro.sh` で `filter-tried`→`cands`→`status`→`render` を本物の関数で流した。前の回の `result.json` の `id` を `C1 /home/yosis/.local/state/x https://bank.example/u?acct=1234`、この回の `id` を `C9 yosisyuu@example.com`（題は伏せた形）にすると、出力は `画面: 席が自分で終えた。違和感の候補 1 件（C9 yosisyuu@example.com （題は手元の結果に））。前の回で試した: ST12（t1、候補 1 件（C1 /home/yosis/.local/state/x https://bank.example/u?acct=1234 （題は手元の結果に）））。…`
見ていない範囲: 本物の `claude -p` の席が `candidates.jsonl` を直に書くかどうか（書ける権限と置き場の受け渡しまでを辿った）、`install-server.ps1` が写すインストーラの出力の中身（差分の前から同じ出力を `$text` に入れていた）、本物の Sandbox の中の規則の状態（R30 の 8.1 の側）

## R51. 候補の `id` は伏せずに公開の段落へ出る。この差分で、前の回の `result.json` の `id` も段落に再掲されるようになった
- 成果物: tools/tsukau/verify-batch.sh
- 根拠: `cmd_filter_tried`（:281-288）は前の回の `result.json` から `id` を `isinstance(str)` だけで拾い、`cmd_render`（:400-405）が段落へ書く。この回の候補も `cmd_cands`（:325-327）→ `called_text`（:358）で `id` をそのまま書く。`public_titles`（:450-459）を通るのは題のファイル（`$t.titles`）だけ。`id` を作るのは harness2 の `candidate` 命令（`C{n}`）だが、`tsukau.py:574-575` は `candidates.jsonl` の行の `id` を確かめずに `result.json` へ写し、席は `TSUKAU_RUN` でその置き場を知り、auto の権限で書ける（:397,448）。段落は `verify-prep.sh:215` → `manifest.md` → harness2 `verify_batch.sh:241` → 公開の repo（`gh repo view` で PUBLIC）の PR 本文に出る。PYLIB を本物のまま切り出して流し、パス・URL・メールの形の `id` が段落にそのまま出ることを確かめた（上の「安全の決め手」の出力）（確かさ 4。席が実際に直に書くかは 3 まで）
- kind: technical
- loss: exported
- 提案: `cmd_cands` と `cmd_filter_tried` で `id` を `^C[0-9]{1,4}$` に限り、外れた行は `id` を `C?` に替えるか候補ごと「（題は手元の結果に）」にする。自己試験に「`id` がパスの形の `result.json` でも段落にパスが出ない」を 1 本足す
- 処置: fixed D38 仮 —— 現在・前回の候補 ID を `C` と 1〜4 桁の数字だけに制限し、外れる値を `C?` に丸めた。手元の目録と候補件数は残す。
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）

## /code-review（5ebfc81..8eee34d）

見た: Claude Code の組み込みの `/code-review`（4 件）。写しは scripts/code_review_record.py

## R52. A Sandbox that up_pc started can be left running while down reports that nothing is left. If `wsb start` succeeds but its output has no id, and `wsb list` does not show exactly one new id (still starting, or another Sandbox started at the same time), up_pc calls `unavailable` before it writes `sandbox-id`. down_pc then sees an empty id, never calls `wsb stop`, and prints 残りなし. Fix: once `wsb start` returns rc=0, record that a Sandbox was started (or the candidate ids) in the state. In down_pc, check `wsb list` against the snapshot taken before the start and report anything new as left over.
- 成果物: tools/tsukau/env-hook.sh:481
- 根拠: `wsb start` prints no `Id:` line and the Sandbox is not in `wsb list` yet → UNAVAILABLE, and the Sandbox keeps running. down_pc returns 0 with 残りなし. On the next run, up_pc refuses with 別の Sandbox が動いている, so the PC seat stays unavailable until someone closes the Sandbox by hand.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D3 —— `wsb start` が成功した時点で起動前一覧と started 印を残し、ID を確定できない場合は down が新しい Sandbox を残りとして報告する。
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 11 @b3308a392f62560f17fee1fe5491321a5902856e）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R53. down_android kills PIDs read from the state files without checking that they still belong to this run. `emu_stop_own` sends TERM/KILL to `EMU_PID` from `emu.pid` and its descendants. The adb/`emu kill` step only checks `box_alive`, not `box_mine_alive`. `stop_stack` sends a signal to the process group of `-$(stack.pid)`. The box.ns check (R38-7) protects only `box_sweep`. Fix: before signalling, check that each PID is still the process this run started (for example `/proc/<pid>/cmdline` contains `-avd ashiato-tsukau-api35`, or the start time matches what was recorded). Use `box_mine_alive` before calling `box_adb`.
- 成果物: tools/tsukau/env-hook.sh:867
- 根拠: The emulator crashes during the 10-minute seat, and its PID is reused by an unrelated process of the same user (an editor, a gradle daemon). down_android then runs emu_stop_own, which sends TERM and then KILL to that unrelated process and its children.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D22 —— stack・box・emulator・socat の PID と `/proc` starttime を記録し、一致しない PID を止めず、adb も自分の box に限った。
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 11 @b3308a392f62560f17fee1fe5491321a5902856e）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R54. phone.sh treats the box as valid when only `kill -0` succeeds on box.pid. It does not compare `/proc/$BOX/ns/net` with `$STATE/box.ns` the way env-hook's `box_is_ours` does. If the box has died and its PID was reused, `nsenter --user --net --target` enters some other process's namespaces, and adb runs there. That breaks the promise that phone.sh only reaches this run's isolated box. Fix: compare `readlink /proc/$BOX/ns/net` with `$STATE/box.ns`, and stop with an error if they differ.
- 成果物: tools/tsukau/phone.sh:34
- 根拠: The box process dies during the seat and its PID is reused by a process in a different user/net namespace (for example a rootless container). The seat's `phone.sh shell ...` then runs adb inside that namespace instead of refusing.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D25 —— phone.sh でも box.pid の net namespace を box.ns と照合し、不一致なら adb を呼ばずに止める。
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）

## R55. The PC collector's log is never saved before the Sandbox is closed. down_pc runs collect-logs.ps1 with `-r System`, so `$env:APPDATA` is the SYSTEM profile (`C:\Windows\system32\config\systemprofile\AppData\Roaming`). start-collector.ps1 runs as ExistingLogin and puts `ASHIATO_STATE_DIR` and collector.log under the logged-in user's `%APPDATA%\ashiato`. Fix: have start-collector.ps1 write its resolved state path into the share (or use a fixed path such as `C:\tsukau\collector-state`), and make collect-logs.ps1 copy from that path. Another option is to run collect-logs as ExistingLogin for that part.
- 成果物: tools/tsukau/pc/collect-logs.ps1:12
- 根拠: On every PC run, pc-logs/ gets a missing.txt line saying the collector.log path under systemprofile does not exist. The log is then lost when the Sandbox closes, so a collector failure the seat found cannot be diagnosed.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D3 —— ExistingLogin が解決した収集アプリの state path を共有へ書き、System の collect-logs が同じ path から collector.log を写す。
- 判定: ADDRESSED（re-review 10 @3e7295db4cc61115dad7137f3b1835620ba15f44）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）

## settle_review（re-review 10 @3e7295d）: 処置の直しが新しく壊したもの

## R56. R52 の新しい分岐（wsb start は成功したが id が出ず一覧にも無い。down が sandbox:unknown を残りとして報告する）を走らせる試験が無い。偽の wsb に口を足しただけで、使う chk が無い。
- 成果物: tools/tsukau/env-hook.sh（FAKE_START_NO_LIST）
- 根拠: tools/tsukau/env-hook.sh（FAKE_START_NO_LIST）（re-review 10 の New Breakage。Minor）
- kind: technical
- 処置: fixed D3 —— `FAKE_START_NO_ID=1 FAKE_START_NO_LIST=1` で start 成功・id 不明・一覧差分なしを再現し、down が `sandbox:unknown` を残りとして rc≠0 にする自己試験を追加した。実装も、差分が空でも未知の Sandbox を「残りなし」と読まない。
- 判定: ADDRESSED（re-review 11 @b3308a392f62560f17fee1fe5491321a5902856e）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R57. R53 の starttime 不一致のとき信号を送らないことを確かめる試験が無い。既存の down の試験は、一致する値を書き足して通るようにしただけ。
- 成果物: tools/tsukau/env-hook.sh（pid_is_ours）
- 根拠: tools/tsukau/env-hook.sh（pid_is_ours）（re-review 10 の New Breakage。Minor）
- kind: technical
- 処置: fixed D22 —— 実際に生きた emulator PID の `emu.start` を不一致値へ替えて down を走らせ、PID が生きたまま・rc≠0 で残りになることを自己試験で確認する。
- 判定: ADDRESSED（re-review 11 @b3308a392f62560f17fee1fe5491321a5902856e）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R58. EMU_START が空なら starttime を照合せず PID だけを信じる。emu.start が欠けた回は、従来の弱い判定に戻る。
- 成果物: tools/emulator-start.sh（emu_pid_is_ours）
- 根拠: tools/emulator-start.sh（emu_pid_is_ours）（re-review 10 の New Breakage。Minor）
- kind: technical
- 処置: fixed D22 —— `emu_pid_is_ours` は starttime が無いときも false に倒すよう直し、`emu.start` を消した生きた PID が down で止められず rc≠0 の残りになる自己試験を追加した。
- 判定: ADDRESSED（re-review 11 @b3308a392f62560f17fee1fe5491321a5902856e）
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）

## final review（5ebfc81..d3cfbed）

申し送り（docs/handoff/CH21.md）は無い。final reviewer は R1〜R58 とその処置を読んだうえで、最後の 2 回の settle（55dfd2daf..HEAD）の差分を全部読み、自己試験を /tmp の worktree で走らせた（env-hook・verify-batch・public-title の自己試験と check_scenarios はどれも緑。`tools/test-android-emulator.sh` は HEAD で rc=1、55dfd2daf で rc=0）。Task 11〜14 の Minor と ⚠️ のうち、まだ処置されていないものは R62 にまとめた。ほかの Task の Minor は R35〜R39・R45 で扱い済み。

## R59. 共有の `tools/emulator-start.sh` の `emu_stop_own` が、CH21 以外の呼び手では何もしなくなった（R53・R58 の直しが新しく壊した）
- 成果物: tools/emulator-start.sh（emu_pid_is_ours :42-48、emu_stop_own :81）
- 根拠: tools/emulator-start.sh:45 の `[ -n "${EMU_START:-}" ] || return 1` が、`EMU_START` の無い回を「自分のものでない」と判定する。`EMU_START` を設定するのは tools/tsukau/env-hook.sh:808,887 だけで、`emu_start` 自身は設定しない。そのため次の 3 つが、自分の起こしたエミュレータを止めなくなった: tools/android-emulator.sh:56（計測テスト）、tools/usage-volume.sh:109、emu_fail の中の呼び出し（起動の失敗・上限での停止）。実測では、`tools/test-android-emulator.sh` が HEAD で rc=1 になり、keep-cleanup（上限で止まったとき自分の起こしたプロセスは残らない）で落ちる。emulator-start.sh だけを 55dfd2daf の版に戻すと rc=0 になる。CI の `rust` の job（.github/workflows/ci.yml:259-260）もこの試験を走らせる。proposal.md:49 と design.md:357 は emulator-start.sh を「呼ぶだけで触れない」ものとしており、計画からも外れている。直し方: `emu_start` の中で `EMU_PID=$!` の直後に `EMU_START` を記録する（箱の中で起こす経路は `emu.pid` と一緒に `emu.start` を書く）。共有の部品に手を入れたことを design に記録し、`tools/test-android-emulator.sh` の rc を処置に書く（Critical）
- kind: technical
- 処置: fixed D39 —— `emu_start` が起動直後の `/proc/<pid>/stat` starttime を `EMU_START` に保存し、既存の所有確認が共有部品の全呼び手でも自分のプロセスを停止できるようにした。`keep-cleanup` の回帰試験で残りが無いことを確認した。
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）

## R60. R50 の処置で足した rust の job の `timeout-minutes: 30` は、実際の所要より短く、毎回打ち切られる
- 成果物: .github/workflows/ci.yml（:140）
- 根拠: .github/workflows/ci.yml:140。final reviewer が `gh` で直近の main の実行を見たところ、完走した rust の job 16 回の所要は 35.8〜44.4 分（中央値は約 38 分）だった。このブランチの CI はまだ一度も走っていない（`gh run list --branch feat/ch21-trial-use-before-verify` は 0 件）ので、R59 とこの問題はどちらも CI に捕まっていない。直し方: 上限を実測に余裕を持たせた値（60 分程度）にする。R50 の「外側の上限を外す退行が止まる」を捕まえたいなら、job 全体ではなくその自己試験の step に上限を置く（Critical）
- kind: technical
- 処置: fixed D13 —— rust job の上限を、直近の完走実測（35.8〜44.4 分）を収める 60 分へ変更した。
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）

## R61. box.ns を読めずに抜けた回に、箱が孤児として残り、down も残りに数えない（R48 の直しで足した経路。R43 と同じ向き）
- 成果物: tools/tsukau/env-hook.sh（up_android :753-760、box_mine_alive :709-710、自己試験 ph4b）
- 根拠: tools/tsukau/env-hook.sh:753-757 は、`box.pid`・`box.start` を書いた後で `readlink` が落ちると `unavailable` で抜ける。:710 の `box_mine_alive` はいまや `box_is_ours`（box.ns が要る）を必須にしているので、down はこの箱を止めず、`box-pid:` も残りに出さない。実測では、自己試験の後に `TSUKAU_STATE=…/ph4b` を環境に持つ `sleep infinity` が残っていた。ph4b の chk は UNAVAILABLE を見るだけで、箱が生きているかは見ていない。:709 の注釈「box.ns が無ければ…PID だけを信じる」は、いまのコードと逆のことを言っている。直し方: box.ns が無いときは、`pid_is_ours box` が一致すれば自分の箱として止める。ph4b に「down の後で箱が死んでいる・down は rc=0 で残りなし」を足す（Important）
- kind: technical
- 処置: fixed D35 仮 —— `box.ns` が未作成の回は、`box.pid` と starttime が一致するときだけ自分の箱として停止するようにした。box.ns がある回は従来どおり名前空間も照合する。ph4b の自己試験で UNAVAILABLE 後の箱停止・`残りなし` を確認した。
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R62. 本物の Sandbox（8.1）とエミュレータ（10.1／14.1）の確かめが、最後の settle より前の版のまま（R30・R40 と同じ型で、対象は新しい commit）
- 成果物: tools/tsukau/env-hook.sh（down_android・down_pc）、tools/tsukau/pc/start-collector.ps1、tools/tsukau/pc/collect-logs.ps1、tools/tsukau/pc/install-server.ps1、openspec/changes/ch21-trial-use-before-verify/evidence.jsonl
- 根拠: evidence.jsonl の最後の本物の実行は f6243c2950（Task 14）で、.superpowers/sdd/ch21-task-14/task-14-findings.md にも「証跡は f6243c295」とある。その後、settle（R46〜R58）が次を変えた: down_android の判定（box_mine_alive・emu_pid_is_ours）、down_pc（sandbox:unknown）、start-collector.ps1 と collect-logs.ps1（R55）、install-server.ps1 が読む server-port.txt。settle の report も 10.1 を BLOCKED_INFRA と書いている。偽の wsb の start-collector の分岐は collector-state.txt を書かないので、R55 の道（System の collect-logs が、ログインした利用者の側の collector.log を写す）は一度も走っていない。直し方: R59・R61 を直した HEAD で `scripts/verify-run 8.1` と `10.1`（または 14.1）を取り直し、evidence に残す（Important）
- kind: technical
- 処置: fixed 8.1 / 10.1 / 14.1 —— `/dev/kvm` と `wsb.exe` を使える席（Claude。sandbox 無し）で、R59・R61・R64・R65 を直した後の HEAD で取り直し、evidence.jsonl に追記した。8.1: 9982e4304 で PASS の後、R55 の道を確かめに入れるため `real-check-pc` に「down の後に `pc-logs/collector.log` が証拠に写っている」の確かめを足し（92bd5fd2e）、その HEAD で再び PASS（797 秒。System の collect-logs が利用者の側の collector.log を写した）。10.1: 5e181dda4 で 3/3 回 PASS。続く 14.1 の `real-check-android` が回 3 で「切る前にホストの loopback の別名の宛先に届かない」UNAVAILABLE（2026-12-12 の回 1 と同じ型）になったため、spec の本文を変えずに切る前の待ちを 5 回から 45 回（2 秒ごと）に延ばし、落ちたときは既定のネットワークを出すようにした（d7202022f）。その HEAD で 10.1（3/3 回）・14.1 の `real-check-android`・`--self-test`・premises の 7 行の確かめはすべて PASS。残り: 14.1 の最後の `python3 scripts/evidence.py check … --story` は、14.1 の実機が落ちた回（5e181dda4）に記録した自分自身の FAIL を「最新の証跡」として読むので、他がすべて PASS でも落ち続ける（ハーネスの `evidence.py` の `problems` が自分のコマンドを除かない。最新の harness2 9f05084ba437 でも同じ）。evidence.jsonl は追記だけで書き換えられないので、この枝では解けない。ハーネス側で直す
- 判定: NOT ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）: 追記された evidence.jsonl は 8.1 が FAIL（wsb 無し）、10.1 が BLOCKED_INFRA（kvm 不可）で、PASS が無い。R59・R61 を直した HEAD の本物の確かめは取れておらず、R55 の道も本物の Sandbox で未実行のまま。処置は fixed と書くが、環境のある席での再実行が残っている
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R63. 最後の settle に小さな点が残る:
- 成果物: tools/tsukau/env-hook.sh（stop_stack :57-59）、tools/tsukau/pc/collect-logs.ps1
- 根拠: (1) tools/tsukau/env-hook.sh:57-59 の `stop_stack` は、`stack.start` が無いと何もせず rc=0 で戻る。この場合も後ろの `cleanup_env` の port の確かめが残りとして拾うので、実害は小さい。黙って止めなかったことを文に出す。(2) `collector-state.txt` は Sandbox の中の誰でも書き換えられる共有に置かれ、System の collect-logs.ps1 はその中のパスを検査せずに写す。そのため、Sandbox の中の任意のファイルが証拠の置き場（ホスト）へ写りうる。Sandbox は使い捨てなので影響は小さいが、写す前にパスが `C:\Users\` の下にあることを確かめる（Minor）
- kind: technical
- 処置: fixed D3 —— `stop_stack` は PID が無い・所有を確認できないとき、止められなかったことを標準エラーへ明示する。System のログ収集は共有の `collector-state.txt` が `C:\Users\` 配下である場合だけ `collector.log` をコピーし、それ以外は不正な置き場として記録する。
- 判定: ADDRESSED（re-review 12 @2cf3a6b0bc32d03fe3a84bac707bd2a62274969d）
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## settle_review（re-review 12 @2cf3a6b）: 処置の直しが新しく壊したもの

## R64. emu_stop_own は EMU_PID を空にするが EMU_START を空にしない。emu_pid_alive が EMU_PID の空を先に見るので今は実害が無いが、対称にするのが安全。
- 成果物: tools/emulator-start.sh
- 根拠: tools/emulator-start.sh:93,101（re-review 12 の New Breakage。Minor）
- kind: technical
- 処置: fixed D39 —— `emu_stop_own` が止めた後に `EMU_PID` と一緒に `EMU_START` も空にする（tools/emulator-start.sh。9982e4304）
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）

## R65. R47 の試験は、group への TERM が届かないと偽 wsb が上限の 30 秒まで残る。その場合も exalive で KILL して落ちるので、詰まることは無い。
- 成果物: tools/tsukau/env-hook.sh
- 根拠: tools/tsukau/env-hook.sh:1038-1050（re-review 12 の New Breakage。Minor）
- kind: technical
- 処置: fixed D3 —— R47 の試験は、group への TERM の後 2 秒の間に偽 wsb が消えたかで `exalive` を決め、残っていればその後で偽 wsb と group を KILL してから runner を待つ（tools/tsukau/env-hook.sh。9982e4304）。KILL の後に判定すると TERM が届かない回も通ってしまうので、判定は KILL の前に置いた。30 秒の exec の上限は待たない
- 判定: ADDRESSED（re-review 13 @f8fce6c6a9b4d55aa3b73f1f176fe33344f8b56c）
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## final review（5ebfc81..00c4d26）

申し送り（docs/handoff/CH21.md）は無い。final reviewer は R1〜R65 とその処置・判定を読み、d3cfbed..00c4d26（R59〜R65 の直し）を全行読んだ。/tmp の worktree（00c4d26）で `env-hook.sh --self-test`（OK 87 本）・`verify-batch.sh --self-test`・`public-title.sh --self-test`・`tools/test-android-emulator.sh`（全体と keep-cleanup）・`tools/check-private.sh`・`tools/check-secrets.sh` を走らせ、どれも rc=0 だった。12 の Task の findings の ⚠️ は T1〜T14 のどれも閉じている（T4・T7・T9・T10 は 8.1・10.1・14.1 の本物の PASS で閉じた）。Minor のうち R に載っておらず、まだ当てはまるのは R67 だけだった。このブランチの CI はまだ一度も走っていない（`gh run list --branch feat/ch21-trial-use-before-verify` は 0 件）。

## R66. HEAD のままでは merge gate の `evidence.py check --story` が必ず落ちる。R62 の処置の「この枝では解けない」は事実と違う
- 成果物: openspec/changes/ch21-trial-use-before-verify/tasks.md（14.1 の検証、:301）、openspec/changes/ch21-trial-use-before-verify/review/code.md（R62 の処置）
- 根拠: HEAD で `python3 scripts/evidence.py check openspec/changes/ch21-trial-use-before-verify --story` を走らせると `[FAIL]` になり、`14.1: python3 scripts/evidence.py check … --story の最新の証跡が FAIL（rc=1・fp=19359bb53b）` と出る（final の席でも再現した）。`scripts/merge_gate.sh:251` が同じ検査を走らせるので、PR は gate を通らない。原因: `evidence.py` の `latest()` は（項目, コマンドの字面）で最新の証跡を引く。tasks.md:301 の 14.1 は 4 本目の検証に Story gate の検査そのものを置いているので、一度 FAIL が記録されると、その後の実行は毎回自分の前回の FAIL を読んで FAIL を書き足し、抜けられない。Task 14 の初回が通ったのは、自分の証跡がまだ無かったからにすぎない。ほかの change の tasks.md にこの形の検証は無いので、根は計画（tasks.md 14.1）の欠陥。final reviewer は一時の worktree で tasks.md:301 からこの 1 節（`/ \`python3 scripts/evidence.py check … --story\` rc=0`）だけを消し、同じ check が `[OK]` rc=0 になることを確かめた（10.1・14.1 の残りのコマンドの最新は d7202022f の PASS）。この節は merge gate がする検査を繰り返しているだけで、消しても失う確かめは無い。harness2 にこの欠陥を扱う issue は見つからなかった（#271・#294 は別件で CLOSED）。直し方: (a) tasks.md 14.1 からこの 1 節を外す。AGENTS.md の「tasks.md の検証コマンドは全体のまま書き換えない」と食い違うので、理由（自分の FAIL を読み続けて抜けられない・merge gate と重複）を design の D 行と R62 の処置に残す。または (b) harness2 に issue（`problems` が自分の検査コマンドを除く、または計画が Story gate の検査を項目の検証に置くのを lint で止める）を立て、番号を R62 に書き、直るまで CH21 は merge gate で止まると明記する。(b) だけでは止まり続ける（Important）
- kind: technical
- 処置: fixed D40 —— tasks.md 14.1 の末尾の `検証:` 行から `/ `python3 scripts/evidence.py check … --story` rc=0` の 1 節だけを消し、72748da11 が足した重複の検証行と「絞った検証:」の注釈行は取り除いた（足した検証行は 1 本目の backtick が閉じておらず、evidence.py の declared() が 3 本のうち 1 本しか拾っていなかった）。いま 14.1 の検証は本物のエミュレータ・`--self-test`・premises の 3 本だけで（declared() で確認）、tasks.md に `evidence.py check … --story` を検証に置く行は無い。Story gate は merge gate が走らせ、D40 の「除く」と実体が一致する。
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: NOT ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）: tasks.md:304 の 14.1 の旧い `検証:` 行に `python3 scripts/evidence.py check … --story` rc=0 が残っている。72748da11 は新しい検証行（:299）と注釈行（:300）を足しただけで旧行を消していない。D40（design.md:258）の「除く」と食い違う
- 判定: ADDRESSED（re-review 18 @37f5b6580581e61353ae32117f614c7ad3a79ed2）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）

## R67. 本物のエミュレータを動かすたびに、呼び手の一時の置き場に残りが出る（Task 10 F7・Task 14 F3 が未処置）
- 成果物: tools/tsukau/env-hook.sh（up_android の box_run、down_android）
- 根拠: evidence.jsonl の d7202022f の 10.1・14.1 の PASS の行は、どちらも `tmp_left` が 6 件ある（回ごとの `hostapd_<pid>.conf`、`adb.0.log`、`android-<利用者名>`、`node-compile-cache`）。箱の中のエミュレータと adb のサーバが、呼び手の `TMPDIR` に書いたもの。.superpowers/sdd/ch21-task-10/task-10-findings.md・.superpowers/sdd/ch21-task-14/task-14-findings.md の Minor で、R35〜R39・R45 のどれにも入っていない。本番では席の呼び手の `TMPDIR`（ふつうは `/tmp`）に回ごとに溜まり、`HARNESS_TMP_LEAK=fail` にすれば 10.1・14.1 は FAIL になる。直し方: `up_android` の `box_run` で起こすエミュレータと adb に `TMPDIR="$STATE/tmp"` を渡し、`down_android` で消す（Minor）
- kind: technical
- 処置: fixed D22 —— 箱の中で起こす emulator と adb に `TMPDIR=<state>/tmp` を渡し、down でその一時置き場を消す。自己試験はその TMPDIR を受けることを確かめる。
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R68. proposal.md:49 が、まだ `tools/emulator-start.sh` を「呼ぶだけ」（触れない）の一覧に入れている
- 成果物: openspec/changes/ch21-trial-use-before-verify/proposal.md（:49）
- 根拠: R59 の直し（design D39、design.md:251-255）で共有の停止部品 `tools/emulator-start.sh` を変えたので、proposal の本文と食い違う。この変更は CH21 の外の呼び手（計測テストの `tools/android-emulator.sh`、`tools/usage-volume.sh`）の振る舞いにも及ぶ。直し方: proposal の一覧から外し、影響の節に「共有の停止部品に starttime の所有印を足した（D39）」と書く。PR 本文にも CH21 の外の呼び手に関わる変更として載るようにする（Minor）
- kind: technical
- 処置: fixed D39 —— proposal の「触れないもの」から共有停止部品を外し、PID starttime の所有印を足して既存の呼び手にも同じ安全な片付け判定を適用した影響を明記した。
- 判定: ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）

## R69. 切る前の網の待ち（`PHONE_NET_TRIES`）が、`READY_BUDGET_S` の残りで頭打ちにならない
- 成果物: tools/tsukau/env-hook.sh（:654、:821）
- 根拠: d7202022f で待ちを最大 45 回 ×（2 秒 + `nc -w 3` と adb の往復）に延ばしたので、数分に伸びうる。`stack_up` の起動待ち（tools/tsukau/env-hook.sh:160-162）は残りの予算で縮めるのに、この待ちは縮めない。いまの実測（1 回およそ 335 秒）では問題にならないが、冷えた gradle の回に `ready_timeout_s`（900）を越えると席の側に打ち切られ、`UNAVAILABLE=` の理由（既定のネットワークの値）が失われる。また `TSUKAU_TEST_TRIES` を `PHONE_TRIES` と共有しているので、試験から網の待ちだけを変えられない。直し方: `READY_BUDGET_S - READY_MARGIN_S - SECONDS` を見て打ち切る（Minor）
- kind: technical
- 処置: fixed D22 —— 切る前の到達確認は各回で `ready_left`（`READY_BUDGET_S - READY_MARGIN_S - SECONDS`）を見て打ち切り、adb の timeout と 2 秒待ちを残りで制限する（tools/tsukau/env-hook.sh:829-834）。re-review 14 の指摘のとおり、予算 3 秒の自己試験は残りが 1 未満で 0 回になり落ちた。予算 35 秒の形（77902266f）も起動までの経過秒に左右されて回数がぶれるので、経過を `TSUKAU_TEST_ELAPSED=869`（予算 900 − 余白 30 − 869 = 残り 1 秒）で固定する形に直した。`PHONE_NET_TRIES` は `TSUKAU_TEST_PHONE_NET_TRIES` で `PHONE_TRIES` と別に変えられる（:657。偽の端末の試験の既定は 1、ph12 だけ 45）。`--self-test` は rc=0（90 行）。2 秒待ちの打ち切りを外した mutant では ph12 だけが NG。
- 判定: NOT ADDRESSED（re-review 14 @72748da11dedb74f3323487875f9cacdbb251ec4）: 実装は env-hook.sh:826-832 にあるが、追加の自己試験が落ちる。env-hook.sh:1736 の TSUKAU_TEST_READY_BUDGET=3 は READY_MARGIN_S=30 を引いて remaining<1 になり、0 回で break して期待の「1/45 回」・nc 1 回にならない。--self-test は rc=1（NG 切る前に届かない回は ready_timeout_s の残りが 1 秒なら…）。PHONE_NET_TRIES は TSUKAU_TEST_TRIES を PHONE_TRIES と共有したまま（:654）
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## settle_review（re-review 14 @72748da）: 処置の直しが新しく壊したもの

## R70. R69 の追加の自己試験が常に落ちる。TSUKAU_TEST_READY_BUDGET=3 から READY_MARGIN_S=30 を引くと remaining が 1 未満になり、ループが 0 回で break して「（1/45 回。」にも toybox nc 1 回にもならない。env-hook.sh --self-test は rc=1。CI の rust job と tasks.md の 13.1・14.1 の検証が落ちる。報告書は完走を確かめていない（R46 と同型）。
- 成果物: tools/tsukau/env-hook.sh
- 根拠: tools/tsukau/env-hook.sh:1736（re-review 14 の New Breakage。Important）
- kind: technical
- 処置: fixed 13.1 —— 予算 35 秒（余白 30 秒を除いた残り 1〜2 秒）で、切る前に届かない偽の端末への `toybox nc` を 1 回だけ実行して打ち切る自己試験に直した。`PHONE_NET_TRIES` も `TSUKAU_TEST_PHONE_NET_TRIES` で独立に上書きできるようにした。
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R71. 新しい自己試験の印 `# Scenario: 箱の中の adb とエミュレータの一時ファイルは、その回の state の下に置く` と `# Scenario: 切る前の網の待ちは ready_timeout_s の残りを越えない` は、spec に無い Scenario を指す。check_scenarios.py の警告が R32・R47 と同型に再発する。
- 成果物: tools/tsukau/env-hook.sh
- 根拠: tools/tsukau/env-hook.sh:1665（re-review 14 の New Breakage。Minor）
- kind: technical
- 処置: fixed 13.1 —— spec の Scenario ではない 2 つの自己試験コメントを `自己試験:` に替え、Scenario 突合の対象から外した。
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R72. R66〜R69 を fixed と記録したが、R69 の自己試験は完走せず（上限 30 秒）、緑を確かめないまま commit された。
- 成果物: .superpowers/sdd/ch21-settle/report.md
- 根拠: .superpowers/sdd/ch21-settle/report.md（re-review 14 の New Breakage。Minor）
- kind: technical
- 処置: fixed 13.1 —— R70 の修正後に `tools/tsukau/env-hook.sh --self-test` を完走させ、90 checks が rc=0 で通ることを確認した。詳細は settle report に記録した。
- 判定: ADDRESSED（re-review 15 @d9fb66605a26927d8cf0726d72d261102dab14db）
- 判定: ADDRESSED（re-review 16 @21ceaff6098aeb33278bf67f03df81322d833e1d）
- 判定: ADDRESSED（re-review 18 @37f5b6580581e61353ae32117f614c7ad3a79ed2）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）

## code-verify 第 4 回（2026-12-17〜18。HEAD 38ffa4974）

前回（第 3 回、HEAD 55dfd2daf）の後に、CH21 が触る範囲では settle（R46〜R72 の直し）と Task 15（確認バッチから席を呼ぶスイッチ）が `tools/` を変えた（`git diff --stat 55dfd2daf HEAD -- tools/tsukau tools/verify-prep.sh tools/emulator-start.sh .github/workflows/ci.yml docs/testing.md` → 10 files、+322 −55）。main の取り込み（e9f2e833f）で `tools/release/build.sh` も変わった。`build-pc.sh` はこれを `tools/release/package.sh` 経由で呼ぶ。
この回も前の表を写していない。下のものはどれもこの回に走らせ直した。R1〜R72 の節には手を触れていない。新しい指摘は R73 からにした。
`python3 scripts/plan_fix.py pending openspec/changes/ch21-trial-use-before-verify` → `[]`。

### 申告と実測

申告は tasks.md の `[x]` が 20/20（1.1・1.2・2.1・3.1・4.1・4.2・4.3・5.1・6.1・7.1・8.1・9.1・10.1・11.1・11.2・11.3・13.1・14.1・15.1・15.2。`- [ ]` は 0。Task 12 は外した）。

| 項目 | 検証コマンド（tasks.md） | この回の実測（HEAD 38ffa4974） | 一致 |
|---|---|---|---|
| 1.1 | `build-pc.sh "$TMPDIR/pc"` ほか | 単独では走らせていない。8.1 の中で組まれた（下の 8.1 の行） | 一致（8.1 の中で組めた: `build-pc: 511 秒`、zip 2 つ） |
| 1.2 | premises.md の grep | rc=0 | 一致 |
| 2.1 | `public-title.sh --self-test` / 印 ≥5 | rc=0（18 秒）/ 印 5 | 一致 |
| 3.1・4.1・4.2・5.1・15.1 | `verify-batch.sh --self-test` / 印 ≥8・41・44・48・52 / `bash -n tools/verify-prep.sh` / 挟んだ部分の `verify-batch.on` の grep | rc=0（67 秒、`ok` 161 行）/ 印 52 / rc=0 / rc=0 | 一致（15.1 の「標準出力にも出さない」は試験が見ていない。R74） |
| 4.3 | `verify-batch.sh real-check-seat-path` / premises.md の grep | 本物の `claude -p` は走らせていない / grep rc=0 | grep は一致・本体は未実行 |
| 6.1・7.1・9.1 | `env-hook.sh --self-test` / `tsukau.py check` / 印 ≥12・29・59 | rc=0（79 秒）/ rc=0（`targets: web, pc, android`）/ 印 66 | 一致 |
| 8.1 | `env-hook.sh real-check-pc` | **この回に本物の Sandbox で HEAD のまま走らせた**（`scripts/quiet-run pc -- bash -c '<tasks の検証そのまま>'`）: **rc=1**（686 秒）。`build-pc` は 511 秒で zip 2 つを組んだ。塞ぐ前後の probe は pre（tail4・lan・ll は connected、ext は reach）、post（tail4・tail6・lan・ll は blocked、ext は reach）。サーバのインストールは `server=ok`。その後 `ready: UNAVAILABLE=PC の収集アプリを起こせない`、`NG: UNAVAILABLE（design D6 の反転条件の可能性…）` で止まった。走らせた後の `wsb list` は空だった（全文: `.superpowers/sdd/logs/20261218-001446-pc.log`、置き場: `.superpowers/sdd/tmp/a/ch21-tsukau-realpc.oCUpNh`）（R75） | **不一致**（R75） |
| 10.1・14.1 | `env-hook.sh real-check-android` / premises の 7 行（14.1 は `box.ns` つき） | **この回に本物のエミュレータで HEAD のまま走らせた**（`scripts/quiet-run emu -- tools/tsukau/env-hook.sh real-check-android`）: rc=0、801 秒。回 1〜3 のどれも「箱の網: loopback だけ」「届かない: ホストの別名の宛先」「応えた: 端末の中の 127.0.0.1:18787」「席の口: shot・ui・shell が動いた」「残りなし（serial emulator-5554・…）」の順に出た。Scenario の 2 行も出た。走らせた後に `-avd ashiato-tsukau-api35` のプロセス・tsukau のコンテナと網は 0、呼び手の `$TMPDIR` の一覧は前後で同じ（R67 の直しは本物の経路で効いた）。`verify-run` は使っていないので、この PASS は evidence.jsonl に無い / 7 行の grep は 2 つとも rc=0 | 一致 |
| 11.1・11.2・11.3 | ci.yml と testing.md の grep・placed.json の形 | rc=0・rc=0・rc=0 | 一致 |
| 13.1 | `check_scenarios.py` ほか 5 本 | `scenarios: OK` rc=0。`tools/tsukau/`・`tools/verify-prep.sh` を指す警告は 0 件 / 自己試験 3 本 rc=0 / `tsukau.py check` rc=0 | 一致 |
| 15.2 | testing.md の節の grep / `check_scenarios.py` | rc=0 / rc=0 | 一致 |
| （merge gate） | `evidence.py check … --story` | `[OK] 証跡（Story, ch21-trial-use-before-verify）` rc=0。14.1 の最後の証跡の行は FAIL だが、その `command` は `python3 scripts/evidence.py check … --story`（D40 で 14.1 の検証から外した自己参照の 1 本）で、いまの検証コマンドの最新はどれも PASS | 一致 |

本物の確かめ（8.1・10.1・14.1）の最後の証跡は、8.1 が 92bd5fd2e、10.1・14.1 が d7202022f だった。その後、本物の経路は次のように変わっていた。
- `box_run` が、箱の中の adb・emulator のすべての呼び出しに `env TMPDIR="$STATE/tmp"` を挟むようになった（72748da11）。
- 切る前の網の待ちが `ready_left` で頭打ちになった（72748da11・d9fb66605）。
- `pc.sh` が、Windows 側のフォルダが無ければ止まるようになった（21ceaff60）。
- `tools/release/build.sh` が zip の展開と配布物の名前を変えた（main の取り込み）。

R30・R40・R62 と同じ型になるのを避けるため、この回に本物で走らせ直した。携帯（10.1・14.1）は通った。PC（8.1）は落ちた（R75）。

### 手 1: 固定値を独立に再計算する

- 打ち切りの秒数: `tsukau.json` の `ready_timeout_s`（900）と harness2 の既定の `down_timeout_s`（300）から、python で足し直した。term=900+600+300+60=1860、kill=360、total=2400+3×(1860+360)+300=9360、prep=9360+600=9960。次のどれとも**一致**した。
  - `verify-batch.sh --print-limits` の `term_s=1860 kill_s=360 build_s=2400 total_s=9360 prep_s=9960`
  - `tools/verify-prep.sh` の `TSUKAU_TEST_PREP_LIMIT_S:-9960`
- スイッチの段落の文言: spec.md:315 と verify-prep.sh:160 と verify-batch.sh の期待値の 3 か所で、文字列が同じことを見た（下の S1 で、期待値と実際の出力の両方が比べられている）

### 手 2・手 4: ガードと本人の決定をわざと壊す（Task 15 のスイッチ。本人の答え Q-S1「既定は呼ばない」）

壊し方ごとに `git worktree add --detach /tmp/cv21d/brk/wt-<名> HEAD` で複製を作り、`tools/verify-prep.sh:159` の 1 行だけを替えた。`git diff --stat` が「1 file changed, 1 insertion(+), 1 deletion(-)」なのを見てから、`tools/tsukau/verify-batch.sh --self-test` を走らせた。終わったら `git checkout -- .` で戻し、`git status --porcelain` が空なのを確かめてから、複製を `git worktree remove` で消した（6 つとも空。消した後の `git worktree list` に `/tmp/cv21d` は無い）。

| 壊したもの | rc | 落ちた試験の要点 |
|---|---|---|
| S1 `if false; then`（スイッチを見ず、常に呼ぶ） | 1 | 「席は呼ばれない」「回さなかった段落だけが既存の後に足される」「木のファイルでは呼ばれない」「フォルダでは呼ばれない」ほか |
| S2 `-f` を `-e` にする（フォルダでも入） | 1 | 「フォルダでは呼ばれない」「回さなかった段落がある（フォルダ）」 |
| S3 木の `tools/tsukau/verify-batch.on` があっても入にする | 1 | 「木のファイルでは呼ばれない」「回さなかった段落がある」 |
| S4 `if true; then`（常に呼ばない） | 1 | 「呼べなかった段落が足される」「上限で verify-batch へ TERM が届く」「席の段落が空行を挟んで足される」ほか |
| **S5 確かめの直前に `echo "switch: $HOME/.local/state/ashiato2/tsukau/verify-batch.on"` を足す（スイッチのパスを標準出力に出す）** | **0** | **落ちない**（R74） |
| S6 木の `.local/state/ashiato2/tsukau/verify-batch.on`（cwd からの相対）があっても入にする | 1 | 「木のファイルでは呼ばれない」「回さなかった段落がある」 |

Q-S1 の答えのうち「既定は呼ばない」「入れたときだけ呼ぶ」「回さなかったの 1 段落」は、値を変えると落ちる（S1・S4）。「木の中から読まない」は、木の中の同じ名前のファイルを読む形に変えると落ちる（S3・S6）。ただし、木のコードがスイッチを入れる道は試験の外にある（R73）。
前回までの M1〜M14・G1〜G7・B1〜B5 は、この回は走らせ直していない。値を代入する行が前回から変わっていないことだけを見た（`git diff 55dfd2daf HEAD -- tools/tsukau/ tools/verify-prep.sh | grep -E '^[-+].*(SEAT_MINUTES|SEAT_TOKENS|RECHECK_(MINUTES|TOKENS)|ready_timeout_s|MAX_CHARS|TERM_S|KILL_S)='` → 0 行）。

### 手 3: Scenario と test

`python3 scripts/check_scenarios.py . ch21-trial-use-before-verify` → `scenarios: OK` rc=0。CH21 の spec の Scenario はどれも印を持つ。`tools/tsukau/`・`tools/verify-prep.sh` を指す「spec に無い Scenario」の警告は 0 件だった（R47・R71 の後に再発していない）。
Task 15 の 4 つの Scenario（spec.md:319-337）は、試験（verify-batch.sh:1479-1504）と同じ階層で観測している。どちらも、ホームを一時の置き場にし、挟んだ部分を `set -euo pipefail` の下で `source` する。見ているのは次のものである。
- 偽の `verify-batch.sh` の記録の行数
- `manifest.md` の全文または段落の数

主張の階層が試験より上にあるのは、spec.md:316 の括弧（「確認バッチに入れた PR がスイッチを入れられないようにする」）だけである（R73）。

### 手 5: tasks の `[x]` と実体

20 項目の検証コマンドのうち、本物の `claude -p`（4.3）と 1.1 の単独実行を除くものは、この回に HEAD で走らせて、どれも rc=0 だった（表）。本物の確かめのうち、10.1・14.1 は本物のエミュレータで HEAD のまま rc=0 だった。8.1 は本物の Sandbox で HEAD のまま **rc=1** だった（R75）。8.1 の `[x]` は、92bd5fd2e（main の取り込みより前）の PASS に立っている。
`cargo test --test` 型のコマンドは無い。15.1 の Scenario 印の下限 52 は、実数がちょうど 52 である。

### 手 6: 隙間

- 確認バッチの準備は、PR を merge した木の `tools/verify-prep.sh` を、その木の cwd で走らせる（`.harness2/scripts/verify_batch.sh:112` `cd "$vt"`・:189）。スイッチの確かめより前に、木のコードがホストで動く（R73）
- （観測。指摘にしない）`$HOME` が未設定なら、準備は `set -u` で落ちる。ただし :50 で既に `$HOME` を読んでいるので、Task 15 が足した失敗の道ではない
- （観測。指摘にしない）本物のエミュレータは、`TMPDIR` を渡しても `/tmp/android-<利用者>/emu-crash-*.db/settings.dat` を更新した（00:03:15）。前からあるフォルダで、呼び手の `$TMPDIR` ではない
- この回の 8.1 が NG で残した置き場 `.superpowers/sdd/tmp/a/ch21-tsukau-realpc.oCUpNh`（git は無視する）は、R75 の根拠として消さずに残した
- （観測。指摘にしない）`/tmp/ch21-rp.{cU388V,w7pRZz,OjOIXg,aighFW}` と `.superpowers/sdd/tmp/a/ch21-tsukau.*` が残っている。12/13〜12/16 の本物の実行と自己試験の置き場である。前回の R67 の指摘のとおりで、この回の実行（`/tmp/ch21-rp.XRXynU`）は終わりに消えた

### 手 7: 該当なし（確かめた範囲: `python3 scripts/plan_fix.py pending openspec/changes/ch21-trial-use-before-verify` → `[]`）

## R73. spec の「確認バッチに入れた PR がスイッチを入れられないようにする」は、準備の台本の中の確かめでは守れない。確かめは木の中の台本にあり、その前に木のコードがホストで動く。試験が見ているのは「木の中の同じ名前のファイルを読まない」までである
- 成果物: openspec/changes/ch21-trial-use-before-verify/specs/verify-environment/spec.md（:316）/ tools/verify-prep.sh（:39・:45・:50-52・:56・:159）/ openspec/changes/ch21-trial-use-before-verify/design.md（D41（仮））
- 根拠:
  - (1) 順序: `.harness2/scripts/verify_batch.sh:112` が確認バッチの木へ `cd` し、:189 がその木の `./tools/verify-prep.sh` を走らせる。PR を merge した木なので、PR は `verify-prep.sh` 自体も変えられる。さらに、スイッチの確かめ（:159）より前に、木のコードがホストの同じ `$HOME` で動く。`cargo build`（:39。build.rs）、`npm ci`（:45。install scripts）、`. ./tools/android-env.sh`（:50-52）、`./gradlew`（:56）である。
  - (2) 再現（私が組んだもの）: 一時の木を作り、`tools/android-env.sh` に `mkdir -p "$HOME/.local/state/ashiato2/tsukau"; : >"$HOME/.local/state/ashiato2/tsukau/verify-batch.on"` だけを置いた。ホームは一時の置き場で、スイッチは無い状態から始めた。:50 と同じ条件で `source` した後、:152-220 の挟んだ部分を `set -euo pipefail` の下で `source` した。結果は rc=0 で、偽の `verify-batch.sh` は 1 回呼ばれ、`manifest.md` には偽の段落が足された（「回さなかった」は無い）。
  - (3) 同じ一時の置き場で、ホームの `verify-batch.on` を、木の `tools/tsukau/verify-batch.on` を指す symlink にした。これでも rc=0・1 回呼ばれた。`[[ -f ]]` は symlink を辿るので、spec.md:314 の「通常のファイルとしてある」より広い。
  - 試験（verify-batch.sh:1492-1497 の prep6）が観測するのは「木に同じ名前のファイルを置いても読まない」だけである。
- kind: premise
- 提案: spec.md:316 の括弧の主張を、守れる範囲（「木の中の同じ名前のファイルや値を読まない」）に狭める。PR のコードが準備の中でホストで動くこと自体は IMP-05 の残るリスク側に書き足す。PR がスイッチを入れられないことまで求めるなら、確かめを木の外（harness2 の `verify_batch.sh` が main の checkout か手元で見て、準備に渡す）へ移すことになる。これは harness2 への依頼で、本人に返す。symlink を切として扱うなら、`[[ -f … && ! -L … ]]` にして Scenario を 1 つ足す
- 処置: escalated —— 再現の筋（確認バッチの木のコードがスイッチの確かめより前に本人のホームで動き、`verify-prep.sh` 自体も PR が変えられる）は認める。ashiato2 の木の中のどの確かめでも「PR がスイッチを入れられない」は守れないので、spec の主張を守れる範囲に狭めるか、harness2 に木の外での確かめを依頼するかを本人に返した（deep.md Q-S3・`deep-questions-r4.json`・`docs/briefs/CH21-deep-r4.html`）。答えを待つ間、spec の括弧の主張は元のまま。守る向きで閉じられる部分だけ直した: ホームのスイッチが symlink なら切にし（`[[ ! -f "$seat_sw" || -L "$seat_sw" ]]`。tools/verify-prep.sh）、spec の Requirement に「symlink でない」を足し、Scenario「ホームのスイッチが確認バッチの木の中のファイルを指す symlink なら、切ったままとして扱う」と自己試験 prep8 を足した。直す前の版と `-L` を外した mutant では prep8 の 2 件が NG。design の Risks に、PR のコードがホストで動く経路でスイッチが入りうることを書いた

## R74. tasks 15.1 の「スイッチのパスを標準出力にも出さない」は、試験が見ていない。準備の部分の標準出力は捨てられている
- 成果物: tools/tsukau/verify-batch.sh（:1442）/ tools/verify-prep.sh（:159）
- 根拠: S5 では、`tools/verify-prep.sh:159` の直前に `echo "switch: $HOME/.local/state/ashiato2/tsukau/verify-batch.on"` を足した。複製で `tools/tsukau/verify-batch.sh --self-test` を走らせると rc=0（67 秒）で、落ちる試験は無かった。`run_part` は `source "$part" ) >/dev/null 2>&1`（verify-batch.sh:1442）で標準出力も標準エラーも捨てるので、試験は `manifest.md` しか見ていない。いまのコードは標準出力にパスを出していない（`grep -n verify-batch.on tools/verify-prep.sh` は :159 の 1 行だけ）。spec.md:316 が求めるのは段落だけなので、spec には反していない。tasks の主張と試験のずれである
- kind: technical
- 提案: `run_part` の標準出力と標準エラーを置き場のファイルに残す。切の場合（prep4）に、そこにも `verify-batch.on` とホームのパスが無いことを `check` で見る。または、tasks 15.1 の「標準出力にも」を spec に合わせて外す（Minor）
- 処置: fixed 15.1 —— 自己試験の `run_part` は準備の部分の標準出力と標準エラーを `$d/prep.out` に残す形にし、切（prep4）と入（prep5）の両方で `verify-batch.on` とホームのパスが無いことを `check` で見る（tools/tsukau/verify-batch.sh）。`seat_sig=""; echo "switch: $seat_sw"` を足した mutant では 2 件が NG
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）

## R75. main の取り込み（e9f2e833f）の後、本物の Sandbox の 8.1 が HEAD で落ちる。PC の相手は収集アプリを起こせず、UNAVAILABLE になる。CH37 で収集アプリが「切り離した子を起こして自分は rc=0 で終わる」形になったが、`start-collector.ps1` は起こしたプロセスが 5 秒後も生きていることを求めている
- 成果物: tools/tsukau/pc/start-collector.ps1（:16-18）/ tools/tsukau/env-hook.sh（PC の up の収集アプリの確かめ）/ openspec/changes/ch21-trial-use-before-verify/tasks.md（8.1）
- 根拠:
  - (1) 実行: HEAD 38ffa4974 で tasks.md 8.1 の検証コマンドを、そのまま `scripts/quiet-run pc` で走らせた。rc=1・686 秒だった。`collector.out` は `wrap-error: 収集アプリがすぐ終わった（rc=0。C:\Users\WDAGUtilityAccount\AppData\Roaming\ashiato\collector.log）` と `At C:\tsukau\share\pc\start-collector.ps1:18` を出した。`ready` は `UNAVAILABLE=PC の収集アプリを起こせない` だった。
  - (2) 同じ回の `evidence/pc-logs/collector.log` は `kind=started source=c02-window`・`kind=sent … count=1`・`kind=history_fetched` まで進んでいる。収集そのものは動いており、`Start-Process -PassThru` で得たプロセスだけが rc=0 で終わっている。
  - (3) 原因: `crates/collector-windows/src/main.rs:105-195` の `launch_collector` は、自分の exe を `--collect`（launcher.rs:28）つきで `DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP` で起こす。結果を待って 1 行出し、`Started` なら rc=0 で終わる。この形は CH37 D8 の 12e79b9a2（2026-12-08「収集を窓を持たないプロセスへ移し、起こした側が結果を 1 行出す」。`git log -S'fn launch_collector'` で特定）で入った。確認バッチ 20261210-0402（#485）を経て main に入っている。8.1 の最後の PASS の木（92bd5fd2e）にも、第 3 回の木（55dfd2daf）にも `launch_collector` は無い（`git show <h>:crates/collector-windows/src/main.rs | grep -c launch_collector` → 0・0）。`git merge-base --is-ancestor 12e79b9a2 92bd5fd2e` は偽、`… 12e79b9a2 e9f2e833f` は真である。
  - (4) `start-collector.ps1:17-18` は `Start-Sleep -Seconds 5; if ($p.HasExited) { throw … }` なので、起こした側が 5 秒以内に結果を受け取って終われば throw する。「毎回起きる」は、1 回の実行と、コードを読んだ判断である（8.1 はこの回に 1 回だけ走らせた。起こした側は `Started` を受け取ると待たずに終わるので、収集のプロセスの起動が 5 秒より遅い回だけが通りうる）。
  - 自己試験（env-hook.sh の偽の wsb）と CI はこれを見ない（`env-hook.sh --self-test` は HEAD で rc=0）。
  - 影響: 手で呼ぶ `/tsukau` でも、スイッチを入れた確認バッチでも、PC の相手は毎回「立てられなかった」になる。完了の判定の「本物の Sandbox で…配る形が入り、片付けで残らない（Task 8）」は、いまの木では成り立たない。片付けについて見た範囲: 走らせた後の `wsb list` は空だった。`state/connect.pid`（162316）は死んでいた。`state/listeners.pids` は空だった。47200・47201 の待ち受けは無かった。
- kind: technical
- 提案:
  - `start-collector.ps1` は、起こした窓の側（launcher）の rc=0 を「起動の結果を受け取った」として受ける。そのうえで、`--collect` を引数に持つ `ashiato-collector-windows.exe` のプロセス（`Get-CimInstance Win32_Process` の CommandLine）が 5 秒後に生きていることを見る形にする。`real_check_pc` の「収集アプリのプロセス数」（env-hook.sh:1928）は `≥1` を見るので、そのままでよい。
  - 直したら `scripts/verify-run 8.1` で HEAD の PASS を取り直す。
  - main の取り込みで、PC の相手が依る製品（収集アプリ・`tools/release/`）が変わったときは 8.1 を走らせ直す。これを tasks か design の D 行に 1 行残す。
- 処置: fixed 8.1 —— 原因（CH37 D8 で起こす側が切り離した収集のプロセスを起こし、結果を受け取ると rc=0 で終わる）はコードで確かめた（crates/collector-windows/src/main.rs の `launch_collector`）。`tools/tsukau/pc/start-collector.ps1` は、起こす側の終わりを最長 90 秒（起こす側の結果の待ち 70 秒より長い）待って rc=0 を「起動の結果を受け取った」として受け、5 秒後に `--collect` を引数に持つ `ashiato-collector-windows.exe`（`Get-CimInstance Win32_Process` の CommandLine）が生きていることを見る形にした（b80a119e5）。`scripts/verify-run 8.1` を b80a119e5 で走らせ PASS（rc=0・639 秒。evidence.jsonl に記録）。main の取り込みで PC の相手が依る製品が変わったら 8.1 を走らせ直すことを design の Risks に 1 行足した
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 18 @37f5b6580581e61353ae32117f614c7ad3a79ed2）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## code-verify の結論
- 結論: 不一致（3 件。R73・R74・R75）。R75 は、完了の判定（Task 8 の本物の Sandbox）がいまの木で成り立たないことを示す。8.1 は HEAD で rc=1 で、原因は main の取り込みで入った CH37 の収集アプリの起動の形（12e79b9a2）。R73 は、spec の主張を狭めるか本人に返す前提の問題。R74 は Minor
- 確かめた範囲: HEAD 38ffa4974 で次のものを走らせた。自己試験 3 本・check_scenarios・tsukau.py check・evidence.py check --story・plan_fix.py pending と、tasks の安い検証コマンド全部（15.1・15.2 を含む）。本物のエミュレータの real-check-android（rc=0。3 回とも残りなし）。本物の Sandbox の 8.1（rc=1）。上限の秒数の独立の計算。スイッチ（verify-prep.sh:159）を 6 通りに壊した 1 本ずつの自己試験。木のコードと symlink でスイッチが入る経路の再現。原因の commit の git での特定
- 見ていない範囲: 次のものは確かめていない。本物の claude -p の席（4.3）。1.1 の単独の実行（8.1 の中で組んだだけ）。前回までの M1〜M14・G1〜G7・B1〜B5 の壊し方の再実行（値の行が変わっていないことだけを見た）。8.1 の 2 回目（1 回だけ走らせた）。R75 の提案の直し方で Sandbox が通るか。また、この回の 10.1 の PASS と 8.1 の FAIL は verify-run を通していないので evidence.jsonl に無い。スイッチを入れた確認バッチの手順書の段落は、人間の確認待ちのまま

## security review（ab25d0f..03afb32）

見た経路:
- 画面と携帯の相手 `env-hook.sh up web|android` → `stack_up` が木の `.env`（`BIND=127.0.0.1:<api>`）と `docker-compose.override.yml`（DB `127.0.0.1:<db>:5432`）を作る → `tools/stack.sh` の `vite preview --host 127.0.0.1`（stack.sh:148）。新しい待ち受けは loopback だけ。合言葉と鍵はその回の乱数で、`.env`・`guide.md` は 0600（4）
- 書庫の取り込み器の置き場 `env-hook.sh:115-118,155-159` → `ASHIATO_INBOX_DIR`・`ASHIATO_DOWNLOADS_DIR`・`ASHIATO_ARCHIVE_COPY_DIR` を `<state>/archive` に向ける。本人のダウンロードフォルダは読まない（2）
- 携帯 `up_android` → `unshare --user --map-root-user --net` の箱（loopback だけ。`box_other_links` で確かめる）→ socat の橋は `<state>/bridge.sock`（mode=600）から、その回の API の 127.0.0.1 へ → 端末の Wi-Fi と携帯回線を切り、届かないことを確かめる → `adb reverse` → APK（`-P` で渡すのはその回の token と uid だけ）（3）
- PC `up_pc` → Sandbox を起こす → 塞ぐ前は私設網・手元の網・リンクローカルに届くことを見る → `block.ps1` で外向きの既定を Block にし、GitHub の番地（`net_rules` が私用・CGNAT・tailscale を落とす）とゲートウェイの 53 番だけを通す → 塞いだ後に `reached_any` で確かめ、だめなら全部塞いで確かめ直す → `install-server.ps1`（その回の乱数の合言葉を読んで消す）（3）
- PC のログ `down_pc` → `collect-logs.ps1`（Sandbox の中）→ `cp -a "$share/logs/."` で `$TSUKAU_EVIDENCE/pc-logs`（手元）へ。中身は Sandbox の中のその回の偽の環境のもの（3）
- 席の題 → `verify-batch.sh` の `cands` → `public_titles`（`public-title.sh`）→ `render` が手順書の段落（`manifest.md`）へ。目録の `run` の絶対パスは `tsukau.json`（手元）にだけ置き、段落には題か「（題は手元の結果に）」だけを出す（verify-batch.sh:371-421）（4。下の台本）
- 席の PATH `verify-batch.sh` `seat_path` → `$ANDROID_HOME`・`$ANDROID_SDK_ROOT` の下を外し、名前で見つかれば席を呼ばない（D32・D33。`env-hook.sh --self-test` が通ることは確かめた）（4）
- `build-pc.sh` → rsync で `C:\dev\ashiato2-tsukau-build\src` へ写す。`.env`・`.env.*`・`local.properties`・`settings.local.json`・`.gitignore` が無視するものを除き、写した後に `.env` と `dist` が無いことを確かめる（build-pc.sh:42-51）（2）

安全の決め手: **席が立てる相手はどれも、その回の乱数の秘密と偽データで動き、手元の新しい待ち受けは 127.0.0.1 だけ。公開側（手順書の段落）へ出るのは `public-title.sh` を通った題だけ** —— 確かさ 4。
走らせた台本は 2 本:
(1) `/tmp/ch21-sec/bind-check.sh`。本物の `env-hook.sh up web` を、偽の stack・docker の下で起こして調べた。出力: `BIND=127.0.0.1:18830`・DB の ports `"127.0.0.1:55460:5432"`・待ち受けは `127.0.0.1:18830` と `127.0.0.1:5230` だけ・`.env` と `guide.md` は 600。down は「残りなし」
(2) `public-title.sh --env <偽>` に 7 題を流した。tailscale の IPv4、`fd7a:` の IPv6、`*.tail…ts.net` の名前（この PC の MagicDNSSuffix で当たる）、`C:/Users/…`、`.env` の 8 字以上の値、`fe80::1%12` は、どれも「（題は手元の結果に）」になった。ふつうの題だけがそのまま残った
ほかに `env-hook.sh --self-test` が rc=0（78 秒）。
見ていない範囲: 次のものは走らせていない。本物の Sandbox・エミュレータでの塞ぎ（code-verify の 8.1・real-check-android の結果に任せた）、`build-pc.sh` の Windows 側の組み立て、`listen.ps1` が Windows のファイアウォールに受け付けの許しを求めるか、`gradle.properties` の `ashiato.webUrl`（`-P` で上書きしない。いまのこの PC の `~/.gradle/gradle.properties` には `ashiato.baseUrl` しかないので、APK には入らない）。
既知の残り（design D6・D32・「残るもの」に書いてあり、新しい指摘にはしない）は 3 つ。席は `$ANDROID_HOME/platform-tools/adb` の絶対パスか 5037 番で本人の実機に届きうる。Sandbox の中の管理者はファイアウォールの規則を外せる。網に掛からない私的な語は題に残りうる

指摘なし

## /code-review（ab25d0f..53bfbbe）

見た: Claude Code の組み込みの `/code-review`（1 件）。写しは scripts/code_review_record.py

## R76. If the verify batch is cancelled from outside, the trial-use seat keeps running for up to about 2.7 hours, along with the Sandbox or emulator it started. GNU `timeout` without `--foreground` moves itself into its own process group, and the Python supervisor starts verify-batch in a new session. A TERM, Ctrl-C or killpg aimed at verify-prep.sh's group therefore reaches neither of them, and verify-prep has no trap that forwards the signal. The comment says the outer TERM reaches the supervisor, but nothing delivers it. Fix: install a TERM/INT/HUP trap in verify-prep.sh that signals the timeout/python PID (run it in the background and `wait`), or use `timeout --foreground` so it stays in the caller's process group.
- 成果物: tools/verify-prep.sh:161
- 根拠: harness2's verify_batch.sh runs `./tools/verify-prep.sh <tag>`. The operator cancels hx or the graph kills the step, and SIGTERM/SIGINT goes to the foreground process group. verify-prep.sh dies, but `timeout 9960 python3 …` sits in its own pgid and is never signalled. verify-batch.sh, tsukau.py, the env-hook stack, the Sandbox or emulator, and the `claude -p` seat keep running until the 9,960-second limit, and they may collide with the next batch's Sandbox or AVD.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed 5.1 —— 再現した: 直す前の `tools/verify-prep.sh`（38ffa4974 の版）で下の自己試験 prep9 を走らせると、準備の PID だけへの TERM で bash が死に、席の trap は走らず、席のプロセスが残った（3 件 NG）。`tools/verify-prep.sh` の席の部分は監督役を `timeout --foreground` で後ろに起こして出力を一時ファイルへ受け、TERM・INT・HUP の trap で timeout へ渡し、監督役が片付けて終わるまで `wait` し直す。止められたら「呼べなかった」の段落を書いてから 128+信号 で終わる。自己試験 prep9（上限 60 秒の終わらない偽の席を起こし、準備の subshell の PID だけへ TERM）を足した: 席の trap が走り、10 秒以内に終わり、席のプロセスは残らない。trap 3 行を消した mutant では 3 件が NG。`--self-test` は rc=0（71 秒）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）

## code-verify 第 5 回（2026-12-18。HEAD 05d8d97bd）

前回（第 4 回、HEAD 38ffa4974）の後に、CH21 が触る範囲のコードで変わったのは 3 つのファイルである（`git diff --stat 38ffa4974 HEAD -- tools/` → 3 files）。
- `tools/tsukau/pc/start-collector.ps1`（R75 の直し。b80a119e5）
- `tools/verify-prep.sh`（R76 の信号を渡す直しと、R73 の symlink を切にする直し。158fb9c18）
- `tools/tsukau/verify-batch.sh`（自己試験の prep8・prep9 と、R74 の `prep.out`）

ほかに、spec のスイッチの Requirement を Q-S3 の答えで狭め、`docs/testing.md` に Task 16 を入れた。
この回も前の表を写していない。下のものはどれもこの回に HEAD 05d8d97bd で走らせ直した。R1〜R76 の節には手を触れていない。新しい指摘は R77 からにした。
`python3 scripts/plan_fix.py pending openspec/changes/ch21-trial-use-before-verify` → `[]`。

### 申告と実測

申告: tasks.md の `[x]` は 21/21（1.1・1.2・2.1・3.1・4.1・4.2・4.3・5.1・6.1・7.1・8.1・9.1・10.1・11.1・11.2・11.3・13.1・14.1・15.1・15.2・16.1）。`- [ ]` は 0。Task 12 は外した。

| 項目 | 検証コマンド（tasks.md） | この回の実測（HEAD 05d8d97bd） | 一致 |
|---|---|---|---|
| 1.1 | `build-pc.sh "$TMPDIR/pc"` ほか | 単独では走らせていない。8.1 の中で組まれた（`== build-pc: 652 秒`） | 一致（8.1 の中で組めた） |
| 1.2 | premises.md の grep | rc=0 | 一致 |
| 2.1 | `public-title.sh --self-test` / 印 ≥5 | rc=0（18 秒）/ 印 5 | 一致 |
| 3.1・4.1・4.2・5.1・15.1 | `verify-batch.sh --self-test` / 印 ≥8・41・44・48・52 / `bash -n tools/verify-prep.sh` / 挟んだ部分の `verify-batch.on` の grep | rc=0（70 秒、`ok` 170 行）/ 印 53 / rc=0 / rc=0 | 一致（ただし 5.1 の上限の試験は R77、R76 の試験は R78） |
| 4.3 | `verify-batch.sh real-check-seat-path` / premises.md の grep | 本物の `claude -p` は走らせていない / grep rc=0 | grep は一致・本体は未実行 |
| 6.1・7.1・9.1 | `env-hook.sh --self-test` / `tsukau.py check` / 印 ≥12・29・59 | rc=0（88 秒）/ rc=0（`targets: web, pc, android`）/ 印 66 | 一致 |
| 8.1 | `env-hook.sh real-check-pc` | **この回に本物の Sandbox で HEAD のまま走らせた**（`scripts/quiet-run pc5 -- bash -c '<tasks の検証と同じ>'`）。rc=0、971 秒で、Scenario の行も出た。<br>・塞ぐ前の probe: `tail4=connected`・`tail6=timeout`・`lan=connected`・`ll=connected`・`ext=reach`<br>・塞いだ後の probe: tail4・tail6・lan・ll は `blocked`、`ext=reach`。`塞いだ: tail6（一時の道を足して、ファイアウォールが拒んだ）`<br>・そのほか: `other=no`、`収集アプリのプロセス数: 1`、`残りなし（Sandbox 2e1aacb6-…）`<br>全文: `.superpowers/sdd/logs/20261218-090704-pc5.log`。終わった後に一時の置き場は無かった。R75 の直しは本物の経路で効いた | 一致 |
| 10.1・14.1 | `env-hook.sh real-check-android` / premises の 7 行 | 本物のエミュレータは、この回は走らせていない（`env-hook.sh`・`phone.sh` は第 4 回の PASS の木 38ffa4974 から変わっていない: `git diff --stat 38ffa4974 HEAD -- tools/tsukau/env-hook.sh tools/tsukau/phone.sh` → 0 行）/ 7 行の grep は rc=0 | grep は一致・本体は前回の PASS に依る |
| 11.1・11.2・11.3 | ci.yml と testing.md の grep・placed.json の形 | rc=0・rc=0・rc=0 | 一致 |
| 13.1 | `check_scenarios.py` ほか 5 本 | `scenarios: OK` rc=0。`tools/tsukau/`・`tools/verify-prep.sh` を指す警告は 0 件 / 自己試験 3 本 rc=0 / `tsukau.py check` rc=0 | 一致 |
| 15.2・16.1 | testing.md の節の grep / `check_scenarios.py` | rc=0・rc=0 / rc=0 | 一致 |
| （merge gate） | `evidence.py check … --story` | `[OK] 証跡（Story, ch21-trial-use-before-verify）` | 一致 |

### 手 1: 固定値を独立に再計算する

- 打ち切りの秒数は、python で足し直した（`ready_timeout_s` 900、片付けの既定 300）。term=900+600+300+60=1860、kill=360、total=2400+3×(1860+360)+300=9360、prep=9360+600=9960。`verify-batch.sh --print-limits` の `term_s=1860 kill_s=360 build_s=2400 total_s=9360 prep_s=9960` と一致した
- `start-collector.ps1` の待ち 90 秒は、起こす側の結果の待ちより長くなければならない。その待ちは `crates/collector-windows/src/launcher.rs:17` の `RESULT_WAIT = 70 秒` で、90 秒はこれより長い。また、起こす側の rc=0 は `Started` と `Refused` のときだけ出ることを読んだ（main.rs の `launch_collector`）。`Refused` には `AlreadyRunning` のほか `Unresponsive`・`MaybePreviousVersion`・`StoppedByUser` がある（launcher.rs:155-190）。なので、rc=0 でも `--collect` のプロセスがあるとは限らない。それを拾うのは、ps1 の 5 秒後の `--collect` の確かめである

### 手 2・手 4: ガードと本人の決定をわざと壊す（この回に変わった `tools/verify-prep.sh`）

`git worktree add --detach /tmp/cv5/wt HEAD` で複製を作り、`tools/verify-prep.sh` を 1 か所ずつ壊した。壊すたびに `git diff --stat` が 1 file なのを見てから `tools/tsukau/verify-batch.sh --self-test` を走らせ、`git checkout -- tools/verify-prep.sh` で戻した。戻した後の `git status --porcelain` は 5 回とも空だった。最後に複製を `git worktree remove` で消した。

| 壊したもの | rc | 落ちた試験の要点 |
|---|---|---|
| V1 `:165` の `\|\| -L "$seat_sw"` を外す（symlink でも入にする。R73 の処置・Q-S3） | 1 | 「symlink では呼ばれない」「回さなかった段落がある（symlink）」 |
| V2 `:223-225` の TERM・INT・HUP の trap 3 行を消す（R76） | 1 | 「準備への TERM が席へ届き、片付けが走る」「席のプロセスは残らない」「止められた準備は呼べなかった段落を書いてから止まる」 |
| V3 `:169` の `--foreground` を外す | 0（335 秒。この回の 8.1 の組み立てと並走していた） | 落ちない。本物のプロセスでも、V3 の複製は group への TERM で rc=143・1 秒で終わり、席も孫も残らなかった。TERM を無視する席でも 9 秒で残りは無かった（下の表）。trap が timeout へ渡すので害は無く、指摘にしない |
| **V4 `:237` の `[[ -z "$seat_sig" ]] \|\| exit $((128 + seat_sig))` を `:` にする（止められた準備が先へ進む）** | **0** | **落ちない**（R78） |
| **V5 `:197` の監督役の KILL までの猶予を `- 5` から `+ 100000` にする（TERM を無視する席の session を KILL しない）** | **0** | **落ちない**（R77） |

| S1（再）`:165` を `if false; then`（スイッチを見ず、常に呼ぶ。Q-S1） | 1 | 「席は呼ばれない」「回さなかった段落だけが既存の後に足される」「木のファイルでは呼ばれない」ほか |
| S4（再）`:165` を `if true; then`（常に呼ばない） | 1 | 「呼べなかった段落が足される」「打ち切ったので呼べなかった段落」「上限で verify-batch へ TERM が届く」ほか |

S1・S4 は別の複製（`/tmp/cv5/wt2`、同じ HEAD）で同じ手順で回し、戻した後の `git status --porcelain` は空だった。
`tools/verify-prep.sh` の第 4 回からの差分は次の 3 つである（158fb9c18）。この回に壊し直したのは V1〜V5 と S1・S4 で、前回の S2・S3・S5・S6 は走らせ直していない。
- `:165` の判定に `-L` が足された
- else の側（`:167-233`）が、後ろに起こして trap で信号を渡す形に書き直された
- `:237` の `exit` が足された

Q-S3 の答え（木の中の同じ名前のファイル・値・木の中を指す symlink を読まない）は、ファイルの symlink については V1 で落ちる。フォルダの symlink では入る（R79）。

本物のプロセスでの確かめ（台本は `/tmp/cv5/grp.sh`・`/tmp/cv5/esc.sh`）。準備の挟んだ部分を、自前の session と process group の bash で `source` して、process group へ信号を送った。偽の席は TERM の trap と孫の `sleep 1000` を持つ。

| 送ったもの | 準備 | 結果 |
|---|---|---|
| HEAD、group へ TERM | `grp.sh` で 1 秒（rc は取っていない）。`esc.sh term-group` では 2 回とも rc=143、1〜2 秒 | 席の trap が走り、席も孫も残らない。「呼べなかった」の段落あり。`== 出来た` は出ない |
| HEAD、group へ INT（INT を既定に戻して起こした） | 2 秒 | 同上 |
| HEAD、group へ HUP | 1 秒 | 同上 |
| HEAD、group へ KILL | — | 席（verify-batch）は PDEATHSIG で死んだ。**孫は残った**（`grand_alive=1`。親は 365 に付け替わっていた）（R77） |
| HEAD、TERM を無視する席・上限 3 秒・猶予 10 秒 | rc=0、9 秒 | 監督役の KILL で席も孫も残らない |
| V5、同じ席 | rc=0、14 秒 | **孫は残った**（`grand_alive=1`）（R77） |
| V4、group へ TERM | **rc=0** | 席は止まるが、**準備は先へ進んで `== 出来た` を出した**（R78） |

（観測。指摘にしない）INT を無視した状態で起こした bash（非対話の shell の `&` から起こしたもの）では、準備の INT の trap が効かない。それでも席は止まる（timeout が監督役へ INT を渡す）が、準備は rc=0 で先へ進んだ。harness2 の台本は `subprocess.run` で起こす（`.harness2/graph/harness_graph/effects.py:273-275`・`:337-340`）。ただし、`hx` の常駐そのものがどう起こされ、SIGINT を無視した状態を受け継ぐかは確かめていない。

### 手 3: Scenario と test

`python3 scripts/check_scenarios.py . ch21-trial-use-before-verify` → `scenarios: OK` rc=0。`tools/tsukau/`・`tools/verify-prep.sh` を指す「spec に無い Scenario」の警告は 0 件だった。
新しい Scenario「ホームのスイッチが確認バッチの木の中のファイルを指す symlink なら、切ったままとして扱う」（spec.md:339-342）は、prep8（verify-batch.sh:1511-1516）が同じ階層で観測している。見ているのは、偽の席の記録の行数と `manifest.md` の段落である。
spec の Requirement の文「木の中のファイルを指す symlink でも入らない（木に置いただけのファイルではスイッチが入らない）」の方が、試験より広い。試験が置くのはファイルの symlink だけで、置き場のフォルダの symlink は試していない（R79）。
上限の Scenario「席の呼び出しが終わらなくても、上限で打ち切って準備を続ける」の THEN は、「10 秒以内に rc=0」と段落を求めるだけである。試験の check 名「TERM を無視する内側の timeout も KILL で片付ける」は、それより上（残らないこと）を名乗るが、観測していない（R77）。

### 手 5: tasks の `[x]` と実体

21 項目の検証コマンドのうち、本物の `claude -p`（4.3）、1.1 の単独の実行、本物のエミュレータ（10.1・14.1）を除くものは、この回に HEAD で走らせ、どれも rc=0 だった（表）。8.1 は本物の Sandbox で HEAD のまま rc=0 だった。
`cargo test --test` 型のコマンドは無い。印の下限は、15.1 の 52 に対して実数が 53 である。

### 手 6: 隙間

- 置き場のフォルダ `~/.local/state/ashiato2/tsukau` が、木の `tools/tsukau` を指す symlink で、その木に通常のファイル `verify-batch.on` があると、スイッチは入になり、席は呼ばれる（R79）
- 準備の process group へ KILL が来ると、席の session の子は残る（R77）
- （観測。指摘にしない）8.1 の塞ぐ前の probe で、`tail6=timeout` だった（私設網の IPv6 には、塞ぐ前から道が無かった）。塞いだ後は、一時の道を足してファイアウォールが拒むことまで見ている（spec の「道が無ければ一時の道を足して」のとおり）

- （観測。指摘にしない）証跡の 5.1・13.1・15.1 の最新の PASS は、どれも 158fb9c18（`tools/verify-prep.sh` と自己試験を変えた）より前の木である。5.1 と 13.1 は fa3e51465（2026-12-12）、15.1 は c237af263（2026-12-17）。`evidence.py check --story` は通る。この回に HEAD で走らせた自己試験は、どれも rc=0 だった

### 手 7: 該当なし（確かめた範囲: `python3 scripts/plan_fix.py pending openspec/changes/ch21-trial-use-before-verify` → `[]`）

## R77. TERM を無視する席を、上限の後に session ごと KILL する経路（監督役の `os.killpg(…, SIGKILL)`）を、自己試験が固定していない。消しても通る。準備が KILL されたときの保険（PDEATHSIG）は、注釈が言う「session を残さない」を満たさない
- 成果物: tools/verify-prep.sh（:177-183・:194-197・:210-216）/ tools/tsukau/verify-batch.sh（:1454-1462 の prep2）
- 根拠:
  - (1) V5（`:197` の猶予を `+ 100000` にして、監督役が KILL を送らないようにする）でも、複製の `verify-batch.sh --self-test` は rc=0（91 秒）だった。prep2 の check「TERM を無視する内側の timeout も KILL で片付ける」が見ているのは、経過秒（`elapsed <= 5`）だけである。V5 では timeout の `-k` が監督役だけを KILL し、準備は 5 秒以内に戻るので、この check は通る。
  - (1') V5 の自己試験そのものが、残りを出した。prep2 の内側の `timeout --foreground 20 bash -c 'trap "" TERM; while :; do sleep 1; done'` の 2 つのプロセス（PID 1908231・1908232）が、09:27:09 に起きてから 09:37 の時点でも生きていた。cwd は消えた `…/ch21-tsukau.06kU6v/prep2` だった。`-k` の無い `timeout --foreground` は、TERM を無視する子を待ち続けるので、上限の 20 秒では終わらない。私が PID を名指して止めた。HEAD の自己試験（2 回）と S1・S4 の後には、同じ残りは無かった（`pgrep -af 'while :; do sleep 1; done'` → 無し）。
  - (2) 本物のプロセス（`/tmp/cv5/esc.sh`）で確かめた。TERM を無視する偽の席と孫（`trap "" TERM; exec sleep 1000`）を、上限 3 秒・猶予 10 秒で走らせた。HEAD では 9 秒で席も孫も残らなかった。V5 では、14 秒で準備は rc=0 で戻ったが、**孫が残った**（`grand_alive=1`）。
  - (3) `:178-179` の注釈は「親が強制終了された後も verify-batch の session を残さないよう」と書く。しかし、`prctl(PR_SET_PDEATHSIG, SIGKILL)` が殺すのは直の子の verify-batch だけである。準備の process group へ KILL を送ると（`/tmp/cv5/grp.sh KILL`）、verify-batch は死んだが、その session の孫は残った（`grand_alive=1`。PPID は 365）。本物の経路でこの孫に当たるのは、`scripts/tsukau.py`・`env-hook.sh up`・`claude -p`・Sandbox やエミュレータの起動元である。
  - 外からの KILL は稀である（systemd が止めるときは cgroup ごと KILL する）。ただし (1) の経路（席が TERM に応えない）は、上限で打ち切るたびに通りうる。
- kind: technical
- 提案: prep2 の偽の席の内側の子に PID を書かせ、準備が戻った後に、その PID が生きていないことを check する（V5 で落ちることを確かめる）。`:178-179` の注釈は、PDEATHSIG が殺すのは直の子だけだと書き直す。session ごと残さないことまで求めるなら、子を cgroup か `systemd-run --scope` に入れる（Minor）
- 処置: fixed 5.1 —— 根拠 (1)(1') を再現した: `:197` の猶予に `+ 100000` を足した mutant（V5 と同じ）で、内側の bash が自分の PID を `inner.pid` に書く形の prep2 を走らせると、新しい check「TERM を無視する席の孫も、上限の後に session ごと KILL されて残らない」だけが NG（`elapsed <= 5` の check は通った）。prep2 の偽の席の内側の bash に PID を書かせ、準備が戻った後（最大 2 秒）その PID が生きていないことを check する形にした（tools/tsukau/verify-batch.sh）。`:178-179` の注釈は、`PR_SET_PDEATHSIG` が止めるのは直の子の verify-batch だけで、外から KILL されたときは session の孫が残りうると書き直し（tools/verify-prep.sh）、その残りを受け入れることを design の Risks に 1 行足した（cgroup・`systemd-run --scope` には入れない。外からの KILL は稀で、上限の道は監督役が session ごと KILL する）。`verify-batch.sh --self-test` は rc=0
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）

## R78. R76 の処置が言う「止められたら『呼べなかった』の段落を書いてから 128+信号 で終わる」の「終わる」を、試験が見ていない。`exit` の行を消しても通り、止められた準備は先へ進んで rc=0 になる
- 成果物: tools/verify-prep.sh（:237）/ tools/tsukau/verify-batch.sh（:1520-1531 の prep9）
- 根拠:
  - V4（`:237` を `:` にする）でも、複製の `verify-batch.sh --self-test` は rc=0（150 秒）だった。prep9 の check「止められた準備は呼べなかった段落を書いてから止まる」が見るのは、段落の数だけである。prep9 は `run_part … &` で後ろに走らせるので、`PREP_RC` は親に戻らず、rc も見ていない。
  - 本物のプロセス（`/tmp/cv5/esc.sh term-group`）で確かめた。HEAD は rc=143 で、`== 出来た` を出さない。V4 は **rc=0** で、`== 出来た` を出した。
  - harness2 の `verify_batch.sh:189` は、準備の rc=0 を「成果物ができた」と受ける。止められた回を、できた回として扱う道になる。
- kind: technical
- 提案: `wait "$bg"` の値は使えない（`run_part` が subshell の rc を `|| PREP_RC=$?` で受けるので 0 になる）。`run_part` が `PREP_RC` を `$d/prep.rc` に書くようにし、prep9 で 143 であることを check する。挟んだ部分の後に `echo after >after` を足し、`after` が無いことも check する（Minor）
- 処置: fixed 5.1 —— 再現した: `:237`（今は `exit $((128 + seat_sig))` の行）を `:` にした mutant で、新しい check「止められた準備は 128+TERM で終わり、挟んだ部分の先へ進まない」だけが NG。自己試験の `run_part` は rc を `$d/prep.rc` に書き、挟んだ部分の後に `echo after >after` を走らせる。prep9 で rc が 143 であることと `after` が無いことを見る（tools/tsukau/verify-batch.sh）。`--self-test` は rc=0
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）

## R79. 置き場のフォルダ `~/.local/state/ashiato2/tsukau` が確認バッチの木の `tools/tsukau` を指す symlink だと、木の中の通常のファイル `verify-batch.on` でスイッチが入る。R73 の処置の `-L` は、最後の名前しか見ていない
- 成果物: tools/verify-prep.sh（:163-165）/ openspec/changes/ch21-trial-use-before-verify/specs/verify-environment/spec.md（:316「木の中のファイルを指す symlink でも入らない（木に置いただけのファイルではスイッチが入らない）」）/ tools/tsukau/verify-batch.sh（prep8）
- 根拠:
  - 一時の置き場 `/tmp/cv5/dirlink` で再現した。木の側に `tools/tsukau/verify-batch.on`（通常のファイル）と偽の `verify-batch.sh` を置いた。ホームの側は `.local/state/ashiato2/tsukau -> <木>/tools/tsukau` にした。
  - HEAD の挟んだ部分を `set -euo pipefail` の下で `source` すると、rc=0 で、偽の席が 1 回呼ばれた（`called=1`）。`manifest.md` には偽の段落が足され、「回さなかった」は無かった。
  - `[[ -f … ]]` はフォルダの symlink を辿る。`[[ -L … ]]` は最後の名前が symlink かどうかしか見ない。
  - 本人の答えとの食い違い: Q-S3 の答えを写した deep.md:245 は「木の中を指す symlink を読まない」と書く。design D41（仮）の守る範囲（design.md:271）は「木の中を指す symlink ではスイッチが入らない」と書く。どちらもファイルの symlink に限っていない。なので、本人の答えの範囲のうち、フォルダの symlink は値を変えても落ちない（手 4）。
  - 前提（ホームに木を指す symlink を作る者がいる）は、R73 の処置で閉じたファイルの symlink と同じ脅威の形である。その symlink を作れるのは、PR のコードか本人の手だけである。PR のコードがホームに書ける経路は、Q-S3 で残るリスクとして受け入れてある。なので重さは小さい。ただし、本人の答え（Q-S3）と spec の文「木の中のファイルを指す symlink でも入らない」とは食い違う。本人の答えの範囲を狭めることになるので、直すか、答えの言い直しを本人に返すかを決める必要がある。spec を狭める方を選ぶなら premise になる。
- kind: technical
- 提案: スイッチの実体のパス（`realpath -e`）が、`$(realpath "$HOME")/.local/state/ashiato2/tsukau/verify-batch.on` と一致するときだけ入にする。prep8 に、フォルダの symlink の形を 1 つ足す。または、spec の文を「スイッチのファイル自身が symlink なら入らない」に狭める（Minor）
- 処置: fixed 15.1 —— 再現した: 直す前の判定（`[[ ! -f "$seat_sw" || -L "$seat_sw" ]]`）に戻した mutant で、置き場のフォルダ `.local/state/ashiato2/tsukau` を木の `tools/tsukau` への symlink にし、木の中に通常のファイル `verify-batch.on` を置く新しい形 prep8b を走らせると、偽の席が呼ばれた（2 件 NG）。スイッチは、通常のファイルで symlink でなく、さらに実体のパス（`realpath -e`）が `$(realpath -e "$HOME")/.local/state/ashiato2/tsukau/verify-batch.on` と一致するときだけ入にした（tools/verify-prep.sh。パスは標準出力に出さない）。本人の答え（Q-S3）の範囲は狭めず、spec の文を「置き場の途中のフォルダが木の中を指す symlink でも入らない」と言い足し、design D41（仮）の形と守る範囲に実体のパスの照合と prep8b を書いた。`--self-test` は rc=0
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）

## code-verify の結論
- 結論: 不一致（3 件。R77・R78・R79）。R77・R78 は Minor。R79 は Minor だが、本人の答え（Q-S3）の範囲に掛かる。前回の R75（8.1 が HEAD で落ちる）は、この回に本物の Sandbox で HEAD のまま rc=0 になり、解けた。R76 の直し（準備への TERM・INT・HUP を席へ渡す）は、process group への信号で効くことを本物のプロセスで確かめた。残ったのは、試験が固定していない 2 つの経路（上限の後の KILL の段上げ: R77、止められた準備が止まること: R78）と、フォルダの symlink でスイッチが入る隙間（R79）である
- 確かめた範囲: HEAD 05d8d97bd で、自己試験 3 本・check_scenarios・tsukau.py check・evidence.py check --story・plan_fix.py pending と tasks の安い検証コマンド全部（16.1 を含む）を走らせた。本物の Sandbox の 8.1 は rc=0・971 秒・残りなし。上限の秒数を独立に計算し、起こす側の待ち（70 秒）を読んだ。verify-prep.sh を 5 通りに壊して自己試験を 1 本ずつ走らせた。本物のプロセスで、group への TERM・INT・HUP・KILL、TERM を無視する席、V4・V5 を確かめた。フォルダの symlink でスイッチが入る経路を再現した
- 見ていない範囲: `start-collector.ps1` の失敗の側（90 秒で終わらない・起こす側の rc≠0・`--collect` のプロセスが無い）は、どれも走らせていない。ps1 を走らせる CI の試験も無い。8.1 は 1 回だけ走らせた。`hx` の常駐が SIGINT を無視した状態で起こされるか。本物の claude -p の席（4.3）、本物のエミュレータ（10.1・14.1。env-hook.sh と phone.sh は前回の PASS の木から変わっていない）、1.1 の単独の実行（8.1 の中で組んだだけ）、前回までの壊し方（M1〜M14・G1〜G7・B1〜B5・S1〜S6）の再実行。この回の 8.1 の PASS は verify-run を通していないので evidence.jsonl に無い。スイッチを入れた確認バッチの手順書の段落は、人間の確認待ちのまま

## security review（ab25d0f..0c97642）

前回の security review（..03afb32）の後に変わったコードは 3 つで、この節はそれだけを辿った（`git diff --stat 03afb32..HEAD -- tools` → `start-collector.ps1`・`verify-batch.sh`（自己試験だけ）・`verify-prep.sh`）。前回の節で辿った経路は、ここでは繰り返さない。

見た経路:
- 準備のスイッチ `verify-prep.sh:163-165` → 利用者のホームの `verify-batch.on` が通常のファイル（symlink でない）のときだけ席を呼ぶ。木の中の同じ名前のファイルは読まない。ファイルの symlink は `-L` で切になる。フォルダの symlink で入る隙間は、code-verify の R79 が持っている（重ねない）（4。自己試験の prep6〜prep8）
- 席の出力 `verify-prep.sh:167-228` → 監督役の stdout だけを `mktemp` の一時ファイルで受ける（前は `$(…)`）→ `cat` で `seat_para` に入れ、すぐ `rm` する → `manifest.md` へ。stderr はこれまでどおり準備の stderr に出て、manifest には入らない（4。下の台本）
- 信号 → TERM・INT・HUP の trap が `timeout` に渡す → 段落は固定の「呼べなかった」だけになる → `exit 128+n`。ここで新しく外へ出るものは無い（4）
- PC の相手 `start-collector.ps1:19-27` → Sandbox の中だけで動く。`Get-CimInstance` の filter は固定の文字列で、外から来る値は入らない。出すのは PID と Sandbox の中の state のパスで、token は出さない（2）
- 自己試験 `verify-batch.sh` prep8・prep9 → 一時の置き場の中で閉じる。足した check は、stdout と stderr にホームのパスと `verify-batch.on` を出さないことを見ている（2）

安全の決め手: **新しい一時ファイルには、もともと公開の手順書の段落になるもの（verify-batch の stdout、つまり `render` の出力）しか入らない。ファイルは 0600 で作られ、KILL のとき以外は必ず消える** —— 確かさ 4。
台本は `/tmp/ch21-sec5/run.sh`。HEAD の `verify-prep.sh` から席の部分を取り出して、偽の verify-batch で走らせた。偽の席は、stdout に段落を、stderr に `SECRET-ON-STDERR` を出し、走っている間に一時ファイルの mode を記録する。出力は次のとおり。
- 通常: rc=0、mode `600`、終わった後に残った一時ファイルは 0。manifest は「使ってみる席: 偽の段落」だけで、SECRET は manifest に 0 件・stderr に 1 件だった
- 準備の subshell に TERM を送ったとき: rc=143、残った一時ファイルは 0。manifest は固定の「呼べなかった」だけだった
- KILL を送ったとき: rc=137。`$TMPDIR` に mode 600 のファイルが 1 つ残り、中身は「使ってみる席: 偽の段落」だった。残るのは公開に出るはずだった段落だけで、私的なデータは入っていない

見ていない範囲: 次のものは走らせていない。`start-collector.ps1` を本物の Sandbox で走らせること（code-verify 第 5 回の 8.1 に任せた）、本物の `claude -p` の席の stdout、harness2 側で `manifest.md` を PR 本文へ写す部分。前回の節の「既知の残り」3 つも、引き続き残っている。

指摘なし

## /code-review（ab25d0f..6bfcf9a）

見た: Claude Code の組み込みの `/code-review`（3 件）。写しは scripts/code_review_record.py

## R80. When the seat finishes, the phone's logs are never copied and the box is not cleaned up properly. The network-less box (`unshare … sleep infinity &`) and the emulator started through `box_run` stay in `up`'s process group. `tsukau.py env_down` first runs `kill_group(self.up)`, which TERMs and then KILLs that whole group before calling `down`. Fix: start the box (and the emulator inside it) with `setsid` so they sit outside up's group, or have down_android collect the logs without needing the box to still be alive.
- 成果物: tools/tsukau/env-hook.sh:765
- 根拠: A normal verify batch android run ends, and tsukau.py calls kill_group(up). The box's `sleep infinity` and the emulator both die. down_android then finds `box_mine_alive` false at line 913, so it skips `adb logcat -d` and `box_sweep`. evidence/phone-logs/logcat.txt is never written, and the evidence the design promises (D3) is missing on every run.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D22 —— 筋を再現した: 自己試験で up を新しい session の頭（tsukau.py と同じ）で起こし、ready の後に up の group へ TERM、1 秒後に KILL（`kill_group` と同じ）を送ると、直す前の形（setsid と EMU_OWN_SESSION を外した mutant）では箱とエミュレータが死に、down は `logcat -d` を呼ばず `phone-logs/logcat.txt` が無かった（2 件 NG）。箱は `setsid "$UNSHARE" …` で、エミュレータは `emu_start` の `EMU_OWN_SESSION=1`（tools/emulator-start.sh。背景の子は group の頭でないので setsid は exec し、`$!` が箱・エミュレータの PID のまま）で up と別の session に置いた。up の group を止めた後も両方が生き、down が端末のログを写してから emu kill し、片付けの後に両方が残らない、を自己試験 ph13 で見る（tools/tsukau/env-hook.sh）。本物のエミュレータの 10.1 を 649c04243 で `scripts/verify-run 10.1` で走らせた: 1 回目は回 1 で「切る前にホストの loopback の別名の宛先に届かない（45/45 回。既定のネットワーク 100）」の UNAVAILABLE で FAIL（R62 と同じ型。橋の socat のログにつながりの記録は無く、端末からの道が箱の中の待ち受けまで来ていない。その間、別の Story の AVD `ashiato-api35` のエミュレータが同じ PC で動いていた）。直さずに走らせ直した 2 回目は 3 回とも通り PASS（rc=0・1350 秒。evidence.jsonl に両方を記録）。片付けの後に `ashiato-tsukau-api35` のエミュレータと箱は残っていない
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R81. down_pc can be killed before it ever stops the Sandbox. The `pcrun System collect-logs.ps1` call goes through pc.sh, whose wsb exec limit defaults to 900 s. tsukau.py gives `down` only `down_timeout_s` = 300 s, and subprocess.run then SIGKILLs the down bash. Fix: give the log copy in down a short limit (e.g. set `TSUKAU_TEST_PC_EXEC_LIMIT_S`/an exec limit around 60–120 s), or run `wsb stop` under its own budget whatever happens to the log copy.
- 成果物: tools/tsukau/env-hook.sh:632
- 根拠: Inside the Sandbox, the wsb exec for collect-logs stops responding. After 300 s tsukau.py kills down, so `wsb stop --id` never runs and the Sandbox keeps running. On the next verify batch, up_pc sees it and bails out with "別の Sandbox が動いている", so the PC seat stays unavailable until someone stops the Sandbox by hand.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D3 —— 筋を再現した: 偽の wsb の exec を 60 秒戻らない形にして down を走らせると、直す前の形（down の上限を外した mutant）では down が写しを 60 秒待った（check の 20 秒を越えて NG）。本物では pc.sh の既定 900 秒が down の上限 300 秒より長いので、down ごと止められて `wsb stop` に届かない。down の collect-logs は `TSUKAU_PC_EXEC_LIMIT_S`（既定 120 秒。pc.sh が呼び手の上限として受ける）で打ち切り、写せなければ `NOT-COPIED.txt` を残して `wsb stop --id` へ進む（tools/tsukau/env-hook.sh・tools/tsukau/pc.sh）。自己試験 dn4: 上限 2 秒で打ち切り、`stop --id sb-1` が呼ばれ、20 秒以内に終わる。本物の Sandbox の 8.1 は走らせていない（変えたのは down の写しの上限だけ）
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R82. emu_stop_own now refuses to kill the emulator unless EMU_START is set. env-hook only writes `emu.start` after emu_wait_boot finishes (line 821), and that wait can last minutes. Fix: have the in-box script write `$EMU_START` next to `emu.pid` straight after emu_start, so down always has the start time.
- 成果物: tools/emulator-start.sh:82
- 根拠: up_android is killed during the boot wait (ready_timeout_s or TERM). emu.pid exists but emu.start does not, so down_android reads an empty EMU_START and `emu_stop_own` returns without signalling. The box is already dead, so box_sweep cannot help. An emulator that ignores the group TERM is no longer KILLed as it was before this change. It is only reported as `emulator-pid:` leftover, and the next run's `avd_running` check then refuses to start.（確かさ 2）
- kind: technical
- 提案: （/code-review は提案を持たない。settle が直し方を決める）
- 処置: fixed D39 —— 筋を再現した: 偽の端末が起動を終えない形（`sys.boot_completed` が 0）で up を起こし、`emu.pid` が置かれた後に up の group を止めて down を走らせると、直す前の形（emu.start を起動の待ちの後に書く mutant）では emu.start が無く、down はエミュレータを止めずに残した（NG）。`emu_start` は `EMU_RECORD` があれば、起こした直後に `<値>.start`（/proc の starttime）と `<値>.pid` をこの順に書く（tools/emulator-start.sh）。env-hook.sh の up は `EMU_RECORD="$STATE/emu"` を渡し、起動の後に starttime を測り直さない。自己試験 ph14 で、待ちの途中で止めた回も emu.start があり、down の後にエミュレータが生きていないことを見る。本物のエミュレータの 10.1 を 649c04243 で `scripts/verify-run 10.1` で走らせた: 1 回目は回 1 で「切る前にホストの loopback の別名の宛先に届かない（45/45 回。既定のネットワーク 100）」の UNAVAILABLE で FAIL（R62 と同じ型。橋の socat のログにつながりの記録は無く、端末からの道が箱の中の待ち受けまで来ていない。その間、別の Story の AVD `ashiato-api35` のエミュレータが同じ PC で動いていた）。直さずに走らせ直した 2 回目は 3 回とも通り PASS（rc=0・1350 秒。evidence.jsonl に両方を記録）。片付けの後に `ashiato-tsukau-api35` のエミュレータと箱は残っていない
- 判定: ADDRESSED（re-review 17 @06b20f611a08e3be590d449c61426e2f639ff152）

## settle_review（re-review 17 @06b20f6）: 処置の直しが新しく壊したもの

## R83. R66 の処置は 14.1 の検証から Story gate 自身を外したと言うが、旧い `検証:` 行に `python3 scripts/evidence.py check … --story` rc=0 が残っている。72748da11 は新しい検証行と注釈行を足しただけで旧行を消していない。D40 の「除く」と実体が食い違い、自分の FAIL 証跡を読み続ける循環が解けない
- 成果物: openspec/changes/ch21-trial-use-before-verify/tasks.md
- 根拠: openspec/changes/ch21-trial-use-before-verify/tasks.md:304（re-review 17 の New Breakage。Important）
- kind: technical
- 処置: fixed D40 —— R66 と同じ直し。14.1 の旧い `検証:` 行（:304）から `--story` の 1 節を消し、重複の検証行と注釈行を取り除いた。14.1 の declared() は 3 本（エミュレータ・自己試験・premises）で、`python3 scripts/evidence.py check … --story` は `[OK]`。
- 判定: ADDRESSED（re-review 18 @37f5b6580581e61353ae32117f614c7ad3a79ed2）
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）

## final review（ab25d0f..e75099e）

申し送り（docs/handoff/CH21.md）は無い。final reviewer は R1〜R83 とその処置・判定、re-review 18 を読んでから、最終の木を何回かに分けて読んだ。全文を読んだのは tools/verify-prep.sh の CH21 の部分、tools/emulator-start.sh・ci.yml の差分、verify-batch.sh・env-hook.sh の本体、pc.sh、phone.sh、pc/*.ps1 の主なもの、docs/testing.md §4.7、docs/changes/CH21.md の差分。自己試験の本体の大半（verify-batch の test_scopes・test_seat、env-hook の :960–1905）・public-title.sh・probe.ps1 などは読んでおらず、これらには所見を出していない。HEAD で `public-title.sh --self-test`・`verify-batch.sh --self-test`・`env-hook.sh --self-test`・`tools/test-android-emulator.sh` を走らせ、どれも rc=0 だった（本物の Sandbox とエミュレータは使っていない）。Critical・Important は無し。先送りの項目の仕分け: Task 15 F1（`$HOME` の素の展開）は CH21 より前の行（ab25d0f の :50・:53）が同じ形なので、CH21 の部分だけを直しても効かない。F2（prep6 が `PREP_RC` を見ない）は同じ切の道を prep4・7・8・8b が見ているので、見た目だけの問題。⚠️ 15.2 は docs/changes/CH21.md に `verify-batch.on` があるので解けている。Task 16 は testing.md §4.7 にある。どれも merge を止めない。そのほか次の推奨がある。HEAD の CI はまだ緑を確かめていない（最後の CI は ecd9b072d。rust の job は 42.5 分で、上限は 60 分）。R81 の後に本物の Sandbox（8.1）を走らせ直していない。外からの TERM の道の余白は 15 秒で、harness2 の `GRACE_S` に依っている。

## R84. PC の相手の片付けは、記録した PID の持ち主を確かめずに止める（R53 の直しが PC 側に及んでいない）
- 成果物: tools/tsukau/env-hook.sh（:536-537 の `connect.pid`、:638 の `kill "$pid"`、:331-335 の `close_listeners`）
- 根拠: socat・stack・箱・エミュレータは、R38(7)・R53・R58 で starttime か名前空間を照合するようになった。一方、`wsb connect` の PID（`connect.pid`）と `listeners.pids` は今も PID だけを信じて kill している。`wsb connect` は up の process group にいるので、tsukau.py の `kill_group(self.up)` で先に死ぬ。その数秒後に `down_pc` が同じ PID へ TERM を送る。PID が使い回されていれば、起こしていないプロセスを止める。確率は低い。直し方: `proc_start "$!" >"$STATE/connect.start"` を書き、socat と同じく `pid_is_ours connect "$pid"` を通ったときだけ kill する。listeners も同じ形にする（Minor）
- kind: technical
- 処置: fixed D3 —— 筋を確かめた: 直す前の形（照合を外した mutant m7）で、`connect.pid` と `listeners.pids` に starttime の合わない生きたプロセス（使い回された PID の代わり）を置いて down を走らせると、そのプロセスが止められた（新しい check が NG）。up は `wsb connect` の起動直後に `connect.start`、一時の口（WSL 側の待ち受けと Windows 側の powershell）の起動直後に `listener.<pid>.start` を書き、`close_listeners` と `down_pc` は `pid_is_ours` を通ったときだけ kill する（tools/tsukau/env-hook.sh）。自己試験の新しい check「starttime が合わない connect と一時の口の PID は止めず、合うものだけを止める」（dn5・dn6）。`tools/tsukau/env-hook.sh --self-test` rc=0。本物の Sandbox の 8.1 は走らせていない
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R85. 席が KILL で終わった回に、携帯の箱（`sleep infinity`）が残っても「片付けに残りがある」に数えられない
- 成果物: tools/tsukau/verify-batch.sh（:197-208 の `snap`）、tools/tsukau/env-hook.sh（:769）
- 根拠: R80 の直しで、箱は `setsid` により up と別の session になった。tsukau.py が `env_down` に届く前に KILL されると、箱が残る。`snap` が数えるのは `wsb:`・`avd:`・`compose:` だけなので、箱は残りに出ない。エミュレータも一緒に残れば `avd:` で気付けるが、箱だけが残る回は気付けない。直し方: `snap` に `unshare … sleep infinity`（箱の印）を足す。または design の Risks に「KILL の道では箱が残りうる」と 1 行書く（Minor）
- kind: technical
- 処置: fixed D22 —— 筋を確かめた: 直す前の `snap`（箱の印を数えない mutant m8）で、席が打ち切られた後に箱だけが残る偽の ps を返すと、段落に「片付けに残りがある」が付かなかった（新しい check が NG）。箱の `sleep` を `exec -a ashiato-tsukau-box` で起こし（tools/tsukau/env-hook.sh。本物の `setsid unshare --user --map-root-user --net` で ps の args が `ashiato-tsukau-box …` になることを確かめた）、`snap` はその印のプロセスを `box:<pid>` として数える（tools/tsukau/verify-batch.sh）。印の無い `sleep infinity` は数えない。自己試験 s16c「携帯の箱だけが残った段落」。`verify-batch.sh --self-test`・`env-hook.sh --self-test` とも rc=0
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R86. tasks.md の Global Constraints（binding）が、最終の差分と合っていない
- 成果物: openspec/changes/ch21-trial-use-before-verify/tasks.md（:7-8）
- 根拠: 「触ってよいのは …」の一覧に、R59・R80・R82 で変えた `tools/emulator-start.sh` が無い。`.github/workflows/ci.yml` も「3 行」とあるが、R60 で `timeout-minutes` を足したので実際は 4 行である。R68 は proposal.md だけを直し、Global Constraints は直していない。後の席が、計画の外で共有部品を変えたと誤って読む。直し方: 一覧に `tools/emulator-start.sh`（design D39。所有の印と `EMU_RECORD`・`EMU_OWN_SESSION`）を足し、ci.yml の行に上限の 1 行を足す（Minor）
- kind: technical
- 処置: fixed tasks.md —— `git diff ab25d0f --stat` で確かめた: CH21 が触った製品以外のファイルは `tools/emulator-start.sh`・`.github/workflows/ci.yml`（4 行。自己試験の 3 行と `timeout-minutes: 60`）を含む。tasks.md の Global Constraints の一覧に `tools/emulator-start.sh`（design D39・R59・R80・R82）を足し、ci.yml の行に `timeout-minutes: 60` の 1 行（R50・R60）を足した（openspec/changes/ch21-trial-use-before-verify/tasks.md）。`[x]` や検証の行には触れていない
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）

## R87. ホームから置き場までの途中に正当な symlink があると、スイッチが黙って切になる。そのことが文書に無い
- 成果物: docs/testing.md（§4.7 の「入れ方」）、tools/verify-prep.sh（:165-171）
- 根拠: 判定は `realpath -e` の結果が `$(realpath -e $HOME)/.local/state/ashiato2/tsukau/verify-batch.on` と一致することを求める。dotfiles の管理などで `~/.local` や `~/.local/state` が symlink だと一致しない。本人が `touch` しても「スイッチが切ってある」の段落になる。安全側に倒れているので守りは崩れないが、本人が入れたつもりで席が回らない。直し方: §4.7 の括弧に「置き場の途中のフォルダが symlink でも切」と 1 句足す（Minor）
- kind: technical
- 処置: fixed 15.1 —— 判定は変えない（安全側のまま）。docs/testing.md §4.7 の「入れ方」の括弧に、`~/.local` や `~/.local/state` など置き場の途中のフォルダが dotfiles の管理による正当な symlink でも切になり、置き場は実体のフォルダで作ることを足した。tools/verify-prep.sh の判定の注釈にも同じことを 1 文足した（コードの振る舞いは変えていない）。`verify-batch.sh --self-test` rc=0
- 判定: ADDRESSED（re-review 19 @dff7294f9ebb9ab3cded3c983186cd79ef0b9787）

## final review（ab25d0f..bc20217）

2 回目の final review。settle（dff7294f9。R84〜R87）の範囲 e75099e..bc20217 を全部読み、そのうえでブランチ全体を見た。申し送り（docs/handoff/CH21.md）は無い。1 回目が読まなかった public-title.sh・pc/*.ps1（probe.ps1 を含む）・pc.sh・phone.sh・verify-batch.sh の 1〜1326 行も全文を読んだ。読んでいないのは、verify-batch.sh の 1326 行以降、env-hook.sh の本体の大半（up_web・up_pc・up_android・real_check_*）、build-pc.sh、wsb-bin.sh、emulator-start.sh の差分、design・spec・tasks・deep の本文。これらには所見を出していない。HEAD で `public-title.sh --self-test`・`verify-batch.sh --self-test`・`env-hook.sh --self-test`・`tools/test-android-emulator.sh` はどれも rc=0 だった。`check_scenarios.py` と `evidence.py check --story` も OK。Critical・Important は無い。R84 の照合の向き（starttime が無い・合わないときは止めない）と、R85 の `snap` の awk が本物の `exec -a` の args に合うことは確かめた。Task 15 の F1・F2、⚠️15.2、Task 16 の仕分けは 1 回目に同意する。そのほか次を推奨する（merge は止めない）。Task gate の証跡が HEAD より古く、`evidence.py check --task` は 8・10・13・14 で FAIL を返す。本物の Sandbox の 8.1（R81・R84 より前の版）と本物のエミュレータの 10.1（R85 より前の版）は、走らせ直すのが安全である。HEAD の CI は、最後に走った ecd9b072d より後の版でまだ緑を確かめていない。

## R88. R85 の直しの試験が、箱に印を付ける側も、印の無いものを数えない側も固定していない
- 成果物: tools/tsukau/verify-batch.sh（:938-940 の偽の ps。s16b・s16c）、tools/tsukau/env-hook.sh（:773 の `exec -a ashiato-tsukau-box`。ph13 など箱の試験）
- 根拠: 偽の ps は `4245 sleep infinity` と `4243 … -avd ashiato-api35` を、打ち切りの前にも後にも出す。このため awk が拾っても `comm -13` で消える。mutant で確かめた。:205 の awk を `sleep infinity|-avd` まで広げても `verify-batch.sh --self-test` は rc=0 だった。env-hook.sh:773 を `exec sleep infinity` に戻しても `env-hook.sh --self-test` は rc=0 だった。印が消えると `snap` は箱を数えなくなり、R85 が黙って元に戻る。s16c の注釈「印の無い sleep infinity は数えない」と s16b の「ほかの AVD は数えない」は、何も固定していない。直し方: 偽の ps に、打ち切りの後だけ出す「印の無い sleep infinity」と「ほかの AVD」の行を足し、数えないことを見る。env-hook の箱の試験（ph13 など）で、`ps -o args= -p "$box"` が `ashiato-tsukau-box` で始まることを check する（Minor）
- kind: technical
- 処置: fixed D22 —— 筋を確かめた: 直す前の試験で、`snap` の awk を `ashiato-tsukau-box|sleep infinity|-avd` に広げる mutant と、env-hook.sh の箱を `exec sleep infinity` に戻す mutant は、どちらも `--self-test` rc=0 だった。直し: 偽の ps に、打ち切りの後にだけ出る「印の無い `sleep infinity`」と「ほかの AVD（`-avd ashiato-api35 -port 5556`）」の行（`FAKE_LEAVE_OTHER`）を足し、s16b はそれが出ても「片付けに残りがある」が付かないことを見る（tools/tsukau/verify-batch.sh）。env-hook.sh の ph13 に「箱のプロセスの args は ashiato-tsukau-box で始まる」の check を足した（tools/tsukau/env-hook.sh）。直した後は、awk の mutant で s16b が NG・`exec -a` を外す mutant で新しい check が NG（どちらも rc=1）。直した木で `verify-batch.sh --self-test`・`env-hook.sh --self-test` とも rc=0
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R89. R84 の直しで、starttime を書く側（`connect.start`・`listener.<pid>.start`）を試験が固定していない。書かなくなると、一時の口が確かめの後も残る
- 成果物: tools/tsukau/env-hook.sh（:357・:386・:538 の `proc_start … >`。:1457-1505 の PC の up・down の試験）
- 根拠: dn5・dn6 は `connect.start` と `listener.<pid>.start` を手で書いている。mutant で確かめた。up の :357・:386・:538 の `proc_start … >` を 3 か所とも消しても、`env-hook.sh --self-test` は rc=0 だった。R84 の後は、starttime が無いと `close_listeners` が一時の口を止めない。WSL 側の python と、手元の網の IPv4 で待ち受ける Windows 側の listen.ps1 は、確かめの後も `PC_LISTEN_S`（300 秒）まで生き続ける。これは R84 の直しで新しくできた壊れ方である。今のコードは書いているので、実害は無い。直し方: PC の up の試験で、ready の後に `listeners.pids` の各 PID が生きていないこと（または各 `.start` があること）と、`connect.start` があることを check する（Minor）
- kind: technical
- 処置: fixed D3 —— 筋を確かめた: 直す前の試験で、up の `proc_start … >"$STATE/listener.$pid.start"`・`… listener.$lpid.start`・`… connect.start` の 3 か所を消す mutant は `env-hook.sh --self-test` rc=0 だった。直し: PC の up が通る回（pc3）の直後に「up は connect.start と、一時の口ごとの listener.<pid>.start（WSL 側と Windows 側の 2 つ以上）を書き、確かめの後に一時の口は 1 つも生きていない」の check を足した（tools/tsukau/env-hook.sh の `starts_ok3`）。直した後は同じ mutant で新しい check が NG（rc=1）。直した木で `env-hook.sh --self-test` rc=0
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
- 判定: ADDRESSED（re-review 22 @13cdf363fd05d30ab0c7312f5e9a9b4ce129d44c）

## R90. R85 の処置は「fixed D22」だが、spec と design は箱を「片付けの残り」に数えると書いていない
- 成果物: openspec/changes/ch21-trial-use-before-verify/specs/verify-environment/spec.md（:84）、openspec/changes/ch21-trial-use-before-verify/design.md（D22）
- 根拠: spec.md:84 は、残りを今も「Sandbox・専用の AVD のエミュレータ・`ashiato-tsukau-` の compose project」の 3 種だけとしている。design にも `ashiato-tsukau-box` や箱の印の記述は無い。e75099e..bc20217 で design.md と spec は変わっていない。観測できる振る舞い（箱だけが残っても「片付けに残りがある」と書く）が正典に無い。R68・R86 と同じ型のずれである。直し方: spec.md:84 の列挙に「`ashiato-tsukau-box` の印を持つ、携帯の網を持たない箱」を足す。design D22 に 1 行足す。s16c を Scenario にするなら、印も揃える（Minor）
- kind: technical
- 処置: fixed D22 —— spec.md の「片付けに残りがあるとみなす」の列挙に「携帯の相手の網を持たない箱（プロセスの名前が印 `ashiato-tsukau-box` のもの。印の無いプロセスは数えない）」を足した（specs/verify-environment/spec.md）。design D22 に「箱の印」の 1 項（`exec -a ashiato-tsukau-box`・KILL の道で箱だけが残りうること・`snap` が `box:<pid>` で数え、印の無い `sleep infinity` とほかの AVD は数えないこと）を足した（design.md）。s16c は Scenario にせず試験のままにした（印は spec の本文が持ち、s16b・s16c と ph13 が固定する）。`openspec validate ch21-trial-use-before-verify --strict` は valid
- 判定: ADDRESSED（re-review 20 @68025041f3c71374b206e1f02e2d89c0c1bb250a）
