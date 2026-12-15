# 片付けの前に、Sandbox の中のログを共有のフォルダの logs\ へ写す（Sandbox は閉じると中身ごと消える。design D3）。
# サービスのログ・更新係の置き場の checks.jsonl とログ・PC の収集アプリのログ・サービスに関わるシステムのイベントの抜き書き。
$ErrorActionPreference = 'Continue'
$dst = 'C:\tsukau\share\logs'
New-Item -ItemType Directory -Force $dst | Out-Null
function Copy-Tree($src, $name) {
  if (Test-Path -LiteralPath $src) { Copy-Item -LiteralPath $src -Destination (Join-Path $dst $name) -Recurse -Force -ErrorAction Continue }
  else { "無い: $src" | Add-Content -Encoding utf8 (Join-Path $dst 'missing.txt') }
}
Copy-Tree 'C:\ProgramData\ashiato\logs' 'service-logs'
Copy-Tree 'C:\ProgramData\ashiato-updater' 'updater'
$collectorState = $null
$stateFile = 'C:\tsukau\share\collector-state.txt'
if (Test-Path -LiteralPath $stateFile) { $collectorState = (Get-Content -LiteralPath $stateFile -Raw).Trim() }
if ([string]::IsNullOrWhiteSpace($collectorState)) { "無い: $stateFile" | Add-Content -Encoding utf8 (Join-Path $dst 'missing.txt') }
else {
  try { $collectorState = [System.IO.Path]::GetFullPath($collectorState) }
  catch { "不正な収集アプリの置き場: $collectorState" | Add-Content -Encoding utf8 (Join-Path $dst 'missing.txt'); $collectorState = $null }
  if ([string]::IsNullOrWhiteSpace($collectorState)) { }
  elseif ($collectorState -notmatch '^[Cc]:\\Users\\') { "不正な収集アプリの置き場: $collectorState" | Add-Content -Encoding utf8 (Join-Path $dst 'missing.txt') }
  else { Copy-Tree (Join-Path $collectorState 'collector.log') 'collector.log' }
}
try {
  Get-WinEvent -FilterHashtable @{ LogName = 'System'; ProviderName = 'Service Control Manager' } -MaxEvents 200 -ErrorAction Stop |
    Where-Object { $_.Message -match 'ashiato' } | Select-Object TimeCreated, Id, Message | Format-List |
    Out-File -Encoding utf8 (Join-Path $dst 'system-events.txt')
} catch { "イベントを読めない: $($_.Exception.Message)" | Out-File -Encoding utf8 (Join-Path $dst 'system-events.txt') }
'logs=copied'
