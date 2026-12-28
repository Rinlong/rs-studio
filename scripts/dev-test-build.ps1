<#
.SYNOPSIS
Fast Windows x64 dev/test build and safe in-place installer for R&S Studio (v0.9.4+).
.DESCRIPTION
Builds the native PC renderer (rinphetamin_native.dll + rinphetamin-native.exe), classic
runtime (rinphetamin.exe, bundling fresh native artifacts via native-pack), and Tauri launcher
(rinphetamin-launcher.exe) using x86-64-v3 codegen and thin LTO (codegen-units=16) by default.
When -InstallDir is supplied, overwritten binaries are backed up to <InstallDir>\_backup_<timestamp>
while saves, mods, runtimes, render.pack, render.pipelines, settings.ini, and launcher-config.json
are preserved untouched.
.PARAMETER TargetDir
Cargo target directory. Defaults to CARGO_TARGET_DIR or <repo>\target.
.PARAMETER Lto
Release LTO mode: 'thin' (default, fast dev builds, codegen-units=16) or 'fat' (release-grade, codegen-units=1).
.PARAMETER InstallDir
Optional existing R&S Studio folder to update safely with an automatic binary backup.
.PARAMETER SkipNative
Skip building native\ (rinphetamin_native.dll and rinphetamin-native.exe).
.PARAMETER SkipLauncher
Skip building the frontend and launcher (rinphetamin-launcher.exe).
.PARAMETER SkipClassic
Skip building the classic runtime (rinphetamin.exe).
.EXAMPLE
.\scripts\dev-test-build.ps1 -InstallDir "D:\Games\RS-Studio"
.EXAMPLE
.\scripts\dev-test-build.ps1 -Lto fat -SkipLauncher -InstallDir "D:\Games\RS-Studio"
#>
[CmdletBinding()]
param(
    [string]$TargetDir = $env:CARGO_TARGET_DIR,
    [ValidateSet('thin', 'fat')][string]$Lto = 'thin',
    [string]$InstallDir = '',
    [switch]$SkipNative,
    [switch]$SkipLauncher,
    [switch]$SkipClassic,
    [switch]$Help
)

$ErrorActionPreference = 'Stop'
if ($Help) {
    Get-Help $PSCommandPath -Detailed
    return
}
if ((-not $SkipNative) -and $SkipClassic -and $InstallDir) {
    throw 'Cannot combine -InstallDir with -SkipClassic when building Native: rinphetamin.exe embeds rinphetamin_native.dll and rinphetamin-native.exe (native-pack BLAKE3) and will overwrite <InstallDir>\native\ back to the old embedded build on next launch. Omit -SkipClassic (use -SkipLauncher to skip only the UI/launcher).'
}

function Find-Dxc {
    if ($env:DXC -and (Test-Path -LiteralPath $env:DXC -PathType Leaf)) {
        return $env:DXC
    }
    $kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
    foreach ($root in @($kits, 'C:\VulkanSDK')) {
        $rel = if ($root -eq $kits) { 'x64\dxc.exe' } else { 'Bin\dxc.exe' }
        $versions = Get-ChildItem -LiteralPath $root -Directory -ErrorAction SilentlyContinue |
            Where-Object { $_.Name -match '^\d+\.\d+(\.\d+){0,2}$' } |
            Sort-Object { [version]$_.Name } -Descending
        foreach ($v in $versions) {
            $candidate = Join-Path $v.FullName $rel
            if (Test-Path -LiteralPath $candidate -PathType Leaf) { return $candidate }
        }
    }
    $cmd = Get-Command -Name dxc.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($cmd) { return $cmd.Source }
    return $null
}

function Find-FirstExisting([string[]]$Candidates) {
    foreach ($c in $Candidates) {
        if ($c -and (Test-Path -LiteralPath $c -PathType Leaf)) {
            return (Get-Item -LiteralPath $c).FullName
        }
    }
    return $null
}

function Test-PipelineListMagic([string]$Path) {
    if (-not $Path -or -not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return $false
    }
    $stream = [System.IO.File]::OpenRead($Path)
    try {
        $buf = New-Object byte[] 8
        $read = $stream.Read($buf, 0, 8)
        if ($read -ne 8) { return $false }
        return ([System.Text.Encoding]::ASCII.GetString($buf) -eq 'VICPSOS1')
    } finally {
        $stream.Dispose()
    }
}

