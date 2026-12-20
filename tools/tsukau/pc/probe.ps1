# 一時の口へつながるかと、外（api.github.com）に HTTPS で届くかを、Sandbox の中から見る。
# 使い方: probe.ps1 <段> <名前>=<宛先>:<port>...（IPv6 は [宛先]:port。リンクローカルは Sandbox の網の口を添えて当てる）。1 行 1 つ「名前=状態」を出す。
# 状態: connected（つながった）・refused（届いたが待ち受けが無い）・timeout・unreachable（道が無い）・blocked（ファイアウォールの拒否）・error
# 塞げたと読めるのは timeout・unreachable・blocked だけ。error は届いた側に倒して読む（呼び側）。
param([string]$Phase, [Parameter(ValueFromRemainingArguments = $true)]$Targets)
$ErrorActionPreference = 'Continue'
$if = (Get-NetAdapter | Where-Object { $_.Status -eq 'Up' } | Sort-Object ifIndex | Select-Object -First 1).ifIndex
foreach ($t in $Targets) {
  $name, $hp = $t -split '=', 2
  $i = $hp.LastIndexOf(':')
  $h = $hp.Substring(0, $i).Trim('[', ']')
  $p = [int]$hp.Substring($i + 1)
  if ($h -like 'fe80:*' -and $h -notlike '*%*') { $h = "$h%$if" }
  $c = $null
  $state = 'error'
  try {
    $ip = [System.Net.IPAddress]::Parse($h)
    $c = New-Object System.Net.Sockets.TcpClient($ip.AddressFamily)   # 宛先と同じ番地の型の口（IPv4 の口で IPv6 へつながない）
    $task = $c.ConnectAsync($ip, $p)
    if ($task.Wait(5000)) { $state = 'connected' } else { $state = 'timeout' }
  } catch {
    $e = $_.Exception
    while ($e.InnerException) { $e = $e.InnerException }
    if ($e -is [System.Net.Sockets.SocketException]) {
      $state = switch ($e.SocketErrorCode.ToString()) {
        'ConnectionRefused' { 'refused' }
        'TimedOut' { 'timeout' }
        'NetworkUnreachable' { 'unreachable' }
        'HostUnreachable' { 'unreachable' }
        'AccessDenied' { 'blocked' }
        default { 'error' }
      }
    }
  } finally { if ($c) { $c.Dispose() } }
  "$name=$state"
}
try {
  Invoke-WebRequest -UseBasicParsing -Uri 'https://api.github.com/' -TimeoutSec 10 | Out-Null
  'ext=reach'
} catch {
  if ($_.Exception.Response) { 'ext=reach' } else { 'ext=no' }
}
