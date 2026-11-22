# Sandbox の中へ配る形のサーバを入れる（-r System。合言葉は共有のフォルダの in\pw.txt から読んで消す）。
# 入れたら loopback で応えるまで待ち、収集アプリの置き場と環境（in\collector-env.json）を作る。
$ErrorActionPreference = 'Stop'
$zips = 'C:\tsukau\zips'
$share = 'C:\tsukau\share'
$server = Get-ChildItem "$zips\ashiato-server-*-windows-x86_64.zip" | Select-Object -First 1
$collector = Get-ChildItem "$zips\ashiato-collector-windows-*.zip" | Select-Object -First 1
if (-not $server -or -not $collector) { throw '配る zip が Sandbox から見えない' }
Expand-Archive -LiteralPath $server.FullName -DestinationPath 'C:\tsukau\server' -Force
Expand-Archive -LiteralPath $collector.FullName -DestinationPath 'C:\tsukau\collector' -Force
$pwFile = Join-Path $share 'in\pw.txt'
$pw = (Get-Content -LiteralPath $pwFile -Raw).Trim()
Remove-Item -LiteralPath $pwFile -Force
$pw, $pw | & 'C:\tsukau\server\ashiato-setup.exe' install
if ($LASTEXITCODE -ne 0) { throw "インストーラが rc=$LASTEXITCODE で終わった" }
$ok = $false
for ($i = 0; $i -lt 90 -and -not $ok; $i++) {
  try { Invoke-WebRequest -UseBasicParsing -Uri 'http://127.0.0.1:18700/healthz' -TimeoutSec 3 | Out-Null; $ok = $true }
  catch { Start-Sleep -Seconds 2 }
}
if (-not $ok) { throw 'サーバが loopback で応えない' }
$settings = Get-Content -LiteralPath 'C:\ProgramData\ashiato\settings\server.json' -Raw | ConvertFrom-Json
@{ base = 'http://127.0.0.1:18700'; token = $settings.API_TOKEN; user = $settings.ASHIATO_ARCHIVE_USER_ID } |
  ConvertTo-Json | Set-Content -LiteralPath (Join-Path $share 'in\collector-env.json') -Encoding utf8
'server=ok'
