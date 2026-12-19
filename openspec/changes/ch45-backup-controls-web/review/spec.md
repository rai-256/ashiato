# CH45 spec の独立検査

対象: `openspec/changes/ch45-backup-controls-web/`（proposal・design・tasks・specs/data-durability・specs/distribution・deep.md・deep-questions.json の note・premises.md と premise-checks/）、`docs/changes/CH45.md`、`docs/requirements.md`（凍結）、正典 `openspec/specs/data-durability`・`distribution`・`data-sensitivity`、依存の仕様 `docs/briefs/deps/ST31@d26fbf9/openspec/changes/st31-offsite-encrypted-copy/`。
通常の spec の段（`--draft`・`--answers` ではない）。観点 6 は呼び出し元の指示で見ない。

## 機械の検査（最初に写す）

| コマンド | 結果 |
|---|---|
| `openspec validate ch45-backup-controls-web --strict` | `Change 'ch45-backup-controls-web' is valid`（rc=0） |
| `python3 scripts/check_chain.py .` | `chain: OK (0 件 / 未回収 0 件 / warn 1 件)`（rc=0。warn は FR-109 の SHALL が 2 つで、CH45 に依らない） |
| `python3 scripts/check_scenarios.py . ch45-backup-controls-web` | `scenarios: FAIL (担保なし 114 件 / 名無しの確認待ち 0 件)`（rc=1）。114 件は全部 CH45 の Scenario で、実装の前なので担保が無いのは想定どおり。**ただし CH45 の新しい Scenario は 115 本で、1 本（`設定のファイルに書けなければ、何も変わらない`）は既存の ST59 の印で「担保あり」に数えられている** → R3 |
| `python3 scripts/review_triage.py . ch45-backup-controls-web` | `triage: OK`（指摘 14 件 / 仮決め 1 件 / 要件へ戻すもの 6 件。deep の段のもの） |
| `python3 scripts/spec_overlap.py candidates . ch45-backup-controls-web` | 2 件: `st31-offsite-encrypted-copy` / data-durability「確かめの通った毎週の完全を、暗号化して拠点外の本人の機器へ送る」（名指し、相手 ADDED）、同 / distribution「本人はインストーラのサブコマンドで、拠点内のバックアップの置き場を別のドライブ・外付けに選べる」（同じ Requirement、自分 MODIFIED / 相手 MODIFIED） |
| `python3 scripts/spec_overlap.py check . ch45-backup-controls-web` | `[FAIL] 判定が無い` × 2（rc=1）→ 下の観点 7 で判定を書いた |
| `python3 scripts/wording.py <change>/specs/*/spec.md <change>/design.md` | 「の口」「る口」「求めの」「断り」「合言葉」の当たりが 30 件 → R11 |

