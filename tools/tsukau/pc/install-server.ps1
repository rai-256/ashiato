# Sandbox の中へ配る形のサーバを入れる（-r System。合言葉は共有のフォルダの in\pw.txt から読んで消す）。
# 入れたら loopback で応えるまで待ち、収集アプリの置き場と環境（in\collector-env.json）を作る。
# 引数で配る zip の置き場を替えられる（既定は起動時に読み取り専用で割り当てた C:\tsukau\zips。
# 前の版から更新する経路は、今の版の zip を書ける共有の下に置いてここに渡す）
param([string]$Zips = 'C:\tsukau\zips')
# 引数なしでも wrap.ps1 は空の 1 行を渡すので、空なら既定に戻す
if (-not $Zips) { $Zips = 'C:\tsukau\zips' }
$ErrorActionPreference = 'Stop'
$share = 'C:\tsukau\share'
$server = Get-ChildItem "$zips\ashiato-server-*-windows-x86_64.zip" | Select-Object -First 1
$collector = Get-ChildItem "$zips\ashiato-collector-windows-*.zip" | Select-Object -First 1
if (-not $server -or -not $collector) { throw '配る zip が Sandbox から見えない' }
Expand-Archive -LiteralPath $server.FullName -DestinationPath 'C:\tsukau\server' -Force
Expand-Archive -LiteralPath $collector.FullName -DestinationPath 'C:\tsukau\collector' -Force
# 試験の組み立てで更新するとき（CH46 の前の版から更新する経路）は、zip の隣の署名ファイルをインストーラの横に置き、
# 試験の公開鍵（16 進）をインストーラの環境に渡す。正式版の系統が入った Windows はラベルの署名を求める（ST64 の守り。
# CH46 review/code.md R1）。配る zip にはどちらも無いので、新しく入れる経路と CH21 の試用は何も変わらない
$sig = Get-ChildItem "$zips\ashiato-label-*-build.sig" -ErrorAction SilentlyContinue | Select-Object -First 1
if ($sig) { Copy-Item -LiteralPath $sig.FullName -Destination 'C:\tsukau\server\' -Force }
$keyFile = Join-Path $zips 'label-test-pubkey.hex'
if (Test-Path -LiteralPath $keyFile) {
  $key = (Get-Content -LiteralPath $keyFile -Raw).Trim()
  if ($key -notmatch '^[0-9a-f]{64}$') { throw '試験の公開鍵の形が違う' }
  $env:ASHIATO_SETUP_TEST_LABEL_PUBKEY = $key
}
$pwFile = Join-Path $share 'in\pw.txt'
$pw = (Get-Content -LiteralPath $pwFile -Raw).Trim()
Remove-Item -LiteralPath $pwFile -Force
# インストーラは実行した利用者の Downloads に読む権限を付ける。本物の利用者には必ずあるが、
# -r System で走らせると systemprofile の Downloads を指し、まっさらな Sandbox にはまだ無い。
New-Item -ItemType Directory -Force -Path (Join-Path $env:USERPROFILE 'Downloads') | Out-Null
# 合言葉の 2 行は PowerShell のパイプを通さず、決めた bytes のファイルから標準入力へ渡す（パイプは
# $OutputEncoding で書き換わりうる。-r System の Sandbox で 1 行目と 2 行目が「一致しない」と断られた）
$pwIn = Join-Path $env:TEMP "ashiato-pw-$PID.txt"
[System.IO.File]::WriteAllText($pwIn, "$pw`r`n$pw`r`n", [System.Text.Encoding]::ASCII)
# インストーラは上限つきで待つ（戻らなければ木ごと止めて断る。review/code.md R39 の 1）。出力は一時のファイルに受けて写す
$setupOut = Join-Path $env:TEMP "ashiato-setup-$PID.out"
$setupLimitMs = 600000
$serverPort = (Get-Content -LiteralPath (Join-Path $PSScriptRoot 'server-port.txt') -Raw).Trim()
$setupTimedOut = $false
$setupRc = $null
try {
  $p = Start-Process -FilePath "$env:ComSpec" -NoNewWindow -PassThru `
    -ArgumentList '/d', '/c', "`"`"C:\tsukau\server\ashiato-setup.exe`" install < `"$pwIn`" > `"$setupOut`" 2>&1`""
  $null = $p.Handle   # 終わった後に ExitCode を読めるよう、先に handle を持つ
  if (-not $p.WaitForExit($setupLimitMs)) {
    & taskkill.exe /T /F /PID $p.Id 2>&1 | Out-Null
    $setupTimedOut = $true
  } else {
    $setupRc = $p.ExitCode
  }
} finally {
  # A timeout is often the most useful failure to diagnose. Copy what the
  # installer wrote before deleting the private temporary file.
  if (Test-Path -LiteralPath $setupOut) { Get-Content -LiteralPath $setupOut }
  Remove-Item -LiteralPath $pwIn -Force -ErrorAction SilentlyContinue
  Remove-Item -LiteralPath $setupOut -Force -ErrorAction SilentlyContinue
}
if ($setupTimedOut) { throw "インストーラが $($setupLimitMs / 1000) 秒で終わらない" }
if ($setupRc -ne 0) { throw "インストーラが rc=$setupRc で終わった" }
$ok = $false
for ($i = 0; $i -lt 90 -and -not $ok; $i++) {
  try { Invoke-WebRequest -UseBasicParsing -Uri "http://127.0.0.1:$serverPort/healthz" -TimeoutSec 3 | Out-Null; $ok = $true }
  catch { Start-Sleep -Seconds 2 }
}
if (-not $ok) { throw 'サーバが loopback で応えない' }
$settings = Get-Content -LiteralPath 'C:\ProgramData\ashiato\settings\server.json' -Raw | ConvertFrom-Json
@{ base = "http://127.0.0.1:$serverPort"; token = $settings.API_TOKEN; user = $settings.ASHIATO_ARCHIVE_USER_ID } |
  ConvertTo-Json | Set-Content -LiteralPath (Join-Path $share 'in\collector-env.json') -Encoding utf8
'server=ok'
