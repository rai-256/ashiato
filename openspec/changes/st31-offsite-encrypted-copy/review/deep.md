# ST31 深掘りの問いの独立検査（deep-review）

対象: `openspec/changes/st31-offsite-encrypted-copy/deep-questions.json`（第 1 回 Q1〜Q8。format 2）・`premises.md`（P1〜P7）・`defaults.md`（C1〜C11）。
手順 1〜8 は一覧を見る前にやり直し、その後で突き合わせた。指摘は R1〜R17。

## 手順ごとの記録

- 手順 1（要件どうしの衝突）:
  FR-68（暗号化した写しを送る）・NFR-15（拠点外に出るのは暗号化したものだけ）と FR-69（暗号化を設定で切れる）は、FR-69 を拠点外の写しに当てると正面からぶつかる。Q1 が扱っているが、FR-69 を拠点外に当てる読みそのものが AI の推奨だった（拠点内に当てる案が欠けている）→ R2。
  NFR-9（月 100 円。上限は変えない）と FR-68・FR-70（毎週送り、12 か月残す）: 重複を除いても保管先の量は「今ある記録と原本の全部」で、年ごとに増え続ける。Q2 の context の見込み（5 年目 約 100 GB で B2 でも月 100 円に届く）どおりなら、いずれ NFR-9 と FR-68 のどちらかを破る。どちらを破るかを C6 が「ログに警告するだけ・送るのも保持も止めない」で決めており、問いが無い → R1。
  FR-51（本文の物理削除。書庫の写しは含めない）と FR-70（拠点外 12 か月）: Q5 が扱うが、書庫の写しの扱いを誤っている → R3。
  扉 34（署名鍵の控えを「FR-68 の拠点外の保管先へ本人が手で置く」）と、この Story が保管先に掛ける自動の削除 → R15
- 手順 2（扉の幅）:
  扉 23（採る）は幅なし。扉 24（資格情報ストア＋紙 1 部・紙が本体）は 3 つの幅が残る。(a) 2026-09-08 の決定で、サーバが仮想のサービスのアカウントで動く前（FR-109 の 2026-11-03 の改訂の前）。どのアカウントの資格情報ストアか・インストーラ（本人）が書いた値をサービスが読めるか → R6。(b) 紙の置き場。紙を自宅に置けば、この Story が備える火事で PC と一緒に失う → R5。(c) 紙は暗号化の鍵だけで、火事の後に保管先へ入る手がかり（保管先のアカウント・保管庫の場所）を持たない → R5
- 手順 3（一方通行）:
  外に出すもの（`exported`）: 写しの中身（暗号化を切れば平文。Q1）・弱い鍵で暗号化した写し（後から鍵を替えても、送った写しは弱い鍵で開くまま。R4）・本文ごと消した記録の本文（Q5。書庫の写しは期限なく残る。R3）・アンインストールの後も保管先に残る写し（R16）。
  捨てるもの（`discarded`）: 12 か月を過ぎた写しの削除（Q4）・未来の日付の写しを基準にした削除（R8）・費用の超過で保持を短くする場合（R1）・支払いの切れで保管先が消す（R10）。
  保存形式・鍵の計算に使う入力: 暗号化の鍵の作り方（Q6）。restic の保管庫の中身を暗号化する鍵は合言葉から作った鍵で包まれていて、合言葉を替えても中身の鍵は替わらない（知識。確かめていない）→ R4。DB の写しは物理の写し（PostgreSQL 17 でしか戻せない）→ C11 が扱う
- 手順 4（日常）:
  回線: 初回の数十 GB と毎週の送りが家の回線を使う。時間帯と速さの上限を C3 が決めずに置いている → R9。
  紙の鍵を書き写す手間と置き場 → Q6・R5。保管先のアカウントとカードの登録・カードの期限 → R10。
  失敗と費用の超過に本人が気づく道: C6 は状態の口とログだけ。ST30 deep Q5 の「画面と通知は後の Story」の後の Story は docs/stories に無い（`grep -ln バックアップ docs/stories/*.md` は ST28・ST30・ST09・ST52・ST54・ST10・ST32・ST61・ST64 で、どれも通知を持たない）→ R10