## R1. 正典の「拠点内の組は状態の置き場の決まった場所に置き、系統で分ける」が、サーバは選んだ置き場を作らない・選ぶのは backup-dir だけ・開発版は 2:30・取り直しは「その日」で数える、と言ったまま残る
- 成果物: openspec/changes/ch45-backup-controls-web/specs/data-durability/spec.md
- 根拠: 正典 `openspec/specs/data-durability/spec.md:1575`（「WHEN 本人がインストーラのサブコマンド `backup-dir` で…選んでいる THE SYSTEM SHALL 組を、選んだフォルダの…に置く」）・`:1576`（「開発版の取る時刻を正式版から 30 分ずらす（2:30）」）・`:1578`（「インストーラが置いた印（`place.json`）があり…ときだけ書く。**選んだ置き場のフォルダをサーバが自分で作らない。**」）・`:1582-1583`（「取り直しの『その日の組』を選んだ置き場で数え…その日のうちに選んだ置き場へ 1 回だけ取る」「この回だけで 1 日 3 回まで」）。CH45 の ADDED は逆のことを言っている: `specs/data-durability/spec.md:386-389`（サーバが `X:\ashiato-backups\sets` を作り、新しい印を置く）、`:9`（開発版は選んだ予定から 30 分）、`:874`（失敗は予定の時刻ごとに 3 回）。CH45 の data-durability の MODIFIED は「サーバは毎日の増分と…」「取る時刻を逃したら…」の 2 つだけで、この Requirement に触れていない（proposal.md:68 の Modified Capabilities にも無い）。deep-review も `review/deep.md` 手順 1 でこの行（data-durability:1578）を名指ししていた
- kind: technical
- 提案: この Requirement を MODIFIED に足し、「画面かインストーラで選んでいる」「印はインストーラかサーバが置く。サーバが作るのは画面で選んだときだけ（data-durability「画面で拠点内の置き場をドライブから選ぶと…」）」「開発版は選んだ予定から 30 分（既定 2:30）」に直す。選んだ置き場に届かない日の「その日のうちに 1 回」「1 日 3 回」を、予定の時刻ごとの数え方（D2）でどう読むかも書く（12 時間・6 時間ごとのとき、届くようになった後の次の予定の時刻で取るのか、すぐ 1 回取るのか）
- 処置: fixed specs/data-durability/spec.md （「拠点内の組は状態の置き場の決まった場所に置き、系統で分ける」を MODIFIED に足した: 画面でも選べる・サーバが作るのは画面で保存したときだけ・開発版は選んだ予定から 30 分・取り直しと 3 回は予定の時刻ごと（毎日の予定では今と同じ）。12 時間ごとの Scenario を 1 本足し、tasks 1.1 に置いた）

## R2. CH39 の 3 つの Requirement が「種類は 3 つ」「領域は backup」「通知の文面は最後に取れた時刻だけ」と閉じたまま残り、CH45 の ADDED と食い違う
- 成果物: openspec/changes/ch45-backup-controls-web/specs/data-durability/spec.md
- 根拠: 正典 `openspec/specs/data-durability/spec.md:2217`（「次の 3 つの種類で判定する」）・`:2220`（`backup_unreadable` の定義に `controls.json` が無い）・`:2221`（「多くても 1 つ…`backup_unreadable`・`backup_stale`・`backup_chosen_unavailable` の順」）・`:2222`（重さの並び）・`:2400`（一覧の 1 件の領域は `backup`）・`:2557`（「通知の文面を、種類ごとの次の決まった文言と…**最後に取れた時刻だけで組ませる**」）。CH45 の `specs/data-durability/spec.md:597-603`（`backup_off` などを「加えて」返し、領域 `offsite` を足す）・`:660-663`（文面の `<日時>` は切った時刻）・distribution `spec.md:37`（`controls.json` が読めないときも `backup_unreadable`）。archive の後の正典に、閉じた列挙と、それに加える ADDED が並ぶ。特に通知の文面は「最後に取れた時刻だけ」と「切った時刻」が正面から食い違う
- kind: technical
- 提案: 「サーバは、バックアップが続けて取れていないことを判定する」（種類・順・重さ・`backup_unreadable` の定義）、「サーバの異常の一覧を…読める」（領域）、「携帯と PC の収集アプリと PC の見張りが…知らせる」（文面の時刻）を MODIFIED にして CH45 の種類と時刻を入れるか、少なくとも閉じた文を「…など。CH45 の種類は『本人が切っている間は…』」と開く
- 処置: fixed specs/data-durability/spec.md （CH39 の 3 つを MODIFIED に足した: 判定は切っている間の種類と `controls.json` が読めないとき・一覧は領域 `offsite` と切った時刻・通知は切った時刻と、短い種類を通知しないこと。Scenario を 2 本足し tasks 7.1 に置いた）

