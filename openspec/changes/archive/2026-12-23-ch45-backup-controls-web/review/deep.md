# CH45 深掘りの問いの独立検査（deep-review）

対象: `openspec/changes/ch45-backup-controls-web/deep-questions.json`（第 1 回 Q1〜Q6・note の「決めたこと」「聞かずに決める既定」）・`premises.md`（P1〜P6）・`proto.html`。
CH45 は `satisfies: []` の change なので、手順 1 の「要件」は、依頼（`docs/changes/CH45.md` の「何を」「どこまで」と `consent_declared`）、積む先の正典（`openspec/specs/data-durability/spec.md` の ST30・CH39 の Requirement、`openspec/specs/distribution/spec.md` の `backup-dir`）と ST31 の仕様（`openspec/changes/st31-offsite-encrypted-copy/specs/`）として読んだ。
手順 1〜8 は一覧を見る前にやり直し、その後で突き合わせた。指摘は R1〜R14。

## 手順ごとの記録

- 手順 1（衝突）:
  - 依頼の「拠点内・拠点外それぞれのオンオフ」と、ST31 design D20（`openspec/changes/st31-offsite-encrypted-copy/design.md:199`。拠点外は ST30 の完全の組が取れて確かめが通った回だけ送る）がぶつかる。拠点内を切ると、拠点外には送るものが無くなる → R3
  - 依頼の「拠点外は毎週 ○ 曜日」と D20 の「完全が取れたら送る」。Q4 の points と context が読み替えを扱っている（抜けではない）
  - 頻度の選択肢（Q4）と、正典の時計の守りの「前回から 2 日を超えて先」（data-durability:1293）・CH39 の「50 時間 = 毎日 2:00 の回 2 回分」（data-durability:2230）・ST30 D52 の「3 日に 1 回だけ起こすなら 1 組も消えない」（ST30 design.md:382）。Q4 の B がこの 3 つを踏む → R7
  - 依頼の「置き場は `backup-dir` と同じ守りで」と、正典の「選んだ置き場のフォルダをサーバが自分で作らない」（data-durability:1578）・distribution:4453 と ST30 D34 の「権限を付けるのは管理者だけができる。画面にすると管理者の権限か、それを頼む別の経路が要る」 → R6
- 手順 2（扉の幅）: CH45 に Story の扉は無い。関わるのは扉 24（鍵は資格情報ストアと紙。`docs/requirements.md:2058`）。扉 24 は鍵を画面に出すことを禁じていないが、依頼の範囲に鍵の扱いが無い → R9。依頼の「どこまで」の「変えない守り」は幅なし
- 手順 3（一方通行）:
  - 拠点外を切っている間、12 か月より古い写しが外れない（`exported`）。ST31 の外し方は送りが確定したときだけ走る → R1。note は「仕様のまま」と書いている → R2
  - 送りかけの区切りのスナップショットは、次の全体が確定するまで外れない。切ったまま・送り先を替えた後は残る（`exported`） → R1
  - 送り先のパスワードが画面（携帯のブラウザ）を通る（`exported`）。一覧は鍵（Q3）だけを問うている → R4
  - 画面で示す「元の保管庫が残る」「前の置き場の組は残る」の案内が届かなかったとき、本人が知らないまま残る（`exported`） → R12
  - 列の型・保存形式: 画面で変えた値は PC の命令と同じ `settings\server.json` の鍵に書く（note）。`repair` で作り直すと消える → R11
