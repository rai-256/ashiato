# リリース手順

本物の作業は ST53 が main に入った後に本人が行う。ST53 の確認バッチでは下書きだけを確認し、本物の印や正式な鍵は扱わない。

## 0. 番号（ST61）

番号は main の番号付け（`.github/workflows/number.yml`）が付ける。人間が `Cargo.toml` を上げたり印を打ったりしない。

### 番号の付き方（D4・D5）

- 付く commit: main への push の CI が成功し、前の番号の commit の子孫（first-parent の上）で、前の番号から `tools/release/changes.sh code` が真（`docs/`・`openspec/`・`*.md` 以外に触れた）で、まだ番号が無いもの。判定は `tools/release/version.sh number <commit>`
- 番号が既にある commit は、走らせ直してもその番号を返し、下書きに欠けた配布物だけを足す
- 右の数字は 1 つずつ進む。前の番号の commit から間に確認バッチの merge（題が `Merge pull request #<数字> from <owner>/verify/` で始まる first-parent の merge。D15）があれば、真ん中を上げて右を 0 にする
- 番号を持たない組み立て（PR の CI・手元）は `Cargo.toml` の `0.0.1`（D6）。番号と取り違えない

### 左の数字を本人が変える（D9）

左の数字は `tools/release/MAJOR`（数字 1 つ。今は `0`）。本人が PR で変える（0.x → 1.0 など）。その PR が main に入って最初に付く番号が `<左>.0.0`。
`Cargo.toml` の版は `0.0.1` のままにする（番号にすると main に commit を積むことになる）。左は上げるだけで、下げない。

### 番号の組み立ての置き場と欠番（D1・D7）

- 番号を決めたら組む前に、その commit を指す印 `build-<番号>` を配布元へ push する（`number.yml` の `tag` の job。`tools/release/number.sh tag build`。書き込み用のデプロイ鍵を使う。§3.2）。同じ名前の印があれば断られる。配った印 `v*` ・開発版の印には数えない
- 組み立てた配布物は、同じ名前の下書きのリリースに置く（`number.sh place`。署名していない携帯の APK `ashiato-collector-<番号>-build-unsigned.apk` も）。説明文の行は `ashiato-build: <番号> <commit の 40 桁>` と `ashiato-built-at: <UTC の日時>`。正式版かベータ版のラベルを一度も付けていない番号の下書きの配布物は、作った日時から 91 日を過ぎると番号付けが消す（`number.sh prune`。この change が入った時から消し、変数 `ASHIATO_LABELS_OPEN` は見ない。消す前に説明文へ `ashiato-pruned: <UTC の日時>` の行を足す）。ラベルを付けた番号の下書きとタグ `build-*` は消さない（下書きのリリースの説明文も残す）
- 番号付けの run が終わると、`.github/workflows/attest.yml` が、その run の成果物に出どころの証明（GitHub の artifact attestations）を付ける。証明は、組んだ物の SHA-256 と名前・証明を付けた workflow と枝・番号の commit を持ち、ラベルの操作（§4）が照らす。証明が無い番号にはラベルを付けられない（証明を付け始める前の番号も）。`attest` の run が落ちたら、番号付けの run より先に、その `attest` の run を走らせ直す（GitHub が走らせ直しを許すのは、最初に走ってから 30 日の間）。番号付けの run を走らせ直すときは「Re-run failed jobs」を選ぶ（全部を組み直すと、先に下書きへ置いた物の証明を付けられなくなる）。30 日を過ぎたら、次の番号で出す
- 組み立てが落ちた番号は、番号付けの run を走らせ直せば同じ番号の欠けた配布物だけを足す（消した番号（`ashiato-pruned:` の行）には何も足さない）。走らせ直さずに次の番号が付けば、落ちた番号は欠番になる（中身は次の番号の組み立てに入っている）。欠番を別の commit に作り直さない。印を消さず動かさない
- 下書きの説明文の commit が渡した commit と違うとき、`number.sh` は何も置かずに止まる（印を消して別の commit に作り直した形）

### 番号付けが止まったとき（D9・D14）

止まると番号付けの run が落ち、理由が出る。

- 左の数字を下げた（`MAJOR` が前の番号の左より小さい）: 番号は下がらない。`MAJOR` を前の番号の左以上に戻す PR を出す
- 上限に届いた（真ん中 999・右 9,999・左 209 を超える。versionCode の式が組めない）: 左の数字を上げるか、式（`tools/release/version-table.tsv` と 4 か所の版の検査）を見直す。真ん中は年に 250 ほど進むので約 4 年で届く
- どちらも直したら、落ちた run を走らせ直す

## 1. 版番号と準備

番号の付き方は §0、正式版とベータ版のラベルは §4。他のファイルに版番号を手書きしない。開発版は、最新の番号に日付を足した `<番号>-dev.YYYYMMDD` とする（`tools/release/version.sh nightly-plan`）。

コードを変更した PR では、CI の `package-linux`・`package-windows`・`package-artifacts` の job が同じ版番号の Linux / Windows のサーバ、PC の収集アプリ、携帯の APK を組み立てる。配布物は `tools/release/check-artifacts.sh` で確認し、1つでも欠けたら公開しない。

配布物の Windows の zip は、読み込む DLL の欠けも `tools/release/check-dll-imports.sh` が見る（`check-artifacts.sh` が呼ぶ）。zip の中の exe・dll が読む DLL を `objdump` で調べ、zip の中にも、Windows の一覧にも、例外の表にも無い名前があれば落とす。`objdump` が PE を読めないとき、zip の中の exe・dll が PE でないとき、遅延読み込みの表を持つとき（`objdump` が遅延読み込みの DLL の名前を出さない）も落とす。PostgreSQL や Visual Studio を上げた PR で落ちることがある。落ちたときは、出た名前で直し方を選ぶ。

- VC ランタイムの名前（`vcruntime`・`msvcp`・`concrt` で始まる）が出たら、`tools/release/build.sh` の `vc_runtime_dlls` に足す。許諾の行と配布物の検査・自己試験の偽の zip も同じ並びから作られる
- Windows の DLL の名前が出たら、まっさらな Windows 10・11 の System32 にあることを確かめてから `tools/release/windows-system-dlls.txt` に足す。VC ランタイムの名前は足さない（欠けを通してしまう）
- ashiato が使わない拡張（言語の処理系を読むものなど）の欠けなら、`tools/release/dll-import-exceptions.txt` に `<zip の中の場所>`・`<無い DLL の名前>`・理由をタブ区切りで足す。足せるのは `pgsql/lib/` の下の場所だけ（`pgsql/bin` や根の行は検査が落とす。VC ランタイムの欠けを表で隠さない）
- 古くなった例外（その拡張がもう無い、または DLL が同梱された）は行を消す

