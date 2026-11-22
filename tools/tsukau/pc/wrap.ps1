# Sandbox の中で他の台本を走らせ、出力を共有のフォルダのファイルへ書く（pc.sh が wsb exec で呼ぶ）。
# 使い方: wrap.ps1 <通し番号> <共有のフォルダの下の台本> [台本の引数...]（引数は位置で渡す）
param([string]$Seq, [string]$Script, [Parameter(ValueFromRemainingArguments = $true)]$Rest)
$share = 'C:\tsukau\share'
$out = Join-Path $share "out\$Seq.txt"
New-Item -ItemType Directory -Force (Split-Path $out) | Out-Null
# 台本が throw しても出力を残し、rc=1 で返す（呼び側は rc と出力の印の両方で成否を決める）
$rc = 0
try {
    $text = & (Join-Path $share $Script) @Rest *>&1 | Out-String -Width 4096
    if ($null -ne $LASTEXITCODE) { $rc = $LASTEXITCODE }
} catch {
    $text = "wrap-error: $($_ | Out-String)"
    $rc = 1
}
$text | Out-File -Encoding utf8 -FilePath $out
exit $rc