## R3. Scenario「設定のファイルに書けなければ、何も変わらない」が ST59 の Scenario と同じ名前で、ST59 の印が CH45 の担保に数えられる
- 成果物: openspec/changes/ch45-backup-controls-web/specs/data-durability/spec.md
- 根拠: `specs/data-durability/spec.md:359`。同じ名前が正典 `openspec/specs/data-sensitivity/spec.md:766` にあり、`crates/server/src/st59_tests.rs:696` に `// Scenario: 設定のファイルに書けなければ、何も変わらない` がある。`check_scenarios.py` の担保なしは 114 件で、CH45 の新しい Scenario 115 本（tasks.md:15 の数）より 1 少ない —— この 1 本は CH45 が試験を書かなくても緑になる（Task 5 の `ch45_settings_` の下限 15 本も、ほかの 14 本と 1 本の別の試験で満たせる）
- kind: technical
- 提案: CH45 の Scenario の名前を変える（例: 「バックアップの設定のファイルに書けなければ、予定も暗号化も変わらない」）。tasks.md の Task 5 の名指しも合わせる
- 処置: fixed specs/data-durability/spec.md （名前を「バックアップの設定のファイルに書けなければ、予定も暗号化も変わらない」に替えた）

## R4. Task 1 が、後の Task が作る口と欄と異常の種類で観る Scenario に印を置く
- 成果物: openspec/changes/ch45-backup-controls-web/tasks.md
- 根拠: tasks.md:31 の Task 1.1 の印のうち、
  - `予定を選んでいなければ、毎日 2:00・日曜に完全の予定を使う`・`予定は起こし直しても repair の後も変わらない`・`入切は起こし直しても repair の後も変わらない`・`既定では拠点内も拠点外も入れている` は、WHEN が「画面のバックアップの設定を読む」（`GET /backup/settings`。作るのは Task 5.1、tasks.md:57）
  - `拠点内を切ると、予定の時刻にも取り直しにも組を取らない` は、THEN が「状態の拠点内の入切は『切る』で、切った時刻は…」（`GET /backup-status` の `local.enabled`・`off_since`。足すのは Task 7.1、tasks.md:72・design D17）
  - distribution の `予定と入切のファイルが読めなければ、取らずに状態を読めないと返す` は、THEN が `GET /server-alerts` の種類 `backup_unreadable`（`controls.json` の分を足すのは Task 7.1、tasks.md:72）
  - `予定は…repair の後も`・`入切は…repair の後も` は、インストーラの `repair` が `controls.json` に触れないこと（Task 9.1・10.1）にも依る
  Task 1.1 の検証（`ch45_plan_` の 17 本）は、Task 5・7 の後でなければ Scenario の言うとおりには書けず、下流は前倒しで口を作るか、Scenario と違う観測（ファイルを直に読むなど）で印を置くことになる（ST64 の型）
- kind: technical
- 提案: 上の 6 本の印を Task 5.1（設定を読む口で観るもの）と Task 7.1（状態の欄・異常で観るもの）へ移し、Task 1.1 の下限の本数と、Task 5・7 の下限の本数を直す。Task 1.1 には `controls.json` の読み書きと予定の判定の試験だけを残す
- 処置: fixed 1.1 （6 本の印を Task 5.1（設定を読む口で観る 4 本）と Task 7.1（状態の欄と異常で観る 2 本）へ移し、下限を 1.1 は 12・5.1 は 19・7.1 は 16 に直した。移した先の Task は後の Task の物を前提にしていない）

