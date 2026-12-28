# Sandbox の画面全体の写しを、共有のフォルダの shots\ へ撮る（利用者のセッションで走らせる）。使い方: shot.ps1 <名前>
param([string]$Name = 'screen')
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$b = [System.Windows.Forms.SystemInformation]::VirtualScreen
$bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($b.Left, $b.Top, 0, 0, $bmp.Size)
$dir = 'C:\tsukau\share\shots'
New-Item -ItemType Directory -Force $dir | Out-Null
$path = Join-Path $dir "$Name.png"
$bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
$g.Dispose(); $bmp.Dispose()
"shot=$Name.png"