function Get-BuildId([string]$Repo) {
    $stamp = (Get-Date).ToUniversalTime().ToString('yyyyMMddHHmmss')
    try {
        $head = (& git -C $Repo rev-parse HEAD 2>$null)
        if ($LASTEXITCODE -eq 0 -and $head) {
            $head = $head.Trim()
            if ($head -match '^[0-9a-f]{12,40}$') {
                return "$($head.Substring(0, 12))-$stamp"
            }
        }
    } catch {
        # Fall back to dev timestamp if git is unavailable.
    }
    return "dev-$stamp"
}

function Invoke-Step([string]$Dir, [hashtable]$EnvVars, [scriptblock]$Script) {
    $saved = @{}
    foreach ($k in $EnvVars.Keys) {
        $saved[$k] = [Environment]::GetEnvironmentVariable($k, 'Process')
        [Environment]::SetEnvironmentVariable($k, $EnvVars[$k], 'Process')
    }
    Push-Location -LiteralPath $Dir
    $ErrorActionPreference = 'Continue'
    try {
        & $Script
        if ($LASTEXITCODE -ne 0) {
            throw "Step failed in '$Dir' with exit code $LASTEXITCODE."
        }
    } finally {
        Pop-Location
        foreach ($k in $saved.Keys) {
            [Environment]::SetEnvironmentVariable($k, $saved[$k], 'Process')
        }
    }
}

function Backup-And-Copy([string]$Src, [string]$Dst, [string]$BackupRoot, [string]$RelPath) {
    if (-not (Test-Path -LiteralPath $Src -PathType Leaf)) {
        throw "Expected build artifact not found: $Src"
    }
    $dstDir = Split-Path -Parent $Dst
    if (-not (Test-Path -LiteralPath $dstDir)) {
        New-Item -ItemType Directory -Path $dstDir -Force | Out-Null
    }
    if (Test-Path -LiteralPath $Dst -PathType Leaf) {
        $backupDst = Join-Path $BackupRoot $RelPath
        $backupDir = Split-Path -Parent $backupDst
        if (-not (Test-Path -LiteralPath $backupDir)) {
            New-Item -ItemType Directory -Path $backupDir -Force | Out-Null
        }
        Copy-Item -LiteralPath $Dst -Destination $backupDst -Force
    }
    Copy-Item -LiteralPath $Src -Destination $Dst -Force
    Write-Host "  Installed: $RelPath" -ForegroundColor Green
}

$repo = (Get-Item -LiteralPath (Join-Path $PSScriptRoot '..')).FullName
if (-not $TargetDir) {
    $TargetDir = Join-Path $repo 'target'
}
$TargetDir = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($TargetDir)
$nativeTargetDir = Join-Path $TargetDir 'native'
$nativeOutput = Join-Path $nativeTargetDir 'release'
$launcherTargetDir = Join-Path $TargetDir 'launcher'

$buildId = Get-BuildId $repo
$codegenUnits = if ($Lto -eq 'fat') { '1' } else { '16' }
$sep = [string][char]0x1F
$rustFlags = "-C$($sep)target-cpu=x86-64-v3"
$buildEnv = @{
    CARGO_ENCODED_RUSTFLAGS             = $rustFlags
    CARGO_PROFILE_RELEASE_LTO           = $Lto
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS = $codegenUnits
    RSSTUDIO_BUILD_ID                    = $buildId
}

$dxc = Find-Dxc
$d3d12Candidates = @($env:RSSTUDIO_D3D12CORE, (Join-Path $repo 'D3D12\D3D12Core.dll'))
$pipelineCandidates = @($env:RSSTUDIO_NATIVE_LIST, (Join-Path $repo 'render.pipelines'))
if ($InstallDir) {
    $InstallDir = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($InstallDir)
    $d3d12Candidates += (Join-Path $InstallDir 'native\D3D12\D3D12Core.dll')
    $pipelineCandidates += (Join-Path $InstallDir 'native\render.pipelines')
}
$d3d12Core = Find-FirstExisting $d3d12Candidates
$renderPipelines = Find-FirstExisting $pipelineCandidates
$hasValidPipelineList = Test-PipelineListMagic $renderPipelines