- 手順 4（日常）: 切っている間の帯（Q2）。本体の画面を毎日開く前提に乗る → R10。6 時間ごとの増分は昼に PC と外付けを動かす（Q4 の A の代償に書かれていない。小さいので R にしない）。操作のたびにパスワードを打ち直す既定（note）は失うもの無し・厳しい側で、P でよい
- 手順 5（既存コードとの突き合わせ。satisfies は空なので、問いと premises が言う「いまの実装」を確かめた）:
  - `crates/server/src/backup/plan.rs:282` `due_at` は 2:00 固定（開発版 2:30）、`:338` `kind_for` は日曜に完全 → P4 のとおり
  - `crates/server/src/backup/alert.rs:87` は `BackupState::Off` で何も返さない → P6・Q2 の points のとおり
  - `crates/server/src/service.rs:275` `replace_setting_at` は鍵を `WEB_PASSWORD_VERIFIER`・`API_TOKEN` に絞っている → P2 のとおり
  - `crates/server/src/lib.rs:5067` に `/backup-status` があり、`grep -rn backup web/src` は異常の帯（`serverAlerts.ts`）と空きの語だけ → Q1 の「画面には出ていない」のとおり
  - `web/src/SettingsView.tsx:169-191` の節の並び → Q1 の context のとおり
  - `crates/server/src/net_guard.rs:47` は loopback でしか待ち受けず、`docs/install.md:10` は `tailscale serve --https=443` で開く → Q3 の context「HTTP で開く」と合わない → R8
  - 「動いているが要件を満たしていない」箇所は、確かめた範囲（上の 6 か所と `crates/installer/src/backup_dir.rs` の権限の手順）では見つからなかった
- 手順 6（過去の取りこぼし。`python3 scripts/upstream_misses.py report` の観点を当てた）:
  - 「〜まで止める規則には、解消しないまま続いたときを書く・上限を問う」 → R1（拠点外を切ったまま）・R10（切ったままの上限）
  - 「OS のサービスの権限を実機で確かめる」 → R6（P1 は確かさ 1）
  - 「秘密をファイルに置く決定は、読む者を表にする」 → R4
  - 「送らずに止める決定は、止めたことを本人がどう知るか」 → Q2 があり、拠点外にも当てている（抜けではない）。拠点内を切り拠点外を入れたままの組み合わせは R3
  - 「副作用を持つ口は、接続が切れて求めが取り消されたときを族として確かめる」 → R11
  - 「示すことを条件にした決定は、示せないときの向きを持つか」 → R12
  - 「時計の決定」「前回が未来にある」 → 画面の「今すぐ」と時刻の変更は、正典の時計の守りの「前回に取りにいった回」に入るだけで、新しい時計の比べ方を足さない。時刻を変えた日に 2 回取る・取らないは R11 の族に入れた
  - 「手元に状態を持つ決定は、置き場が丸ごと消えた場合を問う」 → `repair` で画面の設定が消える（R11。失う側は無い）
- 手順 7（族）: Q3（鍵が画面を通るか）の兄弟の「送り先のパスワードが画面を通るか」が無い → R4。Q5（拠点内の今すぐ）の兄弟の「拠点外の今すぐ」が無い → R5。Q2（拠点内を切ったときの知らせ）の兄弟の「拠点外を切ったときの外し方」「拠点内だけ切ったとき」が無い → R1・R3。案内を示す族 → R12
- 手順 8（前提の確かさ）: P1（確かさ 1）に Q6 の推奨が載る。premises.md の前書きは「問いの答えの前提にはしていない」と書くが、Q6 の context は P1 に依ると書いている。P1 が外れたときの代わりの形は、同意の範囲を変える → R6。Q3 の context が言う接続の形（HTTP）は premises に無く、実物と違う → R8。P2〜P6 は既存のコードを読んだ前提で、手順 5 で同じ結果を得た

## R1. 拠点外を切っている間に 12 か月より古い写しを外すかが問われていない（note は「仕様のまま続く」としているが、ST31 の仕様では続かない）
- 成果物: openspec/changes/ch45-backup-controls-web/deep-questions.json
- 根拠: openspec/changes/st31-offsite-encrypted-copy/specs/data-durability/spec.md:278（外すのは「組の全体のスナップショットが確定して確かめが通る」ときだけ）・:125（送りかけの区切りのスナップショットは、次の組の全体が確定したときにだけ外れる）・distribution/spec.md:70（`offsite-dest off` は設定を外し、保管庫を消さないと示す）・ST31 deep.md Q4・Q5（12 か月で消す）・Q16（元の保管庫が残ることは、示したうえでだけ受け入れた）
- kind: irreversible
- loss: exported
- 提案: 「拠点外を切ったとき」の問いを足す。案は (a) 切っても外し方だけ続ける（rest-server に繋ぎ続ける。「切る」の意味が変わる）(b) 何もしない（切っている間、12 か月より古い写しと送りかけの区切りが本人の機器に残り続ける）(c) `offsite-dest off` と同じに扱う（元の保管庫の場所と手で消す案内を示す）。各案の irreversible に、送りかけの区切りが残ることを書く
- 処置: escalated — Q7（A。loss exported）として足した。案は 消し続ける（推奨。拠点外は切っていても 1 日 1 回繋いで 12 か月より古い写しと送りかけの区切りを外す）／手を付けない／`offsite-dest off` と同じ。note から「仕様のまま続く」を外した

