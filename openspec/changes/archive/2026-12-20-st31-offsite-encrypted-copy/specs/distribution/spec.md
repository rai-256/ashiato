## ADDED Requirements

### Requirement: 本人はインストーラのサブコマンドで暗号化の鍵を作り、紙に書き写したことを確かめてからサーバに渡す

WHEN 本人がインストーラのサブコマンド `ashiato-setup.exe offsite-key new` を開く THE SYSTEM SHALL 管理者の確認（UAC）を 1 回出し、OS の暗号の乱数で 160 ビットの鍵を作り、紙に書き写しやすい 32 文字（数字と大文字の英字。0・1 と紛れる O・I・L・U を使わない）を 4 文字ずつ区切って端末に示す。
WHEN 鍵を示した後 THE SYSTEM SHALL 紙に書くもの（鍵・保管先の rest-server の URL・機器の置き場所・PC なしで機器に入る手立て（私設網のアカウントと rest-server のパスワード、または機器のディスクを直に読む道）・火事の後に PC なしで機器の写しを開く手順の場所 `docs/backup-restore.md`）と、紙を自宅の外に置くことを示し、本人に紙から鍵を打ち直させ、区切りと大文字・小文字の違いを除いて合うまで（3 回まで）確かめる。
IF 3 回とも打ち直した鍵が合わない、または端末が対話できない THEN THE SYSTEM SHALL 鍵をサーバに渡さず、設定を変えずに rc≠0 で止まる。
WHEN 打ち直した鍵が合う THE SYSTEM SHALL 鍵を状態の置き場の引き継ぎのファイル（`settings\offsite-key.handoff`。サーバのサービスのアカウントと管理者だけが読め書ける）に置いてサーバのサービスを起こし直し、サーバが鍵を自分の資格情報ストアに入れて引き継ぎのファイルを消し、状態の置き場の `offsite\key.json` に同じ指紋を書いたことを確かめてから、鍵の指紋（SHA-256 の先頭 8 文字）を示して終える。
WHEN 本人が `ashiato-setup.exe offsite-key enter` を開く THE SYSTEM SHALL 紙の鍵を打ち込ませ、形を確かめて同じ引き継ぎでサーバに渡す（入れ直し・`repair` の後に使う）。
IF 拠点内の暗号化した組が 1 つ以上あり、その指紋を読める（既定の置き場と、設定に選んだ置き場があればその置き場も見える）とき、`offsite-key enter` で打ち込んだ紙の鍵がそのどれとも合わない THEN THE SYSTEM SHALL サーバの控え（`offsite\key.json`）の有無と指紋に依らず鍵を渡さず、控えと引き継ぎを変えずに rc≠0 で止まり、紙を確かめるよう示す。
WHEN 設定に選んだ置き場があり、その置き場が見えない（外付けがつながっていない）ので組の指紋を読めない THE SYSTEM SHALL 既定の置き場の組の指紋に依らず断らずに鍵を渡し、打ち込んだ紙の指紋と「組の鍵と合うかを確かめられなかった」ことを示す。ただし、見えている組のどれかと打ち込んだ紙が合うときは、確かめられなかったことを示さない（その組を開ける紙なので、失うものが無い）。
WHEN 組と合わない紙を断る上の IF に当たらずに受けた紙の鍵が、サーバの控えの指紋と違う THE SYSTEM SHALL 断らずに同じ引き継ぎでサーバに渡し、控えていた指紋と打ち込んだ紙の指紋を並べ、「保管庫の鍵と違う紙なら拠点外の送りが `repo_mismatch` で止まる。正しい紙を `offsite-key enter` で入れ直せば元の保管庫へ戻る」ことを示す。サーバは引き継ぎを取り込むときに控えを打ち込んだ紙の指紋に替え、保管先と保管庫は替えない。
WHILE サーバが保管庫の鍵と違う紙の鍵を持っている THE SYSTEM SHALL 保管庫を作り直さず、控えた保管庫の id と保管先を変えずに、拠点外へ送らない（data-durability の `repo_mismatch`）。正しい紙を `offsite-key enter` で入れ直した後の送りは、同じ保管庫へ届く。
IF サーバに鍵が既にある THEN THE SYSTEM SHALL `offsite-key new` を断り、鍵を替えるには `offsite-key new --replace <新しい保管庫の場所>` を使うよう示す。
WHEN 本人が `offsite-key new --replace <新しい保管庫の場所>` を開く THE SYSTEM SHALL 新しい鍵を同じ手順で確かめて渡し、保管先を新しい保管庫の場所に替え、前の保管庫の場所と「前の保管庫は消さない。12 か月の後に機器で手で消す」ことと、「拠点内の暗号化した組は、30 日の保持で消えるまで前の紙の鍵で解ける。前の紙は 30 日残す」ことを示す。
THE SYSTEM SHALL 鍵を、設定のファイル・ログ・命令の引数・組・拠点外の写しに置かない。鍵を端末に示すのは `offsite-key new` の 1 回だけにする。

