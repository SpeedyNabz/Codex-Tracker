[CmdletBinding(SupportsShouldProcess = $true, ConfirmImpact = "High")]
param(
    [switch]$SkipNode,
    [switch]$SkipRust,
    [switch]$SkipVisualStudio,
    [switch]$SkipWebView2,
    [switch]$SkipCodexCheck
)

$ErrorActionPreference = "Stop"

$requiredNodeVersion = [version]"20.0.0"
$requiredRustVersion = [version]"1.77.2"
$webView2ClientGuid = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"

function Test-Administrator {
    $identity = [Security.Principal.WindowsIdentity]::GetCurrent()
    $principal = [Security.Principal.WindowsPrincipal]::new($identity)
    return $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
}

function Update-SessionPath {
    $machinePath = [Environment]::GetEnvironmentVariable("Path", "Machine")
    $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
    $env:Path = "$userPath;$machinePath"
}

function Get-WingetCommand {
    $command = Get-Command winget.exe -ErrorAction SilentlyContinue
    if ($null -eq $command) {
        throw "Windows App Installer (winget) is required. Install or update App Installer from the Microsoft Store, then rerun this script."
    }

    return $command.Source
}

function Test-WingetPackageInstalled {
    param(
        [Parameter(Mandatory = $true)]
        [string]$Id,

        [Parameter(Mandatory = $true)]
        [string]$Winget
    )

    $output = & $Winget list --id $Id --exact --source winget --disable-interactivity 2>$null
    if ($LASTEXITCODE -ne 0) {
        return $false
    }

    return (($output -join "`n") -match [regex]::Escape($Id))
}

function Invoke-WingetInstall {
    param(
        [Parameter(Mandatory = $true)]
        [string]$Id,

        [Parameter(Mandatory = $true)]
        [string]$DisplayName,

        [string]$Override
    )

    $winget = Get-WingetCommand
    $arguments = @(
        "install",
        "--id", $Id,
        "--exact",
        "--source", "winget",
        "--accept-source-agreements",
        "--accept-package-agreements",
        "--silent",
        "--disable-interactivity"
    )
    if ($Override) {
        $arguments += @("--override", $Override)
    }

    if (-not $PSCmdlet.ShouldProcess($DisplayName, "Install with winget")) {
        return
    }

    Write-Host "Installing $DisplayName..."
    & $Winget @arguments
    $exitCode = $LASTEXITCODE
    if ($exitCode -ne 0 -and -not (Test-WingetPackageInstalled -Id $Id -Winget $Winget)) {
        throw "winget failed to install $DisplayName (exit code $exitCode)."
    }
}

function Get-NodeVersion {
    $node = Get-Command node.exe -ErrorAction SilentlyContinue
    if ($null -eq $node) {
        return $null
    }

    $rawVersion = & $node.Source --version 2>$null
    if ($LASTEXITCODE -ne 0) {
        return $null
    }

    $match = [regex]::Match(($rawVersion | Select-Object -First 1).ToString(), "v(?<version>\d+\.\d+\.\d+)")
    if (-not $match.Success) {
        return $null
    }

    return [version]$match.Groups["version"].Value
}

function Get-RustcVersion {
    $rustc = Get-Command rustc.exe -ErrorAction SilentlyContinue
    if ($null -eq $rustc) {
        return $null
    }

    $rawVersion = & $rustc.Source --version 2>$null
    if ($LASTEXITCODE -ne 0) {
        return $null
    }

    $match = [regex]::Match(($rawVersion | Select-Object -First 1).ToString(), "(?<version>\d+\.\d+\.\d+)")
    if (-not $match.Success) {
        return $null
    }

    return [version]$match.Groups["version"].Value
}

function Invoke-RustupCommand {
    param(
        [Parameter(Mandatory = $true)]
        [string]$Rustup,

        [Parameter(Mandatory = $true)]
        [string[]]$Arguments,

        [Parameter(Mandatory = $true)]
        [string]$Description
    )

    if (-not $PSCmdlet.ShouldProcess("Rustup", $Description)) {
        return
    }

    & $Rustup @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "Rustup failed with exit code ${LASTEXITCODE}: $Description"
    }
}

function Get-VsWherePath {
    $path = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
    if (Test-Path -LiteralPath $path) {
        return $path
    }

    return $null
}

function Get-VisualStudioCppInstallation {
    $vswhere = Get-VsWherePath
    if ($null -eq $vswhere) {
        return $null
    }

    $installationPath = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath 2>$null |
        Select-Object -First 1
    if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($installationPath)) {
        return $null
    }

    return $installationPath.ToString().Trim()
}

function Get-VisualStudioInstallation {
    $vswhere = Get-VsWherePath
    if ($null -eq $vswhere) {
        return $null
    }

    $installationPath = & $vswhere -latest -products * -property installationPath 2>$null |
        Select-Object -First 1
    if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($installationPath)) {
        return $null
    }

    return $installationPath.ToString().Trim()
}