## R5. パスワードの失敗の数えを共有する口の列挙が、正典の「すべての口で 1 つ」と合わない
- 成果物: openspec/changes/ch45-backup-controls-web/specs/data-durability/spec.md
- 根拠: `specs/data-durability/spec.md:299`（「失敗の数えを、ログインの口・収集アプリの設定の文字列を出す口・画面のパスワードを変える口・収集アプリの値を変える口と共有する」の 4 つ）。正典 `openspec/specs/data-sensitivity/spec.md:983`・`:1135` は、承認の口・発行の口・種類の選び直しの口も含めて「画面のパスワードを照らすすべての口…で 1 つにする」と言う。CH45 の列挙はその 3 つを落とし、正典の列挙（`:983`・`:1135` の括弧の中）には CH45 の口が無い。proposal.md:71 は「data-sensitivity は変えない見込み…spec の段で外れると分かったら足す」
- kind: technical
- 提案: CH45 の文を「画面のパスワードを照らすすべての口（data-sensitivity の承認・発行・選び直しの口を含む）と 1 つの数えにする」に直す。data-sensitivity の括弧の列挙を MODIFIED で開くか（`…などの、画面のパスワードを照らすすべての口`）、開かないなら理由を proposal に書く
- 処置: fixed specs/data-durability/spec.md （失敗の数えを「画面のパスワードを照らすすべての口（衛星の承認・発行・種類の選び直しを含む）で 1 つ」に直した。design D9 も同じ）

## R6. 画面で前に使ったドライブを選び直すと `not_empty` で断るのに、backup-dir は受ける。理由が無く、D7 は仮でない
- 成果物: openspec/changes/ch45-backup-controls-web/design.md
- 根拠: design.md:82（D7「前からある置き場: …中身が空か前の印だけのときだけ使う」）・`specs/data-durability/spec.md:387-388`・Scenario `前からある置き場に組があれば、選ばずに組を残す`（:419-423）。一方 distribution の `backup-dir` は組の残る置き場を受け、印を新しくして前の組を残す（`specs/distribution/spec.md:134-138`「前に使ったフォルダを選び直すと、印は新しくなり、前の組は残る」）。依頼は「`backup-dir` と同じ守りで」（CH45.md）。正典は「今の印を持たない組を消さず、書きも消しもしない」（data-durability:1587）で、組の残る置き場を使っても前の組は守られる。外付けを画面で選んで使い、既定に戻し、また挿して携帯から選び直す、という並びで、本人は手で組を消すまで画面から選べない。D7 にはこの条件の理由が無く、`（仮）` の印も無いので、確認バッチにも台帳にも出ない
- kind: technical
- 提案: backup-dir と同じく、組の残る置き場も受けて新しい印を置く形に揃える（前の組は今の印を持たないので触らない）。揃えない理由があるなら D7 から分けて `D<n>（仮）` にし、理由と反転条件を書く
- 処置: fixed D7 （backup-dir の `check_contents` と同じく、前の印を持つ置き場は前の組が残っていても受け、印の無い中身だけを `not_empty` で断る。Scenario を「前に選んでいた置き場を選び直すと…」「印の無い中身がある置き場は選ばない」に替えた）

## R7. 観測できる振る舞いが design・tasks にだけある（片付けたの口・一覧の表示・読めないときの保持・断る順の後半）
- 成果物: openspec/changes/ch45-backup-controls-web/specs/data-durability/spec.md
- 根拠:
  - 「片付けた」の口 `DELETE /backup/leftovers/repos/{index}` は tasks.md:20・:66 にだけあり、spec（`:453`）は「押すと一覧から外す（パスワードは求めない）」だけで、口の名前・ログインが要るか・401/403/415・知らない番号のときの答えが無い（ほかの新しい口は全部 spec に書いてある）
  - D13（design.md:126）の表示の形「<文字>:（<ファイルシステム>・空き <n> GB / <n> GB・外付け）」と、選べない理由の文言「権限を付けられないファイルシステム」「ネットワークのドライブ」「読めません」は spec に無い（`:496` は「理由とともに」だけ。Scenario `:549` も「権限を付けられないことが出て」）
  - D18（design.md:149）の「`controls.json` が読めないときは保持だけの回も走らせない」は spec に無い（distribution `spec.md:37` は「予定の組を取らず」だけ）
  - D10（design.md:105）の「開発の形 409 → 値の検査 → 書く 500」の位置は spec `:307` に無い（「値の検査の順に見る」で止まる）
  `openspec archive` は specs しか正典へ写さないので、これらは archive の後に落ちる