- 手順 5（既存コードと要件の突き合わせ）:
  FR-68・FR-69 を満たすコードは main にも `feat/st30-daily-weekly-backup` にも無い（`git grep -n -i "encrypt\|restic\|offsite\|拠点外" feat/st30-daily-weekly-backup -- crates tools/release` は書き出しの暗号化 zip だけ）。
  暗号化の切り替えの設定は無い。あるのは ST30 の `ASHIATO_BACKUP=off`（`crates/server/src/backup/mod.rs` の `start`）だけ。
  資格情報ストアを使うコードはサーバにもインストーラにも無い（`grep -rn -i "credential\|CredWrite\|dpapi\|wincred" crates/server crates/installer` は衛星の資格情報の表だけ。DPAPI は C-02 の `collector-windows/src/config.rs` だけ）。秘密は `settings\server.json`（`crates/installer/src/secrets.rs:131-147`）。サーバのサービスは `NT SERVICE\ashiato-server`（`crates/installer/src/commands.rs:183`・`lib.rs:888`）→ P6 のとおり。R6。
  ST30 の組は書庫の写しの置き場を含む（ST30 design.md:40 の D3）→ R3。ST30 は日曜以外にも完全を取る（D11: 鎖の元が無い・戻した印・確かめの不通過。design.md:73-79）・同じ日に 2 つの置き場で取る（D35・D38。design.md:225・244）→ R13。
  `tools/check-vulns.sh:4` が見るのは `Cargo.lock`・`web/package-lock.json`・gradle の lockfile だけ → R12
- 手順 6（過去の取りこぼし。`python3 scripts/upstream_misses.py report` の観点を 1 つずつ当てた）:
  「時計が狂う・戻る」→ C5 は「今の回」だけを見る。保管庫に残る未来の日付の写し → R8。
  「見積もり・根拠を実物で測っていない」→ P5・P7 は確かさ 1 → R7・R11。「実物の形式・環境が未確認」→ P4（restic の消し方）は確かさ 1、資格情報ストアは P6 で未確認 → R6・R7。
  「削除が届かない写し」「削除した記録を別の DB の写しが保持する」→ R3。「初回・大量の場合」→ R9。
  「保存場所・手がかりが失われる」→ R5。「生存信号が途中の失敗を見ていない」「欠けた入力を黙って落とす」→ restic は読めないファイルがあっても写しを作って終える（終了コード 3。知識）→ R14。
  「サーバのサービスのアカウントが読める秘密の範囲」→ Q8 が扱う。「本人が切る口を見る前に外へ出る」→ C2 で送らない（該当なし）。
  「他 Story の決定の波及」→ R2（ST30 の FR-109 ★）・R13（ST30 D11・D35・D38）・R14（ST30 D8 の錠）。「申し送りの取りこぼし」→ 申し送り 5 件（C8・R14・R7・Q6・C9）はどれも Q2・Q3・Q5・C10・C11 のどれかが拾っている。C8 の「端末が数えた量で試算し直してから決める」だけは、量を読まずに進めている → R11
- 手順 7（族の網羅）:
  時計の族: 今の回の時計が前・先（C5）／保管庫に残った未来の日付の写し → R8 が抜け。
  保管先に届かない・失う族: 途中で止まる（C3）／保管先を替える（Q2）／支払いが切れて保管先が消す・カードの期限 → R10 が抜け／アンインストール → R16 が抜け／保管先の消す権限（Q8）。
  鍵の族: 作り方（Q6）／置き場（扉 24・C7）／紙を失った・見られた・替えたいとき → R4 が抜け／紙の置き場と保管先に入る手がかり → R5 が抜け。
  暗号化の切り替えの族: 切ったとき（Q1）／切った後に入れ直したとき・切る前に送った写しの扱い → R2 で足す
- 手順 8（前提の確かさ）:
  premises.md:6 は「Q1・Q4・Q5 は外の形式には依らない」と言うが、Q4 の points・gain と Q5 の案 C の不可逆の記述は restic の重複の除去と消し方（P3 確かさ 2・P4 確かさ 1）に依る。保管先が消したファイルを残すか（B2 は既定で古い版を残す、と知識）も確かめていない → R7・R8。
  C6（費用の超過で止めない）・Q2 の推奨は P5（量。確かさ 1）・P7（為替。確かさ 1）に依る → R1・R11。
  C7 は P6（確かさ 2）の上に立ち、確かめを下流へ送っている → R6

