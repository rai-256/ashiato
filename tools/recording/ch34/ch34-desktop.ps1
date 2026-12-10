# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-ashiato-play-services
# 録画専用・前半（ハーネスの record-run が Windows Sandbox の中で走らせる。デスクトップ全体が撮られている）。
# CH34「送信を本文のバイト数で切る」: 取り込み口の上限（2 MiB。docs/contracts/ingest-limits.json）を 1 件で超える記録が
# 未送信の先頭にあっても、収集アプリはそれに送らない印を付けて PC に残し（捨てない・切り詰めない）、後ろの記録を送る。
# 印を新しく付けた契機で 1 回だけ「送れない大きな記録があります」の通知を出す。
#
# **送り先は Sandbox の中に立てる。** Sandbox の網は切ってあり、録画用のサーバには届かない。ここでは loopback に小さな偽のサーバを立て、
# 収集アプリの接続先をそこへ向ける: `GET /contract` は `{"contract_version":1}`、POST（/ingest・/heartbeat）は全件を受け付けた答え。
# 大きな 1 件は、収集アプリが集めた 1 行を写して原文を 2.2 MB に膨らませ、識別子を新しくしたもの（未送信の先頭に置く）。
# 印を付ける判定は送る前に本文のバイト数で決まるので、偽のサーバに大きな 1 件は届かない（届いたら失敗にする）。
# 偽のサーバが受け付けた記録は、閉じた後に tools/record-env.sh after-windows が録画用のサーバへ送れるよう、最後に未送信へ戻す
# （大きな 1 件は戻さない。録画用のサーバへ送ると 413 で after-windows が落ちる）。後半（ch34-result.rec.ts）は、
# 後ろの記録（フォルダ「メモ CH34」）が 1 日の画面に届いたところを見せる。
# 通知を出したことは収集アプリの置き場（too-large-notice.json の notified）とログ（send_too_large_held）でも確かめる。
#
# 失敗は throw（ハーネスの runner.ps1 が result.json に書く）。工程の見出しは Show-RecCaption（下端の帯。前景は取らない）。
$ErrorActionPreference = 'Stop'
$work = $env:REC_WORK
$state = $env:ASHIATO_STATE_DIR
$hold = 6
$port = 18791
$received = Join-Path $work 'received.txt'
$outbox = Join-Path $state 'outbox.jsonl'
$notice = Join-Path $state 'too-large-notice.json'
$log = Join-Path $state 'collector.log'
$exe = Join-Path $env:REC_PAYLOAD 'ashiato-collector-windows.exe'
$utf8 = New-Object System.Text.UTF8Encoding($false)
# 2 MiB（2,097,152 バイト）を確実に超える原文の長さ
$hugeRaw = 2200000

function Wait-Until([scriptblock]$Check, [string]$Message, [int]$Tries = 60) {
  for ($i = 0; $i -lt $Tries; $i++) { if (& $Check) { return }; Start-Sleep -Milliseconds 500 }
  throw $Message
}

function Start-Collector {
  # 収集のプロセスをこの台本から直に起こす（CH37 から、引数なしの起動は窓を持たない別のプロセスを起こしてすぐ終わる。止めるのに PID が要る）
  $p = Start-Process $exe -ArgumentList '--collect' -PassThru -WindowStyle Hidden
  Start-Sleep -Seconds 2
  if ($p.HasExited) { throw "収集アプリがすぐ終わった（rc=$($p.ExitCode)。$log）" }
  return $p
}

function Stop-Collector($p) {
  Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
  Start-Sleep -Seconds 1
  # 止めた収集アプリの「動いている印」を消す。印が新しいうちは二重起動とみなして起動しない（2 分半ほど）。
  # 止めたのはこの台本なので、もう 1 つは動いていない
  Remove-Item (Join-Path $state 'last-seen.txt') -Force -ErrorAction SilentlyContinue
}

function Read-Lines {
  if (-not (Test-Path $outbox)) { return @() }
  return @([System.IO.File]::ReadAllLines($outbox, $utf8) | Where-Object { $_.Trim() })
}

