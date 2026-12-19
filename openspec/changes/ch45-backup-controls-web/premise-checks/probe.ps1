$o='C:\p1\result.txt'
"start admin=" + ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator) | Set-Content $o
# 1. virtual disks: E NTFS, F exFAT, G FAT32, H NTFS (folder made beforehand by the admin, like backup-dir)
New-Item -ItemType Directory C:\vd -Force | Out-Null
$disks = @(@('E','ntfs'),@('F','exfat'),@('G','fat32'),@('H','ntfs'))
foreach ($d in $disks) {
  $l=$d[0]; $fs=$d[1]
  $s = "create vdisk file=C:\vd\$l.vhdx maximum=600 type=expandable`r`nselect vdisk file=C:\vd\$l.vhdx`r`nattach vdisk`r`nconvert mbr`r`ncreate partition primary`r`nformat fs=$fs quick label=T$l`r`nassign letter=$l`r`n"
  Set-Content C:\vd\$l.txt $s -Encoding ascii
  diskpart /s C:\vd\$l.txt | Out-Null
  "disk $l fs=$fs exists=" + (Test-Path "${l}:\") | Add-Content $o
}
# 2. service SID and owner (the person who installed) SID
sc.exe delete ch45probe | Out-Null
$bp = 'cmd.exe /c powershell.exe -NoProfile -ExecutionPolicy Bypass -File C:\p1\svc.ps1'
sc.exe create ch45probe binPath= "$bp" obj= "NT SERVICE\ch45probe" type= own start= demand | Add-Content $o
$svc = ((sc.exe showsid ch45probe) | Select-String 'S-1-5-80-[0-9-]+').Matches[0].Value
$me = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
"svc=$svc owner=$me" | Add-Content $o
"$svc`n$me" | Set-Content C:\p1\sids.txt -Encoding ascii
$dacl = "D:P(A;OICI;0x1301bf;;;$svc)(A;OICI;0x1200a9;;;$me)"
# 3. the default place, made the way the installer makes it (owner Administrators)
foreach ($p in 'C:\ProgramData\ashiato\backups\sets','H:\ashiato-backups\sets') {
  New-Item -ItemType Directory (Split-Path $p) -Force | Out-Null
  $ds = New-Object System.Security.AccessControl.DirectorySecurity
  $ds.SetSecurityDescriptorSddlForm("O:BA$dacl")
  [IO.Directory]::CreateDirectory($p, $ds) | Out-Null
  "admin-made $p owner=" + (Get-Acl $p).GetSecurityDescriptorSddlForm('Owner') + " dacl=" + (Get-Acl $p).GetSecurityDescriptorSddlForm('Access') | Add-Content $o
}
# 4. run as the service account (not administrator)
sc.exe start ch45probe 2>&1 | Out-Null
Start-Sleep 40
Get-Content C:\p1\svc.txt -ErrorAction SilentlyContinue | Add-Content $o
# 5. as the (elevated) person: can read, cannot write into what the service made
foreach ($l in 'C','E') {
  $p = "${l}:\ashiato-backups\sets"
  try { Get-ChildItem $p -ErrorAction Stop | Out-Null; "person list $p = ok" | Add-Content $o } catch { "person list $p = err " + $_.Exception.GetType().Name | Add-Content $o }
  try { Set-Content "$p\person.txt" 'x' -ErrorAction Stop; "person write $p = ok(UNEXPECTED)" | Add-Content $o } catch { "person write $p = denied " + $_.Exception.GetType().Name | Add-Content $o }
}
"done" | Add-Content $o
shutdown.exe /s /t 2
