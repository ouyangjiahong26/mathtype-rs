# 构建 Windows x64 发布包。产物 release-out\mathtype-rs-<版本>-windows-x64.zip
# 含可执行文件、两份代码许可、Latin Modern Math 许可、字体 NOTICE、apps/wps-addin 加载项。
#
# win-ci-vm 是 shell 执行器（Windows PowerShell 5.1）。不设 $ErrorActionPreference='Stop'：
# runner 重定向 stderr 时，原生命令的告警会被包装成 ErrorRecord，Stop 会让第一条告警终止脚本。
# 每个原生命令后显式检查 $LASTEXITCODE。

$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
Set-Location $root

# MR 管线与其他作业一样先合入目标分支，Windows 构建检查的才是合并结果。
if ($env:CI_MERGE_REQUEST_TARGET_BRANCH_NAME) {
    $target = $env:CI_MERGE_REQUEST_TARGET_BRANCH_NAME
    git fetch --no-tags origin $target
    if ($LASTEXITCODE -ne 0) {
        exit $LASTEXITCODE
    }
    git -c user.name=ci -c user.email=ci@example.invalid merge --no-edit "origin/$target"
    if ($LASTEXITCODE -ne 0) {
        Write-Host "合入 $target 失败，先在本地解决冲突"
        git status --short
        exit 1
    }
}

$version = $null
$inSection = $false
foreach ($line in Get-Content -LiteralPath 'Cargo.toml') {
    if ($line -match '^\[') {
        $inSection = $line -match '^\[workspace\.package\]'
        continue
    }
    if ($inSection -and $line -match '^\s*version\s*=\s*"([^"]+)"') {
        $version = $Matches[1]
        break
    }
}
if (-not $version) {
    Write-Error 'Cargo.toml 缺少 [workspace.package] version'
    exit 1
}

$out = 'release-out'
$stage = Join-Path $out 'windows-stage'
$name = "mathtype-rs-$version-windows-x64"
$archive = Join-Path $out "$name.zip"
$packaged = $false

if (Test-Path $out) {
    Remove-Item -Recurse -Force $out
}
New-Item -ItemType Directory -Force -Path $stage | Out-Null