function Get-RowId([string]$line) {
  if ($line -match '^\{"id":"([0-9a-f-]{36})"') { return $Matches[1] }
  throw "未送信の行の先頭に識別子が無い: $($line.Substring(0, [Math]::Min(80, $line.Length)))"
}

# 偽のサーバ（TcpListener。HttpListener は URL の予約が要る）。本文は ASCII で読む（バイト数と文字数が一致する）。
# POST の本文は received.txt に 1 行ずつ足し、件数ぶんの「受け付けた」を返す
$server = Start-Job -ArgumentList $port, $received -ScriptBlock {
  param($port, $received)
  $listener = [System.Net.Sockets.TcpListener]::new([System.Net.IPAddress]::Loopback, $port)
  $listener.Start()
  while ($true) {
    $client = $listener.AcceptTcpClient()
    try {
      $stream = $client.GetStream()
      $reader = New-Object System.IO.StreamReader($stream, [System.Text.Encoding]::ASCII)
      $first = ($reader.ReadLine() -split ' ')
      $method = $first[0]; $path = $first[1]
      $len = 0
      while ($line = $reader.ReadLine()) { if ($line -match '^(?i)content-length:\s*(\d+)') { $len = [int]$Matches[1] } }
      $body = ''
      if ($len -gt 0) {
        $buf = New-Object char[] $len
        $got = 0
        while ($got -lt $len) {
          $n = $reader.Read($buf, $got, $len - $got)
          if ($n -le 0) { break }
          $got += $n
        }
        $body = New-Object string($buf, 0, $got)
      }
      if ($method -eq 'GET' -and $path -like '/contract*') { $status = '200 OK'; $out = '{"contract_version":1}' }
      elseif ($method -eq 'POST') {
        [System.IO.File]::AppendAllText($received, "$path $len $body`n")
        $items = $body | ConvertFrom-Json
        $count = @($items).Count
        if ($items -is [array]) { $count = $items.Count }
        $status = '200 OK'
        $out = '[' + ((1..$count | ForEach-Object { '{"accepted":true}' }) -join ',') + ']'
      }
      else { $status = '404 Not Found'; $out = '' }
      $bytes = [System.Text.Encoding]::UTF8.GetBytes($out)
      $head = [System.Text.Encoding]::ASCII.GetBytes(
        "HTTP/1.1 $status`r`nContent-Type: application/json`r`nContent-Length: $($bytes.Length)`r`nConnection: close`r`n`r`n")
      $stream.Write($head, 0, $head.Length)
      $stream.Write($bytes, 0, $bytes.Length)
      $stream.Flush()
    } catch {
    } finally {
      $client.Close()
    }
  }
}
Start-Sleep -Seconds 3
if ($server.State -ne 'Running') { throw "偽のサーバが立たない: $(Receive-Job $server 2>&1)" }
$env:ASHIATO_BASE_URL = "http://127.0.0.1:$port"

$memo = Join-Path $work 'メモ CH34'
New-Item -ItemType Directory -Path $memo -Force | Out-Null
[System.IO.File]::WriteAllText((Join-Path $memo 'CH34 の録画.txt'), "この窓を前景に置いている間は、エクスプローラーの記録が 1 件。", (New-Object System.Text.UTF8Encoding($true)))

