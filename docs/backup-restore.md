# バックアップの組から手で戻す

毎日と毎週のバックアップ（ST30）の組から、DB・原本の置き場・書庫の写しの置き場を、その組を取った時点の中身に戻す手順です。戻す命令ができるまでは、この手順を手で打ちます。**拠点外の写しから戻せるかどうかだけなら、画面の設定の「バックアップ」の「戻せるか試す」で確かめられます**（いまの記録には触りません）。**保管先か暗号化の鍵を替えたら、前の試しの結果は数えません。** 新しい保管先へ初めて送れた時に、画面の帯と携帯・PC の通知でもう一度促すので、新しい紙の鍵で試してください。手順 2〜6・8・9 の PowerShell と手順 5 の台本は、このページから取り出したものを、サーバか配る形かこのページが変わるたびに CI の Windows でそのまま打ち、記録の件数・原本・書庫の写しが組を取った時点と合うこと、戻した後の権限、サービスが次の組を取れることまで確かめます（`tools/release/restore-install.sh`。手順 1 と手順 7 の `repair` は同じ働きの命令で、`backup-dir` での選び直しは別の試験で確かめます。台本は Git Bash で打ちます）。管理者の端末から開いた WSL で打つ形と、本物の外付けのドライブは確かめていません。

## 戻る前に知ること

- **本文ごと消した記録の本文が戻ります。** 組を取った後に本文ごと消した記録は、本文が戻り、その消去の行は戻りません（ST23 C9）。消し直すものは、戻す前に控えてください。
- **組を取った後の書き出しは、書き出しの台帳に戻りません**（ST33 R23）。書き出したファイルは残りますが、台帳には載っていない状態になります。
- **「衛星に出さない」の印も、組を取った時点に戻ります。** 組を取った後に印を付けた記録は印なしに戻り、承認した衛星（AI を含む）が読めるようになります。後で付けた印を覚えているなら、サーバを起こした後、衛星が読む前に付け直してください（戻す前の DB を残していれば、そこに印の台帳があります）。
- 組を取った後に受け取った記録・原本・書庫の写しは戻りません。収集アプリは、送り終えた記録を送り直しません。
- 組に設定のファイルと合言葉は入っていません。`settings\server.json` はいまのものを使います。
- 組を取った時と同じ版のサーバで戻すことを前提にします。DB の大きい版（17）が違うと戻せません。組を取った後に版を上げていた場合の戻し方は、まだ決めていません（ST32）。

## 拠点外の写しを開くために紙に書くもの

紙には、拠点外の鍵、保管機器の置き場所、PC なしで機器に入る手立て（機器のコンソールまたは別の管理端末への接続方法）を書きます。紙は保管機器と別の場所に置き、失った場合は保管機器の管理者から鍵を復旧できないため、残っている別の紙または保管庫を使える管理端末を先に確認します。鍵が無ければ暗号化した組は開けません。

火事などで PC が無いときは、次のどちらかで写しを開きます。

1. 紙を持って保管機器のコンソール（またはPCなしで入れる管理端末）から `rest-server` の保管庫を確認し、別の PC に restic と鍵を渡して取得する。
2. 紙と外付けディスクを別の PC に持ち、保管機器の URL と鍵で同梱の `restic` を使って取得する。

### 拠点外の最新の写しを、別の場所へ取り出す

いまの記録には触らず、空のフォルダへ取り出します。**管理者の PowerShell** で行い、使い終わったら取り出したフォルダを消します。別の PC でも、サーバの Windows の zip を開けば同じ道具（`restic\restic.exe` と `pgsql\bin`）が入っています。保管機器の私設網につながっていて、写しがまるごと入る空きが要ります。