導出元: 扉 24（★ 2026-11-30。Windows の資格情報ストアに置き、紙が本体。鍵は機械が作る）・FR-68。deep.md Q6（本人の選択（推奨と同じ）: 機械が作り、紙に書き写して確かめる）。defaults.md C7・C12。premises P6（仮想のサービスのアカウントは自分の資格情報ストアに書け、別の起動で読める）・P8（鍵の包みを替えても中身の鍵は替わらないので、鍵を替えるのは新しい保管庫にする）。deep.md Q20（本人の選択（推奨と同じ）: 控えと違う紙も受けて控えを替え、組の指紋を読めるときは合う紙だけ、読めないときは指紋を示して受ける）。design D4・D16・D17・D25・D28。
インストーラ（本人の管理者の権限）はサービスの資格情報ストアに直に書けないので、引き継ぎのファイルを通してサーバ自身が入れる（P6）。

#### Scenario: 鍵は 32 文字で、紛れる文字を持たない

- **WHEN** 鍵を作る関数で 1,000 個の鍵を作る
- **THEN** どれも 32 文字で、数字と `O`・`I`・`L`・`U` を除く大文字の英字だけでできていて、同じものは無い

#### Scenario: 打ち直した鍵が合えば、サーバが鍵を持ち、引き継ぎのファイルは残らない

- **WHEN** 管理者の確認を通して `ashiato-setup.exe offsite-key new` を走らせ、示された鍵を小文字と区切りを変えて打ち直す
- **THEN** rc=0 で鍵の指紋が示され、`settings\offsite-key.handoff` は無く、`offsite\key.json` の指紋は示された指紋と同じである

#### Scenario: 打ち直しが 3 回合わなければ、鍵を渡さない

- **WHEN** `offsite-key new` で示された鍵と違う文字を 3 回打つ
- **THEN** rc≠0 で止まり、`settings\offsite-key.handoff` は無く、サーバは鍵を持たない

#### Scenario: 対話できない端末では鍵を作らない

- **WHEN** 標準入力を端末でないもの（ファイル）にして `offsite-key new` を走らせる
- **THEN** rc≠0 で止まり、鍵は示されず、サーバは鍵を持たない

#### Scenario: 鍵を示す前後に、紙に書くものと置き場所が示される

- **WHEN** `offsite-key new` の出力を読む
- **THEN** 鍵・保管先の rest-server の URL・機器の置き場所と機器に入る手立てを書く欄・`docs/backup-restore.md` の場所と、紙を自宅の外に置くことが出ている

#### Scenario: 鍵が既にあれば、new は断る

- **GIVEN** サーバが鍵を持っている
- **WHEN** `ashiato-setup.exe offsite-key new` を走らせる
- **THEN** rc≠0 で `offsite-key new --replace` の案内が示され、`offsite\key.json` の指紋は前と同じである

#### Scenario: 紙の鍵を打ち込むと、サーバが同じ鍵を持つ

- **GIVEN** サーバが鍵を持っていない（入れ直した後）
- **WHEN** `ashiato-setup.exe offsite-key enter` で紙の鍵を打ち込む
- **THEN** rc=0 で示された鍵の指紋は、`offsite-key new` のときに示された指紋と同じである

#### Scenario: サーバの控えと違う紙でも受け、2 つの指紋と戻し方を示す

- **GIVEN** サーバの控え（`offsite\key.json`）の指紋が鍵 A で、拠点内の暗号化した組は無い
- **WHEN** `ashiato-setup.exe offsite-key enter` で鍵 B の紙を打ち込む
- **THEN** rc=0 で鍵が渡され、出力に鍵 A の指紋と鍵 B の指紋、`repo_mismatch` で止まること、`offsite-key enter` で入れ直せば元の保管庫へ戻ることがある

#### Scenario: サーバは控えと違う紙の引き継ぎを取り込むと、控えをその紙の指紋に替え、保管先を変えない

- **GIVEN** サーバの控えの指紋が鍵 A で、設定に保管先がある
- **WHEN** 鍵 B の引き継ぎのファイルを置いてサーバの鍵の読み込みを通す
- **THEN** `offsite\key.json` の指紋は鍵 B の指紋で、`settings\offsite-key.handoff` は無く、設定の保管先は前と同じである

#### Scenario: 組の指紋を読めるときは、控えと違ってもどれかの組と合う紙を受ける

- **GIVEN** サーバの控えの指紋が鍵 A で、拠点内の暗号化した組に鍵 A の組と鍵 B の組がある
- **WHEN** `offsite-key enter` で鍵 B の紙を打ち込む
- **THEN** rc=0 で鍵が渡される

#### Scenario: 組の指紋を読めて、どの組とも合わない紙は、控えがあっても無くても断る

- **GIVEN** 拠点内の暗号化した組が鍵 A の組だけで、サーバの控えは鍵 A か、控えが無い
- **WHEN** `offsite-key enter` で鍵 C の紙を打ち込む
- **THEN** rc≠0 で紙を確かめる案内が示され、`settings\offsite-key.handoff` は無く、`offsite\key.json` は前と同じである