名前で選べない落ち方は、次のとおり直す。

- 読む DLL は zip にあるのに「読む側から見える置き場にも…無い」と出たら、置き場が違う。読む側から見える置き場は、根の exe なら根、`pgsql/bin` と `pgsql/lib` の直下の exe・dll なら `pgsql/bin`、それ以外なら自分と同じ置き場。見える置き場へ写すか、ashiato が使わない `pgsql/lib/` の下のものなら例外の表に足すかを決める（`vc_runtime_dlls` に足しても `pgsql/bin` にしか写らないので、`pgsql/lib/pgxs/` の下などからは見えないまま）
- 「PE として読めない」「遅延読み込みの表を持つ」と出たら、そのファイルを `objdump -p` で調べる。PE でないものが紛れたなら zip から外し、遅延読み込みなら読む DLL の名前を手で確かめる（この検査は遅延読み込みの名前を読めない）
- 「例外の表の行は pgsql/lib の下に限る」と出たら、その行を消し、欠けた DLL を同梱して直す。Windows の一覧に足してよいのは、その DLL がまっさらな Windows 10・11 の System32 にあると確かめたときだけ（第三者の DLL を一覧に足すと、同梱が要る欠けを見逃す）
- 「objdump が Windows の PE を読めない」と出たら、検査を走らせる環境の `objdump` を PE を読めるもの（`binutils` の `pei-x86-64` を持つもの）にする

リポジトリの名前を変えると、配った版は 7 日後に「確かめられていない」を出します。配った版の更新の確認先は配布後に直せないため、名前を変える前に配布済みの版が参照する更新の確認先と更新係の確かめた記録を確認します。名前を変えた後は、新しいリポジトリを参照する版を改めて配り、利用者に入れ替えてもらいます。

## 2. 鍵を作る

### 正式版

1. 安全な作業場所で、合言葉を標準入力から渡して `tools/release/make-key.sh official <keystore>` を実行する。合言葉をコマンド引数、ログ、標準出力、チャットに書かない。
2. `printf '%s\n' "$PASSWORD" | tools/release/make-key.sh verify <keystore>` で RSA 4096 bit かつ25年以上の有効期限を確かめる。合言葉の値は出力しない。
3. 正式な鍵と PC の署名鍵（§7）の控えを USB 1 本に置き、正式な鍵の合言葉は紙に書いて USB と別に保管する（2027-01-01 本人の決定。前は「USB と拠点外の 2 か所」）。GitHub Environment の値は取り出せないため、控えにはならない。

控えを無くした時は次のとおり。サーバの記録は、どの場合も失わない。

- USB だけを無くした: Environment `release` の鍵で署名を続けられる。鍵を取り出せないので、次に鍵を替えるまでに新しい鍵を用意するかを本人が決める
- USB と Environment の両方を無くした: 鍵を作り直す。正式な鍵が変わると、Android は上書きの更新を断るので、携帯の収集アプリは消して入れ直す（先に未送信を 0 件にする。`docs/collector-setup.md`「携帯を替える前と、収集アプリを入れ直す前に」）。PC は、新しい版が自分に組み込まれた公開鍵で自分を確かめるので、ふだんの更新のしかたで入れ替えられる（`docs/collector-setup.md`）。どちらの鍵を替えた時も、新しい公開の値を main に入れた後に付いた番号から配る
- USB が人の手に渡った: 漏れた鍵として扱い、両方をすぐ作り直して、古い公開鍵を main から外す（§7）。携帯の入れ直しと、先に未送信を 0 件にする事は上と同じ

### 開発版

開発版の鍵は正式な鍵と別にする。開発版に携帯の APK を載せ始めるのは ST54 からなので、ST52 では作らず、`nightly` にも置かない。ST54 で `tools/release/make-key.sh dev <keystore>` を実行し、控えを USB に 1 部置く。

## 3. 最初の公開の前に本人が入れる設定と順

本物の作業は ST53 が main に入った後に本人が行う。**最初の本物の公開は ST63・ST64 の後にする**（D12。ST63 が更新の確認でラベルを読み、ST64 が 0.1.x の機器の入れ替えを決める。その前に出すと、記しの無いラベル付きの配布物が外に出る）。
次の順に進める。順を飛ばさない。

1. エージェントの資格情報の切り替え（§3.1）
2. ルールセットと Environment `release`（§3.2）
3. `check-guards.sh owner`（§3.3）
4. 鍵（§3.4）
5. 変数 `ASHIATO_LABELS_OPEN`（§3.5）

変数と job の中の確かめ（`rules`・`environments`・`approvals`）は守りの本体ではない。書き込みの権限があれば変数は開けられ、印の commit の workflow は変えられる。守りの本体は Environment `release` の承認と、ルールセットと、鍵を置く前の本人の判断である。

### 3.1 エージェントの資格情報

最初の公開の前に、ハーネスの資格情報を、本人と別の、管理者でないアカウントの物に差し替える（PR も push もそのアカウントの名義になる）。そのアカウントには、この repo の書き込みまでを与え、管理者と maintain は与えない。使うのはコード・PR・issue・workflow の書き込みと Actions の読みだけとし、管理の設定・Environment・Secrets を変える権限は持たせない。

fine-grained token は使えない。個人のアカウントの repo に共同作業者として入ったアカウントは対象外で、使えるのは classic token（GitHub の公式文書 [Managing your personal access tokens](https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/managing-your-personal-access-tokens) の「Fine-grained personal access tokens limitations」）。classic token は repo ごとに絞れないので、範囲はアカウントに与える権限で絞る。

**正式な鍵を `release` に置く前に、ST53 で「受け入れて進める（リリースの前に判断し直す）」とした IMP-01・IMP-02 を判断し直す**（2027-01-01 に本人が判断し直した。鍵を作り直して置く時も、もう一度ここで判断する。元の記録は `python3 scripts/imp_ledger.py risks .` に出る。印を push できる人が main を通さずに鍵を読む経路と、本人の管理者の資格情報がエージェントと同じ OS の利用者に残る件。鍵は一度読まれると取り返せないので、鍵を置く前にここで必ず判断する）。

```bash
tools/release/check-guards.sh agent-credential --repo rai-256/ashiato
```

`rc=0` でなければ鍵を置かない。

### 3.2 ルールセットと Environment `release`

