# CH44 の深掘りの問いの検査（deep-review）

対象: `openspec/changes/ch44-updater-no-state-read/deep-questions.json`（Q1・Q2）と `premises.md`。
手順 1〜5 は問いの一覧を見る前に、依頼（`docs/changes/CH44.md`）・正典（`openspec/specs/distribution/spec.md`）・コードから独立にやり直した。

## 手順ごとの記録

- 手順 1（要件どうしの衝突）: 1 件。`update` フォルダについて、状態の置き場の Requirement（spec.md:1157-1209）と更新の手順の Requirement（spec.md:3061）が違う主体の組を言っている → R5
- 手順 2（扉の幅）: CH44 は `satisfies: []`・扉なし。正典の Scenario「更新係のアカウントは状態の置き場を読めない」（spec.md:2302-2305）の幅を見た。WHEN が「インストールした後に」だけで、更新の後・走らせ直しの後を覆わない。開発版のアカウント（spec.md:2278 が名指す `ashiato-updater-dev`）も Scenario に無い → R2・R4
- 手順 3（新たに立つ一方通行）: 該当なし（確かめた範囲: 更新係のコード `crates/updater/src`・`crates/update-check/src` は `C:\ProgramData\ashiato-updater` だけを開き、`update\` を読まない。項目を外しても消えるデータ・外へ出たデータ・凍結した行の書き直しは無い。正典に例外を足さない側を選んでも要件の本文は変わらない）
- 手順 4（日常に影響する選択）: 該当なし（確かめた範囲: ACL の項目は利用者の画面・通知・容量に出ない。本番の PC で 1 回インストーラを走らせる手間だけ）
- 手順 5（既存コードが要件を満たしていない箇所）: `commands.rs:1324-1329` が更新係の `(OI)(CI)RX` を足す（spec.md:2290・2302-2305 に反する）。初回（`main.rs:2798-2802`）と版の更新（`main.rs:1793-1796`）の両方で付く。単体の試験 `lib.rs:629-630` はこの違反を「付くこと」として固めている。いまの命令は `/grant:r` で、並べていない主体の項目を消さない（premises の行 3）。同じ版の走らせ直し・消した後の入れ直し・`repair` は `update` の ACL に触れない（ACL は `main.rs:2734` の `if fresh` の中だけ）→ 問いが拾っている（Q1）。検査の側の抜け → R2
- 手順 6（過去の取りこぼし）: `upstream_misses.py report` のうち当てはまるもの —「前の版のコードが関わる移行の道は、前の版の置き場の状態から新しい版の判定を走らせる試験を tasks に置く」（ch37 Q4）→ R2。「OS の仕組みの既定の振る舞いを premises に挙げる」（ch37 Q3）→ R1。「構造の検査はどの CI の job が毎回走らせるか」（ch17 Q3）→ R2。「CI 前には実地結果を完了証跡にできない」（ch22 Q8）→ R3。「他の change と同じ決まりを変える順」（ch30 Q6）→ 順は本人が CH43 Q5 で決めていて、Q2 が同じ行の扱いを問うている（抜けなし）
- 手順 7（族の網羅）: Q1 は「どのインストーラの実行で消すか」を 3 つの走らせ方で問う。兄弟の走らせ方と置き場が一覧に無い → R4
- 手順 8（前提の確かさ）: `premises.md` はある。`loss` のある決定は無い（Q1・Q2 とも `open`）ので「前提が誤りうる」は当たらない。確かさの段と確かめ方は合っている（読んだだけの行は 2〜3、知識だけの行は 1）。ただし問いの `points`・`cost` が premises に無い事実を言い切っている → R1・R3

## R1. Q1 の「消す命令は、項目が無ければ何もしない。何度走らせても結果は同じ」は前提の表に無く、update フォルダが無い場合と更新係のサービスが無い場合に成り立たない
- 成果物: openspec/changes/ch44-updater-no-state-read/deep-questions.json
- 根拠: Q1 の `points` 3 つ目 / `premises.md` に icacls の `/remove` が「項目が無いとき」「置き場が無いとき」にどう終わるかの行が無い / `crates/installer/src/main.rs:2734-2755`（`update` を作るのは `if fresh` の中と `main.rs:1786-1791` の版の更新だけ。走らせ直しの分岐（`main.rs:2908` 以降）は作らない）→ ST58 より前の版で作った状態の置き場を「消した後に入れ直す」（設定があるので fresh でない）と `update` が無いまま走らせ直しの分岐に入り、そこへ ACL の命令をかけると icacls は対象が無くて落ちる / `crates/installer/src/commands.rs:1310-1311`（登録されていないサービスの名前は icacls が名前で引けず 1332 で落ちる。`docs/install.md:40` は更新係のサービスを手で消す手順を案内している）
- kind: premise
- 提案: `points` の 3 つ目を premises の行（確かさ 1〜2、下流で 4 へ）に移し、Q1 の context に「消す命令は更新係を名前でなく SID（`commands::service_sid`）で指し、`update` が無ければ作ってから（または飛ばして）かける」を書く。A を選んだときの `cost` に「走らせ直しで ACL の命令が落ちるとインストール全体が止まる」を足す。
- 処置: fixed deep-questions.json — Q1 の points から「何度走らせても同じ」を外して context に移し、SID で指すことと update が無ければ飛ばすことを書いた。A の cost に「命令が落ちると走らせ直し全体が止まる」を足した。premises に行を足した（確かさ 1、下流で 4 へ）

## R2. 既に入っている PC が直ることを確かめる道が、問いにも前提にも無い（CI の前の版の zip は同じ commit から組むので、直した後は項目が一度も付かない）
- 成果物: openspec/changes/ch44-updater-no-state-read/deep-questions.json
- 根拠: `.github/workflows/ci.yml:695-704`（更新の試験の zip は同じ commit から版番号だけを替えて組む → 直した後の CI では「前の版」も項目を付けないので、「付いていた項目を更新で消す」道を通らない）/ `tools/release/update-check-install.sh:249-250`（更新係の否定の判定は初回のインストールの後だけ）/ `tools/release/update-apply-install.sh:121-148`（`assert_update_acl` は書きの無い主体を通すので、更新係の読みがあっても落ちない。`:401-405`・`:729-730`）/ 正典の Scenario（spec.md:2302-2305）は WHEN が「インストールした後に」だけ / `crates/installer/src/lib.rs:615-631`（単体の試験が更新係の項目を「付くこと」として持つ）/ 依頼の「どこまで」2 つ目（既に入っている PC の ACL を次の配布で直す道）
- kind: technical
- 提案: Q2 を「新しく入れた PC」と「既に項目が付いている PC」の 2 つの確かめ方に分けるか、Q2 の context に足す。後者は、更新と（Q1 で A なら）同じ版の走らせ直しの前に、CI が `update` に更新係の `(OI)(CI)RX` を付けておき、走らせた後に `icacls … /T` で消えたことを見る形（試験の側で前の版の状態を作る）。`assert_update_acl` に「更新係の項目が無い」を足すか、正典に更新・走らせ直しの後の Scenario を足すかも、spec の段の論点として書く。
- 処置: fixed deep-questions.json — Q2 の context に、CI が先に更新係の項目を付けてから更新・走らせ直しをし icacls /T で消えたことを見る試験と、正典に足す Scenario を書いた（どちらの案でも行う）。premises に前の版の zip の行を足した

## R3. Q2 の A の「判定の 1 行だけを直したコミットの CI で直す前の赤を見る」は、CI がそのコミットで走ることを前提にしているが、前提の表に無い
- 成果物: openspec/changes/ch44-updater-no-state-read/deep-questions.json
- 根拠: `.github/workflows/ci.yml:7-9`（PR の run は ref ごとの組で `cancel-in-progress: true`。製品の直しを続けて push すると、直す前のコミットの run は取り消される）/ `ci.yml:770-773`（install-windows は timeout 125 分の Windows の job）/ `ci.yml:14-17`（Actions の 2,000 分/月を使い切った実測。Windows は 2 倍）/ グラフは publish でまとめて push する（`CLAUDE.md` の「正式な実行経路はグラフ」）/ Q2 の B の `cost`「本物の Windows で見ないまま merge する」も、CH44 の PR でも install-windows 自体は走る（`ci.yml:102` が `crates/` と `tools/release/` の変更で windows=true にする）ので、見ないのは否定の判定の確かさだけ
- kind: premise
- 提案: premises に「直す前のコミットの install-windows を走りきらせる手順（push を分けて待つ）があるか」の行を足し、A の `cost` に「install-windows を 1 回多く走らせ、終わるまで製品の直しを push できない」を書く。赤を見る代わりに、直す前の ACL の出力を与えると判定が落ちる自己試験（`--self-test`）で確かめる案も並べる。B の `cost` は「Windows の CI は走るが、更新係の否定の判定は競合で当てにならない」に直す。
- 処置: fixed deep-questions.json — Q2 の A の context と cost に、PR の CI が後の push で取り消されるので赤で終わるまで次を push しないことを書いた。B の cost を「Windows の CI は走るが否定の判定が当てにならない」に直した。premises に concurrency の行を足した

## R4. Q1 の走らせ方の族に、兄弟の場合（開発版の置き場・直す前の版のインストーラ・消した後の入れ直し・repair・戻し）が無い
- 成果物: openspec/changes/ch44-updater-no-state-read/deep-questions.json
- 根拠: `crates/installer/src/layout.rs:33-45`（開発版も同じ `update_directory_acl_command` を通り、`C:\ProgramData\ashiato-dev\update` に `NT SERVICE\ashiato-updater-dev` が付く）/ spec.md:2278（Requirement は開発版のアカウントも名指す）/ `tools/release/update-check-install.sh:250`（判定は正式版の置き場だけ）/ `crates/installer/src/update_plan.rs:13-25`（同じ系統で版が違えば古い版でも `Update` → 直す前の版のインストーラで走らせると、古いコードが項目を付け直す）/ `main.rs:2701-2710`（プログラムが無い入れ直しは版を比べずに走らせ直しの分岐へ）/ `main.rs:2002-` の `rollback` と `repair` は `update` の ACL に触れない
- kind: technical
- 提案: Q1 の context（または図）に走らせ方の全部を並べる: 初回・版の更新・同じ版の走らせ直し・消した後の入れ直し（走らせ直しと同じ分岐なので A なら直る）・`repair`（触れない）・`rollback`（触れない。直した ACL は残る）・直す前の版のインストーラでの更新（また付く。防げないので install.md か design の Risks に書く）・開発版の置き場（同じ直しが当たる。CI の判定は正式版だけ）。新しい問いにはしなくてよい（どれも失うものが無い）。
- 処置: fixed deep-questions.json — Q1 の context に走らせ方の全部（入れ直し・repair・rollback・直す前の版のインストーラ・開発版の置き場）と、それぞれで項目がどうなるかを並べた。新しい問いにはしない（失うものが無い）

## R5. update フォルダの ACL は、状態の置き場の Requirement と食い違ったままで、CH44 がその食い違いを扱うかどうかが書かれていない
- 成果物: openspec/changes/ch44-updater-no-state-read/deep-questions.json
- 根拠: spec.md:1173-1174（状態の置き場の下の全部で「読みを持つのは 2 つのサービスのアカウントとインストールした本人だけ」）・spec.md:1208-1209（「2 つのサービスのアカウントのほかに書きを持つ項目が無い」）と、spec.md:3061（`update` は管理者と SYSTEM だけが書け、サーバと DB が読む）/ `commands.rs:1313-1323`（本人の読みが無く、Administrators と SYSTEM に `M`）/ `tools/release/install-check.sh:925-927`・`:958-964`（状態の置き場の判定は `update` を見ない）/ note の「サーバと DB のサービスの読みはそのまま残す」
- kind: conflict
- 提案: 同じフォルダの ACL を CH44 が直すので、note か Q1 の context に「この食い違い（管理者と SYSTEM の書き・本人の読みが無いこと）は CH44 の範囲の外に置き、正典の状態の置き場の Requirement に `update` の例外を書くかは別に扱う」と書く（範囲を広げるなら B の問いにする）。spec の段が Scenario を足すときに、状態の置き場の判定で `update` を見る形に広げて別の赤を作らないこと。
- 処置: escalated —— 問いを直して本人に返した（spec の段が deep.md の「問いの検査の指摘の返し先」に書く）。note に、update フォルダの ACL と状態の置き場の正典のずれは範囲の外に置き、広げたいときは Q1 の自由記入に書くよう書いた。spec の段は判定を update まで広げて別の赤を作らない