#### Scenario: 選んだ置き場が見えないときは、既定の置き場に合わない組があっても指紋を示して受ける

- **GIVEN** 設定に選んだ置き場があり、その置き場のフォルダが無く、既定の置き場には鍵 A の暗号化した組があり、サーバの控えは無い
- **WHEN** `offsite-key enter` で鍵 C の紙を打ち込む
- **THEN** rc=0 で鍵が渡され、鍵 C の指紋と、組の鍵と合うかを確かめられなかったことが出力にある

#### Scenario: 取り違えた紙の間は送らず、保管庫の id と保管先を変えない

- **GIVEN** サーバが鍵 A で保管庫へ写しを送っている
- **WHEN** 鍵 B を引き継ぎで渡して次の完全の組を送らせる
- **THEN** 保管庫のスナップショットの数は増えず、最後の失敗の種類は `repo_mismatch` で、`offsite\state.json` に控えた保管庫の id と設定の保管先は前と同じである

#### Scenario: 取り違えた紙の後に正しい紙を入れ直すと、元の保管庫へ送りが戻る

- **GIVEN** 上の Scenario のとおり鍵 B の間に送りが `repo_mismatch` になった
- **WHEN** 鍵 A を引き継ぎで渡し直して次の完全の組を送らせる
- **THEN** `offsite\key.json` の指紋は鍵 A に戻り、同じ保管庫（控えた id が前と同じ）のスナップショットが 1 つ増え、拠点外の状態は `ok` になる

#### Scenario: 鍵を替えると保管先も新しい保管庫になり、前の保管庫の場所が示される

- **GIVEN** サーバが鍵を持ち、保管先に保管庫がある
- **WHEN** `ashiato-setup.exe offsite-key new --replace rest:http://keep-node:8000/ashiato2/` を走らせて新しい鍵を打ち直す
- **THEN** 設定の保管先は新しい場所で、前の保管庫の場所と、前の保管庫は消さないことと、前の紙を 30 日残すことが出力にあり、前の保管庫は rest-server に残っている

#### Scenario: 鍵は設定のファイルとログと命令の引数に出ない

- **WHEN** `offsite-key new` を走らせた後に、`settings\server.json`・ログのファイル・インストーラが組んだ命令の記録を、鍵の値で探す
- **THEN** 見つからない

### Requirement: 本人はインストーラのサブコマンドで、拠点外の保管先を設定し、外せる

WHEN 本人が `ashiato-setup.exe offsite-dest <rest-server の URL>` を開く THE SYSTEM SHALL 管理者の確認を 1 回出し、rest-server の URLの形（`rest:http://<名前>:<番号>/<利用者>/` か `rest:https://…`）を確かめ、rest-server の利用者のパスワードを打ち込ませ、場所とパスワードを設定（`settings\server.json`）に書いて、サーバのサービスを起こし直す。設定のほかの値は変えない。
IF rest-server の URLの形が違う THEN THE SYSTEM SHALL 設定を変えずに、理由を示して rc≠0 で止まる。
WHEN 本人が `offsite-dest` で、サーバの状態（`offsite\state.json`）に控えた保管庫の URL と違う URL を設定する THE SYSTEM SHALL 設定を書いた後に、控えた URL（元の保管庫の場所）と、「元の保管庫へは送らず、12 か月より古い写しも外さない。要らなければ機器で手で消す」ことを示す。控えた保管庫が無い・控えた URL と同じ URL を設定し直すときは、この案内を示さない。
WHEN 本人が `ashiato-setup.exe offsite-dest off` を開く THE SYSTEM SHALL 設定から保管先を外してサーバを起こし直し、保管庫の場所と「保管庫は消さない。要らなければ機器で手で消す」ことを示す。
THE SYSTEM SHALL 保管先を設定する口・外す口で、rest-server へ繋がず、保管庫を作りも消しもしない（保管庫を作るのはサーバの最初の送り）。
WHEN 保管先を設定し終える THE SYSTEM SHALL 紙に書く rest-server の URLと、rest-server を本人の機器で起こす手順の場所（`docs/install.md`）を示す。

導出元: FR-68（★ 2026-11-30）・FR-70（★ 2026-12-10。保管先の URL を替えるときは元の保管庫の場所と手で消す案内を示し、本人が手で消すまで元の保管庫の 12 か月より古い写しが残ることを受け入れる）・PERM-7。deep.md Q2（本人の選択: 自分の別の場所の機器）・Q8・Q16（本人の選択: URL を替えるとき、元の保管庫の場所と手で消す案内を示す）。defaults.md C2・C12・C14。premises P12。design D1・D15・D17・D24。
rest-server（rest-server）は本人が機器で起こす。パスワードと `--private-repos` の付け方は `docs/install.md` に書く（D1）。

#### Scenario: 保管先を設定すると、設定に場所とパスワードが入り、サーバが起き直す

