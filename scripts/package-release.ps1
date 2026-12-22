param(
    [string]$ReleaseDir = (Join-Path $PSScriptRoot '..\target\release'),
    [string]$OutputDir = $ReleaseDir,
    [string]$ModelSource = (Join-Path $ReleaseDir 'models\paddleocr-v5')
)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$release = (Resolve-Path -LiteralPath $ReleaseDir).Path
$output = [IO.Path]::GetFullPath($OutputDir)
New-Item -ItemType Directory -Force -Path $output | Out-Null
$exe = Join-Path $release 'kutilities-desktop.exe'
$directml = Join-Path $release 'DirectML.dll'
foreach ($file in @($exe, $directml)) {
    if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw "Required build file not found: $file" }
}

function Assert-X64Pe([string]$Path) {
    $stream = [IO.File]::OpenRead($Path)
    $reader = [IO.BinaryReader]::new($stream)
    try {
        if ($reader.ReadUInt16() -ne 0x5A4D) { throw "Not a PE executable: $Path" }
        $stream.Position = 0x3c
        $pe = $reader.ReadUInt32()
        if ($pe -gt ($stream.Length - 6)) { throw "Invalid PE header: $Path" }
        $stream.Position = $pe
        if ($reader.ReadUInt32() -ne 0x4550 -or $reader.ReadUInt16() -ne 0x8664) { throw "Not an x64 PE file: $Path" }
    } finally { $reader.Dispose() }
}

function Get-RealFile([string]$Path) {
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) {
        $target = @($item.Target)[0]
        if (-not $target) { throw "Cannot resolve link: $Path" }
        if (-not [IO.Path]::IsPathRooted($target)) { $target = Join-Path $item.DirectoryName $target }
        $item = Get-Item -LiteralPath $target -Force
    }
    if ($item.Length -le 0 -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw "Invalid or unresolved file: $Path" }
    return $item.FullName
}

function Find-VcRuntime {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (-not (Test-Path -LiteralPath $vswhere -PathType Leaf)) { throw 'vswhere.exe not found; install Visual C++ Build Tools and redistributables.' }
    $instances = @(& $vswhere -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath)
    foreach ($instance in $instances) {
        $redist = Join-Path $instance 'VC\Redist\MSVC'
        if (-not (Test-Path -LiteralPath $redist -PathType Container)) { continue }
        $versions = Get-ChildItem -LiteralPath $redist -Directory | Where-Object { $_.Name -match '^\d+(\.\d+)+$' } | Sort-Object { [version]$_.Name } -Descending
        foreach ($version in $versions) {
            $arch = Join-Path $version.FullName 'x64'
            if (-not (Test-Path -LiteralPath $arch -PathType Container)) { continue }
            $crt = Get-ChildItem -LiteralPath $arch -Directory -Filter 'Microsoft.VC*.CRT' | Select-Object -First 1
            if ($crt) { return $crt.FullName }
        }
    }
    throw 'x64 Visual C++ runtime files were not found under Visual Studio VC\Redist\MSVC.'
}