```powershell
$app = "C:\Program Files\ashiato"          # 別の PC では、zip を開いたフォルダ
$out = "D:\ashiato-restore"                # 空のフォルダ（いまの状態の置き場の中にしない）
New-Item -ItemType Directory $out | Out-Null
icacls $out /inheritance:r /grant:r "*S-1-5-32-544:(OI)(CI)F" "*S-1-5-18:(OI)(CI)F" | Out-Null   # 記録の全部が入るので、先に閉じる
$env:RESTIC_REST_USERNAME = "ashiato"
$env:RESTIC_REST_PASSWORD = Read-Host "rest-server のパスワード"
$repo = "rest:https://保管機器の名前/ashiato/"
& "$app\restic\restic.exe" -r $repo restore latest --tag full --target $out --verify
Remove-Item Env:RESTIC_REST_PASSWORD
```

`enter password for repository` と聞かれたら、紙に書いた鍵を打ちます。`wrong password or no key found` と出たら、その紙はこの保管庫の鍵ではありません。

**`--tag full` を外さないでください。** 保管庫には、送っている途中の区切りの写し（印 `part`）もあり、外すと一部のファイルしか無い写しを「最新」として取り出すことがあります。

rest-server のパスワードは紙に書かない決まりなので（[install.md](install.md)）、パスワード管理器を PC の外からも開けることが前提です。開けなければ、上の 1（機器のコンソール）で取り出します。

取り出した組は、`$out` の下に、送ったときの場所の並びのまま入ります。拠点外へ送るのは完全の組だけなので、ほかの組と組み直さずに、DB の写しが欠けていないかを確かめられます。

```powershell
$db = (Get-ChildItem $out -Recurse -Filter backup_manifest | Select-Object -First 1).DirectoryName
& "$app\pgsql\bin\pg_verifybackup.exe" $db
```

`backup successfully verified` と出れば、DB の写しは揃っています。この取り出しと確かめは、Linux の `restic`・`rest-server`・PostgreSQL 17 と偽データで確かめました（2026-12-27）。Windows では、同じ道具と同じ引数を CI の Windows のサービスから走らせて確かめています（画面の「戻せるか試す」の試験）。ここに書いた PowerShell の命令そのものは、Windows ではまだ打っていません。

状態 API に `repo_mismatch` が出ているときは、`docs/install.md` の「紙に書くもの」の手順で原因を見分けます。元の保管庫が見えない間に `offsite-repo new` を走らせた後でなければ、サーバの鍵が保管庫を作った紙と違います。そのときは保管庫を作り直さず、保管庫を作った紙を `offsite-key enter` で入れ直します。

拠点内の暗号化した組は、先に `ashiato-setup.exe backup-decrypt <組> <出力>` で解いてから、このページの ST30 の手順で組を組み直します。紙を失った場合は鍵を推測したり作り直したりせず、別の保管場所にある紙を探します。鍵が無ければ復号できません。

## 場所

| | 正式版 | 開発版 |
|---|---|---|
| 状態の置き場 | `C:\ProgramData\ashiato` | `C:\ProgramData\ashiato-dev` |
| プログラムの置き場 | `C:\Program Files\ashiato` | `C:\Program Files\ashiato-dev` |
| サービス（サーバ / DB） | `ashiato-server` / `ashiato-db` | `ashiato-server-dev` / `ashiato-db-dev` |
| 既定の組の置き場 | `C:\ProgramData\ashiato\backups\sets` | `C:\ProgramData\ashiato-dev\backups\sets-dev` |
| 選んだ組の置き場 | `<選んだフォルダ>\ashiato-backups\sets` | `<選んだフォルダ>\ashiato-backups\sets-dev` |
| 戻した印 | `backups\restored` | `backups\restored-dev` |

DB の置き場は状態の置き場の `db\17`、原本の置き場は `media`、書庫の写しの置き場は `archive-copies` です（`settings\server.json` の `ASHIATO_MEDIA_DIR`・`ASHIATO_ARCHIVE_COPY_DIR` で変えていれば、その場所）。以下は正式版の場所で書きます。

要るもの:

