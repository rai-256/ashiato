$o='C:\p1\svc.txt'
function W($t){ $t | Add-Content $o }
try {
  $sids = Get-Content C:\p1\sids.txt
  $svc=$sids[0]; $me=$sids[1]
  $id=[Security.Principal.WindowsIdentity]::GetCurrent()
  W ("svc who=" + $id.Name + " sid=" + $id.User.Value + " admin=" + ([Security.Principal.WindowsPrincipal]$id).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator))
  $want = "D:P(A;OICI;0x1301bf;;;$svc)(A;OICI;0x1200a9;;;$me)"
  $def = 'C:\ProgramData\ashiato\backups\sets'
  try { W ("svc read default dacl=" + (Get-Acl $def).GetSecurityDescriptorSddlForm('Access')) } catch { W ("svc read default dacl err=" + $_.Exception.Message) }
  foreach ($l in 'C','E','F','G','H') {
    $root = "${l}:\ashiato-backups"; $p = "$root\sets"
    $pre = Test-Path $p
    try {
      if (-not (Test-Path $root)) { New-Item -ItemType Directory $root -ErrorAction Stop | Out-Null }
      if (-not $pre) {
        $ds = New-Object System.Security.AccessControl.DirectorySecurity
        $ds.SetSecurityDescriptorSddlForm($want)
        [IO.Directory]::CreateDirectory($p, $ds) | Out-Null
      }
      $a = Get-Acl $p
      $dacl = $a.GetSecurityDescriptorSddlForm('Access'); $own = $a.GetSecurityDescriptorSddlForm('Owner')
      $wr = 'n/a'
      try { Set-Content "$p\probe.tmp" 'x' -ErrorAction Stop; Remove-Item "$p\probe.tmp" -ErrorAction Stop; Set-Content "$p\place.json" '{}' -ErrorAction Stop; $wr='ok' } catch { $wr = 'err ' + $_.Exception.Message }
      $setacl = 'skip'
      if ($pre) { try { $ds2 = New-Object System.Security.AccessControl.DirectorySecurity; $ds2.SetSecurityDescriptorSddlForm($want); Set-Acl $p $ds2 -ErrorAction Stop; $setacl='ok' } catch { $setacl = 'err ' + $_.Exception.GetType().Name } }
      W ("svc $l preexisting=$pre owner=$own dacl=$dacl same=" + ($dacl -eq $want) + " write=$wr setacl_on_existing=$setacl")
    } catch { W ("svc $l preexisting=$pre create err=" + $_.Exception.Message) }
  }
} catch { W ("svc error=" + $_.Exception.Message) }
