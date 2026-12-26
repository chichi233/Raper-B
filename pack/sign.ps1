# RaperB Authenticode signing helper (Windows PowerShell 5.1 compatible).
# Signer selection (exactly one):
#   RAPERB_SIGN_PFX + RAPERB_SIGN_PFX_PASSWORD  -> PFX file
#   RAPERB_SIGN_THUMBPRINT + optional RAPERB_SIGN_STORE (CurrentUser|LocalMachine)
# Optional: RAPERB_TIMESTAMP_URL, RAPERB_SIGNTOOL, RAPERB_SIGN_EXPECTED_SUBJECT.
# Modes: CheckOnly (validate configured signer, no files changed), Sign, Verify.
[CmdletBinding()]
param(
    [ValidateSet('CheckOnly', 'Sign', 'Verify')]
    [string]$Mode = 'Sign',
    [string]$File,
    [string]$TimestampUrl = $env:RAPERB_TIMESTAMP_URL,
    [string]$PfxPath = $env:RAPERB_SIGN_PFX,
    [string]$PfxPassword = $env:RAPERB_SIGN_PFX_PASSWORD,
    [string]$Thumbprint = $env:RAPERB_SIGN_THUMBPRINT,
    [string]$CertStore = $(if ($env:RAPERB_SIGN_STORE) { $env:RAPERB_SIGN_STORE } else { 'CurrentUser' }),
    [string]$Signtool = $env:RAPERB_SIGNTOOL
)
$ErrorActionPreference = 'Stop'
$script:CodeSigningOid = '1.3.6.1.5.5.7.3.3'
function Fail([string]$Message, [int]$Code = 1) {
    [Console]::Error.WriteLine('sign: ' + $Message)
    exit $Code
}
function Find-SignTool([string]$Explicit) {
    if (-not [string]::IsNullOrWhiteSpace($Explicit)) {
        if (Test-Path -LiteralPath $Explicit -PathType Leaf) { return (Resolve-Path -LiteralPath $Explicit).Path }
        Fail "RAPERB_SIGNTOOL / -Signtool does not exist: $Explicit"
    }
    $roots = @(
        'C:\Program Files (x86)\Windows Kits\10\bin',
        'C:\Program Files\Windows Kits\10\bin'
    )
    foreach ($root in $roots) {
        if (-not (Test-Path -LiteralPath $root -PathType Container)) { continue }
        $found = Get-ChildItem -LiteralPath $root -Directory |
            Sort-Object Name -Descending |
            ForEach-Object { Join-Path $_.FullName 'x64\signtool.exe' } |
            Where-Object { Test-Path -LiteralPath $_ -PathType Leaf }
        if ($found) { return @($found)[0] }
    }
    $cmd = Get-Command signtool.exe -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    Fail 'signtool.exe was not found in the Windows 10/11 SDK. Set RAPERB_SIGNTOOL to its full path.'
}
function Resolve-SigningCertificate {
    $usePfx = -not [string]::IsNullOrWhiteSpace($PfxPath)
    $useThumb = -not [string]::IsNullOrWhiteSpace($Thumbprint)
    if ($usePfx -and $useThumb) { Fail 'Configure only one of RAPERB_SIGN_PFX and RAPERB_SIGN_THUMBPRINT.' 3 }
    if (-not $usePfx -and -not $useThumb) {
        Fail 'No code-signing certificate configured. Set RAPERB_SIGN_PFX (and RAPERB_SIGN_PFX_PASSWORD) or RAPERB_SIGN_THUMBPRINT, then retry. No self-signed fallback is performed.' 3
    }
    $cert = $null
    $cleanThumb = ''
    if ($usePfx) {
        if (-not (Test-Path -LiteralPath $PfxPath -PathType Leaf)) { Fail "RAPERB_SIGN_PFX not found: $PfxPath" 3 }
        if ($null -eq [Environment]::GetEnvironmentVariable('RAPERB_SIGN_PFX_PASSWORD')) {
            Fail 'RAPERB_SIGN_PFX_PASSWORD must be set when RAPERB_SIGN_PFX is used (it may be an empty string for an unprotected PFX).' 3
        }
        try {
            $cert = New-Object System.Security.Cryptography.X509Certificates.X509Certificate2(
                $PfxPath, $PfxPassword,
                [System.Security.Cryptography.X509Certificates.X509KeyStorageFlags]::EphemeralKeySet)
        } catch {
            Fail "Cannot open the PFX with the supplied password: $($_.Exception.Message)" 3
        }
        if (-not $cert.HasPrivateKey) { Fail 'The PFX certificate has no private key; it cannot sign.' 3 }
    } else {
        if ($CertStore -notin @('CurrentUser', 'LocalMachine')) { Fail 'RAPERB_SIGN_STORE must be CurrentUser or LocalMachine.' 3 }
        $cleanThumb = ($Thumbprint -replace '\s', '').ToUpperInvariant()
        if ($cleanThumb -notmatch '^[0-9A-F]{40,64}$') { Fail 'RAPERB_SIGN_THUMBPRINT is not a valid hexadecimal certificate thumbprint.' 3 }
        $store = New-Object System.Security.Cryptography.X509Certificates.X509Store(
            'My', [System.Security.Cryptography.X509Certificates.StoreLocation]$CertStore)
        try {
            $store.Open([System.Security.Cryptography.X509Certificates.OpenFlags]::ReadOnly)
            $found = $store.Certificates.Find(
                [System.Security.Cryptography.X509Certificates.X509FindType]::FindByThumbprint, $cleanThumb, $false)
            if ($found.Count -eq 0) { Fail "No certificate with thumbprint $cleanThumb in Cert:\$CertStore\My." 3 }
            $cert = $found[0]
        } finally {
            $store.Close()
        }
        if (-not $cert.HasPrivateKey) { Fail 'The selected store certificate has no private key; it cannot sign.' 3 }
    }
    $now = Get-Date
    if ($now -lt $cert.NotBefore) { Fail 'The selected certificate is not valid yet.' 3 }
    if ($now -gt $cert.NotAfter) { Fail "The selected certificate expired on $($cert.NotAfter.ToString('o'))." 3 }
    $hasEku = $false
    foreach ($ext in $cert.Extensions) {
        if ($ext.Oid.Value -eq '2.5.29.37') {
            foreach ($oid in $ext.EnhancedKeyUsage) {
                if ($oid.Value -eq $script:CodeSigningOid) { $hasEku = $true }
            }
        }
    }
    if (-not $hasEku) { Fail 'The selected certificate does not carry the Code Signing EKU (1.3.6.1.5.5.7.3.3).' 3 }
    if ($cert.Subject -eq $cert.Issuer) { Fail 'The selected certificate is self-signed; a publicly trusted code-signing certificate is required.' 3 }
    $chain = New-Object System.Security.Cryptography.X509Certificates.X509Chain
    $chain.ChainPolicy.RevocationMode = [System.Security.Cryptography.X509Certificates.X509RevocationMode]::Online
    $chain.ChainPolicy.RevocationFlag = [System.Security.Cryptography.X509Certificates.X509RevocationFlag]::ExcludeRoot
    $chain.ChainPolicy.UrlRetrievalTimeout = [TimeSpan]::FromSeconds(20)
    $built = $false
    try { $built = $chain.Build($cert) } catch { $built = $false }
    if (-not $built) {
        $status = ($chain.ChainStatus | ForEach-Object { "$($_.Status): $($_.StatusInformation.Trim())" }) -join '; '
        Fail "The signing certificate chain is not trusted or usable ($status)." 3
    }
    return [pscustomobject]@{ Cert = $cert; Thumbprint = $cleanThumb; UsePfx = $usePfx }
}
function Assert-SignedFile([string]$Path, [string]$Tool) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { Fail "File to verify not found: $Path" 5 }
    $sig = Get-AuthenticodeSignature -LiteralPath $Path
    if ($sig.Status -ne [System.Management.Automation.SignatureStatus]::Valid) {
        Fail ("Authenticode status is {0}, expected Valid: {1}" -f $sig.Status, $Path) 6
    }
    if ($null -eq $sig.SignerCertificate -or $null -eq $sig.TimeStamperCertificate) {
        Fail "Signature or RFC3161 timestamp certificate is missing: $Path" 6
    }
    if (-not [string]::IsNullOrWhiteSpace($env:RAPERB_SIGN_EXPECTED_SUBJECT)) {
        if ($sig.SignerCertificate.Subject -ne $env:RAPERB_SIGN_EXPECTED_SUBJECT) {
            Fail "Signer subject does not match RAPERB_SIGN_EXPECTED_SUBJECT: $($sig.SignerCertificate.Subject)" 6
        }
    }
    $verifyOut = & $Tool verify /pa /all /v $Path 2>&1
    if ($LASTEXITCODE -ne 0) {
        Fail ("signtool verify failed (exit {0}): {1}" -f $LASTEXITCODE, (($verifyOut | Out-String).Trim())) 6
    }
    Write-Host ("VERIFIED {0} sha256={1}" -f $Path, (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash)
}
try {
    $tool = Find-SignTool $Signtool
    if ([string]::IsNullOrWhiteSpace($TimestampUrl)) { $TimestampUrl = 'http://timestamp.digicert.com' }
    try {
        $uri = [uri]$TimestampUrl
        if (-not $uri.IsAbsoluteUri -or $uri.Scheme -notin @('http', 'https')) { throw 'absolute URL required' }
    } catch { Fail "RAPERB_TIMESTAMP_URL is not an absolute HTTP(S) URL: $TimestampUrl" 3 }
    if ($Mode -eq 'Verify') {
        if ([string]::IsNullOrWhiteSpace($File)) { Fail 'Verify mode needs -File.' 5 }
        Assert-SignedFile $File $tool
        exit 0
    }
    $resolved = Resolve-SigningCertificate
    $cert = $resolved.Cert
    Write-Host ("CERT OK subject={0} thumbprint={1} expires={2}" -f $cert.Subject, $cert.Thumbprint, $cert.NotAfter.ToString('yyyy-MM-dd'))
    if ($Mode -eq 'CheckOnly') { exit 0 }
    if ([string]::IsNullOrWhiteSpace($File)) { Fail 'Sign mode needs -File.' 5 }
    if (-not (Test-Path -LiteralPath $File -PathType Leaf)) { Fail "File to sign not found: $File" 5 }
    $target = (Resolve-Path -LiteralPath $File).Path
    if ($resolved.UsePfx) {
        $signArgs = @('sign', '/fd', 'sha256', '/f', $PfxPath, '/p', $PfxPassword,
                      '/tr', $TimestampUrl, '/td', 'sha256', '/d', 'RaperB', $target)
    } else {
        $signArgs = @('sign', '/fd', 'sha256', '/sha1', $resolved.Thumbprint,
                      '/tr', $TimestampUrl, '/td', 'sha256', '/d', 'RaperB', $target)
    }
    $signOut = & $tool @signArgs 2>&1
    if ($LASTEXITCODE -ne 0) {
        Fail ("signtool sign failed (exit {0}): {1}" -f $LASTEXITCODE, (($signOut | Out-String).Trim())) 4
    }
    Assert-SignedFile $target $tool
    Write-Host ("SIGNED {0}" -f $target)
    exit 0
} catch {
    Fail $_.Exception.Message 1
}