## R2. note の「切っている間も古い組の外し方は続く（ST30・ST31 の仕様のまま）」は誤り。新しい振る舞いとして design に置く必要がある
- 成果物: openspec/changes/ch45-backup-controls-web/deep-questions.json
- 根拠: openspec/specs/data-durability/spec.md:1246（拠点内の 30 日の保持は「回が終わる」ときに走る。切っている間は回が無い）・ST31 spec data-durability:278（R1）・Q2 の context「切っている間も古い組の外し方は続く（決めたこと）」
- kind: premise
- 提案: note の「（ST30・ST31 の仕様のまま）」を外す。拠点内は FR-70（30 日より古い組を消す）の向きなので P のままでよいが、回の無いときに保持を走らせる口（起動時・毎日の見直し）を design の D として書く。拠点外は R1 の答えに従う。Q2 の context も合わせる
- 処置: fixed deep-questions.json —— note と Q2 の context から「切っている間も外し方は続く（仕様のまま）」を外し、Q7 の points に「今は回が終わったときだけ消す」を書いた。回の無いときに保持を走らせる口は Q7 の答えに従って spec の段で design の D にする。premises.md P6 の依る先に Q7 を足した

## R3. 拠点内を切り、拠点外を入れたままにしたときの扱いが問われていない
- 成果物: openspec/changes/ch45-backup-controls-web/deep-questions.json
- 根拠: openspec/changes/st31-offsite-encrypted-copy/design.md:199（D20: 送るのは拠点内の完全の組が取れて確かめが通った回だけ）・docs/changes/CH45.md「バックアップのオンオフ（拠点内・拠点外それぞれ）」・Q2 の選択肢 C の harm.link（「拠点外へ送る完全も取られない」と書くが、問いにはしていない）
- kind: conflict
- loss: uncaptured
- 提案: 組み合わせの問いを足すか、Q2 の兄弟として扱う。案は (a) 拠点内を切ると拠点外も止まると示す（拠点外の「入」は形だけになる）(b) この組み合わせを選ばせない (c) 拠点内を切っても、拠点外へ送るためだけに毎週の完全を取る（「切る」の意味が変わる）。拠点外の帯・状態に「送るものが無い」を出すかもあわせて決める
- 処置: escalated — Q2 の兄弟として扱った。Q2 の points・context に「拠点内を切ると拠点外にも送るものが無いと、拠点外の枚と帯に出す。拠点外のためだけに完全は取らない」を推奨の細部として書き、family に行を足した

## R4. 送り先のパスワードを画面で打つかが問われていない（Q3 の兄弟）
- 成果物: openspec/changes/ch45-backup-controls-web/deep-questions.json
- 根拠: openspec/changes/st31-offsite-encrypted-copy/design.md:29（rest-server は `--append-only` にしない。このパスワードで保管庫を消せる。ST31 Q8）・:265（パスワードは `server.json` に置く）・Q3 の points「鍵は API を通さない」・Q3 の選択肢 B の harm.link（「送り先のパスワードと組み合わせると」と書くが、パスワードを画面で扱うかは問うていない）・依頼「拠点外の送り先」
- kind: irreversible
- loss: exported
- 提案: 「送り先（URL とパスワード）を画面で設定するとき、パスワードも画面で打つか」を足す。案は (a) URL もパスワードも画面で打つ (b) URL だけ画面、パスワードは PC の命令 (c) 送り先は PC の命令のまま、画面は表示と入切だけ。harm には「漏れると拠点外の写しを消せる（中身は鍵が無いと読めない）」と書く。依頼の「送り先」にパスワードが入るかが言い切れないので、本人に確かめる
- 処置: escalated — Q3 を「送り先のパスワードを画面で打つか」（A。loss exported）に置き換えた。推奨は画面で打てる（HTTPS・二度と出さない・保存しない入力欄）