Write-Host '=== R&S Studio Dev Test Build ===' -ForegroundColor Cyan
Write-Host "Repo:       $repo"
Write-Host "TargetDir:  $TargetDir"
Write-Host "Build ID:   $buildId"
Write-Host "LTO:        $Lto (codegen-units=$codegenUnits, target-cpu=x86-64-v3)"
Write-Host "DXC:        $(if ($dxc) { $dxc } else { 'not found (required for Classic shader replacements)' })"
Write-Host "D3D12Core:  $(if ($d3d12Core) { $d3d12Core } else { 'not found (keep existing native\D3D12)' })"
if ($renderPipelines -and $hasValidPipelineList) {
    Write-Host "Pipelines:  $renderPipelines (VICPSOS1 valid)"
} elseif ($renderPipelines) {
    Write-Host "Pipelines:  $renderPipelines (ignored for bundling: header is not VICPSOS1)"
} else {
    Write-Host "Pipelines:  not found (existing render.pipelines kept)"
}
if ($InstallDir) {
    Write-Host "InstallDir: $InstallDir"
}

$sw = [System.Diagnostics.Stopwatch]::StartNew()
$classicExe = Join-Path $TargetDir 'release\rinphetamin.exe'
$nativeDll = Join-Path $nativeOutput 'rinphetamin_native.dll'
$nativeExe = Join-Path $nativeOutput 'rinphetamin-native.exe'
$launcherExe = Join-Path $launcherTargetDir 'release\rinphetamin-launcher.exe'

if (-not $SkipNative) {
    Write-Host "`n[1/3] Building Native PC renderer (rinphetamin_native.dll then rinphetamin-native.exe)..." -ForegroundColor Yellow
    $nativeEnv = $buildEnv.Clone()
    $nativeEnv['CARGO_TARGET_DIR'] = $nativeTargetDir
    if ($dxc) {
        $nativeEnv['DXC'] = $dxc
    }
    # Build lib and bin sequentially: both share the crate name rinphetamin_native (native/apps/game/Cargo.toml).
    Invoke-Step (Join-Path $repo 'native') $nativeEnv {
        cargo build --release -p rinphetamin-game --lib
    }
    Invoke-Step (Join-Path $repo 'native') $nativeEnv {
        cargo build --release -p rinphetamin-game --bin rinphetamin-native
    }
}

if (-not $SkipClassic) {
    Write-Host "`n[2/3] Building Classic runtime (rinphetamin.exe, native-pack)..." -ForegroundColor Yellow
    if (-not $dxc) {
        throw 'DXC (dxc.exe) is required to build Classic shader replacements. Install the Windows SDK or Vulkan SDK, or set $env:DXC to dxc.exe.'
    }
    $classicEnv = $buildEnv.Clone()
    $classicEnv['CARGO_TARGET_DIR'] = $TargetDir
    $classicEnv['DXC'] = $dxc
    $hasNativeOutputs = (Test-Path -LiteralPath $nativeDll -PathType Leaf) -and (Test-Path -LiteralPath $nativeExe -PathType Leaf)
    if ((-not $SkipNative) -or $hasNativeOutputs) {
        $classicEnv['RSSTUDIO_NATIVE_DIR'] = $nativeOutput
    }
    if ($d3d12Core) {
        $classicEnv['RSSTUDIO_NATIVE_D3D12'] = $d3d12Core
    }
    if ($hasValidPipelineList) {
        $classicEnv['RSSTUDIO_NATIVE_LIST'] = $renderPipelines
    }
    Invoke-Step $repo $classicEnv {
        cargo build --release -p larp --features native-pack --bin rinphetamin
    }
}

