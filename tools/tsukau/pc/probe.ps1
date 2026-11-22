# 一時の口へつながるかと、外（api.github.com）に HTTPS で届くかを、Sandbox の中から見る。
# 使い方: probe.ps1 <段> <名前>=<宛先>:<port>...（IPv6 は [宛先]:port）。1 行 1 つ「名前=状態」を出す。
# 状態: connected（つながった）・refused（届いたが待ち受けが無い）・timeout・unreachable・blocked（ファイアウォールの拒否）・error
# 塞げたと読めるのは timeout・unreachable・blocked だけ。error は届いた側に倒して読む（呼び側）。
param([string]$Phase, [Parameter(ValueFromRemainingArguments = $true)]$Targets)
$ErrorActionPreference = 'Continue'
foreach ($t in $Targets) {
  $name, $hp = $t -split '=', 2
  $i = $hp.LastIndexOf(':')
  $h = $hp.Substring(0, $i).Trim('[', ']')
  $p = [int]$hp.Substring($i + 1)
  $c = New-Object System.Net.Sockets.TcpClient
  $state = 'error'
  try {
    $task = $c.ConnectAsync($h, $p)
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
  } finally { $c.Dispose() }
  "$name=$state"
}
try {
  Invoke-WebRequest -UseBasicParsing -Uri 'https://api.github.com/' -TimeoutSec 10 | Out-Null
  'ext=reach'
} catch {
  if ($_.Exception.Response) { 'ext=reach' } else { 'ext=no' }
}