- **WHEN** 管理者の確認を通して `ashiato-setup.exe offsite-dest rest:http://keep-node:8000/ashiato/` を走らせ、パスワードを打ち込む
- **THEN** `settings\server.json` に rest-server の URLとパスワードの項目があり、ほかの項目は走らせる前と同じで、サービス `ashiato-server` は起き直して `/healthz` に 200 で答える

#### Scenario: 形の違う場所は設定しない

- **WHEN** `offsite-dest s3:https://example.com/bucket`・`offsite-dest /mnt/keep`・`offsite-dest rest:ftp://keep-node/ashiato/` をそれぞれ走らせる
- **THEN** どれも rc≠0 で理由が示され、`settings\server.json` は走らせる前と同じである

#### Scenario: 保管先を外しても、保管庫は残る

- **GIVEN** 保管先を設定して、保管庫に写しがある
- **WHEN** `ashiato-setup.exe offsite-dest off` を走らせる
- **THEN** `settings\server.json` に保管先の項目は無く、出力に保管庫の場所と手で消す案内があり、rest-server の保管庫のスナップショットの数は前と同じである

#### Scenario: 保管先の URL を替えると、元の保管庫の場所と手で消す案内が示される

- **GIVEN** サーバの状態に、`rest:http://keep-node:8000/ashiato/` と組で控えた保管庫の id がある
- **WHEN** `ashiato-setup.exe offsite-dest rest:http://keep-node2:8000/ashiato/` を走らせ、パスワードを打ち込む
- **THEN** rc=0 で `settings\server.json` の保管先は新しい URL になり、出力に `rest:http://keep-node:8000/ashiato/` と、元の保管庫へは送らず手で消す案内がある

#### Scenario: 控えた URL と同じ場所を設定し直すと、元の保管庫の案内は出ない

- **GIVEN** サーバの状態に、`rest:http://keep-node:8000/ashiato/` と組で控えた保管庫の id がある
- **WHEN** `ashiato-setup.exe offsite-dest rest:http://keep-node:8000/ashiato/` を走らせ、パスワードを打ち込む
- **THEN** rc=0 で、出力に元の保管庫へは送らない旨と手で消す案内が無い

#### Scenario: 保管先を外した後に別の URL を設定しても、元の保管庫の場所と手で消す案内が示される

- **GIVEN** `offsite-dest off` の後で `settings\server.json` に保管先の項目が無く、サーバの状態に `rest:http://keep-node:8000/ashiato/` と組で控えた保管庫の id がある
- **WHEN** `ashiato-setup.exe offsite-dest rest:http://keep-node2:8000/ashiato/` を走らせ、パスワードを打ち込む
- **THEN** rc=0 で、出力に `rest:http://keep-node:8000/ashiato/` と、元の保管庫へは送らず手で消す案内がある

#### Scenario: 控えた保管庫が無ければ、保管先を設定しても元の保管庫の案内は出ない

- **GIVEN** `settings\server.json` に `rest:http://keep-node:8000/ashiato/` の保管先があり、サーバの状態に控えた保管庫の id が無い
- **WHEN** `ashiato-setup.exe offsite-dest rest:http://keep-node2:8000/ashiato/` を走らせ、パスワードを打ち込む
- **THEN** rc=0 で、出力に元の保管庫へは送らない旨と手で消す案内が無い

#### Scenario: 保管先を設定する口は rest-server へ繋がない

- **WHEN** rest-server が止まっている状態で `offsite-dest rest:http://keep-node:8000/ashiato/` を走らせる
- **THEN** rc=0 で設定が書かれ、インストーラの命令の記録に rest-server への接続も restic の起こし方も無い

#### Scenario: 保管先を設定すると、紙に書く場所と rest-server の手順の場所が示される

- **WHEN** `offsite-dest rest:http://keep-node:8000/ashiato/` の出力を読む
- **THEN** rest-server の URLと `docs/install.md` の場所が出ている

### Requirement: 本人はインストーラのサブコマンドで、控えた拠点外の保管庫を外し、新しい保管庫へ送らせられる

WHEN 本人が `ashiato-setup.exe offsite-repo new` を開く THE SYSTEM SHALL 管理者の確認を 1 回出し、引き継ぎのファイル（`settings\offsite-repo-new.request`。サーバのサービスのアカウントと管理者だけが読め書ける）を置いてサーバのサービスを起こし直し、サーバが控えた保管庫の id を外して引き継ぎのファイルを消したことを確かめてから、外す前に控えていた保管庫の場所と、「元の保管庫が後で見えるようになったら（ディスクが一時に外れていただけだったなど）、送りは `repo_mismatch` で止まる。そのときはもう一度 `offsite-repo new` を走らせると、元の保管庫へ送る。元の保管庫が要らなければ、機器で手で消す。走らせ直したときは、元の保管庫が見えなかった間に新しく作った保管庫（ディスクが外れていたなら、マウント先の下のディレクトリ）が送られないまま残る。その保管庫はディスクが戻ると隠れるので、要らなければディスクを外したときに機器で手で消す」ことを示して終える。
WHEN サーバが起動のときに `settings\offsite-repo-new.request` を見つける THE SYSTEM SHALL 控えた保管庫の id を外し、外した id と保管先の URL をログに 1 行残し、引き継ぎのファイルを消す（次の送りは初めて繋ぐ回と同じに扱う）。
THE SYSTEM SHALL `offsite-repo new` で rest-server へ繋がず、保管庫を作りも消しもしない（保管庫を作るのはサーバの次の送り）。
IF サーバに控えた保管庫の id が無い THEN THE SYSTEM SHALL `offsite-repo new` で設定も状態も変えず、「控えた保管庫は無い」と示して rc=0 で終える。