## R1. 費用が月 100 円を越えるときに NFR-9 と FR-68・FR-70 のどちらを破るかを C6 が決めている。問いにする
- 成果物: openspec/changes/st31-offsite-encrypted-copy/defaults.md
- 根拠: docs/requirements.md:1380-1384（NFR-9「月 100 円の上限は変えない」）/ docs/requirements.md:945-948（FR-68・FR-70）/ defaults.md:30-34（C6「上限を越える見込みはログに警告として出すだけで、送るのも保持も止めない」）/ deep-questions.json Q2 の context（「費用は 12 か月の保持では頭打ちにならない。B2 でも量が 100 GB を越えるあたりで月 100 円に届く」）/ docs/stories/ST31.md の完了の判定「月あたりの費用が 100 円以内に収まっている」
- kind: conflict
- loss: discarded
- 提案: 「費用の見込みが月 100 円を越えたとき」を A の問いとして足す。案は (a) 送り続けて NFR-9 を直す（上限か例外の幅を要件で変える）、(b) 拠点外の保持を 12 か月より短くする・間引く（`discarded`。FR-70 を直す）、(c) 送るのを止める（その後の火事で失う）。C6 からは「止めない」を外し、見込みを出すことだけを残す。ログだけでは本人が気づかないこと（R10）も案の代償に書く
- 処置: escalated —— deep-questions.json Q9 — A の問い（loss: discarded）「費用が上限を越えるとき」を足した。C6 から「止めない」を外し、見込みを出すことだけを残した

## R2. Q1 に「切り替えは拠点内の組（選んだ外付け）に効かせ、拠点外はいつも暗号化する」の案が無い。「FR-69 は拠点外の写し」は本人の決定ではない
- 成果物: openspec/changes/st31-offsite-encrypted-copy/deep-questions.json
- 根拠: deep-questions.json:18（Q1 の points「拠点内の写しはもともと暗号化しない（ST30 で決めた）」）/ docs/requirements.md:1035-1037（この 1 文は「整合の確認 … C1・C6（AI の推奨）」の ★ の中）/ docs/audit/2026-11-28-st30-fr109-consistency.md:76（理由は「FR-69 の暗号化は ST31 の拠点外の写しの側 —— ST31 の satisfies」。Story への割り当ても AI が作ったもの）/ requirements.md:1037（「NTFS の外付けでも、別の PC に挿せばその PC の管理者は所有権を取って読める」）/ ST30 deep.md Q8（本人は外付けを選べるようにした）
- kind: conflict
- 提案: Q1 に案を 1 つ足す:「FR-69 の切り替えは拠点内の組に効かせ（持ち運べる外付けを選んだ人が暗号化を入れられる）、拠点外へは必ず暗号化して送る」。FR-68・FR-69・NFR-15 の本文をどれも変えずに済む読みで、代償は拠点内の組を暗号化する仕組み（ST30 の組・ハードリンクとの兼ね合い）が増えること。points の「ST30 で決めた」は「ST30 の整合の確認で AI が推奨した読み」に直す。あわせて、推奨の案（切ったら送らない）で、切る前に送った写しを 12 か月の保持で消し続けるか・入れ直したときに同じ保管庫へ続けるかを defaults に書く
- 処置: escalated —— deep-questions.json Q1 — 案「切り替えは拠点内の組に効かせ、拠点外はいつも暗号化する」を足し、points と context の「ST30 で決めた」を「AI が推奨した読み」に直した。切る前に送った写し・入れ直したときの扱いは defaults.md C1

