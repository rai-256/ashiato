# Sandbox の中に、私設網の IPv6 の 1 つの宛先への一時の道を足す・外す（design D26（仮））。
# Sandbox の IPv6 はリンクローカルだけで、私設網の IPv6 へは「道が無い」になり、ファイアウォールが塞いでいるかを確かめられない。
# 一時の道（この PC のリンクローカル経由）と一時の送り元の番地を足すと、塞ぐ前は外へ出て（この PC は中継しないので時間切れ）、
# 塞いだ後はファイアウォールが拒む（blocked）ことを見られる。確かめの後に外す。
# 使い方: route6.ps1 add <宛先> <この PC のリンクローカル>  →「route6=added」 / route6.ps1 del <宛先> →「route6=removed」
param([string]$Op, [string]$Dst, [string]$Gw)
$ErrorActionPreference = 'Stop'
$src = 'fd74:7375:6b61:7500::2'   # 一時の送り元（どこにも割り当てられていない私用の番地。Sandbox の中だけで使う）
$if = (Get-NetAdapter | Where-Object { $_.Status -eq 'Up' } | Sort-Object ifIndex | Select-Object -First 1).ifIndex
if ($Op -eq 'add') {
  New-NetIPAddress -InterfaceIndex $if -IPAddress $src -PrefixLength 64 -PolicyStore ActiveStore | Out-Null
  New-NetRoute -InterfaceIndex $if -DestinationPrefix "$Dst/128" -NextHop $Gw -PolicyStore ActiveStore | Out-Null
  'route6=added'
} elseif ($Op -eq 'del') {
  Remove-NetRoute -DestinationPrefix "$Dst/128" -Confirm:$false -ErrorAction SilentlyContinue
  Remove-NetIPAddress -IPAddress $src -Confirm:$false -ErrorAction SilentlyContinue
  'route6=removed'
} else { throw "知らない形: $Op" }
