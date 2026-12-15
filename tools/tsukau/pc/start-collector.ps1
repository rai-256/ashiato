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
$p = Start-Process -FilePath 'C:\tsukau\collector\ashiato-collector-windows.exe' -ArgumentList '--config-from-env' -WindowStyle Hidden -PassThru
Start-Sleep -Seconds 5
if ($p.HasExited) { throw "収集アプリがすぐ終わった（rc=$($p.ExitCode)。$state\collector.log）" }
"collector=running pid=$($p.Id) state=$state"