## R5. 拠点外の「今すぐ送る」で何を送るかが問われていない（Q5 の兄弟）
- 成果物: openspec/changes/ch45-backup-controls-web/deep-questions.json
- 根拠: ST31 design.md:199（送るのは確かめの通った完全の組）・Q1 の draft と figure（「今すぐ送る」のボタンがある）・Q5 は拠点内だけ
- kind: technical
- 提案: B の問い（推奨つき）か P として足す。案は (a) 最新の完全を送る（送り終えていれば何もしないと示す）(b) 新しく完全を取ってから送る (c) まだ送っていない完全があるときだけ押せる。送っている途中・`repo_missing` で止めている間に押したときの扱いも書く
- 処置: escalated — Q8（B）として足した。推奨は確かめの通った最新の完全を送る（送り済みなら理由つきで押せない）

## R6. Q6 の推奨は確かさ 1 の P1 に乗り、正典と ST30 D34 の理由（権限を付けるのは管理者だけ）とも食い違う。P1 が外れたときの代わりの形は同意の範囲を変える
- 成果物: openspec/changes/ch45-backup-controls-web/deep-questions.json / premises.md
- 根拠: premises.md P1（確かさ 1。前書きは「問いの答えの前提にはしていない」と書くが、Q6 の context は P1 に依ると書く）・openspec/specs/data-durability/spec.md:1578（「選んだ置き場のフォルダをサーバが自分で作らない」）・openspec/specs/distribution/spec.md:4453・ST30 design.md D34（仮）（「画面にすると、サーバに管理者の権限か、それを頼む別の経路が要る。範囲を越える」「サーバがフォルダを作ると親の権限を受け継ぎ、ほかの利用者に読める組ができる」。反転条件は「インストーラを呼び出す経路を後の Story で足す」）・crates/installer/src/backup_dir.rs:152-156（持ち主を管理者にする。仮想のサービスのアカウントは持ち主を管理者に替えられない見込み）・docs/changes/CH45.md（同意は「バックアップ先の指定」を画面から）
- kind: premise
- 提案: 問いを出す前に P1 を Windows（Sandbox か CI）で走らせて確かさを 4 以上にする。できないなら、Q6 の前に「どの経路で置き場を作るか」（サーバが自分で作る・権限を上げる別の口を足す・画面は PC の命令を示すだけ）を A として問う。正典 1578 行の MODIFIED と、D34 が理由にした「同じ文字の別の外付け」の場合も問いに書く。P3 の「外付けか」も実物で見ていない（USB のディスクは固定ディスクと出ることがある）ので、Q6 の図の「外付け」の表示も P1 と一緒に確かめる
- 処置: escalated — Q6 を「画面で選んだ置き場にサーバが自分でフォルダを作り権限を付けてよいか」（conflict・loss exported）に作り直し、正典の「サーバが自分で作らない」と ST30 D34 を points に引いた。推奨 A は P1 を spec の段で Windows で確かさ 4 以上に上げるまで仕様に載せず、外れたら Q6 を聞き直すと context に書いた。premises.md の前書きの矛盾を直した。選び方（ドライブの一覧）は Q1 の draft へ移した

## R7. Q4 は B の側に失うものがある（open は分類違い）。context の「頻度を変えても 30 日のまま」も誤り
- 成果物: openspec/changes/ch45-backup-controls-web/deep-questions.json
- 根拠: openspec/specs/data-durability/spec.md:1293（前回から 2 日を超えて先の回は、その前の組を 30 日消さない）・ST30 design.md:382（D52: 「3 日に 1 回だけ起こす使い方では、毎回が `clock_ahead` で 1 組も消えない。空きが足りなくなれば `no_space`」）・data-durability/spec.md:2230（CH39 の 50 時間は「毎日 2:00 の回 2 回分」）・Q4 の context「拠点内の 30 日は日付で数えるので、頻度を変えても 30 日のまま」・Q4 B の cost
- kind: irreversible
- loss: uncaptured
- 提案: B（増分 2・3 日ごと）を選ぶと、毎回が「時計が先へ進んだ回」になって古い組が消えず、空きが尽きると取れなくなる。3 日ごとなら毎回 50 時間を超えて「取れていない」が鳴る。この 2 つを B の irreversible と harm に書き、Q4 を A の問い（loss: uncaptured）にするか、B を選択肢から外して B の問い（推奨つき）として残す。context の 1 文は直す
- 処置: escalated — Q4（A。loss uncaptured）にした。Q4 を irreversible・loss uncaptured にし、案 B に irreversible と harm を書いた。context の「頻度を変えても 30 日のまま」を外し、時計の守り（2 日）と知らせ（50 時間）に当たることを書いた。6 時間ごとが昼に PC を動かすことも足した

