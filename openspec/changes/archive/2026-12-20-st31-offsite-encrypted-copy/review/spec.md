# ST31 spec-review（上流の成果物の整合）

対象: `openspec/changes/st31-offsite-encrypted-copy/`（proposal・specs 3 つ・design D1〜D21・tasks・deep Q1〜Q11・defaults C1〜C15・premises P1〜P14）、
`docs/stories/ST31.md`、`docs/requirements.md` の FR-68/69/70/109・NFR-9・NFR-15・PERM-7・扉 24、ST30 の gate 済みの仕様 `docs/briefs/deps/ST30@574a461/`。

## 機械の検査（2026-12-04、ブランチ docs/st31-upstream の 50b3dcb2e）

- `openspec validate st31-offsite-encrypted-copy --strict` → valid。INFO「distribution MODIFIED … `本人はインストーラのサブコマンドで、拠点内のバックアップの置き場…` not found」は ST30 が archive 前だから（想定どおり）
- `python3 scripts/check_chain.py .` → **FAIL 1 件**「整合の確認の後に要件が変わった（この監査を名指ししない改訂）: FR-109」・warn 1 件（FR-109 に SHALL が 2 つ）。観点 8（stories.json からの再生成との一致）は通っている → R1
- `python3 scripts/check_scenarios.py . st31-offsite-encrypted-copy` → FAIL（担保なし 98 件）。内訳は ST31 の 83 本（data-durability 53・data-sensitivity 3・distribution 27）と、ST30 の `backup-dir` から写した 15 本。上流の段では試験が無いので想定どおり。tasks.md は 83 本を全部名指ししている（`grep -F` で確かめた。名指しの無いのは ST28 の 1 本と ST30 の 15 本だけ）
- `python3 scripts/review_triage.py . st31-offsite-encrypted-copy` → OK（指摘 17 件 / 仮決め 0 件 / 要件へ戻すもの 5 件。review/deep.md の分）
- `python3 scripts/spec_overlap.py candidates . st31-offsite-encrypted-copy` → 1 件（st30-daily-weekly-backup / distribution / `backup-dir` の Requirement。自分 MODIFIED・相手 ADDED）→ 観点 7
- 補足: `python3 scripts/provisional.py pending …` → `["D3","D5","D6","D10"]`（graph の provisional_review が書くもので、いまは指摘しない）

## R1. FR-109 の最新の ★ が整合の確認の監査を名指ししておらず、check_chain が落ちている
- 成果物: docs/requirements.md
- 根拠: `python3 scripts/check_chain.py .` →「[FAIL] 整合の確認: 整合の確認の後に要件が変わった（この監査を名指ししない改訂）: FR-109」。docs/requirements.md:1053-1054（FR-109 の最新の ★「★ 2026-11-30 訂正。ST31 の深掘り Q1（本人の選択）…」に監査のファイル名が無い）。同じ日に改訂した FR-68（:954）・FR-69（:957）・FR-70（:961）・NFR-9（:1406）の最新の ★ は `docs/audit/2026-11-30-st31-fr69-consistency.md` を名指ししていて落ちていない（scripts/consistency_triage.py:136-138 は最新の ★ に監査の名前があるかを見る）。tasks.md:118（Task 10.3）は `check_chain.py` rc=0 を検証に持つので、このままでは下流の検証も通らない
- kind: technical
- 提案: FR-109 の 2026-11-30 の ★ が、その監査（`2026-11-30-st31-fr69-consistency.md`）で確かめた改訂なら、★ の文にその名前を足す。確かめていない改訂なら /requirements の Step 5 をやり直す。どちらでも、終わったら `check_chain.py` rc=0 を確かめる
- 処置: fixed ../../../docs/requirements.md （FR-109 の ★ 2026-11-30 に監査の名前を足した。check_chain rc=0）

## R2. 時計が先へ進んで戻らないと、拠点外の 12 か月分がまとめて消える。D9（仮）が失う側を選んでいる
- 成果物: openspec/changes/st31-offsite-encrypted-copy/design.md
- 根拠: design.md:102-109（D9: 外さないのは「T の組を取った回に ST30 が時計を理由に古い組を消さなかった」その回だけ。「その回の判断をそのまま使い」）/ specs/data-durability/spec.md:229-231・:262-266（Scenario も 1 回だけを見る）/ ST30 design.md:116（「その回だけを見送ると、次の日の回は前回から 1 日に見えて、進む前の組をまとめて消す」。だから ST30 は Q11・Q14 の本人の答えで、進む前の組を 30 日残す。D52）/ ST30 design.md:390（D50: 進む前の組を残している回は `retention_skipped` を書き直さない → 飛んだ後の 2 回目からは、ST31 は ST30 の「消さなかった」を受け取らない）/ defaults.md:33（C5「ST30 deep Q7 と同じ規則を当てる」。Q11・Q14 は写っていない）/ docs/requirements.md:961（FR-70 ★「時計が狂った回は消さない」）。
  例: ST30 の回は毎日ある（ST30 spec data-durability:5-6）ので、時計の飛びを最初に見るのはふつう平日の増分の回になる。月曜〜土曜のどこかで時計が 13 か月先へ進むと、その増分の回が `clock_ahead` になり、次の日曜の完全の回は前回から 1 日に見えて ST30 は消さなかった印を出さない。D9 は日曜の組の時刻（13 か月先）から 12 か月前より古い `full` を全部外す。D9 の守りは一度も効かず、残るのは「最後に送れた写し」だけになる。外した後の `prune --max-unused 0`（D10）で中身も戻らない（日曜に飛んだときも、2 回目の日曜で同じことが起きる）
  加えて、`order_mismatch` は ST30 では「消さない」理由（ST30 design.md:114・ST30 spec data-durability:526）なのに、D9 では「その写しだけ残してほかは消し続ける」（design.md:109）。同じ状態の口に同じ語が違う意味で並ぶ。D9 には反転条件も無い（design.md:202 の「反転条件と一緒に置いた」と食い違う。（仮）で反転条件の無いものは D3・D9・D11・D19 の 4 つ）。`provisional.jsonl` にも D9 は載っていない
- kind: irreversible
- loss: discarded
- 提案: 失わない側は高くつかない（保管先は本人の機器で料金は 0 円。残す期間のぶん空きを使うだけ）。ST30 の Q11 と同じ形で「時計が先へ進んだ回より前の写しは、その回から一定の期間（12 か月か、ST30 と同じ 30 日か）外さない」を spec の Requirement と Scenario（平日の増分の回で時計が先へ進み、次の日曜の完全を送る）に置く。期間の長さが本人の Q4 の答えに当たるなら A として本人に返す。`order_mismatch` は ST30 と同じ意味にするか、別の語に分ける
- 処置: escalated — 第 2 回 Q14。初めは fixed D9 仮で閉じた（以下）が、merge gate で別の席が D9 の「失わない」を否とした（provisional-review.md D9）ので、A として本人に返した。答え「境目をまたぐ写しだけ守り、重ねて延ばさない」を D9 と D23（仮）・spec data-durability に写した。初めの直し: （失わない側: ST30 が clock_ahead と見た回の後に送れた組が 52 になるまで、その回より前のスナップショットを外さない。平日の回で飛んだ Scenario を足した。order_mismatch は future_snapshot に分けた。反転条件は D3・D9・D11・D19 に足した。provisional.jsonl に D9）

## R3. 送るのをやめた組の区切りの写しは、どこからも外されず 12 か月を越えて残る
- 成果物: openspec/changes/st31-offsite-encrypted-copy/specs/data-durability/spec.md
- 根拠: spec data-durability:98（区切りを外すのは「組の全体の写しが確定する」ときに「その組の」区切りだけ）/ :10-11（送り終える前に次の完全が取れる・送っている組が保持で消える → その組の送りをやめる。やめた組の区切りの写しを外す文は無い）/ :197（終了コード 3 で外すのは「その送りの写し」で、区切りの写しを含むか書いていない）/ design.md:104（D9 が選ぶのは `full` の写しだけ）/ design.md:186（初回は数日かかり、送り終わる前に次の完全ができる、を想定している）/ Scenario :71-75 の THEN「前の組の全体の写しは保管庫に無い」は、やめた組の全体はそもそも作られないので、何もしなくても真になる。
  やめた組の区切りの写しが持つ塊（本文ごと消した記録の本文を含みうる）は、`prune` でも消えずに残り続ける。Q4（12 か月より前は消す）・Q5（消す前の写しに **12 か月**残ることを受け入れた）・D10（外した写しの中身を残さない）の範囲を越える
- kind: technical
- 提案: 「組の全体の写しが確定したら、その組以外の組の区切りの写しも外す」（または、送る組を替えたときに前の組の区切りを外す）を Requirement に足す。Scenario :71-75 の THEN を「前の組の名前の印を持つ写しは、区切りも含めて保管庫に無い」に直し、新しい組の全体が確定した後を見る。終了コード 3 のときに外す範囲（区切りの写しを含む）も文にする
- 処置: fixed specs/data-durability/spec.md （全体のスナップショットが確定したら、送りをやめたほかの組の区切りも外す。終了コード 3 は区切りも外す。Scenario を足し、THEN を直した）

