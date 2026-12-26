# RaperB release build + Inno Setup packaging (x64 / ARM64).
#
# Signing is done in the cloud (SignPath Foundation) or by a local certificate:
#   * -UnsignedForCI : release-named, UNSIGNED installers under out\ci-unsigned.
#     Used only by GitHub Actions to hand an artifact to SignPath. Never publish
#     these files; SignPath signs the inner apps and the installer afterwards.
#     powershell -NoProfile -ExecutionPolicy Bypass -File pack/build.ps1 -Arch x64 -UnsignedForCI
#   * Local certificated release (legacy path, requires your own PFX/thumbprint):
#     RAPERB_SIGN_PFX / RAPERB_SIGN_PFX_PASSWORD (or RAPERB_SIGN_THUMBPRINT)
#     powershell -NoProfile -ExecutionPolicy Bypass -File pack/build.ps1 -Arch all
#   * -UnsignedTest : local packaging QA only, separate AppId, out\unsigned-qa.
#
# Optional: -InnoPath (or env HLZ_ISCC) points at ISCC.exe; -WebView2Bootstrapper
# (or env HLZ_WEBVIEW2_BOOTSTRAPPER) embeds Microsoft's WebView2 bootstrapper.
param(
    [ValidateSet('x64', 'arm64', 'all')]
    [string]$Arch = 'all',
    [string]$Version = '1.0.1',
    [switch]$SkipBuild,
    [switch]$Offline,
    [switch]$UnsignedTest,
    [switch]$UnsignedForCI,
    [string]$InnoPath = $env:HLZ_ISCC,
    [string]$WebView2Bootstrapper = $env:HLZ_WEBVIEW2_BOOTSTRAPPER,
    [string]$TimestampUrl = $env:RAPERB_TIMESTAMP_URL
)
$ErrorActionPreference = 'Stop'
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "Version must look like 1.0.1 (got '$Version')." }
if (-not [string]::IsNullOrWhiteSpace($TimestampUrl)) { $env:RAPERB_TIMESTAMP_URL = $TimestampUrl }
if ($UnsignedTest -and $UnsignedForCI) { throw "-UnsignedTest and -UnsignedForCI are mutually exclusive." }

# Resolve paths relative to the repository root (the parent of pack\).
$here = (Resolve-Path (Split-Path -Parent $MyInvocation.MyCommand.Path)).Path
$src = (Resolve-Path (Join-Path $here '..')).Path
$task = $src
$iscc = if (-not [string]::IsNullOrWhiteSpace($InnoPath)) { $InnoPath } else {
    $candidates = @(
        'C:\Program Files\Inno Setup 6\ISCC.exe',
        'C:\Program Files (x86)\Inno Setup 6\ISCC.exe',
        (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'),
        (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe')
    )
    ($candidates | Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Leaf) } | Select-Object -First 1)
}
if ([string]::IsNullOrWhiteSpace($iscc) -or -not (Test-Path -LiteralPath $iscc -PathType Leaf)) { throw "ISCC.exe not found. Install Inno Setup 6 or pass -InnoPath / set HLZ_ISCC." }
$signer = Join-Path $here 'sign.ps1'
$psExe = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
$webViewBootstrapper = $null
if (-not [string]::IsNullOrWhiteSpace($WebView2Bootstrapper)) {
    if (-not (Test-Path -LiteralPath $WebView2Bootstrapper -PathType Leaf)) { throw "WebView2 bootstrapper not found: $WebView2Bootstrapper" }
    $webViewBootstrapper = (Resolve-Path -LiteralPath $WebView2Bootstrapper).Path
}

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
function Invoke-Signer([string[]]$SignerArgs, [string]$FailMessage) {
    & $psExe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $signer @SignerArgs
    if ($LASTEXITCODE -ne 0) { throw "$FailMessage (exit $LASTEXITCODE)" }
}
function Publish-Artifact([string]$From, [string]$To, [string]$ShaFile) {
    $dir = Split-Path -Parent $To
    if (-not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
    # out\ is disposable build output; overwrite in place (CI publishes a fresh directory per run).
    Copy-Item -LiteralPath $From -Destination $To -Force
    $hash = (Get-FileHash -LiteralPath $To -Algorithm SHA256).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText($ShaFile, "$hash  $(Split-Path -Leaf $To)`r`n", [Text.Encoding]::ASCII)
    return $hash
}

if ($UnsignedForCI) {
    Write-Host '== UNSIGNED FOR CI: release-named packages without a signature; SignPath will sign inner binaries and the installer'
} elseif (-not $UnsignedTest) {
    Write-Host '== signing preflight (local certificate release build)'
    $preflightArgs = @('-Mode', 'CheckOnly')
    if (-not [string]::IsNullOrWhiteSpace($TimestampUrl)) { $preflightArgs += @('-TimestampUrl', $TimestampUrl) }
    Invoke-Signer $preflightArgs 'Signing preflight failed; no unsigned release package was emitted'
} else {
    Write-Host '== UNSIGNED QA MODE: output is not a release and uses the isolated test AppId'
}

if (-not $SkipBuild) {
    # Use the cargo/rustup already on PATH (rustup in CI, or a local install). Only fall back to the legacy location.
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        $fallbackCargoBin = 'C:\Program Files\Rust\cargo\bin'
        if ((Test-Path -LiteralPath (Join-Path $fallbackCargoBin 'cargo.exe')) -and $env:Path -notlike "*$fallbackCargoBin*") { $env:Path = "$fallbackCargoBin;$env:Path" }
    }
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { throw 'cargo was not found on PATH. Install Rust (rustup) first.' }
    Remove-Item Env:TAURI_CONFIG -ErrorAction SilentlyContinue
}

