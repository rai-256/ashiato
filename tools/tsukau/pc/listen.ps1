# この PC（Windows 側）の手元の網のアドレスに、確かめの間だけ一時の口を立てる（WSL 側から起こし、確かめの後に止める）。
# 使い方: listen.ps1 <port> <生きる秒数>。立てたら「ADDR=<アドレス>」を 1 行出して待つ。立てられなければ rc≠0。
param([int]$Port, [int]$Seconds = 600)
$ErrorActionPreference = 'Stop'
$route = Get-NetRoute -DestinationPrefix '0.0.0.0/0' | Sort-Object RouteMetric | Select-Object -First 1
$ip = (Get-NetIPAddress -InterfaceIndex $route.ifIndex -AddressFamily IPv4 | Select-Object -First 1).IPAddress
$l = New-Object System.Net.Sockets.TcpListener([System.Net.IPAddress]::Parse($ip), $Port)
$l.Start()
"ADDR=$ip"
$end = (Get-Date).AddSeconds($Seconds)
while ((Get-Date) -lt $end) {
  if ($l.Pending()) { $l.AcceptTcpClient().Close() } else { Start-Sleep -Milliseconds 100 }
}
$l.Stop()