## R4. 拠点内の暗号化を入れた後も、入れる前の平文の組が外付けに 30 日以上残る。D6（仮）は失う側を選んでいる
- 成果物: openspec/changes/st31-offsite-encrypted-copy/design.md
- 根拠: deep.md:112（spec の段が決めること「入れる前に取った暗号化していない組を、30 日の保持で消えるまで残すか。外付けに置いた組は、入れた後もそれまでは読める」）/ design.md:80-82（D6（仮）: 書き換えず 30 日の保持のまま残す。退けた案は「消すと 30 日の戻し先を失う」）/ specs/data-durability/spec.md:287・:324-328 / docs/requirements.md:1051-1054（FR-109: 外付けは別の PC の管理者が所有権を取って読める。それが暗号化を入れる理由）/ ST30 design.md:116・:382（時計が先へ進む・PC を止めると、前の組は 30 日より長く残る）/ provisional.jsonl の D6 は `keeps`・`cost` が null で、どちらの側も失わないことを示していない。
  残せば、本人が守ろうとした外付けに平文が 30〜37 日（時計の守りが効けばさらに長く）残る（`exported`）。消せば 30 日の戻し先を失う（`discarded`）。暗号化し直す案は書き換えの途中で落ちる危険を理由に退けた。どちらの側も失うものがあり、仮で閉じる条件（失わない側があって高くつかない）に当たらない
- kind: irreversible
- loss: exported
- 提案: A として本人に返す。案は (a) 残す（いまの D6）、(b) `backup-encrypt on` のときに、選んだ置き場の平文の組を消すかを本人に選ばせる（消せば戻し先が暗号化した組の分だけになる）、(c) 新しい名前で暗号化した組を作ってから元を消す形で、前の組を暗号化し直す（時間と空き）。答えに合わせて `backup-encrypt on` の出力の文（distribution:104）も直す
- 処置: fixed D6 仮（入れる前の平文の組は ST30 で本人が受け入れた置き場に既にあり、残しても読める人は増えない。消すのは戻らないので残す側。backup-encrypt on がその置き場を示す。早く無くしたい場合の形を反転条件に置いた。provisional.jsonl の D6 に keeps・cost）

## R5. 拠点内の暗号化を入れると、置き場に書いた暗号化したファイルを誰も確かめない
- 成果物: openspec/changes/st31-offsite-encrypted-copy/specs/data-durability/spec.md
- 根拠: spec data-durability:284（DB の写しの確かめを一時の場所で済ませてから暗号化する）/ design.md:66-69（D5: 確かめは一時の場所の平文に掛け、暗号化して書いた後の読み戻しは無い）/ ST30 design.md:89（D13: 写し終えたら組の DB を `pg_verifybackup` で確かめ、通らなければ `verify_failed`、次の回は完全）/ ST30 design.md:279（D40: 共有する前に、前の完全の組のファイルの大きさと SHA-256 を読んで確かめる）/ design.md:68（D5 の共有は「目録の SHA-256 が同じで、鍵の指紋が同じ」だけを見る。目録の SHA-256 は平文のものなので、前の組の暗号化したファイルが壊れていても気づかない）。
  外付けへの書き込みで壊れた暗号化した組は、取れた回として数えられ、次の増分の元にもなる。壊れていたと分かるのは戻すときだけになり、ST30 の「写した後に確かめる」が守っていたものを失う
- kind: technical
- 提案: 暗号化して書いたファイルを読み戻して解き、平文の SHA-256 が一時の写しと合うことを確かめてから目録を書く、を Requirement に足す（合わなければ ST30 と同じ `verify_failed`）。共有する前の前の組の確かめも、解いて SHA-256 を見る形にする。それぞれ Scenario を置く（書いたファイルを 1 バイト壊す差し込みで `verify_failed`、前の組の暗号化したファイルを壊すと共有せずに写す）
- 処置: fixed D5 （書いた後に読み戻して解き SHA-256 を確かめてから目録を書く・共有の前に前の組を解いて確かめる。Scenario 2 本）

## R6. 拠点内の暗号化を入れたまま鍵が無い・替わったときの振る舞いが無く、ST30 の保持が止まりうる
- 成果物: openspec/changes/st31-offsite-encrypted-copy/specs/data-durability/spec.md
- 根拠: spec data-durability:283（目録も暗号化する）/ :288（鍵が無いときに断るのは「入れる」ときのインストーラの口だけ）/ :13（鍵が無いことを理由に拠点内のバックアップを止めない）/ distribution:11（`offsite-key new --replace` は新しい鍵と保管庫に替えるが、拠点内の古い鍵の組に触れない）/ design.md:67（拠点内の鍵は拠点外の鍵から HKDF で作るので、鍵を替えると拠点内の鍵も替わる）/ ST30 design.md:292（目録はあるが読めない組は消さない）・:305（残す組が目録の読めない組に依る回は、どの組も消さない。その鎖が期間を過ぎれば、ほかと同じに消える）。
  次の 3 つが決まっていない:
  1. 印が入っていて鍵を読めない回（資格情報ストアを失った・読めない）に、組を平文で取るのか（本人が暗号化を選んだ外付けに平文が出る）、取らないのか（拠点内のバックアップが止まり :13 と食い違う）
  2. 鍵を替えた後や鍵を読めない間は、暗号化した組の目録をサーバが読めない。ST30 は目録が読めない組を消さず、それに依る回はどの組も消さない（:292・:305）。読めない組は鎖の日付も種類も読めないので、それが期間を過ぎたかを ST30 がどう見るかが決まっていない。決まらなければ、その間は外付けの空きが減り続けて `no_space` になりうる。古い紙の鍵がいつまで要るかも本人に示されない
  3. 暗号化を切った後の平文の増分が暗号化した完全に依る鎖（:336-340）を組み直す Scenario が無い（:330-334 は逆向きだけ）
- kind: technical
- 提案: 1 は失わない側として「印が入っていて鍵が無い回は、選んだ置き場でなく既定の置き場（状態の置き場。DB と同じドライブなので読める人は増えない）に平文で取り、状態とログに語を残す」がある（ST30 D35 の「届かなければ既定の置き場へ」と同じ形）。これを採れないなら A として本人に返す。2 は、保持・鎖・時計の守りが読む欄（種類・通し番号・依る組・時刻）を目録の外の印に平文で置き、鍵が無くても保持が走る形にする。`--replace` の出力に「拠点内の暗号化した組は前の紙の鍵で 30 日解ける」を足す。それぞれ Scenario を置く。3 は Scenario を 1 本足す
- 処置: fixed D22 仮（1: 鍵を読めない回は既定の置き場に暗号化せずに取る。2: encryption.json に保持・鎖・時計の守りの欄を平文で置き、鍵なしで保持が走る。--replace の出力に前の紙を 30 日残すことを足した。3: 逆向きの鎖の Scenario を足した）

## R7. repair の後、拠点内の暗号化の印が黙って外れ、本人は入れ直す案内を受けない
- 成果物: openspec/changes/st31-offsite-encrypted-copy/specs/distribution/spec.md
- 根拠: distribution:183（`repair` の案内は `offsite-dest` と `offsite-key enter` だけ）/ distribution:107（`repair` は印を勝手に入れない。設定のファイルを作り直すので、印は消える）/ distribution:222（ST30: `repair` の後は `backup-dir` で選び直すよう示す）/ Scenario distribution:205-209 は保管先の案内だけを見る。
  `repair` の後に本人が `backup-dir` で外付けを選び直すと、その後の組は平文で外付けに書かれる。本人が暗号化を選んだ外付けに平文が出る（`exported`）
- kind: technical
- 提案: `repair` の案内に「拠点内の暗号化を入れていた場合は `backup-encrypt on` で入れ直してください」を足し、Scenario distribution:205-209 の THEN に入れる。失わない側で、費用は案内の 1 文だけ
- 処置: fixed specs/distribution/spec.md （repair は拠点内の暗号化の印も持たない設定を作り、backup-encrypt on の案内を出す）

## R8. 一時の写しが状態の置き場の空きを食い、拠点外の送りが拠点内のバックアップを止めうる。C15 の「余白に数える」が落ちた
- 成果物: openspec/changes/st31-offsite-encrypted-copy/design.md
- 根拠: design.md:169（D19: 暗号化した完全を `offsite\staging` に解いたまま、送る数日のあいだ置く。空きが足りなければ `no_space`。どの余白で測るかは書いていない）/ design.md:75（D5: 拠点内の暗号化を入れると、組を取るたびに状態の置き場に組 1 つ分の一時の空きが要る）/ defaults.md:82-83（C15「restic の手元の目録と一時の置き場は…その大きさを ST30 の余白に数える」）。D19・D20 にも spec にも写っていない / spec data-durability:13（送れないことを理由に拠点内のバックアップを止めない）。
  拠点外の一時の写し（初回は数十 GB。P5）が状態の置き場を占めている間に ST30 の回が一時の空きを測ると、`no_space` で拠点内の組が取れない。DB と同じドライブなので、DB の書き込みの余白も削る。
  ほかにも次の問題がある:
  - design.md:169「まだ送っていない区切りの分だけ解き直す」は、D7 の 3（design.md:91: 組の全体を 1 つの写しとして送る）が組の全部の平文を要ることと合わない
  - 落ちた後に残る平文の一時の写し（`backups\staging`・`offsite\staging`）を片付ける規則が無い（ST30 D57 は書きかけを残さない理由を書いている）
  - ST30 の空きの見込みは、前の完全と相対の場所と大きさが同じ原本を「共有できる」と数える（ST30 design.md:301）。暗号化を入れた直後・切った直後・鍵を替えた直後は共有できない（D5 の 3 は同じ鍵の指紋のときだけ共有）ので、見込みが小さくなる
  - 一時の空きが足りないときの振る舞い（D5 の代償・D19）は spec に無い
  - D19（暗号化した組は解いてから送る）を担保する Scenario が無い。拠点内の暗号化を入れたまま送る Scenario は 0 本で（data-durability の Scenario のうち「拠点内の暗号化を入れ」を持つ 8 本はどれも送らない）、age の暗号文をそのまま送る実装でも全部の Scenario が通る