- 印を作る鍵（書き込み用のデプロイ鍵）: 印 `v*` と `build-*` を作れるのは、この 1 本だけにする。秘密鍵は、枝 `main` からしか使えない Environment `number` の Secret `ASHIATO_TAG_KEY` だけに置く（リポジトリ全体の Secret と別の Environment には置かない）。鍵が渡るのは、印を 1 つ作るだけの job（`number.yml` の `tag`・`label.yml` の `record`）だけ。**Environment を先に作る**（枝を絞った後に鍵を置くため）。承認者は付けない（付けると、番号が付くたびに承認が要る）。鍵が無い間は、番号付けが `tag` の job で止まり、番号は付かない。鍵を置いた後、止まった run を「Re-run all jobs」で走らせ直せば付く（後の commit に先に番号が付いていれば、中身はその番号に入っているので、番号を付けずに終わる）

  **鍵は本人が、AI の動いていない所で作る。** AI は鍵を作らず、中を読まない。秘密の側は、会話・ログ・repo・画面・コマンドの履歴に出さず、GitHub に置いたら手元から消す。WSL の中からは Windows のファイルも読めるので、WSL で AI を動かしている PC で作るなら、作業の間は AI の会話も、AI を起こす常駐の仕組みも止めておく（確実なのは、作業の前に Windows 側で `wsl --shutdown` を打ち、終わるまで WSL を開かない）。

  1. Environment を作る。画面の Settings → Environments → New environment で `number` を作り、Deployment branches and tags を「Selected branches and tags」にして、枝 `main` だけを足す
  2. クリップボードの履歴と、ほかの機器との同期を切る（Windows の設定 → システム → クリップボード）。切らないと、貼った後も秘密の側の写しが残る
  3. Windows の PowerShell に、次を全部貼る。貼った後に `>>` のまま止まっていたら、Enter をもう 1 回押す。合言葉を 2 回聞かれるので、何も打たずに Enter を押す（合言葉つきの鍵は使えない）。秘密の側は画面に出ず、クリップボードに入る

     ```powershell
     $d = Join-Path $env:TEMP ([guid]::NewGuid()); New-Item -ItemType Directory $d | Out-Null
     try {
       ssh-keygen -q -t ed25519 -C ashiato-tags -f "$d/key"
       if ($LASTEXITCODE -ne 0) { throw 'no key' }
       Get-Content -Raw "$d/key" | Set-Clipboard
       Read-Host 'Environment number の Secret ASHIATO_TAG_KEY に貼って保存したら Enter'
       Get-Content "$d/key.pub"
     } finally { Remove-Item -Recurse -Force $d; Set-Clipboard ' ' }
     ```

  4. 「貼って保存したら Enter」で止まったら、画面の Settings → Environments → `number` → Add environment secret で、名前を `ASHIATO_TAG_KEY`、値を貼り付けにして保存する。**保存できた時だけ Enter を押す。** 出てくる 1 行（`ssh-ed25519` で始まる）は公開鍵で、見えてよい。終わると、途中で落ちた時も、手元の鍵とクリップボードの中身は消える。最後に赤い字が出たら消えていないかもしれないので、下の「窓ごと閉じた時」と同じ所を見る
  5. 公開鍵の 1 行を、画面の Settings → Deploy keys → Add deploy key で「Allow write access」に印を付けて足す
  6. クリップボードの履歴を切り忘れていたら、Win + V → 「すべてクリア」で消す（ピン留めした物は残るので、個別に消す）

  保存に失敗した・途中で閉じた時は、公開鍵を足さずに 3 からやり直す（公開鍵を足していない鍵では何もできない）。公開鍵を足した後にやり直すときは、先にそのデプロイ鍵を消す。PowerShell の窓ごと閉じた・PC が落ちた時は、`%TEMP%` に `key` の入ったフォルダが残っていないかを見て消し、別の文字をコピーしてクリップボードを上書きし、6 の「すべてクリア」もする。

  秘密の側を PowerShell の窓に貼ってしまった時（窓では右クリックも貼り付けになる）は、その鍵を捨てる。公開鍵を足さず、Secret に置いた後なら Secret も消し、窓を閉じ、履歴のファイル（`(Get-PSReadLineOption).HistorySavePath` の場所）から貼った行を消して、3 からやり直す。

  `gh` で置く方法もある。3 の `Set-Clipboard` の行の代わりに `Get-Content -Raw "$d/key" | gh secret set ASHIATO_TAG_KEY --repo rai-256/ashiato --env number` と `if ($LASTEXITCODE -ne 0) { throw 'not saved' }` の 2 行を打つ（クリップボードを使わない。置けなかった時は公開鍵を出さずに止まる）。ただし管理者の資格情報で `gh` にログインしている必要がある。WSL の中の AI は Windows の `gh` も呼べるので、その資格情報を残さないよう、終わったら `gh auth logout` する。公開鍵は `gh repo deploy-key add` で足さない（`gh` の認証を取り消すと、`gh` で足した鍵も消えて番号付けが止まる）。

  鍵を替えるときは、先に古いデプロイ鍵を消し、同じ 3 で作り直す（書き込みできる鍵を 2 本にしない）。鍵を持つ job の action の版は、40 桁の commit で止めてある事だけを検査が見る。版を上げる PR では、その commit が公式の action の物かを見る。GitHub がホスト鍵を替えると印の push が止まるので、公式の文書の指紋と見比べて `number.sh` の値を PR で替える
- ルールセット: 印 `v*` と `build-*` に、2 つに分けて入れる。作成を拒むルール（`creation` だけ）は、例外を「Deploy keys」だけにする。削除と付け替えを拒むルール（`deletion` と、`update` か `non_fast_forward`）には、例外を付けない。1 つに合わせると、例外が削除と付け替えにも効く。2 つがそろうまで、ラベルの操作は守りの確かめで止まる。入れた後に 1 本マージし、その番号が付く事を見てから、その番号を配る。開発版の印 `nightly` は毎回付け替えるので対象にしない
- Environment `release`: 承認者は本人。管理者が飛ばせない設定にし、自分の承認を禁じない。**配る対象は枝 `main` だけ**（旧い印 `v*` ではない）。`nightly` Environment は今のまま枝 `main` だけ
- 枝 `main` のルール: 配布の台本と CI の設定（`.github/CODEOWNERS` に並べた場所）の変更に、本人の承認を必須にする。GitHub では PR を出した人は自分の PR を承認できないので、エージェントの PR を本人と別の名義で出すようにした後（§3.1）に入れる。`.github/CODEOWNERS` が main に入った後、Settings → Rules → Rulesets の main のルールの「Require a pull request before merging」で、「Require review from Code Owners」「Dismiss stale pull request approvals when new commits are pushed」を入れる（2 つ目は、承認の後に足された commit を、承認し直すまで入れないため）。「Require approval of the most recent reviewable push」は入れない（「Required approvals」が 0 でも、並べた場所に触れない PR まで全部に承認が要るようになる。2026-12-29 に確かめた）。「Required approvals」の数は今のまま変えない（並べた場所に触れない PR の扱いを変えない）。入れた後、並べた場所に触れる PR が本人の承認の前にはマージできないことと、触れない PR が今までどおりマージできることを、画面で 1 本ずつ見る
- 枝 `main` のルール（同じ画面）: 「Require status checks to pass」の中の「Require branches to be up to date before merging」に印を付ける。必須の検査 `required` はそのまま。別々に緑だった PR どうしを合わせた物が、検査されないまま main に入るのを止めるため。main が進んだ後の古い PR が、更新するまで入れられないと画面に出ることを見る

