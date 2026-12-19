# PC の収集アプリを利用者のセッション（-r ExistingLogin）で起こす。環境は共有のフォルダの in\collector-env.json から読んで消す。
$ErrorActionPreference = 'Stop'
$envFile = 'C:\tsukau\share\in\collector-env.json'
$e = Get-Content -LiteralPath $envFile -Raw | ConvertFrom-Json
Remove-Item -LiteralPath $envFile -Force
$state = Join-Path $env:APPDATA 'ashiato'
New-Item -ItemType Directory -Force $state | Out-Null
# collect-logs.ps1 は System として走るため APPDATA を共有しない。この回の共有へ
# 解決済みの利用者側の置き場を残し、Sandbox を閉じる前に同じ場所から写す。
$state | Set-Content -LiteralPath 'C:\tsukau\share\collector-state.txt' -Encoding utf8
$env:ASHIATO_BASE_URL = $e.base
$env:ASHIATO_API_TOKEN = $e.token
$env:ASHIATO_USER_ID = $e.user
$env:ASHIATO_DEVICE_ID = 'pc-tsukau'
$env:ASHIATO_STATE_DIR = $state
# 起こす側（窓）は、窓を持たない収集のプロセス（引数 --collect）を起こし、その起動の結果を受け取ると rc=0 で終わる
# （CH37 D8）。起こす側の rc=0 は「起動の結果を受け取った」として受け、生きているかは --collect のプロセスで見る
# （review/code.md R75。起こす側が 5 秒後も生きていることは求めない）。待ちの上限は起こす側の結果の待ち（70 秒）より長く取る
$p = Start-Process -FilePath 'C:\tsukau\collector\ashiato-collector-windows.exe' -ArgumentList '--config-from-env' -WindowStyle Hidden -PassThru
$null = $p.Handle  # 終わった後も ExitCode を読めるように、起こした直後に handle を持つ
if (-not $p.WaitForExit(90000)) { throw "収集アプリの起こす側が 90 秒で終わらない（$state\collector.log）" }
if ($p.ExitCode -ne 0) { throw "収集アプリを起こせなかった（起こす側の rc=$($p.ExitCode)。$state\collector.log）" }
Start-Sleep -Seconds 5
$c = @(Get-CimInstance Win32_Process -Filter "Name = 'ashiato-collector-windows.exe'" |
  Where-Object { $_.CommandLine -match '(^|\s)--collect(\s|$)' })
if ($c.Count -lt 1) { throw "収集のプロセス（--collect）が 5 秒後に生きていない（$state\collector.log）" }
"collector=running pid=$($c[0].ProcessId) state=$state"