- kind: technical
- 提案: 一時の写しと restic の手元の目録を、ST30 の余白の確かめ（状態の置き場のドライブ）に数え、拠点外の一時の写しは拠点内の回の空きを奪わない（拠点内の回を先にし、拠点外が退く）ことを Requirement と Scenario に置く。暗号化の有無・鍵の指紋が前の完全と違う回は、原本の全部を「共有できない」と見込む。起動のときと回の始めに、残った一時の写しを消す。D19 は、組の全部を一度に解く（D7 の 3 に合わせる）か、全体の写しの作り方を変えるかのどちらかに揃える。拠点内の暗号化を入れたまま 2 回の完全を送り、2 回目に増えた保管庫の量が組の大きさより十分小さい（重複の除去が効く）ことと、取り出したファイルが平文の SHA-256 と合うことを見る Scenario を足す
- 処置: fixed D19 （組の全部を解いて送る。一時の写しと restic の手元の目録を空きの見込みに数え、拠点内の回を先にする。落ちた後の一時の写しを消す。共有できない回の見込み（D5）。Scenario 3 本）

## R9. 状態の符号の意味（D12 の対応）と、機器の空き・認証・消す失敗の振る舞いが design だけにあり、Scenario も無い
- 成果物: openspec/changes/st31-offsite-encrypted-copy/specs/data-durability/spec.md
- 根拠: design.md:125（D12: 名前を引けない・繋がらない → `unreachable`、401 → `auth_failed`、507 か空き不足 → `no_space`、forget・prune の失敗 → `prune_failed`、ほか → `send_failed`）は、状態の口の符号の意味を決める観測できる振る舞いで、`openspec archive` で正典に入らない / spec data-durability:351 は語の一覧だけ / spec data-durability:232（機器の空きや費用を理由に新しい写しを消さない）に Scenario が無い / deep.md:121（Q2: 機器の空きが無いとき、古い写しを期間より早く消さない側）/ `auth_failed`・`no_space`・`prune_failed` を出す Scenario は 0 本（3 つの spec の Scenario の本文を awk で抜いて `grep -c` した結果がどれも 0）/ design.md:179（D21: 写しの印 `pg=17`）と defaults.md:62-65（C11: 送る写しの目録に DB の大きな版を書く）は spec にも Task の本文にも無い（tasks.md:20 の名前の一覧にあるだけ）
- kind: technical
- 提案: D12 の対応を data-durability の「バックアップの状態の口に、拠点外の欄を足す」の本文へ移す。受け口が 507 を返す差し込みで「`no_space` になり、保管庫の写しは 1 つも消えない」、違う合言葉で `auth_failed`、prune を失敗させて `prune_failed` の Scenario を置く。DB の大きな版の印は Requirement の 1 文と Scenario（送った写しの印に `pg=17` がある）にし、Task 7.1 に名指しする
- 処置: fixed specs/data-durability/spec.md （失敗の種類の対応を spec に移した。auth_failed・no_space・prune_failed・pg=17 の Scenario を足した）

## R10. 紙に書くものが deep の決めごと・proposal と食い違う（機器へ入る手立てを紙に書かない）
- 成果物: openspec/changes/st31-offsite-encrypted-copy/design.md
- 根拠: deep.md:124（spec の段が決めること「火事の後に、PC なしでその機器へ入る手立て（Tailscale のアカウント・機器の合言葉、または機器のディスクを直に読む）を紙に書く内容に入れる（C12）」）/ deep.md:94（C12: 保管先の名前は「機器の場所とその機器に入る手立て」と読み替える）/ proposal.md:17（「紙には、火事の後に PC なしで機器の写しへたどり着く手立ても書く」）/ design.md:159（D17:「受け口の合言葉と私設網の入り方は本人が別に控える」）/ specs/distribution/spec.md:6・:37-40（示す紙の中身は、鍵・受け口の場所・手順の場所だけ）
- kind: technical
- 提案: deep と proposal のとおり、`offsite-key new` が示す「紙に書くもの」に、機器の置き場所と機器へ入る手立て（私設網のアカウント・受け口の合言葉、またはディスクを直に読む道）を書く欄を足し、Scenario distribution:37-40 の THEN に入れる。紙に書かない側を選ぶなら、その理由を D17 に書き、proposal を直す（火事の後に開けなくなる側なので、そのときは A）
- 処置: fixed D17 （紙に書くものに機器の置き場所と PC なしで入る手立ての欄を足し、spec と Scenario に入れた）

## R11. proposal と defaults C1 は「送っている組を拠点内の保持から守る」と言い、spec と D20 は「守らない」と言う
- 成果物: openspec/changes/st31-offsite-encrypted-copy/proposal.md
- 根拠: proposal.md:18（「送っている組は拠点内の保持で消さない」）/ defaults.md:13（C1「送っている途中の組は、ST30 の保持が消さないよう印を付ける」）。deep.md:83 は C1 の末尾だけを外し、この文は残している / spec data-durability:11・:16（「拠点内の保持は送っている組を待たない」）/ design.md:175（D20: 消えたら最も新しい完全を送る）
- kind: technical
- 提案: spec の側（守らない。新しい完全が常にあるので失うものは無い）を採るなら、proposal.md:18 の句を直し、C1 からの変更とその理由を D20 に 1 行書く
- 処置: fixed proposal.md （送っている組は守らない側に揃え、C1 から変えた理由を D20 に書いた）

## R12. 「切っている間は ST30 の組の形を 1 バイトも変えない」と、「暗号化していなくても組に印を置く」が食い違う
- 成果物: openspec/changes/st31-offsite-encrypted-copy/specs/data-durability/spec.md
- 根拠: spec data-durability:286（どの組にも、目録の外に「暗号化しているか」の印を置く）・:298（既定でも「目録の外の印は『暗号化していない』」）・:340 / tasks.md:22（「拠点内の暗号化を切っている間の組の形は ST30 と 1 バイトも変えない」）/ tasks.md:80（「切っている間は ST30 の流れのまま（1 バイトも変えない）」）/ design.md:80（D6「既定は切る（ST30 の形のまま）」）
- kind: technical
- 提案: どちらかに揃える。印を「暗号化した組にだけ置き、無ければ暗号化していない」と読む形なら、ST30 の形のままで Scenario :298・:340 の THEN を「`encryption.json` に当たる印が無い」に直す。どの組にも置くなら、tasks.md:22・:80 と D6 の「1 バイトも変えない」を外す（その場合、ST30 の書きかけの片付け（ST30 design.md:281「この回に置くものでないファイルは消す」）と ST30 の Scenario に当たらないかを Task 6.1 で確かめる）
- 処置: fixed D5 （encryption.json は暗号化した組にだけ置き、無ければ暗号化していないと読む。Scenario の THEN を直した）

## R13. Scenario の 3 本が、確かめたい性質を測れていない
- 成果物: openspec/changes/st31-offsite-encrypted-copy/specs/data-durability/spec.md
- 根拠: 次の 3 本（行番号は specs/data-durability/spec.md）
  - :24-28「保管庫の中に記録の平文が無い」: restic の保管庫は既定で中身を圧縮する。PostgreSQL も長い値を圧縮して置く。暗号化していなくても印の文字列が見つからないことがあり、「見つからない」が暗号化の証にならない（:48-52 は「鍵が無ければ開けない」も見るので測れている）
  - :244-248「消した写しだけが持っていた中身は保管庫から消える」: THEN「その原本の暗号化した大きさの分だけ減っている」は、同じ回で新しい写しが足され、圧縮と塊の詰め直し（D10）も入るので、等しいかが決まらない
  - :106-110「止まった送りは、確定した区切りを送り直さない」: THEN「保管庫の目録の分を足したものより小さく」の「目録の分」に値が無い。「1 つ目と 2 つ目の区切りの大きさを含まない」は書かれた量からは観測できない
- kind: technical
- 提案: :24-28 に陽性の対照を足す（同じ印の文字列が、拠点内の暗号化していない組では見つかる）か、「鍵が無ければ開けない」と同じ見方にする。:244-248 は乱数の原本を使い、「その原本の塊の id が保管庫の索引に無い」か「減った量が原本の大きさの 9 割以上」のように閾値で書く。:106-110 は「やり直しで書かれた量が、1 つ目と 2 つ目の区切りの大きさの和の 1 割より小さい」のように数で書く
- 処置: fixed specs/data-durability/spec.md （陽性の対照・45 MB 以上・1 割より小さい、の形に直した）

