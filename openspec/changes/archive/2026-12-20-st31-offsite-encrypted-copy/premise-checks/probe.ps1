$o='C:\p6\result.txt'
"start admin=" + ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator) | Set-Content $o
foreach ($m in 'write','read') {
  sc.exe delete st31probe | Out-Null
  $bp = 'cmd.exe /c powershell.exe -NoProfile -ExecutionPolicy Bypass -File C:\p6\cred.ps1 ' + $m
  sc.exe create st31probe binPath= "$bp" obj= "NT SERVICE\st31probe" type= own start= demand | Add-Content $o
  sc.exe start st31probe 2>&1 | Out-Null
  Start-Sleep 25
  Get-Content "C:\p6\svc-$m.txt" -ErrorAction SilentlyContinue | Add-Content $o
}
# 管理者の本人の側から同じ名前を読めるか（読めないのが期待）
. { Add-Type -AssemblyName System.Security } 
"done" | Add-Content $o
shutdown.exe /s /t 2
