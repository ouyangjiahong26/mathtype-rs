# 把本机 MathType 安装里的五个 Euclid 字母面复制到被 git 忽略的构建目录，
# 之后用 `cargo build -p mathtype-rs --release --features euclid-fonts` 就能编进可执行文件。
#
# 用法：
#   powershell -ExecutionPolicy Bypass -File tools\fetch-fonts.ps1
#   $env:MATHTYPE_RS_FONT_DIR = 'D:\MathType\Fonts\TrueType'; tools\fetch-fonts.ps1
#
# 字体不随仓库分发。脚本只从本机的 MathType 安装里复制，不下载任何文件。

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$dest = Join-Path $root 'crates\mt-render\assets\fonts\mathtype'
$files = 'eumat1.ttf', 'eumat1b.ttf', 'eumat2.ttf', 'eufrak.ttf', 'eufrakb.ttf'
$expected = @{
    'eumat1.ttf'  = '5786ddd61ac02d08f8cb4efd3580c77406bafd6afd3edb5187a21da547333bf0'
    'eumat1b.ttf' = '3cb281b0e938291b86762abb29532e24a89ebc9a91891f0cc4befaba76af9d15'
    'eumat2.ttf'  = '2b62705aea1ca12e97b9e6c4274bed6b0e56fff01c155e52ed164fea2be43172'
    'eufrak.ttf'  = '7b82500c4ee4d3672bc4e0087176816a1f6e93add95cb8a4adc691ac7cf73c5b'
    'eufrakb.ttf' = '8af28754eeff64637b1a75d2876f7bbdc266b2b3c251f11fc0305b6c5712bd57'
}

$candidates = @()
if ($env:MATHTYPE_RS_FONT_DIR) { $candidates += $env:MATHTYPE_RS_FONT_DIR }
$candidates += @(
    (Join-Path ${env:ProgramFiles(x86)} 'MathType\Fonts\TrueType'),
    (Join-Path $env:ProgramFiles 'MathType\Fonts\TrueType'),
    (Join-Path $env:LOCALAPPDATA 'MathType\Fonts\TrueType')
)

$found = $null
foreach ($dir in $candidates) {
    if (-not (Test-Path -LiteralPath $dir)) { continue }
    $complete = $true
    foreach ($f in $files) {
        if (-not (Test-Path -LiteralPath (Join-Path $dir $f))) { $complete = $false; break }
    }
    if ($complete) { $found = $dir; break }
}

if (-not $found) {
    Write-Error @'
没有找到完整的 MathType 字体目录。

字体不随仓库分发，需要本机的 MathType 安装提供。两条路：

1. 装 MathType 试用版，安装完成后重新运行本脚本。按 MathType EULA 2.4，
   试用到期后字体仍保留在本机。
   下载地址：https://www.mathtype.com/download/

2. 已经装在别处时，把目录传给脚本：
   $env:MATHTYPE_RS_FONT_DIR = 'D:\MathType\Fonts\TrueType'; tools\fetch-fonts.ps1

常见的默认位置：
  C:\Program Files (x86)\MathType\Fonts\TrueType
  C:\Program Files\MathType\Fonts\TrueType
'@
}

New-Item -ItemType Directory -Force -Path $dest | Out-Null
foreach ($f in $files) {
    Copy-Item -LiteralPath (Join-Path $found $f) -Destination (Join-Path $dest $f) -Force
}

$mismatch = $false
foreach ($f in $files) {
    $actual = (Get-FileHash -Algorithm SHA256 -LiteralPath (Join-Path $dest $f)).Hash.ToLower()
    if ($actual -ne $expected[$f]) {
        Write-Warning "$f 的哈希与常见版本不一致，可能是不同版本的 MathType"
        $mismatch = $true
    }
}

Write-Host "已复制五个字母面到 $dest"
if ($mismatch) {
    Write-Host '版本与常见包不同，构建后请用 --font-report 核对家族与版本' -ForegroundColor Yellow
}

Write-Host @'

下一步：

  cargo build --release -p mathtype-rs --features euclid-fonts
  target\release\mathtype-rs.exe --font-report

--font-report 里五个字母面应显示 source: embedded in the executable。
这些文件在 .gitignore 里，不会被提交。构建产物携带字体，对外分发时按
MathType EULA 2.4.2 处理，不得单独再分发字体文件。
'@