## R14. Task の検証が今の時点で既に通る・名前が食い違う・インストーラが状態の口に入る手立てが無い
- 成果物: openspec/changes/st31-offsite-encrypted-copy/tasks.md
- 根拠: 次の 4 つ
  - tasks.md:116（10.2 の検証 `grep -c "Scenario: " tools/release/install-check.sh` ≥1）は、いま 92 で通る。ST31 の印が 0 本でもチェックが付く。`tools/release/install-check.sh --check-coverage <change>`（install-check.sh:119・:1986。change の Scenario が `--list` と印で覆われているかを見る）がある
  - tasks.md:31-32（1.1）は本文で「`url=` と `sha256=`」と言い、検証の正規表現は `^sha256_(windows|linux)=` を 2 行求める。design.md:136（D14）も `sha256=`
  - tasks.md:56・:60、design.md:56（インストーラは「状態の口の鍵の指紋」を見て終える。`backup-encrypt on` も同じ口で鍵の有無を見る）。`GET /backup-status` は画面のログインが要る口（spec data-durability:350）で、インストーラがどう入るかがどこにも無い
  - tasks.md:33（1.2）の `down` が `$TMPDIR/st31-offsite.env` を消すかが書かれていない（verify-run は検証ごとの `TMPDIR` に残ったものを記録する。`.harness2/scripts/evidence.py:38-43`）
- kind: technical
- 提案: 10.2 の検証を `tools/release/install-check.sh --check-coverage openspec/changes/st31-offsite-encrypted-copy` rc=0 に替える。1.1 は lock の鍵の名前を 1 つに決め、本文・D14・正規表現を揃える。インストーラが鍵の指紋を読む道（サーバが状態の置き場に、管理者が読めるファイルで指紋を書く、など）を D4 に決めて Task 3.1・4.1 に書く。1.2 の `down` に env のファイルを消すことを足す
- 処置: fixed tasks.md （10.2 を --check-coverage に・lock の鍵の名前を揃えた・インストーラは offsite\key.json で鍵の指紋を見る（D4）・down で env のファイルを消す）

## R15. 12 か月の境目（同じ日・月の末日）が spec に無い
- 成果物: openspec/changes/st31-offsite-encrypted-copy/specs/data-durability/spec.md
- 根拠: design.md:104（D9:「12 か月前の同じ日（その日が無い月は月の末日）より前の時刻」）/ spec data-durability:227 は「12 か月前の同じ日より前の時刻」だけで、無い日の読みが無い / Scenario :238-242 は境目から 1 日以上離れた日付だけ（2025-11-30・2025-12-07 と組の時刻 2026-12-06）で、境目の日（2025-12-06）を消すか残すかが決まらない
- kind: technical
- 提案: 月の末日の読みを Requirement の本文に入れる。Scenario を 2 本足す: 境目の日（組の時刻 2026-12-06 に対して 2025-12-06 の写しは残る）と、閏日（組の時刻 2028-02-29 に対して 2027-02-28 の写しは残り、2027-02-27 は消える）
- 処置: fixed specs/data-durability/spec.md （月の末日の読みを本文に入れ、境目の日と閏日の Scenario を足した）

## R16. 子プロセスの検査が見る範囲が Requirement より狭く、spec に Rust の名前が入っている
- 成果物: openspec/changes/st31-offsite-encrypted-copy/specs/data-sensitivity/spec.md
- 根拠: data-sensitivity:9（「サーバが子プロセスとして起こす実行ファイルを…限り、子プロセスを起こすコードを 1 つの部品に集める」）/ tasks.md:43（検査は `crates/server/src` だけを見る）/ crates/server/Cargo.toml:11（`ashiato-build-stamp` は build-dependencies だけでなく通常の依存にもある）と crates/build-stamp/src/lib.rs:270・:294（`Command::new("git")`）。サーバに組み込まれる path の依存の中の子プロセスは、検査の外にある / data-sensitivity:31・:41（Scenario に `std::process::Command`・`tokio::process::Command`・`std::process::Command::new` という実装の名前がある）
- kind: technical
- 提案: 検査の範囲を「サーバが依る workspace の crate」に広げるか、Requirement の範囲を「サーバの crate のコード」に絞り、build-stamp の git が配る組み立ての実行時に届かないことを 1 行書く。Scenario の言葉は「子プロセスを起こす標準の書き方」にし、具体の名前は検査の側（tasks）に置く
- 処置: fixed D13 （Requirement の範囲をサーバの crate のコードに絞り、build-stamp の組み立てのときの git を名前で例外に置く。Scenario から Rust の名前を外した）

## R17. 新しく書いた文の言い換えが、何を指すかを曖昧にしている（重大度: 低）
- 成果物: openspec/changes/st31-offsite-encrypted-copy/specs/data-durability/spec.md
- 根拠: `python3 scripts/wording.py <change>/specs/*/spec.md <change>/design.md` が 44 か所を挙げた（合言葉・口・道・断り）。網に掛からない言い換えも多い。spec data-durability:143「受け口の名前を引き、得た番地」（受け口 = rest-server のエンドポイント、名前を引く = DNS で名前解決する、番地 = IP アドレス）・:100「錠」（restic のロック）・:195「塊」（restic のパック・ブロブ）・:97「区切り」（パート）・:22「その組の名前の印を持つ写し」（写し = restic のスナップショット。同じ文の「DB の写し」は DB のコピーで、1 文に 2 つの意味がある）・:288「インストーラの口」（サブコマンド）・design.md:29「自分の名前の道」（URL のパス）
- kind: technical
- 提案: 新しく足した文で、restic のスナップショットは「スナップショット」、ロック・パックは restic の用語、名前解決・IP アドレス・エンドポイント・パスワード・サブコマンドは一般の技術用語に直す。ST30 の正典の語（組・置き場・目録）と、要件から逐語で引いた「私設網」はそのままにする
- 処置: fixed specs/data-durability/spec.md （restic の用語（スナップショット・ロック・パック）と一般の技術用語（rest-server・URL・IP アドレス・名前解決・パスワード・サブコマンド）に直した。ST30 の正典の語と私設網はそのまま）


---

## 観点ごとの確かめ

- 観点 1（deep の決定が正典に写っているか）: Q1〜Q11 は spec の Requirement・Scenario に写っている（Q1: data-durability:7・:282-289、Q2: :143・distribution:67、Q3: distribution:156、Q4: :227、Q5: :235 の導出元、Q6: distribution:5-7、Q7: :6、Q8: :233、Q9: :232・:389-393、Q10: :350-355、Q11: :101 と 1,024 KiB/s・8:00〜24:00 の数）。覆した Q1・Q2 の古い側（「切ったら送らない」・B2）は specs に残っていない。要件へ戻すもの 5 件と扉 24 は requirements.md に ★ 2026-11-30 で入っている。
  「答えを受けて spec の段が決めること」（deep.md:108-133）の落ち先: 既定 → D6、鍵 → D4・D5、入れる前の組 → D6（R4）、混ざった鎖 → D6・Scenario（逆向きが欠ける。R6）、ST30 との両立 → D5（R5・R8・R12）、暗号化した組を送るもの → D19（R8）、ST30 の仕様の書き直し → distribution の MODIFIED、送り方 → D1・P12、機器の停止・空き → R9、届くか・取り違え → D2・D3・Task 12.1、data-sensitivity → MODIFIED、紙に書く手立て → **欠ける（R10）**、電気代 → D18、C11 → INDEX、C13 → Task 10.3、C14 → GO の段、K2 → D13・Task 2.2、Q8 の範囲 → D1・spec :233
- 観点 2: R13（測れない Scenario）・R9（本文にあって Scenario の無いもの）・R15（数の境目）
- 観点 3: R9（D12・D21）・R15（D9 の月の末日）・R16（spec の中の Rust の名前）。proposal の Capabilities（data-durability・data-sensitivity・distribution）と `specs/` は一致し、INDEX の capability の表も 3 つの行に ST31 がある（docs/stories/INDEX.md:107・:110・:112、訂正の節 :579-582）
- 観点 4: R14。依存順は Task 1（restic の lock）→ 2（spawn）→ 3（サーバの鍵）→ 4（インストーラ）→ 5〜9（送り）→ 10 で、鍵と spawn に依る Task より前にある。人間の確認待ちは 12.1（物理: device）に書かれている。`-- --list` の下限はどの Task も名指しした Scenario の数以上で、crate 名 `ashiato-server`・`ashiato-setup` と道具（`tools/check-offsite.sh`・`check-vulns.sh --self-test`・`check-licenses.sh`・`check-openapi.sh`・`check-log-private.sh`・`ports.sh`・`release/package.sh`・`release/install-check.sh`・`scripts/quiet-run`）は実在する。ST30 の試験の接頭辞 `st30_` も `origin/feat/st30-daily-weekly-backup` の `st30_tests.rs` に 185 本ある。`$TMPDIR` は verify-run が検証ごとに渡す（evidence.py:38）
- 観点 5: check_chain の観点 8（stories.json からの再生成との一致）は通っている。落ちているのは整合の確認の鮮度（R1）。ST31.md の価値・完了の判定（「切っていても拠点外の写しは暗号化」「最新の写しは古くても消えない」「月 100 円以内」）は deep Q1・Q4・Q9 と D18 に合う。satisfies に無い要件を specs は満たしにいっていない（NFR-15・PERM-7 は導出元として引くだけ）
- 観点 6: 該当なし（`spec --answers` の呼び出しではない）
- 観点 8: R17

## 観点 7: 走っている change との前提関係
- st30-daily-weekly-backup / 本人はインストーラのサブコマンドで、拠点内のバックアップの置き場を別のドライブ・外付けに選べる: 前提（ST30 が ADDED する Requirement の本文を写して、導出元の 1 文だけを変えている。ST30 は既に requires にある。写した元の 574a461 と、いまの `origin/docs/st30-upstream`・`origin/feat/st30-daily-weekly-backup`・`origin/main` の ST30 の delta の同じ Requirement は同じで、写した後の食い違いは無い）