導出元: FR-68（★ 2026-11-30）・FR-70（★ 2026-11-30・★ 2026-12-10）。deep.md Q12（本人の選択: 止めて、本人の確かめを待つ。機器を入れ替えた・初期化した後は、本人がインストーラで作り直すと選ぶまで送らない）・Q16（元の保管庫の場所と手で消す案内を示す）。defaults.md C14。premises P15。design D3・D24。
サーバは、保管庫が一時に見えないのか本当に無いのかを見分けられないので、控えた id があるのに保管庫が無いときは送りを止め（`repo_missing`）、本人がこのサブコマンドで確かめを返すまで待つ。

#### Scenario: 控えた保管庫を外すと、サーバの控えが無くなり、前の保管庫の場所が示される

- **GIVEN** サーバに控えた保管庫の id があり、状態の拠点外の最後の失敗が `repo_missing` である
- **WHEN** `ashiato-setup.exe offsite-repo new` を走らせる
- **THEN** rc=0 で、サーバの状態に控えた id は無く、`settings\offsite-repo-new.request` は残っておらず、出力に前の保管庫の場所と、前の保管庫が見えるようになったら `repo_mismatch` で止まり `offsite-repo new` を走らせ直すと元の保管庫へ送ること、走らせ直したときは見えなかった間に新しく作った保管庫が残り、要らなければディスクを外したときに手で消すこと、元の保管庫も要らなければ手で消すことがあり、rest-server には何も作られていない

#### Scenario: 控えた保管庫が無ければ、何も変えない

- **GIVEN** サーバに控えた保管庫の id が無い
- **WHEN** `ashiato-setup.exe offsite-repo new` を走らせる
- **THEN** rc=0 で「控えた保管庫は無い」と出て、`settings\server.json` とサーバの状態は走らせる前と同じである

### Requirement: 本人はインストーラのサブコマンドで、拠点内の組の暗号化を入れ切りできる

WHEN 本人が `ashiato-setup.exe backup-encrypt on` を開く THE SYSTEM SHALL 管理者の確認を 1 回出し、サーバが暗号化の鍵を持っていること（`offsite\key.json`）を確かめ、設定に拠点内の暗号化を入れる印を書いてサーバを起こし直し、「次に取る組から暗号化する。前に取った組は暗号化されないまま 30 日の保持で消えるまで残る」ことと、暗号化していない組がある置き場の場所を示す。
IF サーバが暗号化の鍵を持っていない THEN THE SYSTEM SHALL 設定を変えずに、`offsite-key new` で鍵を作るよう示して rc≠0 で止まる。
WHEN 本人が `ashiato-setup.exe backup-encrypt off` を開く THE SYSTEM SHALL 設定から印を外してサーバを起こし直し、「次に取る組から暗号化しない。暗号化した組は 30 日残り、戻すには鍵が要る」ことを示す。
THE SYSTEM SHALL 走らせ直し・更新・`repair` で、拠点内の暗号化の印を勝手に入れない。

導出元: FR-69（★ 2026-11-30）。deep.md Q1（本人の選択）・Q6。design D5・D6。

#### Scenario: 鍵があれば、拠点内の暗号化を入れられる

- **GIVEN** サーバが暗号化の鍵を持っている
- **WHEN** `ashiato-setup.exe backup-encrypt on` を走らせる
- **THEN** rc=0 で `settings\server.json` に拠点内の暗号化の印があり、出力に「次に取る組から暗号化する」ことと、暗号化していない組が残る置き場の場所がある

#### Scenario: 鍵が無ければ、拠点内の暗号化を入れない

- **GIVEN** サーバが暗号化の鍵を持っていない
- **WHEN** `ashiato-setup.exe backup-encrypt on` を走らせる
- **THEN** rc≠0 で `offsite-key new` の案内が示され、`settings\server.json` は走らせる前と同じである

#### Scenario: 拠点内の暗号化を切れる

- **GIVEN** 拠点内の暗号化を入れている
- **WHEN** `ashiato-setup.exe backup-encrypt off` を走らせる
- **THEN** `settings\server.json` に拠点内の暗号化の印は無く、出力に暗号化した組を戻すには鍵が要ることがある

#### Scenario: 走らせ直しでは、拠点内の暗号化の印は変わらない

