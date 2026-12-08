<#
.SYNOPSIS
    Enter-VsDevShell.ps1 - Activates Visual Studio C++ Environment in PowerShell
    Locates the latest Visual Studio C++ installation and imports INCLUDE, LIB,
    and toolchain PATHs into the current PowerShell session.

.EXAMPLE
    .\Enter-VsDevShell.ps1
    .\Enter-VsDevShell.ps1 -Arch x64
#>

[CmdletBinding()]
param(
    [string]$Arch = "x64"
)

$ErrorActionPreference = 'Stop'

$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
if (-not (Test-Path $vswhere)) {
    Write-Error "vswhere.exe was not found at standard location: $vswhere"
    return
}

$installPath = & $vswhere -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -latest -property installationPath
if (-not $installPath) {
    Write-Error "No Visual Studio C++ Build Tools or IDE installation was detected by vswhere."
    return
}

$batchFile = Join-Path $installPath "VC\Auxiliary\Build\vcvars$Arch.bat"
if (-not (Test-Path $batchFile)) {
    $batchFile = Join-Path $installPath "VC\Auxiliary\Build\vcvarsall.bat"
    $batchArgs = $Arch
} else {
    $batchArgs = ""
}

Write-Host "Importing MSVC $Arch developer environment from: $installPath..." -ForegroundColor Cyan
$cmdOutput = & cmd.exe /c "`"$batchFile`" $batchArgs && set"
$count = 0
foreach ($line in $cmdOutput) {
    if ($line -match "^([^=]+)=(.*)$") {
        $varName  = $matches[1]
        $varValue = $matches[2]
        [System.Environment]::SetEnvironmentVariable($varName, $varValue, "Process")
        $count++
    }
}

Write-Host "[+] MSVC environment successfully imported ($count variables set)." -ForegroundColor Green
Write-Host "    INCLUDE        : $env:INCLUDE" -ForegroundColor DarkGray
Write-Host "    LIB            : $env:LIB" -ForegroundColor DarkGray
Write-Host "    VCINSTALLDIR   : $env:VCINSTALLDIR" -ForegroundColor DarkGray
Write-Host "    WindowsSdkDir  : $env:WindowsSdkDir" -ForegroundColor DarkGray
Write-Host "[+] Environment is ready for MSVC cargo builds and C++ FFI compilation." -ForegroundColor Green