```bash
tools/release/check-guards.sh rules --repo rai-256/ashiato
tools/release/check-guards.sh environments --repo rai-256/ashiato
tools/release/check-guards.sh approvals --repo rai-256/ashiato
```

どれかが `rc=0` でなければ署名の鍵（§3.4）を置かず、公開しない。承認するときは、`label.yml` の判定の要約（§4）を見る。

### 3.3 `check-guards.sh owner`

ルールセットの例外の一覧は workflow の token では返らないので、本人が管理者の資格情報で手元から走らせる。見るのは次の 3 つ: `v*`・`build-*` の規則がそろい、例外があるのは作成だけを拒む規則で、それがデプロイ鍵だけであること。書き込みできるデプロイ鍵が 1 本だけであること。鍵 `ASHIATO_TAG_KEY` が、枝 `main` だけに絞った Environment `number` だけにあること。枝のルールの例外にデプロイ鍵がいないことも見る（いると、この鍵で枝も変えられる）。

```bash
tools/release/check-guards.sh owner --repo rai-256/ashiato
```

`rc=0` でなければ署名の鍵（§3.4）を置かない。走らせた後は、エージェントの資格情報へ戻す。

### 3.4 鍵

§3.1〜§3.3 の後で、正式な証明書の照合番号を main のファイルに入れ、`release` Environment に正式な鍵を置く（§5）。

### 3.5 変数 `ASHIATO_LABELS_OPEN`

リポジトリ変数 `ASHIATO_LABELS_OPEN` を `1` にするまで、`label.sh plan` と `apply` は何も書かずに落ちる。**最後に開ける。** ST63・ST64 が済み、§3.1〜§3.4 が済んだ後に、本人が `1` にする。変数は誤って承認を押すことを防ぐだけで、書き込みの権限があれば変えられる（守りの本体ではない）。
90 日で消す手順（`number.sh prune`）は変数を見ない。変数が閉じていても、ラベルの無い 91 日を過ぎた下書きの配布物は消える。

## 4. ラベルの操作（D4）

正式版（`official`）・ベータ版（`beta`）のラベルは、番号を指す。操作は手動実行の `.github/workflows/label.yml`（`tools/release/label.sh`）だけで、人間が印 `v*` を打たない。

1. Actions から `label.yml` を起こす。入力は `op`（`move`＝ラベルを番号へ動かす・`retract`＝取り下げ）・`label`（`official` / `beta`）・`number`（例 `0.4.1`）。起こすのは本人でもエージェントでも操作盤でもよい
2. `plan` の job が、書かずに判定して run の要約に出す: ラベル・今の番号・次の番号・前の番号へ戻すか・ベータ版も動くか・付けられるか・その番号の依存の脆弱性の検査で効いた例外。下書きから取り寄せた 5 つの配布物は、中身を開く前に出どころの証明と照らす（`.github/workflows/attest.yml`・枝 `main`・番号の commit・配布物の名前と SHA-256）。要約の「次の番号の commit」の日時が、出したい版の頃かを見る。`plan` は Environment も鍵も持たず、main から起こしたときだけ走る（ほかの枝を選ぶと飛ばされ、`apply` も始まらない）
3. 要約を見て、`apply` の job を承認する（Environment `release`。本人）。`apply` は `check-guards.sh rules`・`environments`・`approvals` を走らせ、判定をもう一度行う。続けて、照合番号のファイル（§5）があることを確かめ、下書きの配布物を取り寄せ直して出どころを照らし、その照らした物だけを使う。公開リリースの下書きに決めた名前でない物があれば止まる。初めて付けるときだけ署名して、配布物を検査してから、公開リリースの**下書き**に置く。守りの確かめか判定で落ちれば、鍵を使わず何も書かない。その後で落ちた時は、下の「途中で止まったら」の表
4. `apply` が通ると、続けて 2 つの job が走る（承認はもう要らない）。`record` が、印を作る鍵（§3.2）で記録のタグ `v<番号>` を作る（もうあれば何もしない）。`publish` が、変数・守りの確かめ・`plan` の判定をもう一度通し、2 つの印が承認した commit を指すこと・置いた物が照らした物と同じことを見てから、公開してラベルの行を書く
   - 途中で止まった時に何が残り、どうやり直すかは、下の「途中で止まったら」
   - `record` か `publish` が一時的な理由で落ちたら、「Re-run failed jobs」で落ちた所から走らせ直せる（承認は取り直さない）。その間にラベルの別の操作が終わっていれば、古い承認では書かずに止まる。`label.yml` を新しく起こす
   - `publish` が「置いた配布物が違う」で止まったときは、下書き `v<番号>` の、名前の出た配布物を消し、`label.yml` を新しく起こす（記録のタグは残してよい）。もう公開済みなら消さない（公開の後には足せないので、次からも止まる）。次の番号で出し直す
   - `publish` が判定（脆弱性など）で止まったときは、main の例外の表や守りの設定で済む物なら、直してから `label.yml` を新しく起こす（走らせ直しは、元の run と同じ commit の台本と例外の表を使う）。番号の中身が悪いなら、main で直しても同じ番号は通らない。下の「その番号を捨てる」
   - 90 日の期限（下の「番号が消えた」）は承認の後の `apply` で見る。`apply` が期限の中で通っていれば、`record`・`publish` の走らせ直しが期限を越えても公開できる（配布物が消えていれば止まる）
   - `publish` は書いた後に `tools/release/label.sh verify-labels` を走らせる。見るのは公開リリースの説明文の行 `ashiato-labels:` の数の決まりだけ（`official` は通常のリリースがあればちょうど 1 つ・無ければ 0、`beta` は 1 つまで）。記録のタグ `v<番号>` との突き合わせはしない。手元から `tools/release/label.sh verify-labels` を走らせても同じものを見る