try {
    # 静态链接 MSVC 运行库，压缩包不依赖目标机另装 VC++ 运行库。
    $env:RUSTFLAGS = '-C target-feature=+crt-static'

    # 放入五个 Euclid 字母面时把字体编进可执行文件，发布包自带 MathType 的字形。
    # 若放入了任意字体文件，逐个核验五个文件齐全且非空，防止部分缺失时静默漏编或编译失败。
    $fontDir = 'crates/mt-render/assets/fonts/mathtype'
    $euclidFonts = @('eumat1.ttf', 'eumat1b.ttf', 'eumat2.ttf', 'eufrak.ttf', 'eufrakb.ttf')
    $presentFonts = @($euclidFonts | Where-Object { Test-Path -LiteralPath (Join-Path $fontDir $_) })
    $features = @()
    if ($presentFonts.Count -gt 0) {
        foreach ($fontFile in $euclidFonts) {
            $fontPath = Join-Path $fontDir $fontFile
            if (-not (Test-Path -LiteralPath $fontPath) -or (Get-Item -LiteralPath $fontPath).Length -le 0) {
                Write-Error "$fontPath 缺失或为空文件"
                exit 1
            }
        }
        $features = @('--features', 'euclid-fonts')
        Write-Host "内嵌 Euclid 字母面：$features"
    } else {
        Write-Host "未放入 $fontDir/，按无内嵌字体构建"
    }

    cargo build --release --locked -p mathtype-rs --bin mathtype-rs @features
    if ($LASTEXITCODE -ne 0) {
        exit $LASTEXITCODE
    }

    $exe = Join-Path $root 'target\release\mathtype-rs.exe'
    if (-not (Test-Path $exe)) {
        Write-Error "未找到构建产物 $exe"
        exit 1
    }

    $expected = "mathtype-rs $version"
    $actual = (& $exe --version | Out-String).Trim()
    if ($LASTEXITCODE -ne 0) {
        exit $LASTEXITCODE
    }
    if ($actual -ne $expected) {
        Write-Error "可执行文件 --version 输出为“$actual”，预期“$expected”"
        exit 1
    }

    Copy-Item $exe (Join-Path $stage 'mathtype-rs.exe')
    Copy-Item 'LICENSE-MIT', 'LICENSE-APACHE' $stage
    Copy-Item 'crates\mt-render\assets\fonts\LM-MATH-LICENSE.txt' $stage
    Copy-Item 'assets\fonts\mathtype\NOTICE' $stage

    # 加载项随包发布。VERSION 取同一个工作区版本，install.ps1 在没有仓库 Cargo.toml 时读它。
    $stageApps = Join-Path $stage 'apps'
    New-Item -ItemType Directory -Force -Path $stageApps | Out-Null
    Copy-Item 'apps\wps-addin' $stageApps -Recurse
    [IO.File]::WriteAllText((Join-Path $stageApps 'wps-addin\VERSION'), $version)

    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $archive -CompressionLevel Optimal
    if (-not (Test-Path $archive)) {
        Write-Error "未生成 $archive"
        exit 1
    }

    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [System.IO.Compression.ZipFile]::OpenRead((Resolve-Path $archive).Path)
    $entries = @($zip.Entries | ForEach-Object { $_.FullName -replace '\\', '/' } | ForEach-Object { $_.TrimEnd('/') })
    $zip.Dispose()
    $required = @(
        'LICENSE-APACHE'
        'LICENSE-MIT'
        'LM-MATH-LICENSE.txt'
        'NOTICE'
        'mathtype-rs.exe'
        'apps/wps-addin/install.ps1'
        'apps/wps-addin/uninstall.ps1'
        'apps/wps-addin/verify.ps1'
        'apps/wps-addin/version.ps1'
        'apps/wps-addin/VERSION'
        'apps/wps-addin/main.js'
        'apps/wps-addin/ribbon.xml'
        'apps/wps-addin/images/check_bridge.png'
    )
    $missing = @($required | Where-Object { $entries -notcontains $_ })
    $unexpected = @($entries | Where-Object { $required -notcontains $_ -and $_ -notmatch '^apps(/wps-addin(/.*)?)?$' })
    if ($missing) {
        Write-Error "压缩包缺少成员：`n$($missing | Out-String)"
        exit 1
    }
    if ($unexpected) {
        Write-Error "压缩包含预期之外的成员：`n$($unexpected | Out-String)"
        exit 1
    }

    $tmp = Join-Path $env:TEMP ("mathtype-rs-" + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $tmp | Out-Null
    try {
        Expand-Archive -LiteralPath $archive -DestinationPath $tmp -Force
        $actual = (& (Join-Path $tmp 'mathtype-rs.exe') --version | Out-String).Trim()
        if ($LASTEXITCODE -ne 0) {
            exit $LASTEXITCODE
        }
        if ($actual -ne $expected) {
            Write-Error "压缩包内的可执行文件 --version 输出为“$actual”，预期“$expected”"
            exit 1
        }

        # 包内加载项必须按同一个工作区版本安装、登记、卸载。用临时 APPDATA，不碰本机配置。
        $addinSource = Join-Path $tmp 'apps\wps-addin'
        $marker = (Get-Content -Raw -LiteralPath (Join-Path $addinSource 'VERSION')).Trim()
        if ($marker -ne $version) {
            Write-Error "包内加载项版本标记为“$marker”，预期“$version”"
            exit 1
        }
        $tmpAppData = Join-Path $tmp 'appdata'
        New-Item -ItemType Directory -Force -Path $tmpAppData | Out-Null
        $savedAppData = $env:APPDATA
        try {
            $env:APPDATA = $tmpAppData
            try {
                & (Join-Path $addinSource 'install.ps1') -AddinName MathTypeRs
            }
            catch {
                Write-Error "包内 install.ps1 失败：$($_.Exception.Message)"
                exit 1
            }
            $jsAddons = Join-Path $tmpAppData 'kingsoft\wps\jsaddons'
            $installed = Join-Path $jsAddons "MathTypeRs_$version"
            if (-not (Test-Path -LiteralPath $installed)) {
                Write-Error "install.ps1 未生成 $installed"
                exit 1
            }
            foreach ($manifest in @('jsplugins.xml', 'publish.xml')) {
                $doc = [xml](Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $jsAddons $manifest))
                $entry = $doc.jsplugins.jsplugin | Where-Object { $_.name -eq 'MathTypeRs' } | Select-Object -First 1
                if (-not $entry -or $entry.version -ne $version) {
                    Write-Error "$manifest 中的加载项版本不是 $version"
                    exit 1
                }
            }
            $stamped = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $installed 'js\main.js')
            if (-not $stamped.Contains("var ADDIN_VERSION = '$version';")) {
                Write-Error "安装后的 main.js 没有写入版本 $version"
                exit 1
            }
            if (-not $stamped.Contains("var BRIDGE_PLATFORM = 'windows';")) {
                Write-Error '安装后的 main.js 没有写入 Windows 启动说明'
                exit 1
            }

            # 安装脚本给当前用户写一条登录自启动项，指向包内的可执行文件。卸载要把它清掉：
            # 这条检查在共享 Windows runner 上证明往返不残留，也证明路径解析正确。
            $runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
            # TEMP 可能是 8.3 短名，Join-Path 得到短名路径，注册表里存的是 Resolve-Path 的长名。
            # 逐字比较会不相等，按 Windows 的路径等价规则比较。
            $expectedTarget = (Join-Path $tmp 'mathtype-rs.exe')
            $logon = Get-ItemProperty -Path $runKey -Name 'MathTypeRsBridge' -ErrorAction SilentlyContinue
            $logonMatches = $false
            if ($logon -and $logon.MathTypeRsBridge -match '^"(.*)" --serve 8760$') {
                $logonMatches = [String]::Equals(
                    [IO.Path]::GetFullPath($Matches[1]),
                    [IO.Path]::GetFullPath($expectedTarget),
                    [StringComparison]::OrdinalIgnoreCase
                )
            }
            if (-not $logonMatches) {
                Write-Error "install.ps1 未写自启动项 MathTypeRsBridge，或指向不对：$($logon.MathTypeRsBridge)"
                exit 1
            }

            try {
                & (Join-Path $addinSource 'uninstall.ps1') -AddinName MathTypeRs
            }
            catch {
                Write-Error "包内 uninstall.ps1 失败：$($_.Exception.Message)"
                exit 1
            }
            if (Test-Path -LiteralPath $installed) {
                Write-Error "uninstall.ps1 未删除 $installed"
                exit 1
            }
            $logon = Get-ItemProperty -Path $runKey -Name 'MathTypeRsBridge' -ErrorAction SilentlyContinue
            if ($logon) {
                Write-Error 'uninstall.ps1 未删除自启动项 MathTypeRsBridge'
                exit 1
            }
        }
        finally {
            $env:APPDATA = $savedAppData
            # 失败退出时也不能在共享 runner 上留下指向临时目录的自启动项。
            Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name 'MathTypeRsBridge' -ErrorAction SilentlyContinue
        }
    }
    finally {
        Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
    }

    $packaged = $true
}
finally {
    Remove-Item -Recurse -Force $stage -ErrorAction SilentlyContinue
    if (-not $packaged -and (Test-Path -LiteralPath $archive)) {
        Remove-Item -Force -LiteralPath $archive -ErrorAction SilentlyContinue
    }
}

Write-Host "已生成 $archive"