Show-RecCaption '1. PC の収集アプリを起こし、フォルダ「メモ CH34」を開く（記録が未送信に積まれる）'
$collector = Start-Collector
Start-Process explorer.exe -ArgumentList "`"$memo`""
$sh = New-Object -ComObject WScript.Shell
Wait-Until { $sh.AppActivate('メモ CH34') } '「メモ CH34」の窓を前景にできない'
Start-Sleep -Seconds $hold
# 前景を移して「メモ CH34」の記録を閉じる
Start-Process 'ms-actioncenter:' -ErrorAction SilentlyContinue
Start-Sleep -Seconds 2
$sh.SendKeys('{ESC}')
Wait-Until { (Read-Lines) -like '*メモ CH34*' } "未送信に「メモ CH34」が無い（$outbox）"
Stop-Collector $collector
# 同じ窓の記録が後で積まれ直さないよう閉じる
(New-Object -ComObject Shell.Application).Windows() | Where-Object { $_.LocationName -eq 'メモ CH34' } | ForEach-Object { $_.Quit() }

Show-RecCaption '2. 未送信の先頭に、1 件で取り込み口の上限（2 MiB）を超える記録を置く'
$rows = Read-Lines
$small = @($rows | ForEach-Object { Get-RowId $_ })
$hugeId = [guid]::NewGuid().ToString()
$huge = ([regex]'^\{"id":"[0-9a-f-]{36}"').Replace($rows[0], "{`"id`":`"$hugeId`"", 1)
$huge = ([regex]'"raw":"').Replace($huge, '"raw":"' + ('x' * $hugeRaw), 1)
if ($huge.Length -le 2097152) { throw "大きな記録が上限を超えていない（$($huge.Length) 文字）" }
[System.IO.File]::WriteAllLines($outbox, [string[]](@($huge) + $rows), $utf8)
Show-RecCaption "2. 未送信: 先頭に大きな 1 件（$([Math]::Round($huge.Length / 1MB, 1)) MB）、その後ろに $($small.Count) 件"
Start-Sleep -Seconds $hold

Show-RecCaption '3. 収集アプリを起こし直す。最初の送る契機で大きな 1 件に送らない印 →「送れない大きな記録があります」の通知'
$collector = Start-Collector
Wait-Until { (Test-Path $notice) -and ((Get-Content $notice -Raw -Encoding UTF8) -like "*$hugeId*") } "大きな記録を知らせた印が付かない（$notice）"
Start-Sleep -Seconds $hold

Show-RecCaption '4. 通知の一覧にも残っている（押しても画面は開かない）'
Start-Process 'ms-actioncenter:' -ErrorAction SilentlyContinue
Start-Sleep -Seconds $hold
$sh.SendKeys('{ESC}')

# 後ろの記録は送られた（偽のサーバが受け取り、未送信から無くなった）。大きな 1 件は送られず、未送信に残る
Wait-Until {
  $ids = @(Read-Lines | ForEach-Object { Get-RowId $_ })
  @($small | Where-Object { $ids -contains $_ }).Count -eq 0
} "後ろの記録が未送信から無くならない（$outbox）"
$got = [System.IO.File]::ReadAllText($received)
foreach ($id in $small) { if ($got -notlike "*$id*") { throw "後ろの記録 $id が送り先に届いていない" } }
if ($got -like "*$hugeId*") { throw '大きな 1 件が送り先へ送られた（送る前に印を付けるはず）' }
$left = @(Read-Lines | Where-Object { (Get-RowId $_) -eq $hugeId })
if ($left.Count -ne 1) { throw '大きな 1 件が未送信に残っていない（捨てない・切り詰めないはず）' }
if (-not (Select-String -Path $log -Pattern 'kind=send_too_large_held ' -SimpleMatch -Quiet)) { throw "ログに send_too_large_held が無い（$log）" }
if (Select-String -Path $log -Pattern 'xxxxxxxx' -SimpleMatch -Quiet) { throw 'ログに記録の中身が出ている' }
Show-RecCaption "5. 後ろの $($small.Count) 件は送れた。PC に残るのは大きな 1 件だけ（ログには件数とバイト数だけ）"
Start-Sleep -Seconds $hold

Stop-Collector $collector
Stop-Job $server -ErrorAction SilentlyContinue
Remove-Job $server -Force -ErrorAction SilentlyContinue
# 偽のサーバが受け付けた記録を、閉じた後に録画用のサーバへ送るため未送信へ戻す（大きな 1 件は除く）
$rest = @(Read-Lines | Where-Object { (Get-RowId $_) -ne $hugeId })
[System.IO.File]::WriteAllLines($outbox, [string[]]($rows + $rest), $utf8)
Show-RecCaption '6. この後、送れた記録を録画用のサーバへ渡して 1 日の画面で見る'
Start-Sleep -Seconds 4
Show-RecCaption ''