$arches = if ($Arch -eq 'all') { @('x64', 'arm64') } else { @($Arch) }
$published = @()
foreach ($a in $arches) {
    if ($a -eq 'x64') {
        $target = 'x86_64-pc-windows-msvc'
        $allowed = 'x64compatible'
        $expectedMachine = 0x8664
    } else {
        $target = 'aarch64-pc-windows-msvc'
        $allowed = 'arm64'
        $expectedMachine = 0xAA64
    }
    Write-Host "== $a ($target)"
    if (-not $SkipBuild) {
        $cargoArgs = @('build', '--release', '--target', $target, '-p', 'hlz-desktop', '-p', 'hlz-core')
        if ($Offline) { $cargoArgs += '--offline' }
        Push-Location $src
        try {
            & cargo @cargoArgs
            if ($LASTEXITCODE -ne 0) { throw "cargo build failed for ${target}: exit $LASTEXITCODE" }
        } finally { Pop-Location }
    }
    $rel = Join-Path $task "tmp\target\$target\release"
    $appExe = Join-Path $rel 'hlz-desktop.exe'
    $coreExe = Join-Path $rel 'hlz-core.exe'
    foreach ($f in @($appExe, $coreExe)) {
        if (-not (Test-Path -LiteralPath $f -PathType Leaf)) { throw "Missing compiled binary: $f" }
        $machine = Get-PeMachine $f
        if ($machine -ne $expectedMachine) { throw ("PE machine for {0} is 0x{1:X4}, expected 0x{2:X4}" -f $f, $machine, $expectedMachine) }
    }
    $productVersion = (Get-Item -LiteralPath $appExe).VersionInfo.ProductVersion
    if (($productVersion -split '\s+')[0] -ne $Version) { throw "Built executable version '$productVersion' does not match Version '$Version'; bump source version first." }
    $appHash = (Get-FileHash -LiteralPath $appExe -Algorithm SHA256).Hash.ToLowerInvariant()
    $coreHash = (Get-FileHash -LiteralPath $coreExe -Algorithm SHA256).Hash.ToLowerInvariant()
    Write-Host ("source app: {0} bytes machine=0x{1:X4} sha256={2}" -f (Get-Item -LiteralPath $appExe).Length, $expectedMachine, $appHash)
    Write-Host ("source core: {0} bytes sha256={1}" -f (Get-Item -LiteralPath $coreExe).Length, $coreHash)

    $qaRoot = Join-Path $task "tmp\qa\unsigned-$a"
    $stage = Join-Path $task "tmp\package\$a"
    $workRoot = if ($UnsignedTest) { $qaRoot } else { $stage }
    if (Test-Path -LiteralPath $workRoot) { Remove-Item -LiteralPath $workRoot -Recurse -Force }
    New-Item -ItemType Directory -Path $workRoot -Force | Out-Null
    if ($UnsignedTest) {
        $baseName = "RaperB-$Version-Windows-$a-QA-UNSIGNED"
        $publishDir = Join-Path $task 'out\unsigned-qa'
    } elseif ($UnsignedForCI) {
        $baseName = "RaperB-$Version-Windows-$a-Setup"
        $publishDir = Join-Path $task 'out\ci-unsigned'
    } else {
        $baseName = "RaperB-$Version-Windows-$a-Setup"
        $publishDir = Join-Path $task 'out'
    }
    # Emit the CI hand-off directory as a self-contained SignPath input:
    #   app\RaperB.exe, app\RaperB-Core.exe, installer\<setup>.exe (+ sha256).
    # The outer installer is compiled from these exact bytes; SignPath signs the
    # two inner binaries first and then the installer in the same request.
    $stageApp = Join-Path $workRoot 'RaperB.exe'
    $stageCore = Join-Path $workRoot 'RaperB-Core.exe'
    Copy-Item -LiteralPath $appExe -Destination $stageApp
    Copy-Item -LiteralPath $coreExe -Destination $stageCore

    $outDir = if ($UnsignedForCI) { Join-Path $publishDir ("$a\installer") } else { Join-Path $workRoot 'out' }
    if ($UnsignedForCI) { New-Item -ItemType Directory -Path $outDir -Force | Out-Null } else { New-Item -ItemType Directory -Path $outDir -Force | Out-Null }
    $issArgs = @('/Qp')
    if ($UnsignedTest) {
        $issArgs += '/DTestInstall=1'
    } elseif ($UnsignedForCI) {
        $issArgs += '/DUnsignedForCI=1'
    } else {
        # Inno expands $f to the quoted temporary target file. Inno verifies
        # each returned signature and fails compilation if it is absent/invalid.
        $signCommand = 'powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "' + $signer + '" -Mode Sign -File $f'
        $issArgs += "/Sraperb=$signCommand"
        $issArgs += '/DUseSignTool=1'
    }
    if ($webViewBootstrapper) {
        $issArgs += "/DWebView2Bootstrapper=$webViewBootstrapper"
        $issArgs += '/DIncludeWebView2=1'
    }
    $issArgs += @(
        "/DAppVersion=$Version",
        "/DAppArch=$a",
        "/DArchAllowed=$allowed",
        "/DArchInstallMode=$allowed",
        "/DAppExe=$stageApp",
        "/DOutputDir=$outDir",
        "/DOutputBaseFilename=$baseName",
        (Join-Path $here 'hlz.iss')
    )
    Write-Host "== Inno Setup compile ($a)"
    & $iscc @issArgs
    if ($LASTEXITCODE -ne 0) { throw "ISCC failed for ${a}: exit $LASTEXITCODE" }
    $builtSetup = Join-Path $outDir ($baseName + '.exe')
    if (-not (Test-Path -LiteralPath $builtSetup -PathType Leaf)) { throw "Expected installer not produced: $builtSetup" }

    if ($UnsignedForCI) {
        $appDir = Join-Path $publishDir ("$a\app")
        New-Item -ItemType Directory -Path $appDir -Force | Out-Null
        $destApp = Join-Path $appDir 'RaperB.exe'
        Copy-Item -LiteralPath $stageApp -Destination $destApp -Force
        [IO.File]::WriteAllText($destApp + '.sha256', ((Get-FileHash -LiteralPath $destApp -Algorithm SHA256).Hash.ToLowerInvariant() + "  RaperB.exe`r`n"), [Text.Encoding]::ASCII)
        $destCore = Join-Path $appDir 'RaperB-Core.exe'
        Copy-Item -LiteralPath $stageCore -Destination $destCore -Force
        [IO.File]::WriteAllText($destCore + '.sha256', ((Get-FileHash -LiteralPath $destCore -Algorithm SHA256).Hash.ToLowerInvariant() + "  RaperB-Core.exe`r`n"), [Text.Encoding]::ASCII)
        $destSetup = $builtSetup
        $setupHash = (Get-FileHash -LiteralPath $destSetup -Algorithm SHA256).Hash.ToLowerInvariant()
        [IO.File]::WriteAllText($destSetup + '.sha256', "$setupHash  $baseName.exe`r`n", [Text.Encoding]::ASCII)
        $published += [pscustomobject]@{
            Arch        = $a
            Mode        = 'UNSIGNED_FOR_SIGNPATH'
            Setup       = $destSetup
            SetupBytes  = (Get-Item -LiteralPath $destSetup).Length
            SetupSha256 = $setupHash
            Core        = $destCore
            CoreSha256  = (Get-FileHash -LiteralPath $destCore -Algorithm SHA256).Hash.ToLowerInvariant()
        }
        continue
    }

    if (-not $UnsignedTest) {
        Write-Host "== Authenticode verification of final installer ($a)"
        Invoke-Signer @('-Mode', 'Verify', '-File', $builtSetup) "Final installer signature verification failed ($a)"
    }

    $destSetup = Join-Path $publishDir ($baseName + '.exe')
    $setupHash = Publish-Artifact $builtSetup $destSetup ($destSetup + '.sha256')
    $coreName = if ($UnsignedTest) { "RaperB-Core-$Version-Windows-$a-QA-UNSIGNED.exe" } else { "RaperB-Core-$Version-Windows-$a.exe" }
    $destCore = Join-Path $publishDir $coreName
    $publishedCoreHash = Publish-Artifact $stageCore $destCore ($destCore + '.sha256')
    $published += [pscustomobject]@{
        Arch        = $a
        Mode        = $(if ($UnsignedTest) { 'UNSIGNED_QA' } else { 'SIGNED_RELEASE' })
        Setup       = $destSetup
        SetupBytes  = (Get-Item -LiteralPath $destSetup).Length
        SetupSha256 = $setupHash
        Core        = $destCore
        CoreSha256  = $publishedCoreHash
    }
}
Write-Host '== summary'
$published | ForEach-Object {
    Write-Host ("[{0}] {1} bytes={2} sha256={3} setup={4}" -f $_.Arch, $_.Mode, $_.SetupBytes, $_.SetupSha256, $_.Setup)
    Write-Host ("[{0}] core={1} sha256={2}" -f $_.Arch, $_.Core, $_.CoreSha256)
}
