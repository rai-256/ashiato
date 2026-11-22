# Sandbox の中のファイアウォールで外向きの既定を塞ぐ（design D6）。
# 使い方: block.ps1 allow-external <範囲>...   外向きの既定を塞ぎ、渡した範囲と既定のゲートウェイの 53 番だけ通す
#         block.ps1 all                          外向きを全部塞ぐ（通す規則も置かない）
# Windows のファイアウォールは塞ぐ規則が通す規則に勝つので、塞ぐ範囲は書かず、既定を塞ぐにして通す範囲を書く。
param([string]$Mode, [Parameter(ValueFromRemainingArguments = $true)]$Ranges)
$ErrorActionPreference = 'Stop'
Get-NetFirewallRule -Group 'tsukau' -ErrorAction SilentlyContinue | Remove-NetFirewallRule
Set-NetFirewallProfile -All -Enabled True -DefaultOutboundAction Block
if ($Mode -eq 'allow-external') {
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
