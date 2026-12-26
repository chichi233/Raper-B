# RaperB x64 MSI packaging. Builds the Tauri executable and wraps only the
# main executable in a per-user Windows Installer package. Does not include
# models, inference engines, runtimes, or user data.
#
# Usage from the repository root:
#   powershell -NoProfile -ExecutionPolicy Bypass -File pack\build_msi.ps1 -Offline
#   powershell -NoProfile -ExecutionPolicy Bypass -File pack\build_msi.ps1 -SkipBuild
# With -UnsignedForSignPath the MSI and a byte-identical copy of the app are
# written to out\ci-msi-unsigned\{installer-x64,app-x64}\ for SignPath; the
# files are intentionally unsigned and must not be published as-is.
# WixBin may also come from HLZ_WIX_BIN. If it is absent, the script downloads
# the official WiX 3.14.1 binaries to %TEMP%\hlz-wix314 and checks their hash.
param(
    [string]$Version = '1.0.1',
    [switch]$SkipBuild,
    [switch]$Offline,
    [switch]$UnsignedForSignPath,
    [string]$WixBin = $env:HLZ_WIX_BIN
)
$ErrorActionPreference = 'Stop'
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "Version must look like 1.0.1 (got '$Version')." }

$here = (Resolve-Path (Split-Path -Parent $MyInvocation.MyCommand.Path)).Path
$src = (Resolve-Path (Join-Path $here '..')).Path
$task = $src
$target = 'x86_64-pc-windows-msvc'
$wixVersion = 'WiX 3.14.1 (3.14.1.8722)'
$wixUrl = 'https://github.com/wixtoolset/wix3/releases/download/wix3141rtm/wix314-binaries.zip'
$wixZipSha = '6ac824e1642d6f7277d0ed7ea09411a508f6116ba6fae0aa5f2c7daa2ff43d31'

function Get-PeMachine([string]$Path) {
    $fs = [IO.File]::Open($Path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    try {
        $br = New-Object IO.BinaryReader($fs)
        if ($br.ReadUInt16() -ne 0x5A4D) { throw "Not an MZ executable: $Path" }
        $fs.Position = 0x3C
        $peOffset = $br.ReadInt32()
        $fs.Position = $peOffset
        if ($br.ReadUInt32() -ne 0x00004550) { throw "Missing PE signature: $Path" }
        return $br.ReadUInt16()
    } finally { $fs.Dispose() }
}

function Resolve-WixBin([string]$Requested) {
    if (-not [string]::IsNullOrWhiteSpace($Requested)) {
        $candidate = $Requested
    } else {
        $cache = Join-Path $env:TEMP 'hlz-wix314'
        $candidate = Join-Path $cache 'bin'
        if (-not (Test-Path -LiteralPath (Join-Path $candidate 'candle.exe') -PathType Leaf)) {
            New-Item -ItemType Directory -Path $cache -Force | Out-Null
            $zip = Join-Path $cache 'wix314-binaries.zip'
            if (-not (Test-Path -LiteralPath $zip -PathType Leaf)) {
                Write-Host "Downloading official $wixVersion binaries to $zip"
                & curl.exe -fL --retry 3 --connect-timeout 20 -sS -o $zip $wixUrl
                if ($LASTEXITCODE -ne 0) { throw "WiX download failed (curl exit $LASTEXITCODE). Pass -WixBin to an existing bin folder." }
            }
            $actual = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
            if ($actual -ne $wixZipSha) { throw "WiX zip SHA-256 mismatch: $actual" }
            Expand-Archive -LiteralPath $zip -DestinationPath $cache -Force
        }
    }
    $resolved = (Resolve-Path -LiteralPath $candidate).Path
    foreach ($tool in @('candle.exe', 'light.exe', 'WixUIExtension.dll')) {
        if (-not (Test-Path -LiteralPath (Join-Path $resolved $tool) -PathType Leaf)) { throw "Missing WiX file: $tool in $resolved" }
    }
    $ver = (Get-Item -LiteralPath (Join-Path $resolved 'candle.exe')).VersionInfo.FileVersion
    if (-not $ver.StartsWith('3.14.1')) { throw "Expected $wixVersion, got $ver at $resolved" }
    return $resolved
}

if (-not $SkipBuild) {
    # Use cargo already on PATH (rustup in CI, or a local install). Fall back to the legacy location if needed.
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        $fallbackCargoBin = 'C:\Program Files\Rust\cargo\bin'
        if ((Test-Path -LiteralPath (Join-Path $fallbackCargoBin 'cargo.exe')) -and $env:Path -notlike "*$fallbackCargoBin*") { $env:Path = "$fallbackCargoBin;$env:Path" }
    }
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { throw 'cargo was not found on PATH. Install Rust (rustup) first.' }
    $cargoArgs = @('build', '--release', '--target', $target, '-p', 'hlz-desktop')
    if ($Offline) { $cargoArgs += '--offline' }
    Push-Location $src
    try {
        & cargo @cargoArgs
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed for ${target}: exit $LASTEXITCODE" }
    } finally { Pop-Location }
}