---

# 第 3 回の答え（Q15・Q16）を写した差分の確かめ（2026-12-10、HEAD 83fa80a9d の上の作業木の差分）

機械の検査（差分の範囲で読んだもの）:
- `openspec validate st31-offsite-encrypted-copy --strict`: valid（INFO の「distribution MODIFIED … not found」は差分が触っていない MODIFIED の節で、前からあるもの。ST30 が main に入る前の枝なので archive の時に見る）
- `check_chain.py .`: OK（warn は FR-109 の SHALL 2 つで、今回の差分の外）
- `check_scenarios.py . st31-offsite-encrypted-copy`: 担保なし 127 件（上流の段なので試験はまだ無い。今回足した 5 本はどれも tasks.md に名前で 1 回ずつ名指しされている）
- `review_triage.py`: OK / `spec_overlap.py candidates`: 0 件（`[]`）
- Scenario の本数: data-durability ADDED 78・distribution ADDED 31 / MODIFIED 15。tasks の「ADDED 78 本・31 本、計 112 本」と、4.2 の下限 8（名指し 8 本）・8.1 の下限 19（名指し 19 本）は数え直して合う

足した Scenario の値の検算（D23 の数え方: E＝P から J までの日数 − 1 日、守る範囲＝[P の境目, J の境目)、守る写しは日付 + E で境目と比べる）:
- 「時計が先へ狂ったまま送り続けると…」: P 2026-12-05・J 2027-01-05 で E＝30、守る範囲は 2025-12-05〜2026-01-04。2027-01-10（境目 2026-01-10）で 2025-12-07（+30＝2026-01-06）だけ外れ、2025-12-14 は残る。2027-01-17（境目 2026-01-17）で 2026-01-11（守りの外）が外れ、2026-01-04（+30＝02-03）と 2026-01-18 は残る。THEN と合う。全部を守る退けた案なら 2026-01-11 が残るので、案を見分けられる
- 「時計が戻った知らせを取りこぼしても…」: P 2026-12-01・J 2027-12-02 で E＝365、戻りは 2027-12-02 → 2026-12-03 の 364 日で E＝1。2026-12-13（境目 2025-12-13）で 2025-12-07（+1＝12-08）が外れ、2025-12-14 は残る。THEN と合う。戻りを見つけなければ（E＝365）2025-12-07 が残るので見分けられる
- 「時計が戻った知らせも拠点内の組も無くても…」: E＝364。2026-12-13 の回は `clock_behind` で外さないが、先の日付の写し 2027-12-05 から戻り 357 日を見つけて E＝7。2026-12-20（境目 2025-12-20）で 2025-12-07（+7＝12-14）が外れ、2025-12-14（+7＝12-21）は残る。THEN と合う。ただし 2026-12-20 の回に同じ先の日付の写しからもう一度減らす（350 日）と E＝0 で 2025-12-14 も外れる —— R18
- distribution の 2 本は Requirement の本文と design D24 の文に合う（URL の字面・rc・出力）。足りないものは R19

## R18. 先の日付の写しから見つけた戻りの「同じ戻り」が定まっておらず、design の書き方どおりに作ると足した Scenario が落ちる
- 成果物: openspec/changes/st31-offsite-encrypted-copy/specs/data-durability/spec.md
- 根拠: spec data-durability:284（「1 つの戻りで足す日数を減らすのは 1 回だけにする」。何を同じ戻りとみなすかは書いていない）/ design.md:223（「件ごとに『減らした戻り』（戻った回の組の時刻）を控え、同じ戻りで 2 回減らさない」）/ design.md:225（2 の見つけ方は「送る回に」先の日付の写しがあれば、戻った分を「その回に送った組の時刻の日付まで」と数える）/ spec data-durability:373-377。検算: 2026-12-13 の回で 357 日を減らして E＝7。2026-12-20 の回でも先の日付の写し 2027-12-05 は残っているので、2 の見つけ方はまた戻りを見つける。「戻った回の組の時刻」をその回に送った組（2026-12-20）と読むと別の戻りになり、350 日を減らして E＝0、2025-12-14 が外れて THEN「2025-12-14 の写しは残る」が落ちる。Scenario が正しいのは、2 の見つけ方の戻りを最初に見つけた回（2026-12-13）か先の日付の写しで同定するときだけ。1 と 2 が同じ戻りを別の組の時刻で控えて 2 回減らす場合も同じで、そのときは Q14 で守った延びが 0 に戻る（実際の 12 か月より早くは外れない）
- kind: technical
- 提案: 2 の見つけ方の「同じ戻り」を、件ごとに「減らしに使った先の日付の写し（その中で最も新しいものの id か組の時刻）」で控え、同じ写しでは 2 度減らさないと spec の Requirement と D23 に書く。1 で既にその件の J の後の戻りを減らしていれば 2 では減らさない、も同じ所に書く。Scenario の WHEN の「その間にサーバは起き直さない」は、減らした戻りを `offsite\state.json` に控える（tasks 8.1）なら外すか、起き直しを挟む形にして控えの持続も測る
- 処置: fixed D23 （同じ戻りの見分け方を、組の通し番号の並びで見つけた戻りは戻った組で、先の日付の写しで見つけた戻りは使った写しの id で、と spec data-durability の Requirement と D23・tasks 8.1 に書いた。先の日付の写しはその件にまだ減らした戻りが無いときだけ使う。Scenario の WHEN は 2 回の間にサーバの起き直しを挟む形にした）

## R19. offsite-dest の案内で、「控えた URL と比べる」と「控えが無ければ示さない」を見分ける Scenario が無い
- 成果物: openspec/changes/st31-offsite-encrypted-copy/specs/distribution/spec.md
- 根拠: distribution:69（「控えた保管庫の URL と違う URL を設定する」ときに示し、「控えた保管庫が無い・控えた URL と同じ URL」のときは示さない）/ design.md:245（`server.json` の前の URL でなく控えた URL と比べるのは、`offsite-dest off` の後に別の URL を設定したときも示すため）/ distribution:93-103 の 2 本は、どちらも GIVEN が状態の控えだけで `server.json` の前の URL を決めていない。試験の置き場で `server.json` にも同じ URL を置けば、前の `server.json` の URL と比べる作りでも 2 本とも通る。控えが無いときに示さない側は Scenario が無い
- kind: technical
- 提案: Scenario を 1〜2 本足す。(a) `offsite-dest off` の後（`server.json` に保管先が無い）で状態に `keep-node` の控えがあり、`keep-node2` を設定すると案内が出る。(b) 状態に控えが無い（初めて設定する）ときは案内が出ない。tasks 4.2 の名指しと `-- --list` の下限（8）も合わせて上げる
- 処置: fixed specs/distribution/spec.md （Scenario「保管先を外した後に別の URL を設定しても、元の保管庫の場所と手で消す案内が示される」「控えた保管庫が無ければ、保管先を設定しても元の保管庫の案内は出ない」を足し、tasks 4.2 の名指しと下限を 10 に、Scenario の本数を 114 に直した）

## R20. offsite-repo new の直した文が、ディスクが外れている間にできた保管庫が残ることを示さない
- 成果物: openspec/changes/st31-offsite-encrypted-copy/specs/distribution/spec.md
- 根拠: design.md:241（ディスクが外れている間に走らせると、次の送りが「マウント先の下の空の道に新しい保管庫を作る」。ディスクが戻ると `repo_mismatch` で止まり、走らせ直すと元の保管庫へ送る）/ distribution:117 と Scenario :125-128（示す文は元の保管庫と `repo_mismatch`・走らせ直しだけを言う）。その間にできた保管庫は、ディスクが戻るとマウントに隠れ、控えにも無いので、送りも 12 か月の外し方も走らないまま残る。Q16 の答え（requirements.md FR-70 ★ 2026-12-10「保管先の URL を替える・保管先を外す・鍵を替える・控えた保管庫を外すときは、元の保管庫の場所と手で消す案内を示す」・design.md:245「これで、元の保管庫が残る…どれも場所と手で消す案内を示す」）は、本人が知らないまま写しが残るサブコマンドを無くすことで、この保管庫だけが案内から外れている
- kind: technical
- 提案: 示す文に「走らせ直したときは、ディスクが外れていた間にマウント先の下にできた保管庫が残る。ディスクを外したときに機器で手で消す」を足すか、そうしない理由（中身は同じ鍵の暗号化で、写しの数が少ない等）を D24 に書く。Scenario の THEN の文も合わせる
- 処置: fixed D24 （offsite-repo new の示す文に、走らせ直したときは見えなかった間に新しく作った保管庫が残り、要らなければ手で消すことを足した。spec distribution の本文と Scenario の THEN・tasks 4.4 も合わせた）

## R21. 新しく書いた design の文に、言い換えの語が入っている（重大度: 低）
- 成果物: openspec/changes/st31-offsite-encrypted-copy/design.md
- 根拠: `python3 scripts/wording.py <change>/specs/*/spec.md <change>/design.md` が、今回の差分の行で design.md:241「空の道」（空のディレクトリ）・:245「元の保管庫が残る口」（サブコマンド）・:264「どの口も」（どのサブコマンドも）を挙げた（R17 で直した語の言い戻し）
- kind: technical
- 提案: 「マウント先の下の空のディレクトリ」「元の保管庫が残るサブコマンド（と消すとき）」「どのサブコマンドも」に直す
- 処置: fixed design.md （「空のディレクトリ」「元の保管庫が残るサブコマンド」「どのサブコマンドも」に直した）