- 管理者の PowerShell（インストールした本人の利用者で開く）
- このリポジトリの `tools/backup-restore-files.sh` と、それを走らせる bash と Python 3（管理者の端末から開いた WSL、または Git Bash。Python の名前が `python3` でなければ環境変数 `PYTHON` で指す）。WSL で外付けのドライブが見えないときは `sudo mount -t drvfs E: /mnt/e` のように繋ぎます
- 戻す前のものを残したまま組み直すので、DB と原本と書庫の写しがもう 1 つずつ入る空き

## 1. 戻す組を選ぶ

**既定の置き場と選んだ置き場の両方を見ます。** 選んだ置き場に届かなかった回は、既定の置き場に取られています。前に別のフォルダを選んでいた場合は、そのフォルダにも組が残っています。選んだフォルダは `settings\server.json` の `ASHIATO_BACKUP_CHOSEN_DIR` で分かります。

組のフォルダの名前は `<取った時刻（UTC）>-<full か incr>` です。`manifest.json` がある組だけが使えます（`.part` の付くものは書きかけです）。増分の組は同じ置き場の前の組に依り、**1 つの鎖（完全とそれに続く増分）は 1 つの置き場の中で閉じます**。別の置き場の組を混ぜないでください。

戻す組を決めたら、依る組を当てる順（完全から）に出します（WSL の例）。

```bash
tools/backup-restore-files.sh --chain /mnt/c/ProgramData/ashiato/backups/sets/20261103T170000Z-incr
```

依る組が置き場に無ければ、無い組の名前を示して止まります。その場合は、より前の組か、もう一方の置き場の組を選び直してください。

## 2. 場所を決めて、サービスを止める

**ここから手順 6 まで、管理者の PowerShell の同じ窓で、上から順に打ちます。** どれかがエラーを出したら、次へ進まずに原因を直します。**窓を開き直したら、手順 2 の 1 つ目の枠と手順 3 の 1 つ目の枠の変数の行をもう一度打ちます。** 途中で PC が起き直したら、サービスも自動で起きています。`Stop-Service` の 2 行を打ち直してから、止まった手順の続きを打ちます。手順 5 の台本が成功した後で、3 つの入れ替えを終えていなかったなら、戻した印ももう一度見ます（起きたサーバが組を取ると消えます。台本は成功しているので、このときだけは手順 9 の `New-Item` の行で置き直して構いません）。途中でやめるときは手順 9 で元に戻せます。最初に、戻す組に合わせて次を決めます。`$chain` には、手順 1 で出た名前を出た順に全部並べます（完全だけを戻すなら 1 つ）。

```powershell
$state = "C:\ProgramData\ashiato"
$program = "C:\Program Files\ashiato"
$media = "$state\media"
$copies = "$state\archive-copies"
$sets = "$state\backups\sets"
$chain = "20261101T170000Z-full", "20261102T170000Z-incr", "20261103T170000Z-incr"
```

選んだ置き場の組を戻すなら、`$sets` をその場所にします（例: `"E:\keep\ashiato-backups\sets"`）。開発版は、上の表の場所とサービスの名前に読み替えます。

**原本と書庫の写しの置き場を変えていないかを見ます。** 変えているのに既定の場所へ戻すと、サーバが読まない場所に戻り、成功したように見えます。

```powershell
Get-Content "$state\settings\server.json" -Raw -Encoding UTF8 | ConvertFrom-Json | Format-List ASHIATO_MEDIA_DIR, ASHIATO_ARCHIVE_COPY_DIR
```

どちらも空なら、上の枠のままです。値が出たら、`$media`（1 つ目）と `$copies`（2 つ目）をその場所に替えて打ち直し、手順 5 の台本の 2 つの出力も同じ場所に `.restored` を付けたものに替えます。

**前の復元の残りが無いことを見ます。** 残ったまま進むと、手順 9 で帰るときに、今の記録が前の復元の時の古い記録に替わります。

