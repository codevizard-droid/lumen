#Requires -Version 5.1
<#
.SYNOPSIS
    Signs a Lumen Windows installer or executable with Authenticode.

.DESCRIPTION
    Supports two modes:
      1. PFX file      -> -CertificatePath (or $env:LUMEN_CERT_PATH)
      2. Installed cert -> -Thumbprint (typical for EV hardware tokens)

    Uses SHA-256 and a trusted timestamp server so the signature stays valid
    after the certificate expires.

.PARAMETER Path
    One or more files to sign (.exe, .msi, .dll).

.PARAMETER CertificatePath
    Path to a .pfx file. Defaults to $env:LUMEN_CERT_PATH.

.PARAMETER CertificatePassword
    PFX password. Defaults to $env:LUMEN_CERT_PASSWORD.

.PARAMETER Thumbprint
    Thumbprint of a certificate in the CurrentUser\My store.

.PARAMETER TimestampUrl
    RFC 3161 timestamp server.

.EXAMPLE
    .\sign-windows.ps1 -Path .\bundle\nsis\Lumen_0.1.0_x64-setup.exe -CertificatePath C:\keys\lumen.pfx

.EXAMPLE
    .\sign-windows.ps1 -Path .\bundle\msi\Lumen_0.1.0_x64_en-US.msi -Thumbprint ABC123...
#>
[CmdletBinding(DefaultParameterSetName = 'Pfx')]
param(
    [Parameter(Mandatory, ValueFromPipeline, ValueFromPipelineByPropertyName)]
    [Alias('FullName')]
    [string[]]$Path,

    [Parameter(ParameterSetName = 'Pfx')]
    [string]$CertificatePath = $env:LUMEN_CERT_PATH,

    [Parameter(ParameterSetName = 'Pfx')]
    [string]$CertificatePassword = $env:LUMEN_CERT_PASSWORD,

    [Parameter(Mandatory, ParameterSetName = 'Thumbprint')]
    [string]$Thumbprint,

    [string]$TimestampUrl = 'http://timestamp.digicert.com'
)

begin {
    $ErrorActionPreference = 'Stop'

    function Resolve-SignTool {
        $cmd = Get-Command 'signtool.exe' -ErrorAction SilentlyContinue
        if ($cmd) { return $cmd.Source }

        $kits = @(
            "${env:ProgramFiles(x86)}\Windows Kits\10\bin",
            "$env:ProgramFiles\Windows Kits\10\bin"
        ) | Where-Object { $_ -and (Test-Path $_) }

        foreach ($kit in $kits) {
            $found = Get-ChildItem $kit -Recurse -Filter 'signtool.exe' -ErrorAction SilentlyContinue |
                Where-Object { $_.FullName -match '\\x64\\' } |
                Sort-Object FullName -Descending |
                Select-Object -First 1
            if ($found) { return $found.FullName }
        }

        throw "signtool.exe not found. Install the Windows SDK (Signing Tools)."
    }

    $signTool = Resolve-SignTool
    Write-Host "signtool: $signTool" -ForegroundColor DarkGray

    if ($PSCmdlet.ParameterSetName -eq 'Pfx') {
        if (-not $CertificatePath) {
            throw "Provide -CertificatePath or set `$env:LUMEN_CERT_PATH."
        }
        if (-not (Test-Path $CertificatePath)) {
            throw "Certificate not found: $CertificatePath"
        }
        if (-not $CertificatePassword) {
            throw "Provide -CertificatePassword or set `$env:LUMEN_CERT_PASSWORD."
        }
    }
    else {
        $cert = Get-ChildItem "Cert:\CurrentUser\My\$Thumbprint" -ErrorAction SilentlyContinue
        if (-not $cert) {
            throw "Certificate with thumbprint $Thumbprint not found in Cert:\CurrentUser\My."
        }
        Write-Host "Certificate: $($cert.Subject)" -ForegroundColor DarkGray
    }
}

process {
    foreach ($file in $Path) {
        if (-not (Test-Path $file)) {
            throw "File not found: $file"
        }

        $signArgs = @('sign', '/fd', 'SHA256', '/td', 'SHA256', '/tr', $TimestampUrl, '/v')
        if ($PSCmdlet.ParameterSetName -eq 'Pfx') {
            $signArgs += @('/f', (Resolve-Path $CertificatePath), '/p', $CertificatePassword)
        }
        else {
            $signArgs += @('/sha1', $Thumbprint)
        }
        $signArgs += (Resolve-Path $file)

        Write-Host "Signing $file" -ForegroundColor Cyan
        & $signTool @signArgs
        if ($LASTEXITCODE -ne 0) {
            throw "signtool failed for $file (exit $LASTEXITCODE)"
        }

        Write-Host "Verifying signature" -ForegroundColor Cyan
        & $signTool verify /pa /v $file
        if ($LASTEXITCODE -ne 0) {
            throw "Signature verification failed for $file"
        }
        Write-Host "OK: $file" -ForegroundColor Green
    }
}
