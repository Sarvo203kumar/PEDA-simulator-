<#
.SYNOPSIS
    setup_host_env.ps1 - Automated Host Toolchain Environment Setup Script
    Configures Rust, MSVC C++ Build Tools, Windows SDK, and fixes PATH collisions
    for the IEEE 1800-2023 Native Rust Simulator workspace.

.NOTES
    Run from an Administrator PowerShell prompt:
    Set-ExecutionPolicy -ExecutionPolicy RemoteSigned -Scope Process
    .\setup_host_env.ps1
#>

[CmdletBinding()]
param(
    [switch]$SkipVsBuildTools,
    [switch]$SkipRustup
)

$ErrorActionPreference = 'Stop'
Write-Host "====================================================================" -ForegroundColor Cyan
Write-Host "  IEEE 1800 Native Rust Simulator - Host Environment Setup Script   " -ForegroundColor Cyan
Write-Host "====================================================================" -ForegroundColor Cyan

# -------------------------------------------------------------------------
# Step 1: Fix Git PATH Collision and Add Cargo / Python Script Paths
# -------------------------------------------------------------------------
Write-Host "`n[1/5] Auditing and repairing system PATH ordering..." -ForegroundColor Yellow

$userPath = [Environment]::GetEnvironmentVariable("Path", [EnvironmentVariableTarget]::User)
$sysPath  = [Environment]::GetEnvironmentVariable("Path", [EnvironmentVariableTarget]::Machine)

$gitCmdPath = "C:\Program Files\Git\cmd"
$cargoBinPath = "$env:USERPROFILE\.cargo\bin"
$pyScriptPath = "$env:APPDATA\Python\Python314\Scripts"
$questaPath = "C:\questasim64_10.4e\win64"

# Check if QuestaSim Git.exe is colliding
$testGit = Get-Command git -ErrorAction SilentlyContinue
if ($testGit -and $testGit.Source -like "*questasim*") {
    Write-Host "  [!] Detected QuestaSim legacy Git collision: $($testGit.Source)" -ForegroundColor Red
    Write-Host "  [*] Elevating '$gitCmdPath' to top of User PATH..." -ForegroundColor Green
    
    # Prepend Git to User Path
    $userPathParts = ($userPath -split ';') | Where-Object { $_ -ne $gitCmdPath -and $_ -ne "" }
    $newUserPath = "$gitCmdPath;$cargoBinPath;$pyScriptPath;" + ($userPathParts -join ';')
    [Environment]::SetEnvironmentVariable("Path", $newUserPath, [EnvironmentVariableTarget]::User)
    Write-Host "  [+] User PATH updated successfully." -ForegroundColor Green
} else {
    Write-Host "  [+] Git resolution order is clean or will be corrected." -ForegroundColor Green
}

# Update current process PATH immediately
$env:Path = "$gitCmdPath;$cargoBinPath;$pyScriptPath;$env:Path"

# -------------------------------------------------------------------------
# Step 2: Install Visual Studio 2022 C++ Build Tools & Windows SDK
# -------------------------------------------------------------------------
if (-not $SkipVsBuildTools) {
    Write-Host "`n[2/5] Inspecting Visual Studio C++ Build Tools..." -ForegroundColor Yellow
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    $hasVcTools = $false
    if (Test-Path $vswhere) {
        $vcInstall = & $vswhere -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -latest -property installationPath
        if ($vcInstall) {
            Write-Host "  [+] MSVC C++ Build Tools detected at: $vcInstall" -ForegroundColor Green
            $hasVcTools = $true
        }
    }

    if (-not $hasVcTools) {
        Write-Host "  [!] MSVC Build Tools not found. Installing via winget..." -ForegroundColor Cyan
        Write-Host "      Workload: Microsoft.VisualStudio.Workload.VCTools"
        Write-Host "      Components: MSVC v143, Windows 11 SDK, C++ CMake tools"
        
        $vsArgs = "--passive --wait --norestart --nocache " +
                  "--add Microsoft.VisualStudio.Workload.VCTools " +
                  "--add Microsoft.VisualStudio.Component.VC.Tools.x86.x64 " +
                  "--add Microsoft.VisualStudio.Component.Windows11SDK.22621 " +
                  "--includeRecommended"

        winget install --id Microsoft.VisualStudio.2022.BuildTools --override $vsArgs --accept-source-agreements --accept-package-agreements
        Write-Host "  [+] Visual Studio 2022 Build Tools installation dispatched." -ForegroundColor Green
    }
} else {
    Write-Host "`n[2/5] Skipping Visual Studio Build Tools (--SkipVsBuildTools specified)." -ForegroundColor DarkGray
}