$appExe = Join-Path $task "tmp\target\$target\release\hlz-desktop.exe"
if (-not (Test-Path -LiteralPath $appExe -PathType Leaf)) { throw "Missing compiled binary: $appExe" }
if ((Get-PeMachine $appExe) -ne 0x8664) { throw "Compiled binary is not x64: $appExe" }
$productVersion = (Get-Item -LiteralPath $appExe).VersionInfo.ProductVersion
if (($productVersion -split '\s+')[0] -ne $Version) { throw "Built executable version '$productVersion' does not match Version '$Version'; bump the source version first." }
$appHash = (Get-FileHash -LiteralPath $appExe -Algorithm SHA256).Hash.ToLowerInvariant()
Write-Host "app: $((Get-Item -LiteralPath $appExe).Length) bytes  sha256=$appHash"

$wix = Resolve-WixBin $WixBin
$buildDir = Join-Path $task 'tmp\msi-build'
$objDir = Join-Path $buildDir 'obj'
$scratch = Join-Path $buildDir 'scratch'
foreach ($d in @($objDir, $scratch)) {
    if (Test-Path -LiteralPath $d) { Remove-Item -LiteralPath $d -Recurse -Force }
    New-Item -ItemType Directory -Path $d -Force | Out-Null
}
$oldTemp = $env:TEMP
$oldTmp = $env:TMP
$env:TEMP = $scratch
$env:TMP = $scratch
try {
    $wxs = Join-Path $here 'msi\RaperB.wxs'
    $icon = Join-Path $src 'apps\hlz-app\icons\icon.ico'
    $obj = Join-Path $objDir 'RaperB.wixobj'
    $stagedMsi = Join-Path $buildDir "RaperB-$Version-Windows-x64.msi"
    & (Join-Path $wix 'candle.exe') -nologo -arch x64 "-dAppVersion=$Version" "-dAppExePath=$appExe" "-dIconFile=$icon" -out $obj $wxs
    if ($LASTEXITCODE -ne 0) { throw "candle failed: exit $LASTEXITCODE" }
    & (Join-Path $wix 'light.exe') -nologo -ext WixUIExtension -cultures:zh-cn -out $stagedMsi $obj
    if ($LASTEXITCODE -ne 0) { throw "light failed: exit $LASTEXITCODE" }
} finally {
    $env:TEMP = $oldTemp
    $env:TMP = $oldTmp
}

$outDir = Join-Path $task 'out'
New-Item -ItemType Directory -Path $outDir -Force | Out-Null
$baseName = "RaperB-$Version-Windows-x64.msi"
if ($UnsignedForSignPath) {
    # SignPath hand-off: the MSI embeds the app copy; sign inner binaries first, then the MSI.
    $ciRoot = Join-Path $outDir 'ci-msi-unsigned'
    $outFile = Join-Path $ciRoot "installer-x64\$baseName"
    $appCopyDir = Join-Path $ciRoot 'app-x64'
    New-Item -ItemType Directory -Path (Split-Path -Parent $outFile) -Force | Out-Null
    New-Item -ItemType Directory -Path $appCopyDir -Force | Out-Null
    Copy-Item -LiteralPath $stagedMsi -Destination $outFile -Force
    Copy-Item -LiteralPath $appExe -Destination (Join-Path $appCopyDir 'RaperB.exe') -Force
    $hash = (Get-FileHash -LiteralPath $outFile -Algorithm SHA256).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText("$outFile.sha256", "$hash  $baseName`r`n", [Text.Encoding]::ASCII)
    $appHash = (Get-FileHash -LiteralPath (Join-Path $appCopyDir 'RaperB.exe') -Algorithm SHA256).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText((Join-Path $appCopyDir 'RaperB.exe.sha256'), "$appHash  RaperB.exe`r`n", [Text.Encoding]::ASCII)
    Write-Host "ci-unsigned msi: $outFile ($((Get-Item -LiteralPath $outFile).Length) bytes) sha256=$hash"
    Write-Host "ci-unsigned app: $(Join-Path $appCopyDir 'RaperB.exe') sha256=$appHash"
    Write-Host 'signature: NotSigned (unsigned on purpose; SignPath signs it)'
    return
}
$outFile = Join-Path $outDir $baseName
$outSha = "$outFile.sha256"
# out\ is disposable build output; overwrite in place.
Copy-Item -LiteralPath $stagedMsi -Destination $outFile -Force
$hash = (Get-FileHash -LiteralPath $outFile -Algorithm SHA256).Hash.ToLowerInvariant()
[IO.File]::WriteAllText($outSha, "$hash  $baseName`r`n", [Text.Encoding]::ASCII)
Write-Host "out: $outFile ($((Get-Item -LiteralPath $outFile).Length) bytes)"
Write-Host "sha256: $hash"
Write-Host ("signature: " + (Get-AuthenticodeSignature -LiteralPath $outFile).Status)