```powershell
foreach ($path in "$state\db\17", $media, $copies) {
  foreach ($old in "$path.before-restore", "$path.restored") {
    if (Test-Path $old) { throw "前の復元の残りがある: $old" }
  }
}
```

`前の復元の残りがある` と出たら、先へ進みません。**今回の復元の途中のもの（PC が起き直したなど）なら、消さずに、止まった手順から続けます**（入れ替えの途中なら、それが今の記録です）。前の復元のもので、中身が要らないと確かめたものは「後始末」の消し方で消し、分からないものは、状態の置き場の外の、普段の権限では開けない場所へ移します（移すときも「後始末」と同じく、そのフォルダだけを対象に所有権を取り、管理者の権限を足してからです）。

何も出なければ、サービスを止めます。

```powershell
Stop-Service ashiato-server
Stop-Service ashiato-db
Get-Service ashiato-server, ashiato-db
```

どちらも `Stopped` になったことを確かめます。

## 3. 一時の書きの権限を足し、戻す先を閉じた形で作る

状態の置き場の根は、管理者にも書けない権限になっています。戻す間だけ、根に管理者の群（`S-1-5-32-544`）の権限を足します（手順 6 で必ず外します）。**DB の置き場に足す管理者と SYSTEM の権限は、外さずに残します。**

```powershell
$admins = "*S-1-5-32-544:(OI)(CI)F"
$system = "*S-1-5-18:(OI)(CI)F"
icacls $state /grant $admins
icacls "$state\db" /grant $admins $system
```

原本と書庫の写しを戻す先は、中身を入れる前に、サーバのサービスと管理者だけが開ける形で作ります。入れてから閉じると、その間は普段の権限のプログラムにも読めます。

```powershell
foreach ($path in $media, $copies) {
  New-Item -ItemType Directory "$path.restored"
  icacls "$path.restored" /inheritance:r /grant:r "NT SERVICE\ashiato-server:(OI)(CI)M" $admins $system
}
```

## 4. DB を組み直す

```powershell
$databases = $chain | ForEach-Object { "$sets\$_\db" }
& "$program\pgsql\bin\pg_combinebackup.exe" $databases -o "$state\db\17.restored"
& "$program\pgsql\bin\pg_verifybackup.exe" "$state\db\17.restored"
```

依る組が欠けていると、`pg_combinebackup` は組み直さずに断ります。`backup successfully verified` と出たら次へ進みます。**ここではまだ入れ替えません。** DB だけを入れ替えたところで PC が再起動すると、サービスは自動で起きるので、戻した DB と戻す前の原本が混ざったまま動きます。

## 5. 原本と書庫の写しを組み直し、3 つをまとめて入れ替える

ここだけは、管理者の端末から開いた WSL か Git Bash で打ちます（下は WSL の例。Git Bash では `/mnt/c/` を `C:/` にします）。**渡すのは、戻したい時点の組（手順 1 で出た並びの最後）のフォルダ 1 つだけです**（依る組は台本が同じ置き場から辿ります。手順 4 のように並べて渡しません）。引数は、組のフォルダ・原本の出力・書庫の写しの出力・状態の置き場の順です（開発版は先頭に `--dev` を付けます）。出力は手順 3 で作った空のフォルダです。

```bash
tools/backup-restore-files.sh \
  /mnt/c/ProgramData/ashiato/backups/sets/20261103T170000Z-incr \
  /mnt/c/ProgramData/ashiato/media.restored \
  /mnt/c/ProgramData/ashiato/archive-copies.restored \
  /mnt/c/ProgramData/ashiato
```

この台本は、完全の組から順に目録を当てて組み直します。依る組が置き場に無ければ先へ進まず、増分の組で消えたファイルとして載ったものは戻しません。組み直した中身が目録と合うことを確かめてから、**最後に戻した印 `backups\restored`（開発版は `backups\restored-dev`）を状態の置き場に置きます**。