- kind: technical
- 提案: 片付けたの口を「置き場や送り先を変えた後に…」の Requirement に口の名前と断り方つきで書き、Scenario を 1 本足す（ログインしていなければ断る）。D13 の文言・D18 の保持・D10 の順の後半を、それぞれの Requirement の本文に写す
- 処置: fixed specs/data-durability/spec.md （片付けたの口 `DELETE /backup/leftovers/repos/{番号}` と断り方・Scenario 1 本、D13 の一覧の文言、D10 の順の全部を Requirement に写した。D18 の保持だけの回を走らせないことは distribution の `controls.json` の Requirement に写した）

## R8. 「ブラウザに保存や自動の入力をさせない指定」が何を指すか書かれておらず、Scenario で真偽が決まらない
- 成果物: openspec/changes/ch45-backup-controls-web/specs/data-durability/spec.md
- 根拠: `specs/data-durability/spec.md:499`・Scenario `保存した rest-server のパスワードは、入力に戻らず、保存済みと出る`（:563-566）の THEN「ブラウザに保存や自動の入力をさせない指定を持つ」。指定の中身は design.md:120（D12（仮）: `type="password"`・`autocomplete="off"`・ログインの名前の欄を持たない）にだけある。Q3 の文脈は「ブラウザが入力をどこまで残すかは確かめていない（入力欄は保存しない指定にする）」（deep-questions.json:161）で、指定がブラウザの保存を止めるかは確かめていない（Chromium 系は password の欄の `autocomplete="off"` を保存の提案に効かせないと言われるが、ここでも確かめていない）。Requirement の「させない」は、指定を置くことより強い約束になっている
- kind: technical
- 提案: Scenario の THEN を属性の値で書く（例: 入力の `type` は `password`、`autocomplete` は `off`（または選んだ値）、同じ form に名前の欄が無い）。Requirement は「保存や自動の入力をさせないよう指定する」に弱め、ブラウザが実際に保存を提案しないかは確かめていないことを proposal か確認バッチの問いに置く
- 処置: fixed specs/data-durability/spec.md （Requirement を「させないよう指定する（`type` は `password`・`autocomplete` は `off`・名前の欄を置かない）」にし、Scenario の THEN を属性の値で書いた。ブラウザが実際に提案しないかは確かめていないことを design の Risks に書いた）

## R9. Requirement の本文だけが言い、Scenario が言っていないこと
- 成果物: openspec/changes/ch45-backup-controls-web/specs/data-durability/spec.md
- 根拠:
  - `:452`「保管先の URL を…変える（画面でもインストーラでも）→ 残っている写しの一覧に足す」: インストーラの `offsite-dest` で変えた場合の Scenario が無い（置き場には `インストーラで置き場を変えても、前の置き場が出る` がある）。インストーラは `controls.json` を書かない（distribution `:34`）ので、サーバが起動のときに見つける道が要るが、それも書かれていない（tasks.md:67 は置き場の分だけ書く）
  - `:388`・`:392`: 置き場の断りの理由 `owner`・`network`・`not_ready` と、画面の口にフォルダの場所・ネットワークの場所・無いドライブを送ったときの断り方（どの語で断るか）に Scenario が無い。画面は根の直下しか選ばせないが、口が受ける値の形は spec に無い
  - `:66`「止まった送りの続きも」送らない: Scenario は送っている途中に切る場合（:94-98）だけで、止まった送り（区切りの途中で落ちた後）を切っている間に続けないことは無い
- kind: technical
- 提案: インストーラで URL を変えた後に `GET /backup/settings` の残っている写しに元の保管庫が出る Scenario と、口がドライブの文字以外を受けない Scenario（断る語つき）を足す。理由 `owner` の Scenario を 1 本足す。止まった送りの続きは Scenario を足すか、本文から落とす
- 処置: fixed specs/data-durability/spec.md （インストーラで送り先を変えたときの Scenario・理由 `owner` と `invalid` の Scenario・止まった送りの続きの Scenario を足し、tasks 3.1・6.1・10.1 に置いた）

