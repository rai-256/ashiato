# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
# 録画専用・前半（ハーネスの record-run が Windows Sandbox の中で走らせる。デスクトップ全体が撮られている）。
# CH37「異常終了の後の PC の収集アプリの起動を断らない」:
#   1. 手で起動すると、起動した窓に「収集を始めました。この窓を閉じても止まりません」が出る。収集するのは窓を持たない別のプロセス
#   2. 起動した窓を閉じても収集は続く（フォルダ「CH37 落ちる前」の記録が積まれる）
#   3. 動いている間にもう一度起動すると、2 つ目は収集を始めず「収集アプリはもう動いています」（窓に 1 行と通知が 1 回）
#   4. 収集のプロセスを強制終了する（落ちた。動いている印 last-seen.txt はそのまま残る）→ すぐに起動し直すと 15 秒以内に収集を始める
#      （前の版は印が 150 秒より新しいうちは黙って断っていた）。フォルダ「CH37 起こし直した後」の記録が積まれる
#   5. `stop` で止めると「止めました」と出て、正しく止めた印 clean-stop.txt が残り、収集のプロセスはいなくなる
# Sandbox の網は切ってあるので記録は送れずに積まれ、閉じた後に tools/record-env.sh after-windows がサーバへ送る。
# 後半（ch37-result.rec.ts）が、落ちる前と起こし直した後の 2 つの記録を 1 日の画面で見せる。
# **定期起動のタスクの登録は撮らない**: 録画の収集アプリは設定を環境変数から読むので、タスクを登録しない
# （schedule::task_to_register。開発と試験の起動は利用者のタスクを作らない）。登録・定期起動から戻る・`stop` の後は戻らないは
# tests/runtime_windows.rs と ch37_schedule.rs（Windows の CI の collector-windows-runtime）が見る。
#
# 失敗は throw（ハーネスの runner.ps1 が result.json に書く）。工程の見出しは Show-RecCaption（下端の帯。前景は取らない）。
$ErrorActionPreference = 'Stop'
$work = $env:REC_WORK
$state = $env:ASHIATO_STATE_DIR
$hold = 6
$exe = Join-Path $env:REC_PAYLOAD 'ashiato-collector-windows.exe'
$log = Join-Path $state 'collector.log'
$outbox = Join-Path $state 'outbox.jsonl'
$lastSeen = Join-Path $state 'last-seen.txt'
$cleanStop = Join-Path $state 'clean-stop.txt'
$before = 'CH37 落ちる前'
$after = 'CH37 起こし直した後'
$sh = New-Object -ComObject WScript.Shell

function Wait-Until([scriptblock]$Check, [string]$Message, [int]$Tries = 60) {
  for ($i = 0; $i -lt $Tries; $i++) { if (& $Check) { return }; Start-Sleep -Milliseconds 500 }
  throw $Message
}

# 収集のプロセス（窓を持たない）。起こした側（窓の中の 1 つ目）は結果を出すとすぐ終わるので、
# 落ち着いた後に同じ名前で動いているのは収集のプロセスだけ（Sandbox では Win32_Process の CommandLine で選べなかった。2026-12-09 実測）
function Get-Collectors {
  return @(Get-Process -Name 'ashiato-collector-windows' -ErrorAction SilentlyContinue)
}

function Count-Log([string]$Kind) {
  if (-not (Test-Path $log)) { return 0 }
  return @(Select-String -Path $log -Pattern "kind=$Kind source=" -SimpleMatch).Count
}

# 本人が手で起動する形: 見える窓（PowerShell）で引数なしに収集アプリを起こす。窓は閉じずに残し、出た 1 行を見せる
function Open-LaunchWindow([string]$Title, [string]$Arguments = '') {
  # 先頭の空行は、上端に重なる見出しの帯の下へ出力をずらすため
  $cmd = "`$Host.UI.RawUI.WindowTitle = '$Title'; 1..5 | ForEach-Object { Write-Host '' }; & '$exe' $Arguments; Write-Host ''; Write-Host '（終了コード ' `$LASTEXITCODE '）'"
  $encoded = [Convert]::ToBase64String([System.Text.Encoding]::Unicode.GetBytes($cmd))
  $p = Start-Process powershell.exe -PassThru -ArgumentList @('-NoProfile', '-NoExit', '-EncodedCommand', $encoded)
  # 窓が出たかは題名で見る（AppActivate は起こした窓が自分で前景を取った後だと false を返すことがある。2026-12-09 実測）
  Wait-Until { $p.Refresh(); ($p.MainWindowTitle -eq $Title) -or $sh.AppActivate($Title) } "「$Title」の窓が出ない"
  return $p
}

function Close-Window($p) {
  Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
  Start-Sleep -Seconds 1
}

