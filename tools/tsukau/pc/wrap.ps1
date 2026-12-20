# Sandbox の中で他の台本を走らせ、出力を共有のフォルダのファイルへ書く（pc.sh が wsb exec で呼ぶ）。
# 使い方: wrap.ps1 <通し番号> <共有のフォルダの下の台本> <引数ファイル>（引数は共有ファイルの 1 行ずつで渡す）
param([string]$Seq, [string]$Script, [string]$ArgsFile)
$share = 'C:\tsukau\share'
$out = Join-Path $share "out\$Seq.txt"
New-Item -ItemType Directory -Force (Split-Path $out) | Out-Null
# 台本が throw しても出力を残し、rc=1 で返す（呼び側は rc と出力の印の両方で成否を決める）
$rc = 0
$captured = @()
try {
    $Rest = [System.IO.File]::ReadAllLines((Join-Path $share $ArgsFile))
    # Tee-Object -Variable は pipeline が throw すると代入を完了しない。逐次配列へ
    # 足しておけば、throw より前に出た診断も catch の後で残る。
    & (Join-Path $share $Script) @Rest *>&1 | ForEach-Object { $captured += $_ }
    if ($null -ne $LASTEXITCODE) { $rc = $LASTEXITCODE }
} catch {
    $captured += "wrap-error: $($_ | Out-String)"
    $rc = 1
}
$captured | Out-String -Width 4096 | Out-File -Encoding utf8 -FilePath $out
exit $rc