## R10. 鍵が無いと拠点内の暗号化の入切が押せないので、暗号化を入れたまま鍵を失うと画面から切れない
- 成果物: openspec/changes/ch45-backup-controls-web/specs/data-durability/spec.md
- 根拠: `:500`（「WHILE サーバに暗号化の鍵が無い…拠点内の暗号化の入切を押せない形にして」）。口の側は `:300` で「鍵が無いのに入れる」だけを断り、切るのは断らない。ST31 は暗号化を入れたまま鍵を読めない状態を持つ（`docs/briefs/deps/ST31@d26fbf9/.../specs/data-durability/spec.md` の「拠点内の組の暗号化は設定で入れ切りでき…」の `encrypt_key_missing`。その間の組は選んだ置き場でなく既定の置き場に平文で取る）。その状態で画面は入切を押させず、本人は PC の命令でしか直せない
- kind: technical
- 提案: 押せなくするのを「切っていて鍵が無い（入れられない）とき」に絞り、入れていて鍵が無いときは切れるようにする。Scenario を 1 本足す
- 処置: fixed specs/data-durability/spec.md （押せなくするのを「切っていて鍵が無い」ときだけにし、入れていれば切れる形にした。Scenario を 1 本足し tasks 11.2 に置いた）

## R11. 文: 設定のファイルの「鍵」が暗号化の鍵と読め、「口」「求め」が API のどこを指すか読めない
- 成果物: openspec/changes/ch45-backup-controls-web/specs/distribution/spec.md
- 根拠: distribution `spec.md:5-6`（「同じ設定のファイル…の同じ鍵で読み書き」「自分の書く鍵だけを置き換え」）・`:23`（「**暗号化の鍵** `ASHIATO_BACKUP_ENCRYPT` が入っている」は、設定のファイルに暗号化の鍵が入っていると読める）・data-durability `:302`・Scenario 名 `画面で送り先を変えると、設定のファイルは保管先の鍵だけが変わる`（:347）。ST31 の spec は同じものを「項目」「印」と書く（「rest-server の URLとパスワードの項目」「拠点内の暗号化の印」）。distribution `:5`「画面のバックアップの設定の口」は 3 つのエンドポイントのどれ（全部か）を指すか読めない。`wording.py` は「の口」「求めの」「断り」を 30 件出す
- kind: technical
- 提案: 設定のファイルの「鍵」は「項目」に替える（`:23` は「拠点内の暗号化の印が入っている」）。Scenario の名前を替えるなら tasks の名指しも合わせる。「設定の口」はエンドポイントの名前（`PUT /backup/settings/local`・`PUT /backup/settings/offsite`）で書く
- 処置: fixed specs/distribution/spec.md （設定のファイルの「鍵」を「項目」に、「設定の口」をエンドポイントの名前にした。data-durability も同じ）

## R12. 1 つの Scenario の一部だけを観る試験や、Windows の権限を差し込みで観る Linux の試験にも印を置く
- 成果物: openspec/changes/ch45-backup-controls-web/tasks.md
- 根拠: tasks.md:92（Task 9.1 は `repair の後も、予定と入切は変わらず、案内に画面が出る` に「案内の文の部分」だけで印を置く。Scenario の THEN は 3 つ: ファイルが同じ・案内がある・起きた後の値）。tasks.md:67（Task 6.1 の 14 本に、Task 10 が Windows で観る `NTFS のドライブを選ぶと…`・`画面で作った置き場の権限は、既定の置き場と同じ項目を持つ`・`権限を持たないファイルシステムのドライブは…`・`状態の置き場と同じドライブも選べ、そう示す` が入り、Linux では `ASHIATO_BACKUP_TEST_ACL` の差し込みで観る）。`check_scenarios.py` は印が 1 つあれば緑なので、Windows の通しの印が抜けても、一部しか観ない印で緑になる
- kind: technical
- 提案: Task 9.1 と Task 6.1 の差し込みの試験は、Scenario の印でなく試験の名前だけにし（下限の本数を直す）、Scenario の印は全部を観る Task 10.1 にだけ置く。Task 9.1 で観たい案内の文は別の名前の試験にする
- 処置: fixed 9.1 （Global Constraints に「印は全部を観る試験にだけ」を足し、9.1 の repair の案内と置き場の選び直しは試験の名前だけにして Task 10 に印を寄せた。6.1 の Windows の権限・持ち主・ファイルシステムで観る 6 本も Task 10 に寄せた）