function Open-Folder([string]$Name) {
  $dir = Join-Path $work $Name
  New-Item -ItemType Directory -Path $dir -Force | Out-Null
  [System.IO.File]::WriteAllText((Join-Path $dir 'CH37 の録画.txt'), "この窓を前景に置いている間は、エクスプローラーの記録が 1 件。", (New-Object System.Text.UTF8Encoding($true)))
  Start-Process explorer.exe -ArgumentList "`"$dir`""
  Wait-Until { $sh.AppActivate($Name) } "「$Name」の窓を前景にできない"
  Start-Sleep -Seconds $hold
  # 前景を移して記録を閉じる（未送信に積まれる）
  Start-Process 'ms-actioncenter:' -ErrorAction SilentlyContinue
  Start-Sleep -Seconds 2
  $sh.SendKeys('{ESC}')
  Wait-Until { (Test-Path $outbox) -and ((Get-Content $outbox -Raw -Encoding UTF8) -like "*$Name*") } "未送信に「$Name」が無い（$outbox）"
  (New-Object -ComObject Shell.Application).Windows() | Where-Object { $_.LocationName -eq $Name } | ForEach-Object { $_.Quit() }
}

New-Item -ItemType Directory -Path $state -Force | Out-Null

Show-RecCaption '1. 収集アプリを手で起動する（窓に結果が 1 行出る。収集するのは窓を持たない別のプロセス）'
$w1 = Open-LaunchWindow 'CH37 1 回目の起動'
Wait-Until { (Count-Log 'started') -ge 1 } "収集を始めない（$log）"
Wait-Until { (Get-Collectors).Count -eq 1 } "窓を持たない収集のプロセスが 1 つでない（$((Get-Collectors).Count) つ）"
Start-Sleep -Seconds $hold

Show-RecCaption '2. 起動した窓を閉じても、収集は止まらない'
Close-Window $w1
Start-Sleep -Seconds 2
if ((Get-Collectors).Count -ne 1) { throw '起動した窓を閉じたら収集のプロセスが止まった' }
Open-Folder $before

Show-RecCaption '3. 動いている間にもう一度起動する →「収集アプリはもう動いています」（窓と通知）。2 つ目は収集しない'
$refused = Count-Log 'already_running'
$w2 = Open-LaunchWindow 'CH37 2 回目の起動'
Wait-Until { (Count-Log 'already_running') -gt $refused } "2 つ目の起動が断られない（$log）"
Start-Sleep -Seconds $hold
if ((Get-Collectors).Count -ne 1) { throw "収集のプロセスが $((Get-Collectors).Count) つ（2 つ目が収集を始めた）" }
Close-Window $w2

Show-RecCaption '4. 収集のプロセスを強制終了する（落ちた。動いている印 last-seen.txt は残る）'
$dead = (Get-Collectors)[0]
Stop-Process -Id $dead.Id -Force
Wait-Until { (Get-Collectors).Count -eq 0 } '収集のプロセスが止まらない'
if (-not (Test-Path $lastSeen)) { throw "動いている印が無い（$lastSeen）。落ちた直後の形になっていない" }
$age = ((Get-Date) - (Get-Item $lastSeen).LastWriteTime).TotalSeconds
Show-RecCaption ("4. 印は {0:N0} 秒前のまま（前の版はこれが 150 秒より新しいうちは黙って断っていた）" -f $age)
Start-Sleep -Seconds 3

Show-RecCaption '5. すぐに起動し直す → 15 秒以内に収集を始める'
$started = Count-Log 'started'
$t0 = Get-Date
$w3 = Open-LaunchWindow 'CH37 落ちた直後の起動'
Wait-Until { (Count-Log 'started') -gt $started } "落ちた直後の起動で収集を始めない（$log）" 30
$took = ((Get-Date) - $t0).TotalSeconds
if ($took -gt 15) { throw ("落ちた直後の起動で収集を始めるまで {0:N1} 秒（15 秒以内のはず）" -f $took) }
Wait-Until { (Get-Collectors).Count -eq 1 } "起こし直した後の収集のプロセスが 1 つでない（$((Get-Collectors).Count) つ）"
Show-RecCaption ("5. {0:N1} 秒で収集を始めた" -f $took)
Start-Sleep -Seconds $hold
Close-Window $w3
Open-Folder $after

Show-RecCaption '6. stop で止める →「止めました」。正しく止めた印が残り、収集のプロセスはいなくなる'
if (Test-Path $cleanStop) { throw "止める前から正しく止めた印がある（$cleanStop）" }
$w4 = Open-LaunchWindow 'CH37 stop' 'stop'
Wait-Until { (Get-Collectors).Count -eq 0 } '`stop` で収集のプロセスが止まらない'
Wait-Until { Test-Path $cleanStop } "正しく止めた印が無い（$cleanStop）"
Start-Sleep -Seconds $hold
Close-Window $w4
if (Select-String -Path $log -Pattern $before -SimpleMatch -Quiet) { throw 'ログに窓の題名が出ている' }

Show-RecCaption '7. この後、積んだ記録を録画用のサーバへ渡して 1 日の画面で見る'
Start-Sleep -Seconds 4
Show-RecCaption ''