## 観点ごとの確かめ（第 3 回の差分の範囲）

- 観点 1: Q15 は spec data-durability:276 の Requirement（本文 :284・説明 :291-292・導出元 :289）と Scenario 3 本、design D9 の代償・D23（依る決定に ST30 D50・D52）・Risks、tasks の本人の決定・8.1 に写っている。Q16 は spec distribution:69（本文）・:74 の導出元・Scenario 2 本、offsite-repo new の文（:117・:128）、design D15 の表・D24（依る決定に D3・D4）・Risks、tasks 4.2・4.4 に写っている。D23・D24 の（仮）は spec・design・tasks の全部から外れ、tasks の「仮:」の一覧からも消えた（provisional.jsonl に resolved がある）。要件へ戻すもの（第 3 回）は requirements.md の FR-70 ★ 2026-12-10 にある（この枝の要件定義書に凍結の印は無い。凍結の後の main への取り込みの処置は deep.md の「main を取り込むとき」に書かれている）
- 観点 2: 足した Scenario の値は上の検算で合う。見分けられない作り方があるのは R18・R19。Scenario「時計が先へ狂ったまま送り続けると…」は THEN に 2 回分の主張を束ねているが、既にある時計の Scenario と同じ形で、どれか 1 つが落ちれば落ちるので指摘しない
- 観点 3: 足した design の文のうち観測できる振る舞い（offsite-dest の案内の出る・出ない、戻りの見つけ方と減らす日数）は spec の Requirement の本文にも書かれている。差分に実装の名前は入っていない（`offsite\state.json`・`settings\server.json` は前から spec にあるファイルの場所）
- 観点 4: 4.2 の下限 6→8、8.1 の下限 16→19 は名指しの本数と合う。4.4 は Scenario の名前が変わらず、示す文の変更だけ。依存順は変わらない
- 観点 5: ST31.md の完了の判定（:83）に「時計が先へ狂ったまま送り続けた間は、狂った分だけ早く外れることがある」が入り、FR-70 ★ 2026-12-10・Q15 と合う。check_chain は OK
- 観点 6: answers.md に Q15・Q16 とも写った、答え以外の変更なしと書いた（（仮）の印を外したこと・Q の範囲の書き換え・D23 の控えの欄・退けた案（戻りの見つけ方）・D24 の (a) の説明は、どれも Q15・Q16 の答えか「一緒に直すもの」から来る）
- 観点 7: 該当なし（spec_overlap.py candidates が 0 件）
- 観点 8: R21
- 観点 9: 該当なし（explain.md が無い）

# R18〜R21 の直しの確かめ（2026-12-10）

- R18: 閉じた。spec data-durability:284・design D23（:223）・tasks 8.1 に、同じ戻りを組（置き場の印と通し番号）か先の日付のスナップショットの id で見分けること、先の日付のスナップショットはその件にまだ減らした戻りが無いときだけ使うことが入った。Scenario「…先の日付の写しから…」は起き直しを挟む形になり、減らした戻りが `offsite\state.json` に残ることも測る。値は前の検算のまま合う（E＝364 → 357 を 1 回だけ減らして 7。2026-12-20 で 2025-12-07 が外れ、2025-12-14 が残る）。逆の順で 2 回減らす場合が残っている —— R22
- R19: 閉じた。distribution に 2 本が入った（`off` の後に別の URL・控えが無い）。後者は `server.json` に前の URL を置いて別の URL を設定するので、前の `server.json` の URL と比べる作りを落とせる。distribution の ADDED 33 本、計 114 本、tasks 4.2 で名前を挙げた 10 本と下限 10 は合う
- R20: 閉じた。spec distribution:129 の本文・Scenario の THEN・D24・tasks 4.4 に、走らせ直したときに見えなかった間に作った保管庫が残り、手で消すことが入った。spec と design で示す文が食い違う —— R23
- R21: 閉じた。`wording.py` が design.md:241・:245・:264 の語を挙げなくなった（残りの :29・:31・:34・:179・:254 は今回の差分の外）
- `openspec validate --strict`: valid（INFO は前からある distribution の MODIFIED の節のもの）

## R22. 組の並びで見つけた戻りに「まだ減らしていないときだけ」の守りが無く、同じ送る回で先の日付の写しを先に見ると 2 回減らす（重大度: 低）
- 成果物: openspec/changes/st31-offsite-encrypted-copy/specs/data-durability/spec.md
- 根拠: spec data-durability:284（「先の日付のスナップショットから見つけるのは、その J の守りでまだ戻りを減らしていないときだけにする」。組の通し番号の並びで見つけるほうには、同じ守りが無い）/ design.md:223-225（1 と 2 を同じ送る回に見る。どちらを先に見るかは書いていない）。J の完全の組を送った後に平日の回で時計が戻り、次に送る回で拠点内の組（戻った組）と先の日付の写しの両方が見えるとき、2 を先に見ると 2 で減らし、続く 1 は戻った組を別の戻りと見て、もう一度減らす。E は 0 より下がらないので実際の 12 か月より早くは外れないが、PC を止めた日数の分の Q14 の延びが消えうる
- kind: technical
- 提案: 1 回の送る回の中で 1 を 2 より先に見ると spec の本文と D23 に書くか、1 にも「その件で先の日付のスナップショットから既に減らしていれば、その写しより後に送った組の戻りは減らさない」と書く
- 処置: fixed D23 （1 回の送る回の中では組の通し番号の並びを先に見てから先の日付の写しを見る、と spec data-durability の Requirement・D23・tasks 8.1 に書いた。先の日付の写しは件にまだ減らした戻りが無いときだけ使うので、同じ戻りを 2 回減らさない）

## R23. offsite-repo new の示す文が、spec と design で食い違う（重大度: 低）
- 成果物: openspec/changes/st31-offsite-encrypted-copy/specs/distribution/spec.md
- 根拠: spec distribution:129（「…マウント先の下のディレクトリ）が送られないまま残るので、要らなければ機器で手で消す」）/ design.md:241（「…が送られないまま残る。要らなければ、ディスクを外したときに機器で手で消す」）/ tasks 4.4（「要らなければ機器で手で消す」）。その保管庫はディスクが戻るとマウントに隠れて見えないので、design の「ディスクを外したときに」が無いと本人は見つけられない。示す文の正は spec で、design とも合わない
- kind: technical
- 提案: spec の本文・Scenario の THEN・tasks 4.4 の文に「ディスクを外したときに」を入れ、design の文と揃える
- 処置: fixed specs/distribution/spec.md （「要らなければディスクを外したときに機器で手で消す」を spec の本文・Scenario の THEN・tasks 4.4 に入れ、design D24 と揃えた）

# R22・R23 の直しの確かめ（2026-12-10）

- R22: 閉じた。spec data-durability:284・D23（:223）・tasks 8.1 に「送る回の中では組の並びを先に見て、先の日付のスナップショットはその件にまだ減らした戻りが無いときだけ使う」が入り、同じ戻りを 2 回減らす順は無くなった
- R23: 閉じた。spec distribution:129 の本文・:141 の Scenario の THEN・tasks 4.4 に「ディスクを外したときに」が入り、design D24（:241）と揃った
- `openspec validate --strict`: valid / `review_triage`: OK / 新しい指摘なし

# Q19 の答えを写した後の確かめ（2026-12-16。`spec --answers Q18,Q19`）

## R24. 新しい Scenario の比べる相手「その組の目録」が、取り出した一覧と同じものになりえない（重大度: 低）
- 成果物: openspec/changes/st31-offsite-encrypted-copy/specs/data-durability/spec.md
- 根拠: 目録（`SetManifest`）は DB の写しを `db_manifest_sha256` の 1 値でしか持たず、全体のスナップショットには `db/*` と `manifest.json` も入る。同じ Requirement の 1 本目の Scenario と D26 は「その組の DB の写し・原本の写し・書庫の写しの一覧と同じ」と書く
- kind: technical
- 提案: 1 本目の Scenario と同じ書き方にそろえる
- 処置: fixed specs/data-durability/spec.md （THEN を「その組の DB の写し・原本の写し・書庫の写しの一覧と同じ」に直し、tasks 15.1 も揃えた）

## R25. Requirement の「区切りのための写しを作らない」を、どの Scenario も確かめていない（重大度: 低）
- 成果物: openspec/changes/st31-offsite-encrypted-copy/specs/data-durability/spec.md
- 根拠: 新しい Scenario は `offsite\staging` の下だけを見るので、区切りの写しを組のフォルダに作って後で消す作りを落とせない
- kind: technical
- 提案: 止めた所で組のフォルダの中身が送る前のままであることを THEN に足す
- 処置: fixed specs/data-durability/spec.md （止めた所で組のフォルダの相対の場所・大きさ・SHA-256 の一覧が送る前と同じことを THEN に足し、一覧の一致は AND に分けた。tasks 15.1 も揃えた）