- **GIVEN** 拠点内の暗号化を切っている
- **WHEN** インストーラを走らせ直す
- **THEN** `settings\server.json` に拠点内の暗号化の印は無い

### Requirement: 本人は紙の鍵で、暗号化した拠点内の組を解ける

WHEN 本人が `ashiato-setup.exe backup-decrypt <組のフォルダ> <出力のフォルダ>` を開く THE SYSTEM SHALL 紙の鍵を打ち込ませ、組の印の鍵の指紋と合うことを確かめてから、組のファイルを解いて出力のフォルダに ST30 の組と同じ形で書く。
IF 鍵の指紋が組の印と合わない、または組が暗号化されていない THEN THE SYSTEM SHALL 出力のフォルダに何も書かずに、理由を示して rc≠0 で止まる。
THE SYSTEM SHALL 組のフォルダを書き換えない。

導出元: FR-69。扉 24（紙が本体）。design D5。手で戻す手順の全体と本人が使う戻す命令は ST32（FR-71）。

#### Scenario: 紙の鍵で解いた組は、暗号化しない組と同じ形になる

- **GIVEN** 拠点内の暗号化を入れて取った完全の組がある
- **WHEN** `backup-decrypt` に正しい鍵を打ち込んで解く
- **THEN** 出力のフォルダの DB の写しは `pg_verifybackup` が通り、原本と書庫の写しのファイルの SHA-256 は組の目録と合う

#### Scenario: 違う鍵では解かない

- **WHEN** `backup-decrypt` に違う鍵を打ち込む
- **THEN** rc≠0 で鍵が合わないことが示され、出力のフォルダは空である

### Requirement: サーバの Windows の配布物は、版と指紋を固定した restic を持つ

THE SYSTEM SHALL サーバの Windows の配布物に、版と指紋（SHA-256）を固定した restic の実行ファイル（0.18.1）と、その許諾の文を入れる。
IF 取ってきた restic の指紋が固定した指紋と違う THEN THE SYSTEM SHALL 配布物を組まない。
THE SYSTEM SHALL 依存の脆弱性の検査で、固定した restic の版を見る。

導出元: FR-68。deep.md Q3（本人の選択（推奨と同じ）: restic を同梱する）。design D14。
restic の許諾は BSD 2 条項。PostgreSQL の固定（`tools/release/pgsql.lock`）とは別のファイルに置く（`ch26-nightly-vulns-cleanup` と重ねない）。

#### Scenario: 配布物に restic と許諾の文がある

- **WHEN** 組んだサーバの Windows の zip の中身を読む
- **THEN** restic の実行ファイルがあり、その SHA-256 は固定した指紋と同じで、restic の許諾の文が許諾の一覧に載っている

#### Scenario: restic の指紋が違えば組まない

- **WHEN** 固定した指紋を差し替えた lock で restic を取る
- **THEN** rc≠0 で「指紋が違う」と示され、配布物は組まれない

#### Scenario: 脆弱性の検査が restic の版を見る

- **WHEN** 既知の脆弱性を持つ版として偽の答えを返す差し込みで、依存の脆弱性の検査を走らせる
- **THEN** 検査は restic の名前と版を挙げて落ちる

### Requirement: 消す・走らせ直す・更新・repair は、拠点外の写しと鍵を消さない

WHEN 利用者がサーバを消す THE SYSTEM SHALL 拠点外の保管庫に触れず、保管先を設定していればその場所と「機器の場所を取り続ける。要らなければ機器で手で消す」ことを示す。
THE SYSTEM SHALL サーバを消しても、サーバの資格情報ストアの鍵を消さない（記録を残して入れ直したときに、同じ鍵で続けて送る）。
THE SYSTEM SHALL 走らせ直しと更新で、保管先の設定・ rest-server のパスワード・拠点内の暗号化の印・サーバの鍵を変えない。
WHEN `repair` が設定を作り直す THE SYSTEM SHALL 保管先の設定と拠点内の暗号化の印を持たない設定を作り、「拠点外へ送っていた場合は `offsite-dest` で設定し直し、鍵が無いと出れば `offsite-key enter` で紙の鍵を入れてください。拠点内の暗号化を入れていた場合は `backup-encrypt on` で入れ直してください」と示す。

導出元: FR-108・FR-109・FR-68。defaults.md C14。design D16。

#### Scenario: 消すときに保管庫の場所が示され、保管庫は残る

- **GIVEN** 保管先を設定して、保管庫に写しがある
- **WHEN** インストーラの `uninstall` の口でサーバを消す
- **THEN** 出力に保管庫の場所と手で消す案内があり、rest-server の保管庫のスナップショットの数は前と同じである

#### Scenario: 消して入れ直すと、同じ鍵で続けて送る

- **GIVEN** 保管先と鍵を設定して 1 回送った後に、記録を残してサーバを消した
- **WHEN** もう一度インストールし、次の完全の組が取れる
- **THEN** `offsite\key.json` の指紋は消す前と同じで、新しい写しは同じ保管庫に届く

#### Scenario: 更新しても、拠点外の設定は変わらない