$runtime = Find-VcRuntime
$directmlSource = Get-RealFile $directml
# Matches DirectML 1.15.4 distributed with the locked ort-sys Windows package.
$directmlSha256 = '9c9e6d822561c6c41b90e6994b3e8857cf1d66dbfb1e0c4c799c7c89b4e92da1'
if ((Get-FileHash -LiteralPath $directmlSource -Algorithm SHA256).Hash -ne $directmlSha256) { throw 'Unexpected DirectML.dll; rebuild the locked dependencies or review and update the pinned hash.' }
Assert-X64Pe $exe
Assert-X64Pe $directmlSource
$tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
$stage = Join-Path $tempRoot ('KUtilities-package-' + [guid]::NewGuid().ToString('N'))
$fullStage = [IO.Path]::GetFullPath($stage)
if (-not $fullStage.StartsWith($tempRoot, [StringComparison]::OrdinalIgnoreCase)) { throw 'Invalid temporary package path.' }
$package = Join-Path $stage 'KUtilities'
$archive = Join-Path $stage 'KUtilities-windows-x64.zip'
$extract = Join-Path $stage 'verify'
try {
    New-Item -ItemType Directory -Path $package | Out-Null
    Copy-Item -LiteralPath $exe -Destination (Join-Path $package 'kutilities-desktop.exe')
    Copy-Item -LiteralPath $directmlSource -Destination (Join-Path $package 'DirectML.dll')
    foreach ($name in @('msvcp140.dll','msvcp140_1.dll','vcruntime140.dll','vcruntime140_1.dll')) {
        $src = Join-Path $runtime $name
        if (-not (Test-Path -LiteralPath $src -PathType Leaf)) { throw "Missing Visual C++ runtime file: $src" }
        Assert-X64Pe $src
        Copy-Item -LiteralPath $src -Destination (Join-Path $package $name)
    }
    foreach ($name in @('README.md','LICENSE','THIRD_PARTY_NOTICES.md','THIRD_PARTY_DEPENDENCIES.md')) {
        Copy-Item -LiteralPath (Join-Path $repo $name) -Destination (Join-Path $package $name)
    }
    New-Item -ItemType Directory -Path (Join-Path $package 'licenses') | Out-Null
    Copy-Item -LiteralPath (Join-Path $repo 'licenses\DIRECTML-NOTICE.txt') -Destination (Join-Path $package 'licenses\DIRECTML-NOTICE.txt')
    $modelDir = Join-Path $package 'models\paddleocr-v5'
    New-Item -ItemType Directory -Force -Path $modelDir | Out-Null
    $models = @{
        'det.onnx' = 'a431985659dc921974177a95adcfbb90fd9e51989a5e04d70d0b75f597b6e61d'
        'rec_multi.onnx' = 'da72dc72ca4dc220df0dfde68c1dedc31c58d3e76a25871122e5056227d50092'
        'rec_thai.onnx' = '27618be66018f8598ac0a526a593f9f1cebf794e7eded93428e8fb016e537f5f'
    }
    foreach ($name in $models.Keys) {
        $src = Join-Path $ModelSource $name
        if ((Test-Path -LiteralPath $src -PathType Leaf) -and ((Get-FileHash -LiteralPath $src -Algorithm SHA256).Hash -eq $models[$name])) {
            Copy-Item -LiteralPath $src -Destination (Join-Path $modelDir $name)
        }
    }
    & (Join-Path $PSScriptRoot 'install-paddleocr-models.ps1') -Destination $modelDir
    $manifest = Join-Path $package 'SHA256SUMS.txt'
    $entries = Get-ChildItem -LiteralPath $package -File -Recurse | Sort-Object FullName | ForEach-Object {
        $relative = $_.FullName.Substring($package.Length + 1).Replace('\','/')
        "$( (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant() )  $relative"
    }
    [IO.File]::WriteAllLines($manifest, [string[]]$entries, [Text.UTF8Encoding]::new($false))
    Compress-Archive -LiteralPath $package -DestinationPath $archive -CompressionLevel Optimal
    Expand-Archive -LiteralPath $archive -DestinationPath $extract
    $unpacked = Join-Path $extract 'KUtilities'
    foreach ($line in Get-Content -LiteralPath (Join-Path $unpacked 'SHA256SUMS.txt')) {
        if ($line -notmatch '^([0-9a-f]{64})  (.+)$') { throw 'Invalid package checksum manifest.' }
        $expected = $Matches[1]; $relative = $Matches[2].Replace('/','\')
        $file = Join-Path $unpacked $relative
        if (-not (Test-Path -LiteralPath $file -PathType Leaf) -or (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $expected) { throw "Package checksum failed: $relative" }
    }
    # The extracted executable loads DirectML before main, then initializes both OCR models.
    $oldModelDir = $env:KUTILITIES_OCR_MODEL_DIR
    try {
        $env:KUTILITIES_OCR_MODEL_DIR = Join-Path $unpacked 'models\paddleocr-v5'
        $process = Start-Process -FilePath (Join-Path $unpacked 'kutilities-desktop.exe') -ArgumentList '--verify-package' -WorkingDirectory $unpacked -WindowStyle Hidden -PassThru
        if (-not $process.WaitForExit(120000)) { Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue; throw 'Extracted package verification timed out.' }
        if ($process.ExitCode -ne 0) { throw "Extracted package verification failed with exit code $($process.ExitCode)." }
    } finally { $env:KUTILITIES_OCR_MODEL_DIR = $oldModelDir }
    $destination = Join-Path $output 'KUtilities-windows-x64.zip'
    Move-Item -LiteralPath $archive -Destination $destination -Force
    $digest = (Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText("$destination.sha256", "$digest  KUtilities-windows-x64.zip`n", [Text.UTF8Encoding]::new($false))
    Write-Host "Verified package: $destination"
    Write-Host "SHA256: $digest"
} finally {
    if (Test-Path -LiteralPath $fullStage) { Remove-Item -LiteralPath $fullStage -Recurse -Force }
}