function Install-VisualStudioCppTools {
    $existingInstallation = Get-VisualStudioCppInstallation
    if ($existingInstallation) {
        Write-Host "Microsoft C++ Build Tools already installed: $existingInstallation"
        return
    }

    Invoke-WingetInstall `
        -Id "Microsoft.VisualStudio.2022.BuildTools" `
        -DisplayName "Visual Studio 2022 Build Tools" `
        -Override "--quiet --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"

    if ($WhatIfPreference) {
        return
    }

    $existingInstallation = Get-VisualStudioCppInstallation
    if ($existingInstallation) {
        Write-Host "Microsoft C++ Build Tools ready: $existingInstallation"
        return
    }

    $installationPath = Get-VisualStudioInstallation
    $setup = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\setup.exe"
    if ($installationPath -and (Test-Path -LiteralPath $setup)) {
        if ($PSCmdlet.ShouldProcess("Visual Studio 2022", "Add the C++ desktop workload")) {
            & $setup modify `
                --installPath $installationPath `
                --add Microsoft.VisualStudio.Workload.VCTools `
                --includeRecommended `
                --quiet `
                --wait `
                --norestart
            if ($LASTEXITCODE -ne 0) {
                throw "Visual Studio Installer failed to add the C++ workload (exit code $LASTEXITCODE)."
            }
        }
    }

    if (-not (Get-VisualStudioCppInstallation)) {
        throw "Visual Studio C++ Build Tools were not detected after installation."
    }
}

function Get-WebView2Version {
    $registryPaths = @(
        "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\$webView2ClientGuid",
        "HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients\$webView2ClientGuid",
        "HKCU:\Software\Microsoft\EdgeUpdate\Clients\$webView2ClientGuid"
    )

    foreach ($registryPath in $registryPaths) {
        try {
            $properties = Get-ItemProperty -LiteralPath $registryPath -ErrorAction Stop
            $version = $properties.pv
            if ([string]::IsNullOrWhiteSpace($version)) {
                $version = $properties.version
            }
            if (-not [string]::IsNullOrWhiteSpace($version)) {
                return $version.ToString()
            }
        }
        catch {
            # The runtime may be registered in another supported registry view.
        }
    }

    return $null
}

function Ensure-Node {
    $nodeVersion = Get-NodeVersion
    $npm = Get-Command npm.cmd -ErrorAction SilentlyContinue
    if ($nodeVersion -and $nodeVersion -ge $requiredNodeVersion -and $npm) {
        Write-Host "Node.js ready: $nodeVersion"
        return
    }

    Invoke-WingetInstall -Id "OpenJS.NodeJS.LTS" -DisplayName "Node.js LTS"
    Update-SessionPath
    if ($WhatIfPreference) {
        return
    }

    $nodeVersion = Get-NodeVersion
    if (-not $nodeVersion -or $nodeVersion -lt $requiredNodeVersion -or -not (Get-Command npm.cmd -ErrorAction SilentlyContinue)) {
        throw "Node.js 20 or newer with npm was not detected after installation. Open a new terminal and rerun this script."
    }

    Write-Host "Node.js ready: $nodeVersion"
}

function Ensure-Rust {
    $rustcVersion = Get-RustcVersion
    $cargo = Get-Command cargo.exe -ErrorAction SilentlyContinue
    if ($rustcVersion -and $rustcVersion -ge $requiredRustVersion -and $cargo) {
        Write-Host "Rust and Cargo ready: $rustcVersion"
        return
    }

    Invoke-WingetInstall -Id "Rustlang.Rustup" -DisplayName "Rustup"
    Update-SessionPath
    $rustup = Get-Command rustup.exe -ErrorAction SilentlyContinue
    if ($null -eq $rustup) {
        if ($WhatIfPreference) {
            return
        }
        throw "Rustup was not detected after installation. Open a new terminal and rerun this script."
    }

    Invoke-RustupCommand -Rustup $rustup.Source -Arguments @("set", "profile", "minimal") -Description "Set the minimal installation profile"
    Invoke-RustupCommand -Rustup $rustup.Source -Arguments @("toolchain", "install", "stable", "--profile", "minimal") -Description "Install the stable MSVC toolchain"
    Invoke-RustupCommand -Rustup $rustup.Source -Arguments @("default", "stable") -Description "Set stable as the default toolchain"
    if ($WhatIfPreference) {
        return
    }

    Update-SessionPath
    $rustcVersion = Get-RustcVersion
    if (-not $rustcVersion -or $rustcVersion -lt $requiredRustVersion -or -not (Get-Command cargo.exe -ErrorAction SilentlyContinue)) {
        throw "Rust 1.77.2 or newer with Cargo was not detected after installation. Open a new terminal and rerun this script."
    }

    Write-Host "Rust and Cargo ready: $rustcVersion"
}

function Ensure-WebView2 {
    $webView2Version = Get-WebView2Version
    if ($webView2Version) {
        Write-Host "WebView2 Runtime ready: $webView2Version"
        return
    }

    Invoke-WingetInstall -Id "Microsoft.EdgeWebView2Runtime" -DisplayName "Microsoft Edge WebView2 Runtime"
    if ($WhatIfPreference) {
        return
    }

    $webView2Version = Get-WebView2Version
    if (-not $webView2Version) {
        throw "Microsoft Edge WebView2 Runtime was not detected after installation."
    }

    Write-Host "WebView2 Runtime ready: $webView2Version"
}

if ($env:OS -ne "Windows_NT" -or -not [Environment]::Is64BitOperatingSystem) {
    throw "Codex Tracker prerequisites require 64-bit Windows 10 or Windows 11."
}

if (-not $WhatIfPreference -and -not (Test-Administrator)) {
    throw "Run this script from an Administrator PowerShell window."
}

Write-Host "Installing Codex Tracker build prerequisites..."
if (-not $SkipNode) {
    Ensure-Node
}
if (-not $SkipRust) {
    Ensure-Rust
}
if (-not $SkipVisualStudio) {
    Install-VisualStudioCppTools
}
if (-not $SkipWebView2) {
    Ensure-WebView2
}

if (-not $SkipCodexCheck -and -not (Get-Command codex.exe -ErrorAction SilentlyContinue)) {
    Write-Warning "Codex CLI was not found on PATH. Install Codex separately and sign in before running the app."
}

Write-Host "Prerequisite setup complete. Open a new terminal before running npm run tauri dev."
