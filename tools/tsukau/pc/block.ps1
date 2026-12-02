# Sandbox の中のファイアウォールで外向きの既定を塞ぐ（design D6）。
# 使い方: block.ps1 allow-external   外向きの既定を塞ぎ、共有のフォルダの in\ranges.txt の範囲（GitHub の番地。1 行 1 つ）と既定のゲートウェイの 53 番だけ通す
#         block.ps1 all              外向きを全部塞ぐ（通す規則も置かない）
# Windows のファイアウォールは塞ぐ規則が通す規則に勝つので、塞ぐ範囲は書かず、既定を塞ぐにして通す範囲を書く。
# Sandbox を起こすたびに Windows が足す「Container: allow outbound」（行き先を問わず外向きを通す）が残ると、既定を塞いでも
# 全部通る（2026-12-02 実測）ので、どちらの形でも先に切り、切れたことを確かめて「container=off」を出す。
param([string]$Mode)
$ErrorActionPreference = 'Stop'
Get-NetFirewallRule -Direction Outbound -ErrorAction SilentlyContinue | Where-Object { $_.DisplayName -eq 'Container: allow outbound' } | Disable-NetFirewallRule
$left = @(Get-NetFirewallRule -Direction Outbound -ErrorAction SilentlyContinue | Where-Object { $_.DisplayName -eq 'Container: allow outbound' -and $_.Enabled -eq 'True' })
if ($left.Count -gt 0) { throw '既定の何でも通す規則（Container: allow outbound）を切れない' }
Get-NetFirewallRule -Group 'tsukau' -ErrorAction SilentlyContinue | Remove-NetFirewallRule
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
'container=off'