## R3. 「消した本文も 12 か月で拠点外から消える」は誤り。書庫の写しは消さないので、本文は最新の写しにも残り続ける
- 成果物: openspec/changes/st31-offsite-encrypted-copy/deep-questions.json
- 根拠: deep-questions.json:147（Q4 推奨の gain「消した本文も 12 か月で拠点外から消える」）/ deep-questions.json:186（Q5 の図「12 か月で古い写しが消えると本文もどこからも消える」と、その下の文「推奨の保持では、消した日から 12 か月で本文は拠点外からも消える」）/ openspec/changes/archive/2026-10-30-st23-record-erasure/deep.md:24-29（Q4「写しは消さない」）と :45（FR-51 の「本文」は書庫の写しを含めない）/ openspec/changes/st30-daily-weekly-backup/design.md:40（D3: 組は書庫の写しの置き場 `ASHIATO_ARCHIVE_COPY_DIR` を写す）/ docs/handoff/ST30.md の st23-record-erasure C9
- kind: premise
- loss: exported
- 提案: Q4 の gain と Q5 の図・図の下の文を「DB の本文は 12 か月で拠点外から消える。書庫（Takeout など）から取り込んだ記録の本文は、書庫の写しが残る限り、最新の写しにも入ったまま」に直す。Q5 の案の harm（when・link）もこの範囲で書き直す。書庫の写しを拠点外へ送るかどうか（C1 の「中身は ST30 の組と同じ」）が、この期限を決める本当の選択になるので、Q5 の案か C1 に「書庫の写しを送らない」の扱いを書く（送らなければ、拠点の火事で書庫の元のファイルを失う）
- 処置: escalated —— deep-questions.json Q4・Q5 — 「DB の本文は 12 か月で消える。書庫の元のファイルの本文は残る」に直した。Q5 の points・図・案の irreversible と harm、context に書庫の写しを足した。書庫の写しを送ることは defaults.md C1

## R4. Q6 は `open` ではない。弱い鍵で送った写しは、後から鍵を替えても開けられるまま残る
- 成果物: openspec/changes/st31-offsite-encrypted-copy/deep-questions.json
- 根拠: deep-questions.json:239（Q6 の why「鍵を後から替えると、保管庫を作り直して送り直す（失うものは無い）」）/ premises.md の P3（restic は保管庫の中身を暗号化する）。restic の保管庫は中身の鍵を合言葉から作った鍵で包み、合言葉の変更（`restic key passwd`）は包みを替えるだけで中身の鍵を替えない（知識。premises に無い・確かめていない）/ 保管先が消したファイルを残すか（Q1・Q5 の harm.unknown が「確かめていない」と言う）
- kind: irreversible
- loss: exported
- 提案: Q6 を `irreversible`・`loss: exported` にし、案「本人が決めたパスワード」に irreversible「弱い合言葉で送った写しは、保管先や保管先の鍵を盗んだ人が手元で試し続けられる。後から替えても、送った写しと前の包みは残りうる」と harm を書く。why は「替えるには保管庫を作り直し、前の保管庫を消す（12 か月の戻し先を捨てる）」に直す。族の兄弟「紙を失った・人に見られたとき、どう替えるか」を defaults か Q6 の context に足す。restic の包みの仕組みは premises に P を足して確かめる
- 処置: escalated —— deep-questions.json Q6 — irreversible・loss: exported に上げ、why と案の irreversible・harm を直した。鍵を替える手順は defaults.md C12、restic の包みは premises.md P8

## R5. 紙の鍵の置き場と、火事の後に保管先へ入る手がかりが、どこにも無い
- 成果物: openspec/changes/st31-offsite-encrypted-copy/deep-questions.json
- 根拠: docs/requirements.md:1868-1873（扉 24: 「紙で 1 部物理保管」。置き場は言わない）/ docs/stories/ST31.md の価値（「火事や盗難でも全部は失いたくない」）/ deep-questions.json:235（Q6 の points「紙と PC を一緒に失うと、拠点外の写しは開けない」）/ defaults.md:10-13（C2: 保管先のサービスの鍵はインストーラで入れ、PC の中にだけある）/ openspec/changes/st30-daily-weekly-backup/design.md の D20（設定と合言葉は写さない）
- kind: daily
- 提案: Q6 の points か新しい B の問いに「紙を自宅に置けば、火事で PC と紙を一緒に失い、拠点外の写しは開けない」を書き、紙に書くもの（暗号化の鍵のほか、保管先の名前・保管庫の場所・アカウントの入り方）と置き場（自宅の外・財布など）を推奨つきで問う。保管先のアカウントを携帯の 2 段階の確かめに頼る場合、携帯も同じ火事で失いうることも書く
- 処置: escalated —— deep-questions.json Q6・defaults.md C12 — 紙を自宅の外に置くこと、紙に書くもの、携帯の 2 段階の確かめを points と context に書いた