5. 公開した配布物を手元で確かめるときは、最新の main を checkout した手元で取り寄せて検査する（`--channel` は `official` なら `release`、`beta` なら `beta`）。検査の台本は main の物を使う（記録のタグの commit には照合番号のファイルが無いことがある）。検査は APK の署名が正式な鍵かを見るので、次の 2 つが要る（無いと落ち、配布物が壊れて見える）
   - Android SDK の build-tools と cmdline-tools（`apksigner`・`aapt2`・`apkanalyzer`）。PATH に無ければ `ANDROID_HOME` で SDK を指す（`tools/release/android-tools.sh` が探す）
   - 正式な証明書の照合番号のファイル `tools/release/official-cert.sha256`（§5。main にある）

   ```bash
   dir="$(mktemp -d)"
   gh release download v<番号> -D "$dir"
   tools/release/check-artifacts.sh "$dir" --channel <release|beta> --expect-version <番号> --asset-version <番号>-build --expect-commit "$(git rev-parse 'v<番号>^{commit}')"
   ```

   サーバの 2 つと PC の収集アプリは、出どころの証明も手元で見られる（公開した携帯の APK は承認の後に正式な鍵で署名した物なので、証明でなく上の照合番号で見る）。

   ```bash
   for f in "$dir"/ashiato-server-* "$dir"/ashiato-collector-windows-*; do
     gh attestation verify "$f" --repo rai-256/ashiato --source-ref refs/heads/main --deny-self-hosted-runners \
       --cert-identity https://github.com/rai-256/ashiato/.github/workflows/attest.yml@refs/heads/main \
       --predicate-type https://github.com/rai-256/ashiato/number-build/v1
   done
   ```

ラベルの操作の run は 1 本ずつ走る（`label.yml` の `concurrency`。group `label`。走っている run は止めない）。GitHub は group ごとに走っている run 1 本と待ちの run 1 本しか持たないので、次の 3 つに気を付ける。

- 承認を待っている run も group を握る。その間に起こした run は、取り下げの判定も含めて始まらない。急ぎで別の操作（取り下げなど）をするときは、承認待ちの run を Actions の画面で却下（Reject）してから起こす
- 待ちは 1 本だけ。待ちの run があるときにさらに起こすと、前の待ちは取り消される。起こし直すのは前の run が終わってから
- 取り消された run は何も書いていない（判定の job も始まっていない）。要る操作なら起こし直す

手元から `label.sh --repo <owner/repo>` で走らせるとき、gh はそのリポジトリへ、印 `build-<番号>` と記録のタグ `v<番号>` の読み書き（git）は `ASHIATO_LABEL_REMOTE`（既定 `origin`）へ向く。`plan move`・`apply`・`publish` は、その remote の URL が `--repo` と同じリポジトリを指さなければ何もせずに止まる。使い捨てのリポジトリへ向けるときは、そのリポジトリの clone から走らせる（main と印 `build-<番号>` をそのリポジトリへ入れておく）。記録のタグは、そのリポジトリのデプロイ鍵を `ASHIATO_TAG_KEY` に入れ、`GITHUB_REPOSITORY=<owner/repo> tools/release/number.sh tag v <番号> <commit> <ラベル>` で作る（`apply` の後、`publish` の前）。

### 途中で止まったら

止まった段と所は、run の赤い job と、その最後の `NG:` の行で分かる。「走らせ直す」は、その run の「Re-run failed jobs」（承認は取り直さない）。「新しく起こす」は、同じ入力でもう一度 `label.yml` を起こす（`apply` の承認がもう一度要る。できている物は使い、足りない物だけを足す）。

| 段 | 止まった所 | 残る物 | やり直し方 |
|---|---|---|---|
| `apply`（署名して下書き） | 下書きを作る前 | 何も残らない | 原因を直して新しく起こす |
| | 配布物を一部だけ置いた | 下書き `v<番号>` と、置けた配布物 | 新しく起こす。置いてある物が違う・main の番号付けの組み立てだという証明が無い、と出たら（途中で切れた物もこうなる）、名前の出た配布物を下書き `v<番号>` から消してから |
| | 5 つとも置いた | 下書き `v<番号>` の全部 | 新しく起こす |
| `record`（印） | push の前（鍵が無い・読めない・登録されていない） | 下書きの全部。印は無い | 鍵を直して（§3.2）走らせ直す |
| | push は通り、その後の確かめで落ちた | 下書きの全部と、印 `v<番号>` | 走らせ直す（印があるのを見て終わる） |
| `publish`（公開） | 書く前 | 下書きの全部と、**消せない印** `v<番号>`。まだ公開されていない | 下の「印はできたが公開できなかった」 |
| | 公開したが、ラベルの行がまだ | 公開された `v<番号>`（ラベルなし）。ラベルは前の番号にある | すぐ走らせ直す。今の更新の確認はラベルを見ず一番大きい版を取るので、もう利用者に届く。出したくないなら取り下げる（下） |
| | ラベルの行は書いたが、前の番号から外す前 | 同じラベルが 2 つの番号にある | 走らせ直す（前の番号から外す）。それまで `verify-labels` は落ちる |
| | 正式版は動いたが、一緒に動くベータ版がまだ | 正式版のラベルは新しい番号、ベータ版は前の番号。`v<番号>` は先行公開のまま。`verify-labels` は通るので、これでは気づけない（初めての正式版なら落ちる） | 走らせ直す |
| | 前の番号から外したが、通常のリリースにする前（正式版だけ） | ラベルは正しく、`v<番号>` が先行公開のまま。初めての正式版なら、`verify-labels` は落ちる | 走らせ直す |

走らせ直しが「古い承認では書かない」で止まる・30 日を過ぎて押せない時は、新しく起こす。もうある印と署名ファイルはそのまま使う。

#### 印はできたが公開できなかった

印 `v<番号>` は消せず、付け替えもできない。残したまま、次のどちらかにする。

- **同じ番号でやり直す**: 番号の中身がそのままでよい時。GitHub の一時的な失敗・守りの設定・変数・例外の表・置いた配布物の差し替わり、など。原因を直し、走らせ直すか新しく起こす（main の例外の表を直した時は、新しく起こす）
- **その番号を捨てる**: 番号の中身が悪い時。配布物が壊れている・例外にできない脆弱性がある・移行や契約の検査に落ちる、など。main で直して、次の番号にラベルを付ける。番号は使い回さない

捨てた番号は、下書き `v<番号>` と `build-<番号>`・印 `v<番号>` が残るだけで、次の番号付け・判定・公開の邪魔をしない（ラベルの無い下書きは「今の番号」に数えない）。下書き `v<番号>` は消してもよい。ただし、**印の付いた番号は、公開していなくても「配った番号」に数える**:

