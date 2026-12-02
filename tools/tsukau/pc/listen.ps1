# この PC（Windows 側）に、確かめの間だけ一時の口を立てる（WSL 側から起こし、確かめの後に止める）。
# 手元の網のアドレス（IPv4）と、Sandbox がつながる網（vEthernet (Default Switch)）のこの PC のリンクローカル（IPv6）に、同じ port で待ち受ける。
# 使い方: listen.ps1 <port> <生きる秒数>。立てたら「ADDR=<アドレス>」と、あれば「LL=<リンクローカル（% の後は付けない）>」を出して待つ。
# 手元の網の口を立てられなければ rc≠0（リンクローカルは無ければ出さない）。
param([int]$Port, [int]$Seconds = 600)
$ErrorActionPreference = 'Stop'
$route = Get-NetRoute -DestinationPrefix '0.0.0.0/0' | Sort-Object RouteMetric | Select-Object -First 1
$ip = (Get-NetIPAddress -InterfaceIndex $route.ifIndex -AddressFamily IPv4 | Select-Object -First 1).IPAddress
$ls = @()
$l = New-Object System.Net.Sockets.TcpListener([System.Net.IPAddress]::Parse($ip), $Port)
$l.Start(); $ls += $l
"ADDR=$ip"
$ll = Get-NetIPAddress -AddressFamily IPv6 -InterfaceAlias 'vEthernet (Default Switch)' -ErrorAction SilentlyContinue |
  Where-Object { $_.IPAddress -like 'fe80:*' } | Select-Object -First 1
if ($ll) {
  try {
    $l6 = New-Object System.Net.Sockets.TcpListener([System.Net.IPAddress]::Parse("$($ll.IPAddress)"), $Port)
    $l6.Start(); $ls += $l6
    "LL=$(($ll.IPAddress -split '%')[0])"
  } catch { }
}
$end = (Get-Date).AddSeconds($Seconds)
while ((Get-Date) -lt $end) {
  $any = $false
  foreach ($x in $ls) { if ($x.Pending()) { $x.AcceptTcpClient().Close(); $any = $true } }
  if (-not $any) { Start-Sleep -Milliseconds 100 }
}
foreach ($x in $ls) { $x.Stop() }
