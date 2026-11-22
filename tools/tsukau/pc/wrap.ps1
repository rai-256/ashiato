# Sandbox の中で他の台本を走らせ、出力を共有のフォルダのファイルへ書く（pc.sh が wsb exec で呼ぶ）。
# 使い方: wrap.ps1 <通し番号> <共有のフォルダの下の台本> [台本の引数...]（引数は位置で渡す）
param([string]$Seq, [string]$Script, [Parameter(ValueFromRemainingArguments = $true)]$Rest)
$share = 'C:\tsukau\share'
$out = Join-Path $share "out\$Seq.txt"
New-Item -ItemType Directory -Force (Split-Path $out) | Out-Null
& (Join-Path $share $Script) @Rest *>&1 | Out-String -Width 4096 | Out-File -Encoding utf8 -FilePath $out
exit $LASTEXITCODE
