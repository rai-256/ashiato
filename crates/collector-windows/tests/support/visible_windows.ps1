# 実行時テストの相手役（CH35 の見張りの前提）。
# 環境変数 ASHIATO_PROBE_MARKER を命令行に含むプロセスと、その子孫が持つ「見えるトップレベルの窓」の数を、
# 指定の秒数のあいだ 200ms ごとに数え、最大値を最後に `max <n>` と 1 行で返す。
# 見つけた印つきのプロセスの木の大きさの最大値も `procs <n>` で出す（0 なら木を一度も見つけていない＝ max 0 は中身が無い）。
# $StopFile が指すファイルができたら（または $Seconds が尽きたら）終える。
# 自分自身は数えない。窓があった間に見えた題名は `seen <pid> <title>` で出す。
# このファイルは UTF-8 BOM 付き（Windows PowerShell 5.1 は BOM が無いと ANSI として読む）。
param([int]$Seconds = 10, [string]$StopFile = "")
Add-Type @"
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class AshiatoWin {
  delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc p, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  public static List<string> Visible(HashSet<uint> pids) {
    var r = new List<string>();
    EnumWindows((h, l) => {
      uint pid; GetWindowThreadProcessId(h, out pid);
      if (pids.Contains(pid) && IsWindowVisible(h)) {
        var sb = new StringBuilder(256); GetWindowText(h, sb, 256);
        r.Add(pid + " " + sb);
      }
      return true;
    }, IntPtr.Zero);
    return r;
  }
}
"@
$marker = $env:ASHIATO_PROBE_MARKER
$self = $PID
$max = 0
$procs = 0
$deadline = (Get-Date).AddSeconds($Seconds)
[Console]::Out.WriteLine("ready")
[Console]::Out.Flush()
while ((Get-Date) -lt $deadline -and -not ($StopFile -and (Test-Path -LiteralPath $StopFile))) {
  $all = Get-CimInstance Win32_Process
  $set = New-Object 'System.Collections.Generic.HashSet[uint32]'
  foreach ($p in $all) {
    if ($p.ProcessId -ne $self -and $p.CommandLine -and $p.CommandLine.Contains($marker)) { [void]$set.Add([uint32]$p.ProcessId) }
  }
  $grew = $true
  while ($grew) {
    $grew = $false
    foreach ($p in $all) {
      if ($p.ProcessId -ne $self -and -not $set.Contains([uint32]$p.ProcessId) -and $set.Contains([uint32]$p.ParentProcessId)) {
        [void]$set.Add([uint32]$p.ProcessId); $grew = $true
      }
    }
  }
  if ($set.Count -gt $procs) { $procs = $set.Count }
  $seen = [AshiatoWin]::Visible($set)
  foreach ($s in $seen) { [Console]::Out.WriteLine("seen " + $s) }
  if ($seen.Count -gt $max) { $max = $seen.Count }
  Start-Sleep -Milliseconds 200
}
[Console]::Out.WriteLine("procs " + $procs)
[Console]::Out.WriteLine("max " + $max)
[Console]::Out.Flush()