## R8. Q3 の context「画面は自宅の網か私設網の中から HTTP で開く」は実物と違う
- 成果物: openspec/changes/ch45-backup-controls-web/deep-questions.json
- 根拠: crates/server/src/net_guard.rs:47（サーバは loopback でしか待ち受けない）・docs/install.md:10（`tailscale serve --bg --https=443 http://127.0.0.1:18700`。画面は Tailscale の HTTPS URL で開く）
- kind: premise
- 提案: context を「サーバ PC の上では loopback、携帯からは私設網の HTTPS で開く」に直す。B の harm の when「網の途中に鍵が残った」は根拠が無いので外し、残るのはブラウザと携帯の画面だけと書く。接続の形を premises.md に 1 行足す
- 処置: fixed deep-questions.json —— 置き換えた Q3 の context に「サーバは PC の中でしか待ち受けず、携帯からは私設網の HTTPS で開く（docs/install.md）」を書いた

## R9. Q3（鍵を画面でも作るか）は、依頼の範囲から A が一意に導けるので要らない
- 成果物: openspec/changes/ch45-backup-controls-web/deep-questions.json
- 根拠: docs/changes/CH45.md の「何を」（画面にするのは「拠点内の組を暗号化するか（FR-69 の切り替えを画面からも）」と「拠点外の送り先」。鍵を作る・打ち込むは無い）・`consent_declared`・CLAUDE.md「何を作るかは本人の同意の範囲の中だけ」・ST31 deep.md Q6・design D4（鍵は API を通さない）
- kind: defer
- 提案: Q3 を一覧から外し、「鍵は PC の命令のまま。画面には鍵が無いことと命令を示す」を note の「決めたこと」に依頼の範囲を出所として書く。画面で鍵を扱いたいかは、範囲を広げる案として受け皿に置く（推奨の A は変わらない）
- 処置: fixed deep-questions.json —— 鍵の問いを外し、note の「決めたこと」に「鍵は今のまま PC の命令だけ。画面は命令と指紋だけ」を出所（依頼の「何を」・ST31 Q6）つきで書いた

## R10. Q2 の推奨 A は、本人が本体の画面を開く前提に乗っている。切ったままの上限も無い
- 成果物: openspec/changes/ch45-backup-controls-web/deep-questions.json
- 根拠: docs/brief.md「構成の方針」（眺める画面は衛星で作る。本体は管理の画面）・価値観 1（「本人が画面を見に行かなくても気づける形で知らせる」）・正典 data-durability の CH39（取れていないことを OS の通知でも知らせる）・Q2 の選択肢 A の gain「切ったことを忘れにくい」
- kind: daily
- loss: uncaptured
- 提案: A の cost に「本体の画面を開かない間は気づけない」を書く。案に「帯に出し、切ってから N 日たったら OS の通知を 1 回出す」と「N 日で自動で入れ直す」を足すか、選ばない理由を why に書く。帯だけにするなら、それが価値観 1 と合う理由を context に書く
- 処置: escalated — Q2。Q2 の推奨を「帯に出し続け、切ったまま 7 日を超えたら OS の通知も出す（以後 7 日ごと）」に直し、帯だけの案を B として irreversible・harm つきで残した。context に docs/brief.md の「画面を見に行かなくても気づける」を引いた