- **GIVEN** 保管先と拠点内の暗号化を設定している
- **WHEN** 更新の手順で新しい版を入れる
- **THEN** `settings\server.json` の保管先・ rest-server のパスワード・拠点内の暗号化の印は更新の前と同じで、`offsite\key.json` の指紋も同じである

#### Scenario: repair で設定を作り直すと、保管先の設定し直しを示す

- **GIVEN** 保管先を設定していたが、設定のファイルを退けて止まっている
- **WHEN** `ashiato-setup.exe repair` を走らせる
- **THEN** 作り直した `settings\server.json` に保管先の項目と拠点内の暗号化の印は無く、出力に `offsite-dest`・`offsite-key enter`・`backup-encrypt on` の案内がある

## MODIFIED Requirements

### Requirement: 本人はインストーラのサブコマンドで、拠点内のバックアップの置き場を別のドライブ・外付けに選べる

WHEN 本人がインストーラのサブコマンド `ashiato-setup.exe backup-dir <フォルダ>` を開く THE SYSTEM SHALL 管理者の確認（UAC）を 1 回出し、そのフォルダの下に自分の系統の組の置き場（`ashiato-backups\sets`、開発版は `ashiato-backups\sets-dev`）を、無ければ作り、既定の置き場（`backups\sets`）と同じ権限を付け、新しい印（`place.json`。選ぶたびに新しく作る）を置き、置き場と印を設定（`settings\server.json`）に書いて、サーバのサービスを起こし直す。
WHEN 本人が `ashiato-setup.exe backup-dir default` を開く THE SYSTEM SHALL 設定から選んだ置き場を外し、既定の置き場（状態の置き場の `backups\sets`）に戻して、サーバのサービスを起こし直す。
IF 選ぼうとしたフォルダが、ドライブの文字で始まる絶対の場所でない・ネットワークの場所（`\\` で始まる・ネットワークのドライブ）・状態の置き場かプログラムの置き場の中にある THEN THE SYSTEM SHALL 何も作らず設定も変えずに、理由を示して rc≠0 で止まる。
IF 組の置き場に権限を付けて読み返し、既定の置き場（`backups\sets`）と同じ権限になっていない（権限を持たないファイルシステムなど） THEN THE SYSTEM SHALL この回に作ったフォルダと印だけを消し（前からあったフォルダと組は消さない）、設定を変えずに、「この置き場には権限を付けられない」と示して rc≠0 で止まる。
WHEN 置き場を選び終える THE SYSTEM SHALL 新しい置き場の場所と、前に選んでいた置き場があればその場所と「前の置き場の組は消さず、サーバはもう触らない」ことを示す。選んだフォルダが状態の置き場と同じドライブにあれば、「同じドライブです。ドライブの故障は守りません」と示す。
THE SYSTEM SHALL 置き場を選ぶ口で、組を写さず・動かさず・消さない。
THE SYSTEM SHALL 走らせ直しと更新で、選んだ置き場の設定を変えない。
WHEN `repair` が設定を作り直す THE SYSTEM SHALL 選んだ置き場の設定を持たない設定を作り、「バックアップの置き場を選んでいた場合は、`backup-dir` で選び直してください」と示す（`repair` は設定のファイルが無いときに走るので、前に選んでいた置き場を知らない）。

導出元: FR-109（★ 2026-11-28）・FR-66・FR-67。deep.md Q8（本人の選択: 別のドライブ・外付けを選べるようにする）。design D19・D34（仮）・D36（仮）・D37（仮）。
選ぶサブコマンドをインストーラに置くのは、設定（`settings\server.json`）はサービスだけが書け、選んだ置き場に権限を付けるのは管理者だけができるため（D34（仮））。
権限を付けられるかは、ファイルシステムの名前でなく、付けて読み返して決める（premises P15。FAT32 / exFAT が権限を持たないことは確かめていない）。
外付けを別の PC に挿すと、その PC の管理者は所有権を取って読める（状態の置き場と同じ形で、ほかの管理者からは守れない）。
★ ST31: 拠点内の組の暗号化を入れていれば（`backup-encrypt on`）、所有権を取って読めても、組の中身は暗号化の鍵が無ければ解けない。既定は切る（ST31 の deep.md Q1・design D6）。

#### Scenario: 別のドライブのフォルダを選ぶと、組の置き場と印ができ、サーバが起き直す

- **WHEN** 管理者の確認を通して `ashiato-setup.exe backup-dir E:\keep` を走らせる
- **THEN** `E:\keep\ashiato-backups\sets` と、その下の印 `place.json` があり、`settings\server.json` に選んだ置き場と同じ印があり、サービス `ashiato-server` は起き直して `/healthz` に 200 で答える

#### Scenario: 選んだ置き場の権限は既定の置き場と同じになる

- **WHEN** `ashiato-setup.exe backup-dir E:\keep` の後に、`E:\keep\ashiato-backups\sets` の権限を読む
- **THEN** 親から受け継がず、書きを持つのはサーバのサービスのアカウントだけで、インストールした本人は読めて書けず、`Users`・`Authenticated Users`・`Everyone` の項目が無い