## R6. 扉 24 の「資格情報ストア」は仮想のサービスのアカウントを前提にしていない。C7 が確かめを下流へ送っている
- 成果物: openspec/changes/st31-offsite-encrypted-copy/defaults.md
- 根拠: defaults.md:36-40（C7「下流で Windows の CI で確かめ、書けなければ扉 24 を変える問いとして人間に返す」）/ premises.md の P6（確かさ 2。「書けるかは確かめていない」）/ docs/requirements.md:1868-1873（扉 24 は 2026-09-08 の決定）と :1024-1026（FR-109 の 2026-11-03 の改訂でサーバをサービスにした）/ `grep -rn -i "credential\|CredWrite\|dpapi" crates/server crates/installer` は 0 件（資格情報ストアを使うコードが無い）/ crates/installer/src/commands.rs:183（`NT SERVICE\{service}`）
- kind: premise
- 提案: spec の前に、仮想のサービスのアカウントの資格情報ストアに、インストーラ（本人の権限）が値を置いてサービスが読めるかを Windows の実行時の試験で走らせ、P6 を 4 に上げる。成り立たなければ、扉 24 の改訂を第 1 回の問いとして本人に返す（下流で見つかった答えを spec へ戻す道は無い）。案は「`settings\server.json` と同じ権限の置き場」「サービスのアカウントの DPAPI で包んだファイル」など
- 処置: fixed defaults.md C7 — 確かめを下流から spec の段（draft の前）の Windows の実行時の試験へ前倒しし、成り立たなければ spec-review が A として返すと書いた

## R7. premises.md の「Q1・Q4・Q5 は外の形式に依らない」は誤り。Q4・Q5・Q8 は restic と保管先の消し方（確かさ 1）に乗っている
- 成果物: openspec/changes/st31-offsite-encrypted-copy/premises.md
- 根拠: premises.md:5-6 / deep-questions.json Q4 の points「重複を除く形（Q3 の推奨）では、消して減るのは、その後に変わった DB の部分と消えたファイルだけ」と context の費用の段 / deep-questions.json Q5 の context「案 C は、重複を除く形では、消した日より前の写しを全部外すことになる」 / premises.md の P4（`forget --keep-within`・`prune`。確かさ 1「走らせていない」）/ Q8 の context「保管先の自動の規則で消す形が restic と両立するかは確かめていない」。B2 の箱は既定で古い版を残し、消したファイルは「隠す」になる（知識。premises に無い）
- kind: premise
- loss: discarded
- 提案: premises.md の 5-6 行を直し、Q4・Q5 を P3・P4 の上に立つと書く。P4 を使い捨ての S3 互換の置き場で走らせて 4 に上げ（C9 の器を spec の前に使う）、あわせて「B2 で restic が消したファイルは本当に消えるか（古い版・隠したファイルが残り費用と本文が残るか）」を P として足して確かめる。残るなら Q4 の「消して減る」・Q5 の案 C の不可逆の記述・Q8 の案（隠してから N 日で消す規則という中間の案）を書き直す
- 処置: escalated —— premises.md — Q4・Q5・Q8・Q9 が P4・P9、Q6 が P8 に乗ると書き直し、P8〜P11 を足した。spec の段で使い捨ての S3 互換の置き場で 4 へ上げる