if (-not $SkipLauncher) {
    Write-Host "`n[3/3] Building Launcher frontend & Tauri binary (rinphetamin-launcher.exe)..." -ForegroundColor Yellow
    $launcherDir = Join-Path $repo 'launcher'
    $pnpmCmd = Get-Command -Name pnpm.cmd -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $pnpmCmd) {
        $pnpmCmd = Get-Command -Name pnpm -ErrorAction SilentlyContinue | Select-Object -First 1
    }
    $nodeModulesExists = Test-Path -LiteralPath (Join-Path $launcherDir 'node_modules')
    if ($pnpmCmd) {
        $pnpmExe = $pnpmCmd.Source
        if (-not $nodeModulesExists) {
            Invoke-Step $launcherDir @{ COREPACK_ENABLE_AUTO_PIN = '0' } {
                & $pnpmExe install --frozen-lockfile --config.strict-dep-builds=false
            }
        }
        Invoke-Step $launcherDir @{ COREPACK_ENABLE_AUTO_PIN = '0' } {
            & $pnpmExe run build
        }
    } else {
        if (-not $nodeModulesExists) {
            Invoke-Step $launcherDir @{} {
                npm ci
            }
        }
        Invoke-Step $launcherDir @{} {
            npm run build
        }
    }
    $launcherEnv = $buildEnv.Clone()
    $launcherEnv['CARGO_TARGET_DIR'] = $launcherTargetDir
    Invoke-Step (Join-Path $launcherDir 'src-tauri') $launcherEnv {
        cargo build --release
    }
}

if ($InstallDir) {
    if (-not (Test-Path -LiteralPath $InstallDir -PathType Container)) {
        throw "InstallDir does not exist: $InstallDir"
    }
    $stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
    $backupRoot = Join-Path $InstallDir "_backup_$stamp"
    Write-Host "`nInstalling to '$InstallDir' (backups -> $backupRoot)..." -ForegroundColor Cyan

    if (-not $SkipClassic) {
        Backup-And-Copy $classicExe (Join-Path $InstallDir 'rinphetamin.exe') $backupRoot 'rinphetamin.exe'
        if ($SkipNative -and (Test-Path -LiteralPath $nativeDll -PathType Leaf) -and (Test-Path -LiteralPath $nativeExe -PathType Leaf)) {
            Backup-And-Copy $nativeDll (Join-Path $InstallDir 'native\rinphetamin_native.dll') $backupRoot 'native\rinphetamin_native.dll'
            Backup-And-Copy $nativeExe (Join-Path $InstallDir 'native\rinphetamin-native.exe') $backupRoot 'native\rinphetamin-native.exe'
        }
    }
    if (-not $SkipLauncher) {
        Backup-And-Copy $launcherExe (Join-Path $InstallDir 'rinphetamin-launcher.exe') $backupRoot 'rinphetamin-launcher.exe'
    }
    if (-not $SkipNative) {
        Backup-And-Copy $nativeDll (Join-Path $InstallDir 'native\rinphetamin_native.dll') $backupRoot 'native\rinphetamin_native.dll'
        Backup-And-Copy $nativeExe (Join-Path $InstallDir 'native\rinphetamin-native.exe') $backupRoot 'native\rinphetamin-native.exe'
        $installD3D12 = Join-Path $InstallDir 'native\D3D12\D3D12Core.dll'
        if (-not (Test-Path -LiteralPath $installD3D12) -and $d3d12Core) {
            Backup-And-Copy $d3d12Core $installD3D12 $backupRoot 'native\D3D12\D3D12Core.dll'
            $license = Join-Path (Split-Path -Parent $d3d12Core) 'LICENSE.txt'
            if (Test-Path -LiteralPath $license -PathType Leaf) {
                Backup-And-Copy $license (Join-Path $InstallDir 'native\D3D12\LICENSE.txt') $backupRoot 'native\D3D12\LICENSE.txt'
            }
        }
    }
    Write-Host 'Preserved saves, mods, runtimes, render.pack, render.pipelines, settings.ini, and launcher-config.json.' -ForegroundColor DarkGray
}

$sw.Stop()
Write-Host ("`nDone in {0:mm\:ss}." -f $sw.Elapsed) -ForegroundColor Green
if (-not $InstallDir) {
    Write-Host 'Outputs:'
    if (-not $SkipNative)   { Write-Host "  $nativeDll"; Write-Host "  $nativeExe" }
    if (-not $SkipClassic)  { Write-Host "  $classicExe" }
    if (-not $SkipLauncher) { Write-Host "  $launcherExe" }
}