#### Scenario: 権限を付けられない置き場は選ばせない

- **WHEN** 権限を読み返すと既定の置き場（`backups\sets`）と違う置き場（試験の組み立ての差し込みで読み返しを食い違わせる）で `backup-dir` を走らせる
- **THEN** rc≠0 で「この置き場には権限を付けられない」が示され、そのフォルダの下に `ashiato-backups` は無く、`settings\server.json` は走らせる前と同じである

#### Scenario: ネットワークの場所と、状態の置き場の中は選ばせない

- **WHEN** `backup-dir \\nas\keep`・`backup-dir keep`・`backup-dir C:\ProgramData\ashiato\keep`・`backup-dir "C:\Program Files\ashiato\keep"`・ネットワークのドライブ（試験の組み立ての差し込みでドライブの種類をネットワークと見せる）の `backup-dir Z:\keep` をそれぞれ走らせる
- **THEN** どれも rc≠0 で理由が示され、何も作られず、`settings\server.json` は走らせる前と同じである

#### Scenario: 選び直すと前の置き場の場所を示し、前の組は残る

- **GIVEN** `E:\keep` を選んで組が 1 つ取れている
- **WHEN** `ashiato-setup.exe backup-dir F:\keep` を走らせる
- **THEN** 出力に `F:\keep\ashiato-backups\sets` と `E:\keep\ashiato-backups\sets` の場所と、前の置き場の組は消さないことがあり、`E:\keep\ashiato-backups\sets` の組は残っている

#### Scenario: 既定の置き場に戻せる

- **GIVEN** `E:\keep` を選んでいる
- **WHEN** `ashiato-setup.exe backup-dir default` を走らせる
- **THEN** `settings\server.json` に選んだ置き場の鍵が無く、出力に既定の置き場の場所と `E:\keep\ashiato-backups\sets` の場所がある

#### Scenario: 状態の置き場と同じドライブのフォルダを選ぶと、故障を守らないことを示す

- **WHEN** 状態の置き場と同じドライブの `C:\keep` で `backup-dir` を走らせる
- **THEN** 置き場は選ばれ、出力に「同じドライブです。ドライブの故障は守りません」がある

#### Scenario: 既定の置き場から選ぶと、既定の置き場の組は残り、選んだ置き場は空で始まる

- **GIVEN** 既定の置き場に組が 2 つある
- **WHEN** `ashiato-setup.exe backup-dir E:\keep` を走らせる
- **THEN** 既定の置き場の 2 つの組は中身ごと残り、`E:\keep\ashiato-backups\sets` には印 `place.json` のほかに何も無い

#### Scenario: backup-dir の管理者に上がる起こし直しは 1 回だけ

- **WHEN** 管理者に上がっていない状態の `backup-dir E:\keep` が組む命令を読む
- **THEN** 自分を管理者として起こし直す命令はちょうど 1 つで、上がった後の段は起こし直しの命令を組まない

#### Scenario: 前に使ったフォルダを選び直すと、印は新しくなり、前の組は残る

- **GIVEN** `E:\keep` を選んで組が 1 つ取れた後に、`F:\keep` に替えた
- **WHEN** もう一度 `ashiato-setup.exe backup-dir E:\keep` を走らせる
- **THEN** `E:\keep\ashiato-backups\sets\place.json` の印は前と違い、前の組は残っている

#### Scenario: 前からある置き場で権限の読み返しが食い違っても、前の組は消さない

- **GIVEN** `E:\keep\ashiato-backups\sets` に前の組がある
- **WHEN** 権限の読み返しを食い違わせる差し込みで `backup-dir E:\keep` を走らせる
- **THEN** rc≠0 で止まり、前の組は残り、`settings\server.json` は走らせる前と同じである

#### Scenario: 更新しても、選んだ置き場の設定は変わらない

- **GIVEN** `E:\keep` を選んでいる
- **WHEN** 更新の手順で新しい版を入れる
- **THEN** `settings\server.json` の選んだ置き場と印は更新の前と同じである

#### Scenario: repair で設定を作り直すと、置き場の選び直しを示す

- **GIVEN** `E:\keep` を選んでいたが、設定のファイルを退けて止まっている
- **WHEN** `ashiato-setup.exe repair` を走らせる
- **THEN** 作り直した `settings\server.json` に選んだ置き場の鍵は無く、出力に `backup-dir` で選び直す案内がある

#### Scenario: 置き場を選んだ後に、書きの権限が残らない

- **WHEN** `backup-dir` を終えた後に、状態の置き場の権限を読む
- **THEN** 2 つのサービスのアカウントのほかに書きを持つ項目が無い

#### Scenario: 走らせ直しても、選んだ置き場の設定は変わらない

- **GIVEN** `E:\keep` を選んでいる
- **WHEN** インストーラを走らせ直す
- **THEN** `settings\server.json` の選んだ置き場と印は走らせる前と同じである