# -------------------------------------------------------------------------
# Step 3: Install Rustup, Stable & Nightly Toolchains
# -------------------------------------------------------------------------
if (-not $SkipRustup) {
    Write-Host "`n[3/5] Inspecting Rust Toolchain..." -ForegroundColor Yellow
    if (-not (Get-Command rustup -ErrorAction SilentlyContinue)) {
        Write-Host "  [!] rustup not found in PATH. Downloading official rustup-init.exe..." -ForegroundColor Cyan
        $rustupUrl = "https://win.rustup.rs/x86_64"
        $installerPath = "$env:TEMP\rustup-init.exe"
        
        Invoke-WebRequest -Uri $rustupUrl -OutFile $installerPath
        Write-Host "  [*] Executing rustup-init (Target: x86_64-pc-windows-msvc, Profile: default)..." -ForegroundColor Cyan
        & $installerPath -y --default-toolchain stable --default-host x86_64-pc-windows-msvc
        Remove-Item $installerPath -Force -ErrorAction SilentlyContinue
    } else {
        Write-Host "  [+] rustup already installed." -ForegroundColor Green
    }

    # Ensure cargo/rustup are in process PATH
    $env:Path = "$cargoBinPath;$env:Path"

    Write-Host "  [*] Installing / updating Rust Stable toolchain..." -ForegroundColor Cyan
    & rustup toolchain install stable
    & rustup default stable

    Write-Host "  [*] Installing Rust Nightly (required for portable SIMD & sanitizers)..." -ForegroundColor Cyan
    & rustup toolchain install nightly

    Write-Host "  [*] Adding required components (rust-src, clippy, rustfmt, llvm-tools-preview, miri)..." -ForegroundColor Cyan
    & rustup component add rust-src clippy rustfmt llvm-tools-preview --toolchain stable
    & rustup component add rust-src clippy rustfmt llvm-tools-preview miri --toolchain nightly

    # Also add GNU target if MinGW cross-testing is desired
    Write-Host "  [*] Adding x86_64-pc-windows-gnu target for MinGW interoperability..." -ForegroundColor Cyan
    & rustup target add x86_64-pc-windows-gnu --toolchain stable
} else {
    Write-Host "`n[3/5] Skipping Rustup setup (--SkipRustup specified)." -ForegroundColor DarkGray
}

# -------------------------------------------------------------------------
# Step 4: Install Useful Cargo Development Utilities
# -------------------------------------------------------------------------
Write-Host "`n[4/5] Checking recommended Cargo utilities..." -ForegroundColor Yellow
if (Get-Command cargo -ErrorAction SilentlyContinue) {
    Write-Host "  [*] Installing cargo-nextest (high-performance test runner)..." -ForegroundColor Cyan
    cargo install cargo-nextest --locked
} else {
    Write-Host "  [!] Cargo not yet available in current session. Run in a new terminal." -ForegroundColor DarkYellow
}

# -------------------------------------------------------------------------
# Step 5: Verify VS Developer Shell Helper Script
# -------------------------------------------------------------------------
Write-Host "`n[5/5] Inspecting VS Developer Shell helper script..." -ForegroundColor Yellow
$devShellPath = Join-Path $PSScriptRoot "Enter-VsDevShell.ps1"
if (Test-Path $devShellPath) {
    Write-Host "  [+] Developer shell helper present: $devShellPath" -ForegroundColor Green
} else {
    Write-Host "  [!] Enter-VsDevShell.ps1 missing at expected location: $devShellPath" -ForegroundColor DarkYellow
}

Write-Host "`n====================================================================" -ForegroundColor Green
Write-Host "  Host Environment Configuration Complete!                          " -ForegroundColor Green
Write-Host "  Open a NEW PowerShell window to reload all environment variables. " -ForegroundColor Green
Write-Host "====================================================================" -ForegroundColor Green
