param(
    [Parameter(Mandatory)][string]$Cli,
    [Parameter(Mandatory)][string]$Package,
    [Parameter(Mandatory)][string]$App,
    [Parameter(Mandatory)][string]$Out
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function Assert([bool]$ok, [string]$what) {
    if (-not $ok) { throw "failed: $what" }
    Write-Host "ok: $what"
}

$ProgressPreference = 'SilentlyContinue'
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$arch = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'x64' }
$installer = Join-Path $Out 'windowsappruntimeinstall.exe'
Invoke-WebRequest "https://aka.ms/windowsappsdk/2.7/2.7.2/windowsappruntimeinstall-$arch.exe" -OutFile $installer -UseBasicParsing
$signature = Get-AuthenticodeSignature $installer
Assert ($signature.Status -eq 'Valid' -and $signature.SignerCertificate.Subject -like '*O=Microsoft Corporation*') 'the runtime installer is signed by Microsoft'
& $installer --quiet
Assert ($LASTEXITCODE -eq 0) 'the Windows App Runtime installs'
Get-AppxPackage Microsoft.WindowsAppRuntime.2* | ForEach-Object { Write-Host "runtime: $($_.Name) $($_.Version)" }

$cert = New-SelfSignedCertificate -Type Custom -Subject 'CN=Widget Demo' -KeyUsage DigitalSignature -CertStoreLocation Cert:\CurrentUser\My -TextExtension @('2.5.29.37={text}1.3.6.1.5.5.7.3.3', '2.5.29.19={text}')
$env:NSH_WINDOWS_CERT_PASSWORD = [Guid]::NewGuid().ToString('N')
$pfx = Join-Path $Out 'ci.pfx'
$cer = Join-Path $Out 'ci.cer'
Export-PfxCertificate -Cert $cert -FilePath $pfx -Password (ConvertTo-SecureString $env:NSH_WINDOWS_CERT_PASSWORD -AsPlainText -Force) | Out-Null
Export-Certificate -Cert $cert -FilePath $cer | Out-Null
Import-Certificate -FilePath $cer -CertStoreLocation Cert:\LocalMachine\TrustedPeople | Out-Null

$widgets = Join-Path $Out 'widgets.msix'
& $Cli msix --app $App --msix $Package --sign $pfx --out $widgets
Assert ($LASTEXITCODE -eq 0) 'nsh-widgets msix adds the widgets and signs'
Remove-Item $pfx, $cer, $installer

Add-AppxPackage $widgets
$installed = Get-AppxPackage dev.supernsh.widgets.demo
Assert ($null -ne $installed) 'the package with widgets installs'
try {
    $dir = Join-Path $installed.InstallLocation 'nsh\assets\.nsh-widgets\windows'
    $hostExe = Join-Path $dir 'nsh-widgets-host.exe'
    Assert (Test-Path $hostExe) 'the installed app carries the widget host where the app looks for it'
    Assert (@(Get-ChildItem $installed.InstallLocation -Filter *.exe).Count -ge 1) 'the app program is at the package root'
    [xml]$manifest = Get-Content (Join-Path $installed.InstallLocation 'AppxManifest.xml') -Raw
    Assert ($manifest.OuterXml.Contains('com.microsoft.windows.widgets')) 'the manifest declares a widget provider'

    $report = Join-Path $Out 'provider.json'
    Invoke-CommandInDesktopPackage -PackageFamilyName $installed.PackageFamilyName -AppId App -Command $hostExe -Args "provider --out `"$report`""
    $deadline = (Get-Date).AddSeconds(60)
    while (-not (Test-Path $report) -and (Get-Date) -lt $deadline) { Start-Sleep -Milliseconds 500 }
    Start-Sleep -Seconds 1
    Assert (Test-Path $report) 'the check ran inside the package'
    $result = Get-Content $report -Raw | ConvertFrom-Json
    '*WebExperience*', '*WidgetsPlatformRuntime*' | ForEach-Object { Get-AppxPackage $_ } | ForEach-Object { Write-Host "widgets platform: $($_.Name) $($_.Version)" }
    $framework = Get-AppxPackage Microsoft.WindowsAppRuntime.2 | Select-Object -First 1
    (Select-String -Path (Join-Path $framework.InstallLocation 'AppxManifest.xml') -Pattern 'Microsoft\.Windows\.Widgets\.[A-Za-z.]+' -AllMatches).Matches.Value | Sort-Object -Unique | ForEach-Object { Write-Host "runtime registers: $_" }
    Write-Host "widget manager class: $($result.managerClass)"
    Write-Host "widget manager: $($result.widgetManager)"
    Assert ($result.runtime -eq 'ok') "the Windows App Runtime widget types load inside the package: $($result.runtime)"
    Assert ($result.provider -eq 'ok') "Windows starts the widget provider and calls it: $($result.provider)"
    Get-Process nsh-widgets-host -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "provider process: $($_.Id)" }
} finally {
    Get-Process nsh-widgets-host -ErrorAction SilentlyContinue | Stop-Process -Force
    Remove-AppxPackage $installed.PackageFullName
}
Write-Host 'the Widgets Board provider works'
