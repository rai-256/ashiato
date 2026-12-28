param([string]$mode)
$out = 'C:\p6\svc-' + $mode + '.txt'
try {
$src = @"
using System; using System.Runtime.InteropServices; using System.Text;
public static class C {
 [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] public struct CRED { public int Flags; public int Type; public string TargetName; public string Comment; public long LastWritten; public int CredentialBlobSize; public IntPtr CredentialBlob; public int Persist; public int AttributeCount; public IntPtr Attributes; public string TargetAlias; public string UserName; }
 [DllImport("advapi32.dll", CharSet=CharSet.Unicode, SetLastError=true)] public static extern bool CredWriteW(ref CRED c, int f);
 [DllImport("advapi32.dll", CharSet=CharSet.Unicode, SetLastError=true)] public static extern bool CredReadW(string t, int ty, int f, out IntPtr c);
 public static string W(string t, string v){ var b=Encoding.Unicode.GetBytes(v); var c=new CRED(); c.Type=1; c.TargetName=t; c.UserName="ashiato"; c.Persist=2; c.CredentialBlobSize=b.Length; c.CredentialBlob=Marshal.AllocHGlobal(b.Length); Marshal.Copy(b,0,c.CredentialBlob,b.Length); bool ok=CredWriteW(ref c,0); return ok?"write=ok":"write=err"+Marshal.GetLastWin32Error(); }
 public static string R(string t){ IntPtr p; if(!CredReadW(t,1,0,out p)) return "read=err"+Marshal.GetLastWin32Error(); var c=(CRED)Marshal.PtrToStructure(p,typeof(CRED)); var b=new byte[c.CredentialBlobSize]; Marshal.Copy(c.CredentialBlob,b,0,b.Length); return "read=ok value="+Encoding.Unicode.GetString(b); }
}
"@
Add-Type -TypeDefinition $src
$who = whoami
$prof = $env:USERPROFILE
if ($mode -eq 'write') { $r = [C]::W('ashiato/offsite-key','st31-probe-value') } else { $r = [C]::R('ashiato/offsite-key') }
"who=$who profile=$prof $r" | Set-Content $out
} catch { "error=" + $_.Exception.Message | Set-Content $out }