## R13. spec に設定のファイルの内部の項目名（環境変数の名前）が入っている
- 成果物: openspec/changes/ch45-backup-controls-web/specs/data-durability/spec.md
- 根拠: data-durability `:351`（`ASHIATO_OFFSITE_URL`・`ASHIATO_OFFSITE_PASSWORD`）・`:389`（`ASHIATO_BACKUP_CHOSEN_DIR`・`ASHIATO_BACKUP_CHOSEN_ID`）・distribution `:23`（`ASHIATO_BACKUP_ENCRYPT`）。正典と ST31 の spec はこれらを名前で書かず「選んだ置き場と印」「保管先の項目」と書いている（`ASHIATO_BACKUP=off` は正典にある開発用の設定で別）
- kind: technical
- 提案: 「保管先の URL とパスワードの 2 つの項目だけが変わる」「選んだ置き場と印の項目」のように、正典と同じ語で書く。名前は design か tasks に置く

---
- 処置: fixed specs/data-durability/spec.md （`ASHIATO_OFFSITE_URL` などの項目名を、正典と同じ語（保管先の URL・選んだ置き場の項目・拠点内の暗号化の印）に替えた。`ASHIATO_BACKUP=off` は正典の語なので残す）

## 観点 1: deep の決定が正典に写っているか
R1・R2 のほかは写っている。確かめた範囲:
- Q1（本人の選択: タブ・状態は節の先頭に 2 行・置き場と暗号化と送り先はいつも開く・タブごとの「保存」1 つ・切っている間は先頭に「切っています（いつから）」と今すぐを押せない・未設定なら鍵を作る命令）: data-durability:491-510 と Scenario 514-593。当初案（縦に 2 枚・各枚の先頭・たたむ・項目ごとの「変える」）は spec・design・tasks のどこにも残っていない。spec の段への注（要る項目が 1 つでもあれば打ち直し）は :297-298・:504 と Scenario :324-328・:525-538
- Q2: :595-711（帯はすぐ、OS の通知は 7 日を超えてから。数値 7 日は Scenario :616-620 の「7 日ちょうど」と「1 分後」にある）。拠点外だけを切った場合 :622-626、拠点内だけを切った場合の帯と状態の 2 行目 :494・:568-572・:677-681、送るためだけに完全を取らない :68・:100-104
- Q3: :297・:306・:353-357・:499・:563-566（R8 は指定の中身の書き方）
- Q4（毎日以上だけ。50 時間と 2 日は変えない）: :5-13 と Scenario :31-35。数値（24・12・6 時間、0〜23 時の正時）は Requirement と Scenario にある
- Q5: :197-243。Q8（当初案を覆した「新しく完全を取ってから送る」）: :245-290。覆す前の「最新の完全を送る」は今すぐ送るの文に残っていない（D4 の入れ直しの送りは別の場面）
- Q6（P1 が確かさ 5 になったので載せた）: :382-446、premises.md P1、premise-checks/p1-result-2026-12-19.txt。持ち主がサーバになる違いは design D7 と distribution :74・:81
- Q7: :124-195（30 日・12 か月・最新は残す）
- note の既定: 次の回から効く・途中の回は止めない（:11・:67・:305）、`repair` で消えない置き場（distribution :31-63）、残っている写しを出し続ける（:448-487）、鍵は PC の命令だけ（:500-501）、今すぐ送るも昼は絞る（:281-285）
- 要件へ戻すもの: `docs/requirements.md` は凍結（:7 の印）。FR-66（:1048）・FR-67（:1051）・FR-68（:1055）に置き換えの印（→ CH45（2026-12-17）…）があり、★ の追記・本文の書き換えは無い（`git log -- docs/requirements.md` の CH45 の commit は 7f89999ce の 1 つで、印の行だけ）

