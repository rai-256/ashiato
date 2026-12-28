# CH44 仮で進めた決定の確かめ（provisional）

## D2
- 判定: 確か
- 根拠:
  1. 失うもの: 消すのは `<状態の置き場>\update` の更新係の ACE 1 つだけ（design.md:52。`/remove:g *<SID>`、`/T` なし）。記録・設定・秘密のファイルには触れない。ACE は ACL の項目で、入力が残っていれば `update_directory_acl_command` で付け直せるので `rewrite-all` にも当たらない。更新係の ACE を付けているのは更新の置き場だけ（`crates/installer/src/commands.rs:1312-1332`。更新係の SID を使うほかの所は `:539-563` `:565-577` で、どちらも `C:\ProgramData\ashiato-updater` 側）なので、ほかの置き場に残る項目は無い。本番で観測された項目も update だけ（CH43 run 49616288008 の install-windows のログ「`C:\ProgramData\ashiato\update NT SERVICE\ashiato-updater:(OI)(CI)(RX)`」）。`uncaptured` / `discarded` / `exported` / `rewrite-all` のどれも起きない
  2. 条件を確かめた: 走らせ直しで更新係を登録するのは `main.rs:2921-2922`（`if !service_exists(..) { register_updater_command }`）、権限は `:2943-2946`。design の呼ぶ場所 3（登録と権限の後）なら、登録し直した回も名前を引ける。初回の登録は `:2780-2788`、更新の置き場の権限は `:2799-2802` の後なので場所 1 も登録の後。更新（`update_install_attempt`、`:1793-1796`）は登録しないので、未登録なら飛ばす（1332 を避ける。`commands.rs:1310-1311` のコメントと一致）。update が無いまま走らせ直しの分岐に入る道（`main.rs:2701` の判定は設定とプログラムの有無だけ、update を作るのは `:2734` の `if fresh` と `:1792`）も、条件で飛ばすので止まらない
  3. 費用: 命令 1 本と単体の試験 1 本。範囲は `crates/installer/src/{commands,main,lib}.rs` の中。要件の本文の変更（走らせ直しで消す）は Q1 で本人が A を選んだもの（deep-answers-1.txt「Q1 -> A. 版を上げる更新と、同じ版の走らせ直しの両方で消す」）で、仮の決定が足したものではない
  4. `rests_on` について: 場所 3（走らせ直し）は Q1 の答えに乗るが、Q1 は本人が答えた問いで確認バッチで変わる仮ではないので、載っていなくても隠れた土台にはならない（記録するなら `--follows Q1`）。項目が無いときの `/remove:g` の終わり方は未確認（premises.md の 7 行目、確かさ 2）だが、外れれば既存の場面「同じ版で走らせ直すと、更新の手順に入らない」（`tools/release/update-apply-install.sh:28`。更新係は既定で入る —— `:435`）が merge の前に赤くするので、失うものは無い（反転条件 design.md:67）

## D3
- 判定: 確か
- 根拠:
  1. 失うもの: 試験の台本（`tools/release/update-apply-install.sh`）に場面を足すだけで、製品のデータも外へ出るものも無い。前準備の `icacls /grant "NT SERVICE\ashiato-updater:…"` は名前で付けるので、更新係が入っていなければ空振りの緑にならずに落ちる（tasks.md 3.1 の「付いたことを確かめてから」）。各場面の前に `C:/ProgramData/ashiato-updater` などを消して作り直す（`update-apply-install.sh:192-204`）ので、付けた項目は後の場面に漏れない
  2. 費用: install-windows の時間の上限は 125 分（`.github/workflows/ci.yml:771`）。main の直近の緑の 2 回は 66 分と 65 分（`gh run view` の install-windows の startedAt/completedAt。2026-12-15 04:36→05:43、2026-12-13 15:05→16:10）で、場面 2 つ（いまの場面は 34 本）を足しても上限まで余裕がある。範囲は Global Constraints が許す台本の中
  3. `follows` は無い。2 つ目の場面（同じ版の走らせ直し）は Q1 の答え（A）と同じ向き
  4. `rests_on`: 2 つ目の場面は Q1 に乗る（本人の答えなので D2 と同じく隠れた土台ではない）。D2 の消し方の形（`/T` の有無など）には乗らず、後の観測（`icacls C:\ProgramData\ashiato /T` に更新係の行が無い）だけを見るので、D2 の反転条件で形が変わっても試験は使える

