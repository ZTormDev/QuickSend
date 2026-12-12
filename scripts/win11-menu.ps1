# Windows 11 modern context menu ("Send to Phone" without "Show more options").
#
#   .\scripts\win11-menu.ps1 build                    # -> target\win11-menu\QuickSendMenu.msix + QuickSendMenu.cer
#   .\scripts\win11-menu.ps1 install   -Dir <folder>  # trust the cert (one UAC prompt) and register the package
#   .\scripts\win11-menu.ps1 uninstall
#
# <folder> must contain QuickSend.exe, quicksend-shell.exe and quicksend_menu.dll.
# `build` signs with a self-signed "CN=QuickSend" certificate kept in CurrentUser\My
# (created on first use). Its private key never leaves this machine.
param(
    [Parameter(Mandatory)][ValidateSet("build", "install", "uninstall")][string]$Action,
    [string]$Dir,
    [string]$Msix,
    [string]$Cer
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$out = Join-Path $root "target\win11-menu"
$packageName = "QuickSend.ContextMenu"
$subject = "CN=QuickSend"

function Find-SdkTool($name) {
    $tool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\$name" -ErrorAction SilentlyContinue |
        Sort-Object FullName -Descending | Select-Object -First 1
    if (-not $tool) { throw "$name not found. Install the Windows 10/11 SDK." }
    $tool.FullName
}

switch ($Action) {
    "build" {
        $stage = Join-Path $out "stage"
        Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue
        New-Item -ItemType Directory -Force "$stage\Assets" | Out-Null
        Copy-Item "$root\win11-menu\package\AppxManifest.xml" $stage
        foreach ($logo in "StoreLogo.png", "Square150x150Logo.png", "Square44x44Logo.png") {
            Copy-Item "$root\desktop\src-tauri\icons\$logo" "$stage\Assets\"
        }
        $msixPath = Join-Path $out "QuickSendMenu.msix"
        & (Find-SdkTool makeappx.exe) pack /o /nv /d $stage /p $msixPath | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "makeappx failed" }

        $cert = Get-ChildItem Cert:\CurrentUser\My | Where-Object { $_.Subject -eq $subject -and $_.HasPrivateKey -and $_.NotAfter -gt (Get-Date) } |
            Select-Object -First 1
        if (-not $cert) {
            $cert = New-SelfSignedCertificate -Type Custom -Subject $subject -KeyUsage DigitalSignature `
                -FriendlyName "QuickSend package signing" -CertStoreLocation Cert:\CurrentUser\My -NotAfter (Get-Date).AddYears(10) `
                -TextExtension @("2.5.29.37={text}1.3.6.1.5.5.7.3.3", "2.5.29.19={text}")
        }
        & (Find-SdkTool signtool.exe) sign /q /fd SHA256 /sha1 $cert.Thumbprint /s My $msixPath
        if ($LASTEXITCODE -ne 0) { throw "signtool failed" }
        Export-Certificate -Cert $cert -FilePath (Join-Path $out "QuickSendMenu.cer") | Out-Null
        Write-Host "Built $msixPath"
    }
    "install" {
        if (-not $Dir) { throw "-Dir is required" }
        if (-not $Msix) { $Msix = Join-Path $out "QuickSendMenu.msix" }
        if (-not $Cer) { $Cer = Join-Path $out "QuickSendMenu.cer" }
        $Dir = (Resolve-Path $Dir).Path
        $cert = New-Object System.Security.Cryptography.X509Certificates.X509Certificate2 (Resolve-Path $Cer).Path
        $trusted = Get-ChildItem Cert:\LocalMachine\TrustedPeople | Where-Object Thumbprint -eq $cert.Thumbprint
        if (-not $trusted) {
            # Windows only installs packages signed by a machine-trusted certificate: one UAC prompt.
            $p = Start-Process certutil.exe -ArgumentList "-addstore", "TrustedPeople", "`"$((Resolve-Path $Cer).Path)`"" `
                -Verb RunAs -WindowStyle Hidden -Wait -PassThru
            if ($p.ExitCode -ne 0) { throw "Could not trust the QuickSend certificate (certutil exit $($p.ExitCode))" }
        }
        Get-AppxPackage $packageName | Remove-AppxPackage
        Add-AppxPackage -Path $Msix -ExternalLocation $Dir
        # Newer Windows 11 builds also show classic verbs in the modern menu: drop ours so
        # "Send to Phone" appears once. quicksend-shell/QuickSend read ModernMenu and skip them.
        if (-not (Test-Path HKCU:\Software\QuickSend)) { New-Item HKCU:\Software\QuickSend | Out-Null }
        Set-ItemProperty HKCU:\Software\QuickSend ModernMenu 1 -Type DWord
        foreach ($k in 'HKCU:\Software\Classes\*\shell\QuickSend', 'HKCU:\Software\Classes\Directory\shell\QuickSend') {
            Remove-Item -LiteralPath $k -Recurse -Force -ErrorAction SilentlyContinue
        }
        Write-Host "Registered $packageName -> $Dir"
    }
    "uninstall" {
        Get-AppxPackage $packageName | Remove-AppxPackage
        if (Test-Path HKCU:\Software\QuickSend) { Set-ItemProperty HKCU:\Software\QuickSend ModernMenu 0 -Type DWord }
        Write-Host "Removed $packageName"
    }
}