台本が成功を出さずに止まったときは、サービスを起こさず、**戻した印も手で作らず**に原因を直し、出力のフォルダの**中身だけ**を消してこの手順をやり直します（フォルダごと消すと、手順 3 で閉じた権限も消えます）。

**戻した印を必ず確かめてください。** PowerShell の窓に戻り、次が `True` であることを見ます。

```powershell
Test-Path "$state\backups\restored"
```

`True` でなければ、台本が途中で止まっています（中身が目録と合うかを確かめ終えていません）。印だけを作って先へ進まず、この手順 5 の台本からやり直します。印があると、**戻した後の最初の回は完全のバックアップになります**。印が無いまま戻すと、次の増分が戻す前と分かれた歴史に積まれ、気づかないまま組み直せてしまいます。印はサーバが次の組を取れたときに消します。

`True` なら、DB・原本・書庫の写しをまとめて入れ替えます。いまのものは消さずに、名前に `.before-restore` を付けて残します（まだ無いものは飛ばします）。途中で止まったら、原因を直して同じ枠をもう一度打てば、残りだけを入れ替えます。

```powershell
foreach ($path in "$state\db\17", $media, $copies) {
  $name = Split-Path $path -Leaf
  if (Test-Path "$path.restored") {
    if (Test-Path $path) { Rename-Item $path "$name.before-restore" }
    Rename-Item "$path.restored" $name
  }
}
foreach ($path in "$state\db\17", $media, $copies) {
  if ((Test-Path "$path.restored") -or -not (Test-Path $path)) { throw "入れ替わっていない: $path" }
}
Get-Item "$state\db\17*", "$media*", "$copies*"
```

`入れ替わっていない` と出ず、元からあったものに `.before-restore` の付いたフォルダが 1 つずつ並ぶことを確かめます。

## 6. 持ち主をそろえ、一時の権限を外して、サービスを開始する

戻したファイルの持ち主は、打った利用者になっています。持ち主は普段の権限でもファイルの権限を書き換えられるので、管理者の群に替えます。その後で、根に足した権限を外します。

```powershell
foreach ($path in "$state\db\17", $media, $copies) {
  icacls $path /setowner "*S-1-5-32-544" /T /L /Q
}
icacls $state /remove:g "*S-1-5-32-544"
Start-Service ashiato-db
Start-Service ashiato-server
```

`http://127.0.0.1:18700/healthz`（開発版は 18701）が `ok` を返し、画面にログインして記録が見えることを確かめます。書庫の確認待ちのうち写しが無いもの（DB を写した後に消えたもの）は、状態に数が出て、確認待ちは残ります。起きたら手順 8 へ進みます。

## 7. サーバが DB に繋げないとき: `repair` で設定を揃え直す

DB を戻すと、DB の役割の合言葉は組を取ったときのものになります。その後に合言葉が変わっていると、サーバは繋げません（`C:\ProgramData\ashiato\logs\server` で確かめます）。`repair` は設定のファイルがあると断るので、`server.json` を退けてから走らせます。

```powershell
Rename-Item "C:\ProgramData\ashiato\settings\server.json" "server.json.before-restore"
& "C:\Program Files\ashiato\ashiato-setup.exe" repair
```

名前を変えるのを断られたら、設定のフォルダを管理者が開けない前の版です。手順 3 の `icacls $state /grant $admins` で根に権限を足し、名前を変えた後に、手順 6 の `icacls $state /remove:g "*S-1-5-32-544"` で外します。

`repair` の前に、手順 6 で根の権限を外したことを確かめてください（残っていると、`repair` が本人を 1 人に決められずに止まります）。`repair` は DB の役割の合言葉と設定を作り直します。記録は変えません（[install.md](install.md) の「秘密が欠けて止まったとき」）。

**`repair` が作り直した設定は、組の置き場が既定に戻ります。** 別のフォルダを選んでいた場合は、`backup-dir` で選び直します（渡すのは `ashiato-backups` の親の、選んだフォルダです）。