## R11. 回が走っている間に設定を変えたとき・画面の求めが途中で切れたとき・設定を効かせるときの扱いが、問いにも note にも無い
- 成果物: openspec/changes/ch45-backup-controls-web/deep-questions.json
- 根拠: crates/server/src/backup/mod.rs:98-131（バックアップの設定は起きたときに 1 回読む）・ST31 spec data-durability:125（送りかけの区切り）・distribution/spec.md 4441 節（PC の命令はサーバを起こし直す）と ST31 distribution:149 節（`repair` は暗号化の印・送り先を持たない設定を作る）・crates/server/src/backup/plan.rs:310-313（その日の組は「取る時刻から今まで」に取れた組で数える。時刻を後ろへ変えた日はもう 1 回取る）
- kind: technical
- 提案: 失うものはほぼ無いので P でよいが、族として design に置く: 組を取っている途中・送っている途中に置き場・送り先・入切・暗号化を変えたら（前の置き場に残る書きかけの組はサーバがもう触らない）／「今すぐ」の求めが切れたら／設定を効かせるのにサーバを起こし直すなら、CH39 の起動の後の待ちと送りの区切りへの響き／`repair` で画面の設定が既定に戻ったことの示し方／時刻を変えた日の回数。台帳に載せるときは rests_on に ST30 D34・D36・ST31 D7・D20 を挙げる
- 処置: fixed deep-questions.json —— note の「聞かずに決める既定」に、次の回から効く・途中の回は止めない・求めが途中で切れたら何も変えない・間隔と入切は repair で消えない所に置き、消える項目は repair の出力で案内、を書いた。spec の段で design の D にする

## R12. 画面で示す「元の保管庫・前の置き場が残る」の案内を、示せなかったときの扱いが無い
- 成果物: openspec/changes/ch45-backup-controls-web/deep-questions.json
- 根拠: note の「決めたこと」（送り先を画面で変えたときも元の保管庫の場所と手で消す必要を示す。ST31 Q16）・ST31 deep.md Q16（本人は「示す」ことを条件に、元の保管庫が残ることを受け入れた）・distribution/spec.md 4441 節（`backup-dir` は前の置き場の組が残ることを示す）・ST31 distribution:149 節（`backup-encrypt on` は暗号化していない組が残る置き場を示す）
- kind: technical
- loss: exported
- 提案: PC の命令は同じ窓に出すので必ず見えるが、画面は応答が届かないと何も見えない。失わない側（残っている元の保管庫・前の置き場・暗号化していない組を、本人が消したと押すまで節に出し続ける）は高くつかないので P として note か design に書く。Q1 の draft にもその置き場を足す
- 処置: escalated — Q3・Q6 の推奨の細部として context に書き、note の「聞かずに決める既定」に、前の置き場の組・元の保管庫が残っている間はバックアップの節に出し続ける、を書いた

## R13. note の「決めたこと（本人の決定から）」に、AI が仮で置いた決定が混じっている
- 成果物: openspec/changes/ch45-backup-controls-web/deep-questions.json
- 根拠: note「前の置き場の組は消さない（ST30 Q8 の答えと design D36）」「前に取った組は書き換えない（ST31 design D6）」・ST30 design.md D36（仮）・ST31 design.md:87（D6（仮））・docs/brief.md「ぶつかったとき」4（AI が置いた既定は最も弱い）
- kind: premise
- 提案: どちらも今の振る舞い（正典）で、依頼の「守りは変えない」で保てるので問いにしなくてよい。ただし出所を「本人の決定」でなく「依頼の『変えない』と、いまの正典（ST30 D36（仮）・ST31 D6（仮））」と書き分ける
- 処置: fixed deep-questions.json —— note を「本人の決定から」「前の Story で AI が仮で置いた決定（ST30 D36（仮）・ST31 D6（仮））」「聞かずに決める既定」に分けた

## R14. points に説明の無い言葉がある
- 成果物: openspec/changes/ch45-backup-controls-web/deep-questions.json
- 根拠: Q2 の points「（CH39）」（change の番号）・Q4 の選択肢 B の cost「鎖が長くなり」（増分が前の完全から何本続くかの内輪の呼び名）
- kind: technical
- 提案: 「（CH39）」は外すか「バックアップの異常の知らせ」と書く。「鎖」は「次の完全までの増分の数が増え、戻すときに順に当てる組が増える」と書く
- 処置: fixed deep-questions.json —— 「（CH39）」を「（サーバの異常の知らせ）」に、Q4 の「鎖」を「戻すときに重ねる増分」に言い換えた