## R8. 時計の族の兄弟が抜けている: 保管庫に残った未来の日付の写しが、12 か月の数えの基準になる
- 成果物: openspec/changes/st31-offsite-encrypted-copy/defaults.md
- 根拠: defaults.md:25-28（C5 は「時計が前回の送れた時刻より前か、ずっと先なら、その回は消さない」で、今の回だけを見る）/ premises.md の P4（確かさ 1）。restic の `--keep-within` は今の時刻でなく、保管庫で最も新しい写しの時刻から数える（知識。確かめていない）/ openspec/changes/st30-daily-weekly-backup/design.md の D18（ST30 は通し番号の順の食い違いも見る）
- kind: premise
- loss: discarded
- 提案: C5 に「時計が先に進んだ回に作った写しが保管庫に残った後」の規則を足す（例: 数えの基準を最も新しい写しでなくサーバの今の時刻にする・今より先の日付の写しは数えの基準から外す・順の食い違う写しがある間は消さない）。どの形でも、時計が直った後に正しい写しを消さず、かつ消すのが永久に止まらないことを、spec の前に restic で走らせて確かめる
- 処置: escalated —— defaults.md C5 に既定を置き、Q4 の context で本人に見せた。数えの基準をサーバの今の時刻にし、先の日付の写しがある間は消さず、順の食い違いとして状態に出す規則を足した。restic の数え方は premises.md P10

## R9. 回線を使う時間帯と速さの上限を、問わずに C3 で済ませている
- 成果物: openspec/changes/st31-offsite-encrypted-copy/defaults.md
- 根拠: defaults.md:15-18（C3「初回は量が大きく、家の回線では数日かかりうる」「送る間もサーバと受け取りは止めない」。時間帯と速さは書いていない）/ premises.md の P5（1 年目 約 40 GB）/ schema の deep 手順 4（日常に影響する選択）
- kind: daily
- 提案: B の問いを足す:「送るのを夜だけにするか・いつでも送るか、速さに上限を付けるか」。推奨を付ける（例: 2:00 の毎週の完全の後に始め、昼は上限を掛ける）。代償に、夜だけにすると初回が何晩もかかり、その間は拠点外の写しが無いことを書く
- 処置: escalated —— deep-questions.json Q11 — B の問い「回線の使い方」を推奨つきで足した

## R10. 支払いの切れ・送れない日が続くことに本人が気づく道が無い。ST30 の「画面と通知は後の Story」の後の Story は無い
- 成果物: openspec/changes/st31-offsite-encrypted-copy/defaults.md
- 根拠: defaults.md:30-34（C6「画面と通知は作らない」「上限を越える見込みはログに警告として出すだけ」）/ openspec/changes/st30-daily-weekly-backup/deep.md Q5（本人は「サーバの状態に残すだけ（画面と通知は後の Story）」を選んだ。これは拠点内の写しの問い）/ `grep -ln バックアップ docs/stories/*.md` の中に通知を持つ Story が無い
- kind: daily
- 提案: 「拠点外へ送れない日が続く・費用の見込みが上限を越えた・保管先に入れない（支払いの切れ・カードの期限で保管先が写しを消しうる）ことを、本人にどう知らせるか」を B の問いにする。ST30 Q5 の答えは拠点内の写しについてのもので、拠点外は「その間に火事があると全部を失う」ので同じ答えとは限らない。推奨を付け、通知を持つ Story が無いことを代償に書く。保管先が支払いの切れの後に写しを消すまでの日数は確かめていないこととして unknown に置く
- 処置: escalated —— deep-questions.json Q10 — B の問い「送れないことに気づく道」を足した。支払いが切れた後に保管先が消すまでの日数は確かめていないと context に書いた

## R11. 費用の見込みの土台が弱い。量の数え方から書庫の写しと DB の物理の写しの大きさが抜け、税・手数料も無い
- 成果物: openspec/changes/st31-offsite-encrypted-copy/premises.md
- 根拠: premises.md の P5（確かさ 1。記号データと画像だけを数え、ST30 の組に入る書庫の写しの置き場（design.md:40）と、DB の物理の写しの索引・WAL の分を数えていない。週ごとの DB の写しの重複の除け方も測っていない）・P7（為替。確かさ 1）/ docs/requirements.md:1365-1366（NFR-5・NFR-6 は記録の量で、物理の写しの大きさではない）/ docs/handoff/ST31.md C8（「導入後に端末が数えた量で費用を試算し直してから決める」）/ Q2 の図（B2 100 GB で約 94 円。上限との間は 6 円）
- kind: premise
- 提案: spec の前に測れるものを測る: 偽データ（`tools/seed.sh`）で ST30 の完全を 2 回取り、restic へ続けて送って 2 回目に増えた量を見る（重複の除け方）。量の見込みに書庫の写しの置き場と DB の物理の写しを足す。為替・消費税・カードの海外手数料は確かめていないこととして Q2 の unknown に書く（いまの見込みは上限まで 6 円しかない）。R1 の問いは、この見込みが外れても成り立つ形にする
- 処置: fixed premises.md P5・deep-questions.json Q2 — 数えていないもの（書庫の元のファイル・索引と WAL・為替・税・手数料）を書き、spec の段で偽データで 2 回目に増えた量を測ると書いた。Q9 は見込みが外れても成り立つ形にした