## D4
- 判定: 否
- 根拠:
  - 条件 4（`rests_on` に挙がっていない土台の決定がある）で否。台帳の `keeps` は「CH44 の CI でも前準備で判定が項目を拾うことを見るので、判定が空振りしたまま merge しない」と書き、design.md:84 も「D3（仮）の前準備…が、判定が空振りしていないことの確かめになる」と書く。D4 の「失わない」（空振りの緑で merge しない）は D3 の前準備に乗っているのに、`rests_on` は `[]`。D3 は仮なので確認バッチで変わりうる（例: 本人が場面を足さないことにする、反転条件 design.md:77 で畳む）。そのとき D4 の根拠が崩れたことを台帳が示せない
  - 条件 1〜3 は満たす（中身は確か）: 直す前の赤は確かに CH43 の CI に出ている（`gh run view 49616288008 --log-failed` の install-windows に「NG: 状態の ACL に更新係がある」と、`C:\ProgramData\ashiato\update NT SERVICE\ashiato-updater:(OI)(CI)(RX)` の行）。判定の字面は CH43 のブランチと同じ（`git diff origin/main origin/feat/ch43-fix-pipefail-grep-q-race -- tools/release/update-check-install.sh` の 249 行が `grep -Fi … >/dev/null`）。PR の run は後の push で取り消される（`ci.yml:7-9` の `cancel-in-progress: true`）ので、CH44 の PR の中で赤を見る手順が下流に無いのも事実。失うものは無く、費用は「赤をもう一度は見ない」だけ
  - あわせて: D4 は Q2 の本人の答え（deep-answers-1.txt「Q2 -> A. …CH44 の CI で緑を見る（直す前の赤は CH43 の CI で出ている）」）そのものなので、`follows: Q2` が載っているべき。台帳に戻すなら `--follows Q2 --rests-on D3` で載せ直す

## D6
- 判定: 確か
- 根拠:
  1. 失うもの: 直す前の版のインストーラが付け直すのは更新の置き場の読みの ACE 1 つで（`commands.rs:1324-1329` の旧コード）、次にこの版以降で入れ直せば D2 で消える。記録・設定・秘密は書き換えない。更新係のプログラムは更新の置き場を開かない（premises.md の 1 行目。`crates/updater/src`・`crates/update-check/src` が使うのは `C:\ProgramData\ashiato-updater` だけ）ので、ACE が付いている間も外へ出るもの（`exported`）は無い
  2. 防げないことを確かめた: 同じ系統で版が違えば古い版でも `Update`（`crates/installer/src/update_plan.rs:13-25`）で、古い版の `update_install_attempt` が旧 `update_directory_acl_command` を呼ぶ。古い版のコードは変えられない。`rollback`（`main.rs:2002-`）と `repair`（`main.rs:3585-`）は `update_directory_acl_command` を呼ばない（呼び出しは `main.rs:1794` と `:2800` の 2 か所だけ。`grep -n update_directory_acl_command crates/installer/src/main.rs`）ので、消した項目を戻さない
  3. 費用: `docs/install.md` の 1 行（tasks.md 4.1。Global Constraints の触ってよいファイルの中）。要件の本文は変えない
  4. `follows`・`rests_on` は無く、挙がっていない土台も無い（D2 の消し方に乗るのは「次にこの版以降で入れ直せば消える」だが、これは D1・D2 のどの形でも成り立つ —— 付ける命令から更新係が外れれば、名前で付いた項目は D2 が登録済みのときに消す）