- その番号にある移行は、後から消せず、中身も変えられない。移行が悪くて捨てたときも、消さずに、直す移行を新しく足す。消すと、次の番号の判定も CI も落ちる
- 送信契約の欄を変えるときは、その番号より版を上げる
- 衛星の契約の「配った日」は、その番号の印の日からも数える。新しい版を初めて含む番号を捨てると、利用者に届く前から 6 か月が始まるので、古い版を外す前に、実際に公開した日から 6 か月たったかも見る

### 前の番号へ戻す（D10）

ラベルは前の番号へも動かせる。要約が「前の番号へ戻す」と今と次の番号を出す。効くのはラベルを読む更新の確認（ST63）の組み立てからで、**今の更新の確認は配布物の名前の版の最大を取るので、戻しても今は効かない**。今の確認から外すには取り下げ（下）を使う。

### ベータ版が付いて動く（D11）

正式版がベータ版より新しい番号へ動くと、ベータ版も同じ番号へ動く（「新しい」は番号の 3 つの数字の比べ）。ベータ版を一度も付けていなければ、ベータ版は付かない。

### 取り下げ（D14）

`label.yml` の `op=retract`（`label.sh retract <番号>`）は、ラベルの無い公開リリースを下書きへ戻す。ラベルの行が空でなければ断る（先にラベルを別の番号へ動かす）。記録のタグと下書き `build-*` は消さない。取り下げの `plan` は、公開リリースがあることとラベルの行が空なことだけを見て、配布物・凍結と契約・依存の脆弱性の検査を通さない（勧告の出た番号も取り下げられる。D21（仮））。

### 急ぎの直し（D9）

別の枝の番号は作らない。壊れた番号は削除・付け替えせず、**main で直して次の番号へ正式版のラベルを動かす**。出したくない変更が main に入っていれば、main で戻してから次の番号（CI が通って付く）を待つ。修正の枝（`release/*`）は切らない。

### 番号が消えた・ラベルを付けられない

ラベルを一度も付けていない番号の下書きの配布物は、作った日時（`ashiato-built-at:`）から 91 日を過ぎると消える（§0）。消した番号（`ashiato-pruned:` の行）と、記録のタグが無く 90 日を過ぎた番号には、`label.sh plan` がラベルの付与を断る。新しい番号で出し直す。

消す手順（`number.sh prune`）が落ちると、番号付けの run のその step が赤くなり（run 自体は続く）、注釈と run の要約に「番号の下書きを消す手順が落ちた」と番号・落ちた要求・出力が出る。原因の下書きを直すまで、毎回の run で赤く出続ける。

- 要求が `date -u -d '…'`（説明文の `ashiato-built-at:` の日時を解せない）: その下書き `build-<番号>` の説明文の行を `ashiato-built-at: <UTC の日時>`（例 `2026-12-04T00:00:00Z`）の形に直す（`gh release edit build-<番号> --notes-file <直した説明文>`）。日時が分からなければ、行を作った日（下書きの作成日）で書く
- 要求が `gh release view` / `edit` / `delete-asset`: 出力を読む。権限や一時的な応答の失敗なら、次の run で走らせ直される。同じ下書きで落ち続けるなら、その下書きを手で直すか、配布物を `gh release delete-asset build-<番号> <名前> --yes` で消す（下書きとタグ `build-*` は消さない）
- 「番号の順と main の commit の順が合わない」と出たら、名前の出た小さい方の番号の印 `build-<番号>` が、番号付けの付けた物かを見る（手で付けた印が 1 つでも混ざると、それより前の commit の番号に付けられない）

## 5. 鍵と Secrets

§3.1〜§3.3 の後で、`release` Environment に正式な鍵を置く。`ASHIATO_SIGNING_KEYSTORE_B64`、`ASHIATO_SIGNING_STORE_PASSWORD`、`ASHIATO_SIGNING_KEY_ALIAS`、`ASHIATO_SIGNING_KEY_PASSWORD` を同じ名前で登録する。keystore の値は `base64 -w0 <正式なkeystore>`（`-w` が無い環境では改行を除いた base64）から作る。

正式な証明書の照合番号（SHA-256）は、鍵を置く前に main のファイル `tools/release/official-cert.sha256` に入れる。中身は小文字の 16 進 64 桁の 1 行だけ。PR で入れ、本人が手元で計算した値と 1 文字ずつ同じことを見てから承認する。照合番号は配った APK から誰でも読める値で、秘密ではない（秘密は keystore と合言葉）。計算は次のコマンドでする。

```bash
keytool -exportcert -keystore <正式なkeystore> -alias "$ASHIATO_SIGNING_KEY_ALIAS" -storepass:env ASHIATO_SIGNING_STORE_PASSWORD | sha256sum | cut -d' ' -f1
```

このファイルが無い・空・形が違うとき、`sign-apk.sh … official` は署名せず、`check-artifacts.sh` は正式版とベータ版の配布物を通さない。渡した鍵の証明書が照合番号と違うときも署名しない。Environment の変数は見ない。

`nightly` には正式な鍵、Secret、証明書指紋を置かない。携帯の開発版鍵を作って置くのは ST54 の作業とする（`sign-apk.sh … dev` は開発版の鍵の指紋を `ASHIATO_EXPECT_DEV_CERT_SHA256` で受け取り、無ければ署名しない）。

開発版の公開設定はリポジトリ変数 `ASHIATO_NIGHTLY_PUBLISH=on` とし、設定が無い間は公開しない。

## 6. 開発版の公開と PR の成果物

開発版の公開を始めるときは、main の変更がある日に nightly workflow を動かし、`ASHIATO_NIGHTLY_PUBLISH=on` のときだけ公開する。nightly の公開先は main に開いた `nightly` Environment である。携帯の APK は開発版の鍵で公開 job 内だけで署名し、正式版とは別のアプリとして公開する。開発版は正式版と別の DB に接続し、説明文の先頭にサポートしない旨を毎回書き直す。
最初の公開では workflow がリリース `nightly` を先行公開として作る（手で作らなくてよい）。公開は、新しい配布物を先に載せ（同じ名前は置き換え）、載った後で今回の配布物に無い名前（前日の版の配布物）だけを消し、最後に印 `nightly` を動かす。載せるのに失敗したときは前の配布物が残る。

PR の成果物は ST53 が main に入った後に本人が掃除する。ST53 より前の commit の `package-linux`・`release-package` だけを対象にし、ST53 後の成果物は消さない。