## R12. Q3 の代償「依存の脆弱性の検査に入る」は今の検査では成り立たない
- 成果物: openspec/changes/st31-offsite-encrypted-copy/deep-questions.json
- 根拠: deep-questions.json:110（Q3 推奨の cost）/ tools/check-vulns.sh:4（「何を見るか: Cargo.lock、web/package-lock.json、携帯の全 gradle.lockfile」）。同梱する Go の実行ファイル（restic）は、どの lockfile にも載らない
- kind: premise
- 提案: cost を「restic の更新と勧告は、今の検査（lockfile を見る）では捕まらないので、追う仕組みを足す（同梱の PostgreSQL と同じ扱いか、版を固定して勧告を見る道を足す）」に直す。追う仕組みを足すのが Story の範囲を越えるなら、その旨も書く
- 処置: fixed deep-questions.json Q3 — cost を「今の依存の検査では捕まらないので、追う仕組みを足す」に直した

## R13. FR-68 の「完全が完成する」の幅: 日曜以外の完全と、同じ日の 2 つの置き場の完全を C1 が決めていない
- 成果物: openspec/changes/st31-offsite-encrypted-copy/defaults.md
- 根拠: defaults.md:5-8（C1「毎週の完全」）/ openspec/changes/st30-daily-weekly-backup/design.md:73-79（D11: 鎖の元が無い・戻した印・確かめの不通過・位置の比べで、その回を完全にする）/ design.md:225・244（D35・D38: 外付けに届かない日は C: に取り、戻った日に外付けへもう 1 回取る）/ docs/requirements.md:945-946（FR-68 は「WHEN 完全バックアップが完成する」）
- kind: technical
- 提案: C1 に、日曜以外に取れた完全も送るか（FR-68 の字どおりなら送る）、同じ日に C: と外付けで完全が 2 つできたらどちらを送るか、送っている途中の組を ST30 の保持が消さないことを書く。どれも失うものは無く、AI の既定でよい
- 処置: fixed defaults.md C1 — 日曜以外の完全も送る・同じ日に 2 つなら後の方・送っている途中の組に印を付けて保持から守る、を足した

## R14. restic を同梱したときの ST30 と FR-109 との繋ぎ目が defaults に無い（錠・状態の置き場・終了コード 3）
- 成果物: openspec/changes/st31-offsite-encrypted-copy/defaults.md
- 根拠: openspec/changes/st30-daily-weekly-backup/design.md:60（D8: バックアップと夜の書き直しは 1 つの錠を握る）と defaults.md:15-18（C3: 初回は数日かかりうる）/ docs/requirements.md:1024（FR-109: S-01 が持ち続ける状態のすべてを PC 全体の置き場に置く。restic の手元の写しの目録（cache）と錠は、既定ではサービスのアカウントのプロファイルの下に作られる —— 知識）/ restic は読めないファイルがあっても写しを作り、終了コード 3 で終える（知識）/ defaults.md:20-23（C4 は送った後の保管庫の整合だけを見る）
- kind: technical
- 提案: defaults に足す: 何日も続く送りが ST30 の錠を握らない（毎日の増分と夜の書き直しを止めない）こと、restic の手元の目録と一時の置き場を FR-109 の置き場の下に置き、その大きさを ST30 の余白（D22）に数えること、終了コード 3（写しはできたが欠けがある）を「送れた」と数えず失敗として状態に残すこと。restic の振る舞いは spec の前に premises に足して走らせる
- 処置: fixed defaults.md C15 — 錠を握らない・restic の目録を状態の置き場の下に置いて余白に数える・終了コード 3 を失敗とする、を足した。premises.md P11