## R26. D19 に「（仮）」が残っているが、Q19 で本人が「暗号化した組は今のまま C: に解く」を選んだ（重大度: 低）
- 成果物: openspec/changes/st31-offsite-encrypted-copy/design.md
- 根拠: deep.md Q19 の答え「暗号化した組は今のまま C: に解く」
- kind: technical
- 提案: D19 の見出しと tasks の「仮:」の並びから D19 を外す
- 処置: rejected: D19 の見出しの（仮）は台帳（openspec/changes/st31-offsite-encrypted-copy/provisional.jsonl:14 の D19。一時の写しを消す時期、review/code.md R33）と結びついており、反転条件（openspec/changes/st31-offsite-encrypted-copy/design.md:195-196。区切りごとに解く・解いた写しを残す）も仮のまま残る。見出しを外すと台帳と design が食い違うので、D19 の本文に「解いてから送る形は Q19 で本人が選んだ。仮で残るのは消す時期と反転条件」を 1 行足した

## R27. design の Risks に「初回の量（P5 は推測で約 40 GB）」が古いまま残る（重大度: 低）
- 成果物: openspec/changes/st31-offsite-encrypted-copy/design.md
- 根拠: Q19 の背景と D26 は 1 年目 約 100〜120 GB
- kind: technical
- 提案: Q19 の見込みに合わせる
- 処置: fixed design.md （Risks の行を「動画の原本と衛星に渡した記録の台帳を足すと 1 年目 約 100〜120 GB。Q19」に直した）

- ほか: tasks 15.1 の `st31_send_ -- --list` の下限が弱い（今 36 本）との観察で、下限を 37（今の 36 本＋`st31_send_direct_` の 1 本）に上げた

# Q20 の答えを写した後の確かめ（2026-12-18。`spec --answers Q20`）

機械の検査（写した後の作業ツリー）:
- `openspec validate st31-offsite-encrypted-copy --strict`: valid
- `check_chain.py .`: OK（warn 1 件は FR-109 の SHALL の数で、この change の外）
- `check_scenarios.py . st31-offsite-encrypted-copy`: FAIL 5 件（Q20 で足した 5 本の Scenario に印が無い。どれも未完の Task 16 が置く印で、16.2 の検証にこの検査の rc=0 が入っている）
- `review_triage.py . st31-offsite-encrypted-copy`: FAIL 7 件（review/code.md R6・R25・R32・R45・R52・R74・R100。判定の後の commit 42949fa が成果物に触れた。この席の外の帳簿）
- `spec_overlap.py candidates . st31-offsite-encrypted-copy`: 0 件（観点 7: 該当なし）

観点 1・5・9 は今回の差分では該当なし（要件へ戻すもの無し。deep.md:315-317。explain.md は無い。ST31.md の完了の判定は enter の受け方に触れない）。
観点 6 は review/answers.md（Q20: 写った。答え以外の変更は D28（仮））。

## R28. Requirement の本文で「控えと違う紙は断らない」と「どの組とも合わない紙は断る」が同じ入力で食い違い、どちらを先に当てるかが書かれていない（重大度: 中）
- 成果物: openspec/changes/st31-offsite-encrypted-copy/specs/distribution/spec.md
- 根拠: spec.md:10 は「控えの指紋と違う → 断らずに渡す」と無条件に言い、spec.md:11 は「組の指紋を読めて、どれとも合わない → 控えの有無に依らず断る」と言う。控え A・組 A・紙 C は両方に当たる。Scenario「組の指紋を読めて、どの組とも合わない紙は、控えがあっても無くても断る」（:70-74）と design D25 の順（:264-268 の 1. が 4. より先）では断るが、本文だけ読むと「断らずに渡す」も読める
- kind: technical
- 提案: :10 の WHEN に「組の指紋を読めて、どの組とも合わない紙のときを除き」を足すか、:10 と :11 の順を入れ替えて「上の IF に当たらなければ」と書く
- 処置: fixed specs/distribution/spec.md （断る IF を先に置き、控えと違う紙を受ける WHEN を「上の IF に当たらずに受けた紙」に直した。design D25 の 1.〜4. の順と揃う）

## R29. 「どの組とも合わない紙は断る」の条件に「組が 1 つ以上ある」が無く、暗号化した組が 0 のときに全部の紙を断ると読める（重大度: 中）
- 成果物: openspec/changes/st31-offsite-encrypted-copy/specs/distribution/spec.md
- 根拠: spec.md:11 の IF は「組の指紋を読める…とき、そのどれとも合わない」だけで、組が 0 なら「どれとも合わない」が常に真になる。design D25 の 1.（「組が 1 つ以上あれば」）・3.（「暗号化した組が無いときは受ける」。design.md:265,267）と、Scenario「サーバの控えと違う紙でも受け、控えを替える」（GIVEN 組は無い・受ける。:58-62）と食い違う。今の `enter_allowed`（crates/installer/src/offsite.rs:209 の `!sets.is_empty()`）も組 0 は受ける
- kind: technical
- 提案: :11 の条件を「拠点内の暗号化した組が 1 つ以上あり、その指紋を読める（…）とき」に直す
- 処置: fixed specs/distribution/spec.md （IF の条件を「拠点内の暗号化した組が 1 つ以上あり、その指紋を読める」に直し、design D25 の 1. も同じ字面にした）

## R30. Scenario「サーバの控えと違う紙でも受け、控えを替える」が 3 つの主張を束ね、印を付ける試験がそのうち 1 つしか確かめられない（重大度: 中）
- 成果物: openspec/changes/st31-offsite-encrypted-copy/specs/distribution/spec.md、openspec/changes/st31-offsite-encrypted-copy/tasks.md
- 根拠: THEN（spec.md:62）は (1) rc=0 で 2 つの指紋が出力にある (2) 取り込んだ後の `key.json` の指紋が鍵 B (3) 設定の保管先が前と同じ、を AND で持つ。tasks 16.1 (c) は印をインストーラの純粋な関数の試験に付け、(2) は既存のサーバの試験 `st31_key_handoff_replaces_an_existing_key_after_matching_readback` が持つとするが、その試験（crates/server/src/st31_offsite_tests.rs:454-463）は `key.json` があることしか見ず、指紋が新しい鍵のものかを見ない。印も無い。(3) は 16.1 のどの試験も見ない。インストーラの側が (1) を満たせば、サーバが控えを替えなくてもこの Scenario は緑になる
- kind: technical
- 提案: Scenario を「インストーラは控えと違う紙を受けて 2 つの指紋を示す」と「サーバは引き継ぎを取り込むと控えを入れた紙の指紋に替え、保管先は変えない」の 2 本に割り、後者はサーバの試験（既存の試験に `key.json` の指紋が新しい鍵と同じかの確かめを足すか 16.2 の試験）に印を付ける
- 処置: fixed specs/distribution/spec.md （インストーラ側「…2 つの指紋と戻し方を示す」とサーバ側「…控えをその紙の指紋に替え、保管先を変えない」の 2 本に割った。tasks 16.2 (a) でサーバの試験が key.json の指紋が鍵 B と同じこと・保管先が同じことを見る）

## R31. Scenario「取り違えた紙の後に正しい紙を入れ直すと、元の保管庫へ送りが戻る」の THEN が 6 つの主張を束ねている（重大度: 低）
- 成果物: openspec/changes/st31-offsite-encrypted-copy/specs/distribution/spec.md
- 根拠: spec.md:86 の THEN は、鍵 B の間のスナップショットの数・失敗の種類 `repo_mismatch`、鍵 A の後の同じ id・スナップショットが 1 つ増える・状態 `ok`・保管先が一度も替わらない、を 1 本で持つ。片方の局面だけ直した作りでも、試験の書き方しだいで 1 本の緑に隠れる。tasks 16.2 が見る「`key.json` が鍵 A の指紋に戻る」は Scenario に無い
- kind: technical
- 提案: 「違う紙の間は送らず `repo_mismatch` を残し、控えた id と保管先を変えない」と「正しい紙に戻すと同じ保管庫へ送り `ok` になる」の 2 本に割る（16.2 の試験 1 本に 2 つの印を付けてよい）
- 処置: fixed specs/distribution/spec.md （「取り違えた紙の間は送らず、保管庫の id と保管先を変えない」と「…元の保管庫へ送りが戻る」の 2 本に割り、key.json が鍵 A に戻ることを後者の THEN に足した。tasks 16.2 (b) を揃えた）

## R32. Requirement の本文の「違う紙の間に取った拠点内の組は、その紙の鍵で暗号化される（その紙で解ける）」を、どの Scenario も言っていない（重大度: 低）
- 成果物: openspec/changes/st31-offsite-encrypted-copy/specs/distribution/spec.md
- 根拠: spec.md:13 の最後の文。Q20 の答え（deep.md:308）で本人が受け入れた帰結だが、:58-86 の 5 本の Scenario と tasks 16.2 はどれも、違う紙の間に取った組の `encryption.json` の指紋や `backup-decrypt` で解けるかを見ない
- kind: technical
- 提案: 約束として残すなら、16.2 の流れの鍵 B の間に組を 1 つ取らせ、その組の印の指紋が鍵 B のものであることを THEN に足す。約束でなく説明なら、本文から design D25 の段落（design.md:270）へ移す
- 処置: fixed specs/distribution/spec.md （約束でなく Q20 で受け入れた帰結の説明なので、本文から外し design D25 の段落に残した）