```bash
# 対象の候補を挙げる（id・名前・組んだ commit・作った日時）
gh api --paginate repos/rai-256/ashiato/actions/artifacts \
  --jq '.artifacts[] | select(.name == "package-linux" or .name == "release-package") | [.id, .name, .workflow_run.head_sha, .created_at] | @tsv'
# 組んだ commit が ST53 の merge の commit より前のものだけを消す（rc=0 なら前）
git merge-base --is-ancestor <head_sha> <ST53 の merge の commit>
gh api --method DELETE repos/rai-256/ashiato/actions/artifacts/<artifact-id>
```

## 7. 本人の環境を移す

本人の環境の切り替えは、[本人の環境を新しい形へ移す手順](owner-migration.md) に従う（ST64）。ST55 の同梱 PostgreSQL のインストーラが済む前に Docker の DB から切り替えない。

### PC の署名鍵を最初の本物のラベルより前に作る

最初の本物のラベルを付ける前に、本人が `tools/release/label-key.sh new` で PC 用の新しい Ed25519 鍵を作り、公開鍵を `tools/release/label-keys/<作った日>.pub` として先に main へ入れます。秘密鍵は `ASHIATO_LABEL_KEY` にだけ置き、配布物やログへ書きません。鍵を替えるときは新しい公開鍵を足してから古い公開鍵を外し、漏れたときは漏れた鍵を外す PR を入れます。前の鍵でラベルを付けた版はその鍵のまま確かめます。

## 7.5 本人の PC に入れる前と後（AI が行う。2026-12-06）

入れること自体は本人の承認が要る（本番の変更）。前後の確かめは AI が読み取りだけで行い、本人に確かめさせない。例外は、入れる前にバックアップを取って写す段（管理者の権限が要るので本人が行う）。

**この版で変わったこと**（入れる前に。2026-12-08）: 前の版の commit から今の版の commit までに archive された change と Story の
人間向けの説明（`openspec/changes/archive/*/explain.md`、無ければ `go.json` の目的と前後）から、本人向けの 1 ページを書く。
harness3 の PR（枝 `h3/…`）はそこに無いので、PR 本文の「何が変わるか」と「確かめていない事」から写す。
change と PR ごとに 1〜3 行（使っていて何が変わるか・うまくいかないときどうなるか）と、「確かめていないこと」を残す。
値は**その版の説明と正典から**写し、並行の change や後の決定の値を混ぜない。置き場は `docs/observations/<日付>-<版>.md` の
「この版で変わったこと」の節と、リリースの本文。本人は入れる前に読めるが、読むことも返事も必須ではない（使って驚いたら違和感）。

**入れる前**: 本人が画面の「今すぐ取る」で組を 1 つ取り、取れたことを画面の「最後に取れた」で確かめる。バックアップの置き場が DB と同じドライブなら、本人が管理者の PowerShell で、その組と、それが依る前の組の全部（直前の完全の組まで。並びは `docs/backup-restore.md` の戻す組の出し方）を、別の物理ドライブの、管理者だけが開けるフォルダへ写す（組から戻す手順は `docs/backup-restore.md`。AI の普段の権限では、DB の接続も組のファイルも開けない）。
携帯と PC の未送信を見ておく（PC は `%LOCALAPPDATA%` の outbox。携帯の画面にふだんの件数は出ないので、`docs/collector-setup.md` の「携帯を替える前と、収集アプリを入れ直す前に」の 3 つで見る）。戻し方（`ashiato-setup.exe rollback`）を本人に示す。

**入れた後**（入れた直後と、翌日に 1 回）:
1. サービス（`ashiato-db`・`ashiato-server`）が動き、サーバのログに新しいエラーが無い。更新の結果（`update/outcomes.jsonl`）が `rolled_back` でない
2. 前の版から入った change の tasks.md の「人間の確認待ち」のうち **`> 物理: deploy`** の項目を全部確かめる
   （`git diff --name-only <前の版の commit> <今の版の commit> -- 'openspec/changes/archive/*/tasks.md'` の各ファイル）
   別のドライブの置き場が前の版の形なら、インストーラの出力に閉じる命令が出る。本人が場所を見て 1 か所につき 1 回だけ打つ（`docs/install.md`「別のドライブの置き場を閉じる」）
3. 収集が続いている（携帯と PC の最新の取り込みの時刻・未送信の件数が減る）、毎日のバックアップが取られる
4. 結果を `docs/observations/<日付>-<版>.md` に書く（確かめたこと・通った／通らなかった・数）。あわせて、使っていて気づいた
   **使いにくさ・使われていない機能・新しい価値の種**を「気づいたこと」の節に書く。これが AI の企画（`/hanasu 企画`）の材料になる
5. 通らなかったものは、直す change の依頼（`scripts/hx change`）にする。本番が壊れている（収集の停止・データの消失）ときは
   すぐ本人に知らせ、戻すかを本人と決める

## 8. 壊れた版

壊れた番号は削除・付け替えしない。急ぎの直しは §4 の「急ぎの直し」のとおり、main で直して次の番号へ正式版のラベルを動かす。今の更新の確認から外したいときは取り下げ（§4）を使う。

### PostgreSQL の小さい版を上げる PR

`tools/release/pgsql.lock` を変える PR では、CI の `package-windows` が更新の試験の古い側の zip を、
PR が変える前の lock（base との分岐点の lock）で組みます。`install-windows-update-apply` が、その古い側から
新しい側（PR の lock）への更新と、移行が落ちたときの古い側への戻しを Windows で通します。手で通す必要はありません。

- PR では `install-windows` と `install-windows-update-apply` が緑で、`package-windows` の出力に `古い側 <前の版> → 新しい側 <今の版>` があることを見ます。
- 大きい版（major version）が前の lock と違う lock では、CI が古い側を組まずに落ちます（大きい版を上げる道は別の Story が扱います）。
- 分岐点の lock が取れないときや、前の lock と中身が同じときも CI が落ちます。lock を変えない PR は今のまま組みます。
- 判定と確かめは `tools/release/pgsql-prev-lock.sh` にあります（`--self-test` と `check-workflow` は `chain` の job が走らせます）。

## 9. ST53 の確認バッチ（人間の確認待ち）

PR の CI が緑になった後、使い捨ての値と下書きで次を本人が確認する。本物の印、正式な鍵、本人のサーバの切り替えは行わない。**準備の間は本人の携帯を繋がない。**

### 11.1 下書きのリリースで許諾の 3 点を見る

この Story の PR の `package` の run で、`tools/release/draft.sh <run-id> 0.1.0-beta.1` を、その PR の **head の commit を checkout** した手元（`git rev-parse HEAD` が run の `head_sha` と同じ）で走らせる。作る前と後で印の数が同じことを見る。

```bash
before="$(git ls-remote --tags origin 'v*' | wc -l)"
tools/release/draft.sh <run-id> 0.1.0-beta.1
after="$(git ls-remote --tags origin 'v*' | wc -l)"
test "$before" = "$after"
```