## R15. 扉 34 の署名鍵の控えは「FR-68 の拠点外の保管先へ本人が手で置く」。自動で消す・間引く規則がそれを消しうる
- 成果物: openspec/changes/st31-offsite-encrypted-copy/defaults.md
- 根拠: docs/requirements.md:1917-1921（扉 34: 署名鍵の控えは手元の USB と、本人が拠点外の保管先へ手で置く写しの 2 か所）/ docs/production-prep.md の A-3 の表（「FR-68 の拠点外の保管先へ本人が手で置く写し」）/ Q4（12 か月より前を消す）・Q8（サーバの鍵に消す権限）・R7（保管先の箱ごとの自動の規則）
- kind: conflict
- 提案: defaults に「サーバが消すのは自分の保管庫の中だけで、本人が手で置いたものに触れない（箱ごとの自動の規則を使うなら、手で置く場所を別の箱にする）」を書き、Q2 の案ごとに手で置けるか（自分の別の場所の機器でも置けるか）を context に足す
- 処置: escalated —— defaults.md C13 に既定を置き、Q2 の context で本人に見せた。サーバが消すのは自分の保管庫の中だけと書いた。Q2 の context に、手で置けることを足した

## R16. アンインストールした後の拠点外の写しの扱いが無い
- 成果物: openspec/changes/st31-offsite-encrypted-copy/defaults.md
- 根拠: openspec/changes/st30-daily-weekly-backup/deep.md の「当初案を覆したもの」C3（消す口の Scenario と `docs/install.md` の消す手順は拠点内の組を示す）/ defaults.md C1〜C11 に拠点外の写しを消す・残す扱いが無い / NFR-15（拠点外に出るのは暗号化したバックアップのみ）
- kind: daily
- 提案: 「消す（アンインストール）とき、拠点外の写しを消すか・残すか」を B の問いか C にする。残す既定なら、消す手順に「保管先に写しが残り、費用がかかり続ける」と残し方を書く。自動で消す案は `discarded`（入れ直した後に戻す先を失う）になるので、選ぶなら A に上げる
- 処置: escalated —— defaults.md C14 に残す側の既定を置き、Q4 の context で本人に見せた。消す手順の出力に、残ることと費用がかかり続けることを出す

## R17. 説明の無い言葉: Q6 の points に「扉 24」、Q5 の points に Story の番号と深掘りの番号
- 成果物: openspec/changes/st31-offsite-encrypted-copy/deep-questions.json
- 根拠: deep-questions.json:235（「鍵の置き場は決まっている（扉 24）」）/ deep-questions.json:183（「ST30 の深掘り Q6 で本人は受け入れ」）と Q5 の points 1 の「本文ごと消す（ST23）」/ skills/story-upstream/SKILL.md の「人間に見せる文の書き方」（ハーネスの内部の呼び名・扉の番号は出さない）
- kind: technical
- 提案: 「扉 24」は「2026-09-08 に本人が決めたとおり」に、「ST30 の深掘り Q6」は「拠点内のバックアップを決めたときに本人は受け入れ」に、「（ST23）」は消す機能の名前に言い換える
- 処置: fixed deep-questions.json Q5・Q6 — 「扉 24」「ST30 の深掘り Q6」「（ST23）」を言い換えた

## 不要・分類について見たもの（指摘にしない）

- Q3 の案「毎週の組を 1 つの塊にして送る」は、自分の cost で NFR-9 を越えると言う。選べない案を並べているが、問いは B で推奨があり、人間の時間はほぼ使わない。指摘にしない
- Q7・Q8 は B（`open`）。どちらも「後から替えれば、その日から先は替わる」で、替える前に災害・乗っ取りが起きた分だけを失う。失うかどうかが選んだ後の出来事に依るので B のままでよいと判断した。Q2〜Q8 の B はどれも `recommended` がある
- Q1・Q4・Q5 の `loss` は、それぞれ平文で送る（`exported`）・古い写しを消す（`discarded`）・本文が拠点外に残る（`exported`）で、再計算で戻るものではない。分類は正しい（Q5 の範囲の誤りは R3）
- C10（FR-70 を satisfies に足す）・C11（DB の大きな版）・C2・C8・C9 は、失うものが無く、要件と ST30 の決定に沿う。指摘なし
