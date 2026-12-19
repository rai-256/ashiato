# Sandbox の中のファイアウォールで外向きの既定を塞ぐ（design D6）。
# 使い方: block.ps1 allow-external   外向きの既定を塞ぎ、共有のフォルダの in\ranges.txt の範囲（GitHub の番地。1 行 1 つ）と既定のゲートウェイの 53 番だけ通す
#         block.ps1 all              外向きを全部塞ぐ（通す規則も置かない）
# Windows のファイアウォールは塞ぐ規則が通す規則に勝つので、塞ぐ範囲は書かず、既定を塞ぐにして通す範囲を書く。
# 明示した Allow 規則は既定の Block より優先する。Sandbox が持ち込む規則も組み込みの規則も残さず切り、
# この台本が tsukau グループで作る許可だけを例外にする。
param([string]$Mode)
$ErrorActionPreference = 'Stop'
Get-NetFirewallRule -Group 'tsukau' -ErrorAction SilentlyContinue | Remove-NetFirewallRule
$allow = @(Get-NetFirewallRule -Direction Outbound -ErrorAction SilentlyContinue | Where-Object {
  $_.Enabled -eq 'True' -and $_.Action -eq 'Allow' -and $_.Group -ne 'tsukau'
})
if ($allow.Count -gt 0) { $allow | Disable-NetFirewallRule }
$left = @(Get-NetFirewallRule -Direction Outbound -ErrorAction SilentlyContinue | Where-Object {
  $_.Enabled -eq 'True' -and $_.Action -eq 'Allow' -and $_.Group -ne 'tsukau'
})
if ($left.Count -gt 0) { throw 'tsukau 以外の外向き Allow 規則を切れない' }
Set-NetFirewallProfile -All -Enabled True -DefaultOutboundAction Block
if ($Mode -eq 'allow-external') {
  $Ranges = @(Get-Content -Path (Join-Path $PSScriptRoot '..\in\ranges.txt') -ErrorAction Stop | Where-Object { $_.Trim() })
  if (-not $Ranges) { throw '通す範囲が渡っていない' }
  New-NetFirewallRule -DisplayName 'tsukau-external' -Group 'tsukau' -Direction Outbound -Action Allow -Profile Any -RemoteAddress $Ranges | Out-Null
  $gw = (Get-NetRoute -DestinationPrefix '0.0.0.0/0' | Sort-Object RouteMetric | Select-Object -First 1).NextHop
  if ($gw) {
    foreach ($proto in 'UDP', 'TCP') {
      New-NetFirewallRule -DisplayName "tsukau-dns-$proto" -Group 'tsukau' -Direction Outbound -Action Allow -Profile Any `
        -RemoteAddress $gw -Protocol $proto -RemotePort 53 | Out-Null
    }
  }
} elseif ($Mode -ne 'all') { throw "知らない形: $Mode" }
"mode=$Mode"
'outbound-allow=off'