```powershell
& "C:\Program Files\ashiato\ashiato-setup.exe" backup-dir "E:\選んだフォルダ"
```

`server.json` に手で足していた鍵（原本の置き場の変更など）があれば、退けたファイルと見比べてください。退けたファイルには前の秘密が入っているので、確かめたら消します。

## 8. インストーラを走らせ直し、携帯と PC を確かめる

`repair` を走らせなかったときは、同じ版のインストーラを 1 回走らせ直します。本番の様子だけを読む役割（`tools/prod-status.py`）の合言葉も組を取ったときのものに戻っているので、走らせ直して揃えます。`repair` を走らせた場合は揃っています。

```powershell
& "C:\Program Files\ashiato\ashiato-setup.exe" install
```

携帯と PC の収集アプリから送れることを確かめます。`repair` を走らせた場合は、画面の合言葉と収集アプリの合言葉（`API_TOKEN`）が新しくなっています。画面の「収集アプリの設定」から文字列を作り直し、使っているすべての携帯と PC に貼り直します（[collector-setup.md](collector-setup.md)）。

## 9. 途中でやめて、戻す前に帰る

手順 5 の台本が通らない、起こしてみたら違う組だった、というときは、戻す前の DB・原本・書庫の写しに帰れます（`.before-restore` を消していない間だけです）。

- **この枠は、今回の手順 5 で入れ替えを始めた後にだけ打ちます。** 入れ替えを始める前にやめるなら、手順 6 の `icacls $state /remove:g` の行と `Start-Service` の 2 行だけを打ちます。
- **戻した後に受け取った記録と原本は、帰った先にはありません。** 名前に `.restored` を付けたフォルダにだけ残ります。収集アプリは、送り終えたものを送り直しません。

管理者の PowerShell で、手順 2 の 1 つ目の枠を打ってから打ちます。

```powershell
Stop-Service ashiato-server
Stop-Service ashiato-db
icacls $state /grant "*S-1-5-32-544:(OI)(CI)F"
foreach ($path in "$state\db\17", $media, $copies) {
  $name = Split-Path $path -Leaf
  if (Test-Path "$path.before-restore") {
    if (Test-Path $path) { Rename-Item $path "$name.restored" }
    Rename-Item "$path.before-restore" $name
  }
}
foreach ($path in "$state\db\17", $media, $copies) {
  if ((Test-Path "$path.before-restore") -or -not (Test-Path $path)) { throw "帰り終えていない: $path" }
}
New-Item -ItemType File -Force "$state\backups\restored"
```

`帰り終えていない` と出たら、原因を直して同じ枠をもう一度打ちます（残りだけを戻します）。最後の行は、帰った後の最初の回も完全のバックアップにする印です（開発版は `backups\restored-dev`）。手順 5 の台本が失敗したときに印を手で作ってはいけない決まりは、組み直しが済んだと偽らないためのもので、ここでは当てはまりません。

その後、**手順 6 の枠を必ず打ちます**（根に足した権限を外し、サービスを起こします）。手順 7 か 8 を打った後に帰ったときは、DB の合言葉も前に戻っています。サーバが繋げなければ手順 7 を（退けた `server.json.before-restore` があれば、先に別の名前に変えます）、繋げれば手順 8 を、もう一度打ちます。

残った `.restored` は、復元をやり直す前に片付けます。**消すと、戻した後に受け取った記録と原本は失われます。** 要るなら消さずに、手順 2 で書いたとおり別の場所へ移します。

## 後始末

数日使って問題が無いことと、新しい完全のバックアップが取れたことを確かめてから、`db\17.before-restore`・`media.before-restore`・`archive-copies.before-restore` を消します。どれも記録そのものが入っています。消し方は [install.md](install.md) の「消す」と同じく、対象のフォルダを限定して所有権を取ってから消します。