## 観点 2: Scenario が検証可能か
R3・R8・R9・R12。ほかの Scenario は、状態符号・本文の語・欄の値・時刻の幅（「4:00 から 4:01 の間」など）・実寸と横スクロール量で真偽が決まる形になっている。

## 観点 3: 置き場の誤り
R1・R2・R7・R13。proposal の Capabilities（data-durability・distribution）と `specs/` のディレクトリは一致する。CH45 は change で、INDEX の capability 表は Story の割当なので行は無い（前倒しの理由を書く対象ではない）。

## 観点 4: tasks が検証を持つか
R4・R12。各 `- [ ]` はコマンドと rc の終了条件を持ち、件数は `-- --list` / テストの結果の数で下限を見ている。Task の名指しの本数を数え直すと CH45 の 115 本（data-durability ADDED 98・MODIFIED で足した 8、distribution ADDED 7・MODIFIED で足した 2）がどこかの Task に当たる。人間の確認待ちは 13.1（`物理: device`）に書いてある。Task 10.1 の本物の通しは CI の `install-windows` が見ると書いてある。

## 観点 5: change の依頼と完了の判定
- 完了の判定は `docs/changes/CH45.md` にあり、Scenario の本数（115）・既定の予定で前と同じ・e2e・Windows の CI・人間の確認・archive の条件（ST31 が archive 済み）を持つ。deep の決定と specs に合っている
- 「壊してはいけないもの」: 保持の日数と最新を残す（:137-195）、時計の守り・50 時間（:13・:149-165・:640-644）、空きの見込み（:234-238）、間隔は毎日以上（:31-35）、鍵は画面に出さない（:557-561）、送り先のパスワードを出さない（:353-357）、PC の命令は使える（distribution :3-29・:169-179）、前の置き場・元の保管庫を消さない（:436-440・:477-481）、守りの弱まる操作は打ち直し（:318-334）は Scenario になっている。「暗号化を入れても切っても前に取った組を書き換えない」は ST31 の「拠点内の組の暗号化は設定で入れ切りでき…」の「WHEN 暗号化を入れる、または切る…書き換えず」が経路を問わずに言っている
- 依頼の範囲: 越える足し分・欠けは見つからない。拠点外の曜日を拠点内の完全の曜日に従わせる読み替えは、Q4 の文脈で本人に示されている（review/deep.md 手順 1）

## 観点 6
呼び出し元の指示で見ない（通常の spec の段）。

## 観点 7: 走っている change との前提関係
- st31-offsite-encrypted-copy / 確かめの通った毎週の完全を、暗号化して拠点外の本人の機器へ送る: 前提（今すぐ送る・拠点外の入切・入れ直したときの送りが、ST31 の送り方・区切り・昼の絞り・`not_configured` を当てにしている。CH45 の requires に ST31 があるので R は立てない）
- st31-offsite-encrypted-copy / 本人はインストーラのサブコマンドで、拠点内のバックアップの置き場を別のドライブ・外付けに選べる: 前提（CH45 の MODIFIED は ST31 の差分（d26fbf9）の本文を写して書き換えたもので、ST31 が先に archive されないと正典の基になる文が違う。requires に ST31 があるので R は立てない）

## 観点 8: 文
R11。wording.py の当たりのうち「合言葉」（design.md:119）は ST59 の画面の文言を引いた箇所で指摘しない。

## 観点 9: 人間向けの説明
該当なし（確かめた範囲: `openspec/changes/ch45-backup-controls-web/explain.md` は無い）。