## R33. Scenario「選んだ置き場が見えないときは、指紋を示して受ける」が既定の置き場の組の有無を決めておらず、片方だけ読めるときの受け方を落とせない（重大度: 低）
- 成果物: openspec/changes/st31-offsite-encrypted-copy/specs/distribution/spec.md
- 根拠: spec.md:78 の GIVEN は「選んだ置き場のフォルダが無く、控えも無い」だけ。design D25 の 1.（design.md:265）は既定と選んだ置き場の両方が見えるときだけ組で判定し、選んだ置き場が見えなければ既定の置き場に合わない組があっても 2. で受ける。既定の置き場が空の試験だけでは、「既定の置き場の組で判定して断る」作りも、D25 の否（provisional.jsonl の D25 resolved。指紋の集まりが空になってどの紙も受ける）と同じ型の取りこぼしも見分けられない
- kind: technical
- 提案: GIVEN に「既定の置き場には打ち込む紙と合わない暗号化した組がある」を足し、それでも受けて「確かめられなかった」を示すことを THEN で見る（D25 の読み方を変えるなら design と spec を一緒に直す）
- 処置: fixed specs/distribution/spec.md （GIVEN に既定の置き場の鍵 A の組を足し、鍵 C の紙で受けて「確かめられなかった」を示すことを見る形にした。design D25 の 2. と tasks 16.1 (c) も揃えた）

## R34. tasks 16.1 の試験の数の下限 5 が、今ある 3 本に 2 本を足すだけで通る（重大度: 低）
- 成果物: openspec/changes/st31-offsite-encrypted-copy/tasks.md
- 根拠: tasks.md:165 の `st31_key_enter_ -- --list` の下限は 5。今ある `st31_key_enter_` の試験は 3 本（crates/installer/src/offsite.rs:616・628・663）。16.1 (c) が印を付ける Scenario は 4 本で、「どの組とも合わない紙は、控えがあっても無くても断る」は控えあり・控え無しの 2 つの場合を持つ
- kind: technical
- 提案: 下限を 7（今の 3 本 ＋ Scenario 4 本）に上げる（Q19 の確かめで 15.1 の下限を今の本数＋足す本数に上げたのと同じ形）
- 処置: fixed 16.1 （下限を 7 に上げた。今の 3 本 ＋ インストーラ側の Scenario 4 本）

## R35. D28（仮）の示す文（`repo_mismatch` で止まる・入れ直せば戻る）は観測できる出力だが、design にだけあり spec に無い（重大度: 低）
- 成果物: openspec/changes/st31-offsite-encrypted-copy/design.md
- 根拠: design.md:303 は「保管庫の鍵と違う紙なら拠点外の送りが `repo_mismatch` で止まる。正しい紙を `offsite-key enter` で入れ直せば元の保管庫へ戻る」を示すと決め、tasks 16.1 (a) もこの文を作らせる。spec.md:10 と Scenario（:62）は 2 つの指紋しか言わない。`openspec archive` は main specs しか更新しないので、この案内は正典に残らない
- kind: technical
- 提案: spec.md:10 の「控えていた指紋と打ち込んだ紙の指紋を示す」に案内の中身を足し、Scenario の THEN（R30 で割った後のインストーラ側）に出力の確かめを足す
- 処置: fixed specs/distribution/spec.md （受けた後に示す文（2 つの指紋・repo_mismatch で止まる・enter で入れ直せば戻る）を本文に置き、インストーラ側の Scenario の THEN で見る）

## R36. design D25 の冒頭が「下の第 2・3 段」を指すが、書き直した後の段の並び（1.〜4.）と合わない（重大度: 低）
- 成果物: openspec/changes/st31-offsite-encrypted-copy/design.md
- 根拠: design.md:259「`enter` の受け方（下の第 2・3 段）は第 7 回の Q20 で本人が決めた」。書き直した後の受け方は :264-271 の段落と 1.〜4. の番号付きの並びにあり、「第 2・3 段」はもう存在しない並びを指している
- kind: technical
- 提案: 「下の受け方（1.〜4.）」に直す
- 処置: fixed design.md （「下の 1.〜4.」に直した）

## R37. 書き直した D25 に「保管庫の合言葉」「鍵を失った回の口」が残る（重大度: 低）
- 成果物: openspec/changes/st31-offsite-encrypted-copy/design.md
- 根拠: `python3 scripts/wording.py …/design.md` が design.md:270「合言葉」・:264「の口」を挙げる。:270 は restic の保管庫のパスワード、:264 は `offsite-key enter` のサブコマンドを指す
- kind: technical
- 提案: 「保管庫のパスワード（鍵から作る）」「鍵を失ったときに使うサブコマンド」に直す
- 処置: fixed design.md （「保管庫のパスワード（鍵から作る）」「鍵を失ったときに使うサブコマンド」に直した）

# R28〜R37 の処置の確かめ（2026-12-18）

- R28・R29・R31・R32・R35・R36・R37: spec distribution:10-13 と design D25（:259-275）・D28（:303）で閉じた。Q20 の 4 つの要素（控えと違う紙を受けて控えを替える／組の指紋を読めて組があれば合う紙だけ／選んだ置き場が見えなければ指紋を示して受ける／違う紙の間は `repo_mismatch` で送らず正しい紙で同じ保管庫へ戻る）は本文と 7 本の Scenario にある
- R30・R33・R34: spec の側は閉じた（Scenario を割り、GIVEN に既定の置き場の鍵 A の組を足した）。tasks の側は下の R38 のとおり、直した 16.1 が壊れた形で入っている
- `openspec validate --strict`: valid / `check_chain`: OK / `check_scenarios`: FAIL 7 件（Q20 の Scenario 7 本の印が無い。未完の Task 16 が置く）/ `review_triage`: FAIL 7 件（code.md R6 ほか。前回と同じ、この席の外）

## R38. tasks.md に Task 4.2〜15.2 が丸ごと 2 回入り、Task 16.1 が食い違う 2 つの版で残っている（重大度: 高）
- 成果物: openspec/changes/st31-offsite-encrypted-copy/tasks.md
- 根拠: `git diff -U0 -- tasks.md` は :160 に 118 行を足す 1 か所だけ。`sed -n 60,158p` と `sed -n 166,264p` を diff すると一致し（済んだ 4.2〜15.2 の写し）、番号の重なりは 20 件（4.2・4.3・4.4・5.1・5.2・6.1・6.2・7.1・8.1・9.1・10.1〜10.4・11.1・13.1・14.1・15.1・15.2・16.1）。`## Task 16` も :160 と :266 の 2 回ある。2 つの 16.1 は中身が食い違う:
  - :164 の 16.1 は直した後の (c)（「…2 つの指紋と戻し方を示す」「…既定の置き場に合わない組があっても指紋を示して受ける」、控えあり・無しの両方）を持つが、次の行 :165 は Task 4.1 の検証（`st31_key_ … -ge 5`。:59 と同じ）で、clippy と絞った検証が無い
  - :270 の 16.1 は直した後の検証（`st31_key_enter_ … -ge 7` と clippy）を持つが、(c) は直す前の字面のまま。いまの spec に無い Scenario の名前「サーバの控えと違う紙でも受け、控えを替える」「選んだ置き場が見えないときは、指紋を示して受ける」を印に付けさせ、控えが替わることを既存の `st31_key_handoff_replaces_an_existing_key_after_matching_readback` に任せている（R30 の処置と食い違う）
  - 下流の Task agent が :270 の (c) に従うと、印は spec に無い名前に付き（`check_scenarios` は `spec に無い Scenario を指す印` の warn しか出さず、16.2 の `check_scenarios` rc=0 で初めて落ちる）、:164 に従うと試験の本数の下限が 5 のままになる
- kind: technical
- 提案: :160〜:265（壊れた 1 回目の Task 16 と、済んだ Task の写し）を消し、:270 の 16.1 の (c) を :164 の直した字面に置き換える。直した後に番号の重なりが 0 件で、16.1 が 1 つだけ残ることを確かめる
- 処置: fixed tasks.md （写り込んだ 1 つ目の Task 16 と Task 4.2〜15.2 の写しを消し、16.1 の (c) を直した後の字面にした。tasks.md の差分は Task 16 の節だけ）

## R39. 本文の「上の IF に当たらずに受けた紙」が、上にある 2 つの IF のどちらを指すか読み分けられない（重大度: 低）
- 成果物: openspec/changes/st31-offsite-encrypted-copy/specs/distribution/spec.md
- 根拠: spec.md:12 の「上の IF」より上に、:7「IF 3 回とも打ち直した鍵が合わない…」と :10「IF 拠点内の暗号化した組が 1 つ以上あり…」の 2 つの IF がある。意図は :10 だが、字面は特定しない
- kind: technical
- 提案: 「上の、組の指紋と合わない紙を断る IF に当たらずに受けた紙」のように名指す
- 処置: fixed specs/distribution/spec.md （「組と合わない紙を断る上の IF に当たらずに」と名指しした）

# R38・R39 の処置の確かめ（2026-12-18）

- R38: 閉じた。`git diff -U0 -- tasks.md` は :160 に 12 行（Task 16 の節）を足す 1 か所だけで、番号の重なりは 0 件、`## Task 16` は 1 つ。16.1 の (c) は直した後の字面、検証は `st31_key_enter_ … -ge 7` と clippy。Q20 の Scenario 7 本の名前は、どれも tasks.md に 1 回ずつ（16.1 に 4 本、16.2 に 3 本）ある
- R39: 閉じた。spec.md:12 が「組と合わない紙を断る上の IF」と名指す
- `openspec validate --strict`: valid / `check_scenarios`: FAIL 7 件（Q20 の 7 本の印は未完の Task 16 が置く）
- 新しい指摘なし