4 つの配布物を落として、tar / zip の根に `LICENSE`・`THIRD-PARTY-NOTICES.txt`・`SOURCE.txt` の 3 点があること、APK は `unzip -l` で `assets/licenses/` に 3 点があることを見る。`SOURCE.txt` が `Commit:` を持つこと、`gh api repos/rai-256/ashiato/actions/runs/<run-id> --jq .head_sha` の値と配布物の組み立ての印の commit が同じで `.dirty` が無いことを見る。

**使い回した run の見方**（CH17 design D3）: Windows の配布物を使い回した run（`package-windows` の組み立ての step が飛ばされた run）では、Windows の 2 つの zip の印と `SOURCE.txt` は、それを組んだ commit（同じ PR の前の push の head か main の commit）を指し、`head_sha` と一致しない。そのときは 2 つの zip について、`SOURCE.txt` の `Commit:` と組み立ての印の commit が同じで `.dirty` が無いことを見る（`head_sha` との照合は、ほかの配布物だけで行う）。さらに、その commit が PR の履歴（`gh api repos/rai-256/ashiato/pulls/<PR>/commits --jq '.[].sha'`、force-push で消えた push は PR の画面の履歴）にあることを確かめてから zip を使う。同じ PR の前の push が保存した組み立ては、後の run が中身を確かめずに使う（CH17 design の Risks「同じ PR の前の push の保存物を確かめずに使う」。深掘り第 2 回 Q4 で受け入れた）。

見た後に下書きと不要な成果物を削除する。

### 11.2 承認者が job を止めることと、権限を絞った token が承認できないこと

使い捨ての Environment `st53-probe` に本人を必須の承認者として付け、使い捨ての Secret を置く。main に無い枝の commit に、その Environment を使う workflow を足して 1 回だけ走らせ、承認するまで job が始まらず Secret が読まれないことを見る。さらに §3 の権限で作った token で、保留中の実行の承認（`gh api -X POST repos/rai-256/ashiato/actions/runs/<id>/pending_deployments`）を試み、断られることを見る。最後に Environment と枝と token を消す。

### 11.3 公開の job から承認者の設定を読めるか

11.2 の workflow の中で `tools/release/check-guards.sh approvals --repo rai-256/ashiato --reviewer <本人>`（`GITHUB_TOKEN`）を走らせ、`st53-probe` を `release` の代わりに読ませて rc を見る。読めなければ D11（仮）の反転条件で上流へ返し、結果を P15 として書く。

### 11.4 GitHub の許諾の表示

この Story の枝の `LICENSE` を GitHub の画面で開き、許諾の判定の表示（AGPL-3.0 か Other か）を見る。Other でも止めない（README が名指しする）。結果を P16 として書く。

### 11.5 PR の head を後から取れるか

使い捨ての枝に 1 commit を足して PR を開き、`git rev-parse HEAD` で head を控える。枝を rebase して force-push し直し、新しい head も控える。PR を merge せずに閉じ、別の空の clone で控えた 2 つ（push し直す前の head と最後の head）を `git fetch origin <commit>` で取れるかを見る。最後に枝を消す。取れれば P14 の確かさを 4 にし、取れなければ D9 の反転条件で上流へ返す。

使い捨ての Environment で、PR の枝から `release` 相当の Secret が読めないことも確認してから Environment を削除する。11.2 で承認できた・承認の前に job が始まった・Secret が読めた場合は、鍵を置かず、ST53 の深掘りの Q3（正式な鍵を置く前に、印から鍵を読める経路をどう閉じるか）を人間に聞き直す。

## 9. 開発版を正式版と並べて使う

ST53 の確認後、開発版の公開を始める前に本人が次を行う。

1. 正式版とは別の開発版の鍵を安全な作業場所で `tools/release/make-key.sh dev <keystore>` として作り、合言葉は標準入力から渡す。合言葉や鍵の値をコマンド、ログ、チャットに出さない。鍵の控えを USB に 1 部置く。
2. `nightly` Environment に、開発版の keystore を base64 にした `ASHIATO_SIGNING_KEYSTORE_B64`、`ASHIATO_SIGNING_STORE_PASSWORD`、`ASHIATO_SIGNING_KEY_ALIAS`、`ASHIATO_SIGNING_KEY_PASSWORD` の Secret を置く。開発版の証明書の SHA-256 指紋を `ASHIATO_CERT_SHA256` 変数に置く。値は手順やログに出さない。
3. 携帯と PC に正式版と開発版を並べて入れる。PC は正式版と別のフォルダに展開してよい。同じ `ASHIATO_STATE_DIR` を渡した場合も、開発版はその下の `dev` を使い、除外の登録は渡された置き場から読む。
4. 開発版のサーバは `127.0.0.1:18788` で待ち受ける。`BIND` を渡すとその値が既定より優先されるので、正式版の `.env`（`BIND=127.0.0.1:18787` を持つ）を読み込んだ環境で起こすときは `BIND=127.0.0.1:18788` を渡すか、`BIND` を外す。DB は `ASHIATO_DB_PORT=55433 docker compose -p ashiato-nightly up -d db` で起こし、開発版の `DATABASE_URL` をその DB に向ける。正式版の DB と同じ DB を使わない。
5. 開発版の DB が止まったら、エラーの `kind=channel_mismatch` は DB とサーバの系統が違うこと、`kind=db_ahead` は DB がそのサーバより先に進んでいることを示す。`db_ahead` の場合は DB を直接書き換えず、手元の clone で main 側に直しの移行を追加してから、同じ移行を当てた新しい開発版を使う。

   `migrations/LINEAGE` は開発版と正式版の系統を記録する場所ではなく、旧名の移行を新しい名前へ対応づける台帳である。空行と `#` で始まる行を除き、1 行に次のいずれかを書く。

   ```text
   renamed   202611030001_old_name  202611030002_new_name
   removed   202611030003_removed_name
   rewritten 202611030004_old_shape  202611030005_new_shape
   ```

   `renamed old new` は旧名を新名へ変えた移行、`removed old` は旧名の移行を取り除いた場合、`rewritten old new` は中身を作り直した移行の対応である。`rewritten` は旧名を先に、新名を後に書く。`db_ahead` の表示に旧名が出た場合は、その旧名を必要なら `renamed`・`removed`・`rewritten` の行に追加し、main で両方の DB の中身に対して同じ結果になる直しの移行を作って公開する。
6. 手元の clone で開発版の印を更新する前に `git fetch --tags --force` を実行し、`nightly` と main の先祖関係を最新にする。
