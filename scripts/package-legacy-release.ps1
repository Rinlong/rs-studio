param(
    [Parameter(Mandatory = $true)]
    [string]$OutDir,

    [string]$RepoRoot = '',

    [string]$PascalSource = '',

    [string]$LegacySource = '',

    [string]$PascalShaderDir = '',

    [string]$BaseReleaseZip = '',

    [string]$BaseAssetsDir = '',

    [string]$VietHoaDir = '',

    [string]$LauncherExe = '',

    [switch]$RequireReleaseBuildId
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem

if (-not $RepoRoot) {
    $RepoRoot = Split-Path -Parent $PSScriptRoot
}

if (-not $PascalSource) {
    $PascalSource = Join-Path $RepoRoot 'preview-legacy\cores\pascal'
}
if (-not $LegacySource) {
    $LegacySource = Join-Path $RepoRoot 'preview-legacy\cores\legacy'
}
if (-not $PascalShaderDir) {
    $compiledShaders = Join-Path $RepoRoot 'core-pascal-src\target\shader-replace'
    $PascalShaderDir = if (Test-Path -LiteralPath $compiledShaders) {
        $compiledShaders
    } else {
        Join-Path $PascalSource 'shader-replace'
    }
}
if (-not $BaseAssetsDir) {
    $BaseAssetsDir = Join-Path $RepoRoot 'preview-legacy'
}
if (-not $VietHoaDir) {
    $candVh = Join-Path $RepoRoot 'packages\viethoa'
    if (Test-Path -LiteralPath $candVh) {
        $VietHoaDir = $candVh
    }
}

if (-not $LauncherExe) {
    $cand1 = Join-Path $RepoRoot 'launcher\src-tauri\target\release\rinphetamin-launcher.exe'
    $cand2 = Join-Path $RepoRoot 'target\release\rinphetamin-launcher.exe'
    $LauncherExe = if (Test-Path -LiteralPath $cand1) { $cand1 } else { $cand2 }
}

foreach ($req in @($LauncherExe, $PascalSource, $LegacySource, $PascalShaderDir)) {
    if (-not (Test-Path -LiteralPath $req)) {
        throw "Required input not found: $req"
    }
}

$stageRoot = Join-Path $OutDir '_stage_legacy'
if (Test-Path -LiteralPath $stageRoot) {
    Remove-Item -LiteralPath $stageRoot -Recurse -Force
}
New-Item -ItemType Directory -Path $stageRoot -Force | Out-Null
New-Item -ItemType Directory -Path $OutDir -Force | Out-Null

$script:SkipTreeDirNames = @('cache', 'dump', 'precache', 'logs')

function Copy-TreeClean([string]$Src, [string]$Dst) {
    New-Item -ItemType Directory -Path $Dst -Force | Out-Null
    foreach ($item in Get-ChildItem -LiteralPath $Src -Force) {
        if ($item.PSIsContainer) {
            if ($script:SkipTreeDirNames -contains $item.Name.ToLowerInvariant()) {
                continue
            }
            Copy-TreeClean $item.FullName (Join-Path $Dst $item.Name)
        } else {
            if ($item.Name -match '\.(log|pdb|tmp)$') {
                continue
            }
            Copy-Item -LiteralPath $item.FullName -Destination (Join-Path $Dst $item.Name) -Force
        }
    }
}

$assetDirs = @('D3D12', 'mods', 'plugins', 'profiles', 'scripts\lib', 'ultrawide')
$assetFiles = @(
    'SDL3.dll',
    'sdl3-license.txt',
    'bindings.ini',
    'vise.ini',
    'vise_core.dll',
    'vise-bundle.json',
    'xinput1_4.dll'
)

if ($BaseReleaseZip -and (Test-Path -LiteralPath $BaseReleaseZip)) {
    Write-Host "[1/6] Extracting clean Mod Core, Agility SDK, SDL3, bindings & ultrawide from base release zip ($BaseReleaseZip)..."
    $extractPrefixes = @('D3D12/', 'mods/', 'plugins/', 'profiles/', 'scripts/lib/', 'ultrawide/')
    $zip = [System.IO.Compression.ZipFile]::OpenRead($BaseReleaseZip)
    try {
        foreach ($entry in $zip.Entries) {
            if (-not $entry.Name) { continue }
            $norm = $entry.FullName.Replace('\', '/')
            $take = $assetFiles -contains $norm
            if (-not $take) {
                foreach ($pfx in $extractPrefixes) {
                    if ($norm.StartsWith($pfx, [System.StringComparison]::OrdinalIgnoreCase)) {
                        $take = $true
                        break
                    }
                }
            }
            if (-not $take) { continue }
            $destPath = Join-Path $stageRoot ($norm.Replace('/', '\'))
            New-Item -ItemType Directory -Path (Split-Path -Parent $destPath) -Force | Out-Null
            [System.IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $destPath, $true)
        }
    } finally {
        $zip.Dispose()
    }
} elseif (Test-Path -LiteralPath $BaseAssetsDir) {
    Write-Host "[1/6] Copying clean Mod Core, Agility SDK, SDL3, bindings & ultrawide from $BaseAssetsDir..."
    foreach ($f in $assetFiles) {
        $src = Join-Path $BaseAssetsDir $f
        if (Test-Path -LiteralPath $src) {
            Copy-Item -LiteralPath $src -Destination (Join-Path $stageRoot $f) -Force
        }
    }
    foreach ($d in $assetDirs) {
        $src = Join-Path $BaseAssetsDir $d
        if (Test-Path -LiteralPath $src) {
            Copy-TreeClean $src (Join-Path $stageRoot $d)
        }
    }
} else {
    throw "Neither BaseReleaseZip nor BaseAssetsDir exists. Provide -BaseReleaseZip or -BaseAssetsDir."
}

# Place SDL3 LICENSE.txt at root too if its SHA-256 matches runtimes.rs so SDL3 shows SHA-256 Verified out of the box.
$sdlLic = Join-Path $stageRoot 'sdl3-license.txt'
if (Test-Path -LiteralPath $sdlLic) {
    $sdlHash = (Get-FileHash -LiteralPath $sdlLic -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($sdlHash -eq '1c040b8271b37e5076359f8fd54240e371114112924d2df81ef87c7d6a1dfdfd') {
        Copy-Item -LiteralPath $sdlLic -Destination (Join-Path $stageRoot 'LICENSE.txt') -Force
    }
}

Write-Host '[2/6] Staging compiled R&S Studio Legacy launcher, docs, licenses, and scripts...'
Copy-Item -LiteralPath $LauncherExe -Destination (Join-Path $stageRoot 'rinphetamin-launcher.exe') -Force
foreach ($f in @('Start-RS-Studio-Legacy.cmd', 'rinphetamin-portable.txt', 'README.md', 'README.vi.md', 'ATTRIBUTION.md', 'CHANGELOG.md', 'LICENSE')) {
    Copy-Item -LiteralPath (Join-Path $RepoRoot $f) -Destination (Join-Path $stageRoot $f) -Force
}
Copy-TreeClean (Join-Path $RepoRoot 'licenses') (Join-Path $stageRoot 'licenses')
New-Item -ItemType Directory -Path (Join-Path $stageRoot 'scripts') -Force | Out-Null
Copy-Item -LiteralPath (Join-Path $RepoRoot 'scripts\get-runtimes.ps1') -Destination (Join-Path $stageRoot 'scripts\get-runtimes.ps1') -Force

Write-Host '[3/6] Staging isolated dual Legacy cores (cores\pascal + cores\legacy)...'
$pascalDst = Join-Path $stageRoot 'cores\pascal'
$legacyDst = Join-Path $stageRoot 'cores\legacy'
New-Item -ItemType Directory -Path $pascalDst -Force | Out-Null
New-Item -ItemType Directory -Path $legacyDst -Force | Out-Null

# R&S Pascal Core (compiled from source with R&S Studio Glass F10/F9 overlay; renamed rinphetamin-pascal*.exe)
$pascalPairs = @(
    @{ Src = 'rinphetamin-pascal.exe'; Dst = 'rinphetamin-pascal.exe' },
    @{ Src = 'rinphetamin-pascal-avx1.exe'; Dst = 'rinphetamin-pascal-avx1.exe' },
    @{ Src = 'd3d12.dll'; Dst = 'd3d12.dll' },
    @{ Src = 'ambient-live.txt'; Dst = 'ambient-live.txt' },
    @{ Src = 'ambient-live-defaut.txt'; Dst = 'ambient-live-defaut.txt' }
)
foreach ($pair in $pascalPairs) {
    $src = Join-Path $PascalSource $pair.Src
    if (-not (Test-Path -LiteralPath $src)) {
        throw "Required R&S Pascal Core file missing: $src"
    }
    Copy-Item -LiteralPath $src -Destination (Join-Path $pascalDst $pair.Dst) -Force
}
foreach ($d in @('meshemu', 'tools', 'D3D12')) {
    $src = Join-Path $PascalSource $d
    if (Test-Path -LiteralPath $src) {
        Copy-TreeClean $src (Join-Path $pascalDst $d)
    }
}
Write-Host "    Staging Pascal shader-replace from $PascalShaderDir..."
Copy-TreeClean $PascalShaderDir (Join-Path $pascalDst 'shader-replace')
$pascalDxilCount = (Get-ChildItem -LiteralPath (Join-Path $pascalDst 'shader-replace') -File -Filter '*.dxil').Count
if ($pascalDxilCount -lt 109) {
    throw "Incomplete Pascal shader-replace pack: found only $pascalDxilCount .dxil files (expected >= 109). Rebuild core-pascal-src shaders first."
}
Write-Host "    Pascal shader-replace verified: $pascalDxilCount .dxil files."

# R&S Legacy Core (built-in compute NoMesh, NO d3d12.dll proxy; renamed rinphetamin-legacy.exe)
$legacySrcExe = Join-Path $LegacySource 'rinphetamin-legacy.exe'
if (-not (Test-Path -LiteralPath $legacySrcExe)) {
    $legacySrcExe = Join-Path $LegacySource 'vodka.exe'
}
if (-not (Test-Path -LiteralPath $legacySrcExe)) {
    throw "Required R&S Legacy Core executable missing in $LegacySource"
}
Copy-Item -LiteralPath $legacySrcExe -Destination (Join-Path $legacyDst 'rinphetamin-legacy.exe') -Force
$legacyBuildId = Join-Path $LegacySource 'BUILD-ID.txt'
if (Test-Path -LiteralPath $legacyBuildId) {
    Copy-Item -LiteralPath $legacyBuildId -Destination (Join-Path $legacyDst 'BUILD-ID.txt') -Force
}
Copy-TreeClean (Join-Path $LegacySource 'shader-replace') (Join-Path $legacyDst 'shader-replace')
Copy-TreeClean (Join-Path $stageRoot 'D3D12') (Join-Path $legacyDst 'D3D12')

# Mirror SDL3.dll + VISE Mod Core (DLLs, configs, plugins, profiles, scripts) into BOTH cores
$viseMirrorFiles = @('SDL3.dll', 'xinput1_4.dll', 'vise_core.dll', 'vise.ini', 'vise-bundle.json')
$viseMirrorDirs = @('plugins', 'profiles', 'scripts')
foreach ($coreDir in @($pascalDst, $legacyDst)) {
    foreach ($f in $viseMirrorFiles) {
        $src = Join-Path $stageRoot $f
        if (Test-Path -LiteralPath $src) {
            Copy-Item -LiteralPath $src -Destination (Join-Path $coreDir $f) -Force
        }
    }
    foreach ($d in $viseMirrorDirs) {
        $src = Join-Path $stageRoot $d
        if (Test-Path -LiteralPath $src) {
            Copy-TreeClean $src (Join-Path $coreDir $d)
        }
    }
}

Write-Host '[4/6] Auditing staged root documentation, core executable branding, and Build IDs...'
foreach ($doc in @('README.md', 'README.vi.md', 'ATTRIBUTION.md', 'CHANGELOG.md')) {
    $content = Get-Content -LiteralPath (Join-Path $stageRoot $doc) -Raw -Encoding UTF8
    if ($content -match '(?i)tequila') {
        throw "Forbidden upstream mention found in staged $doc!"
    }
}
$staleCoreExes = Get-ChildItem -LiteralPath $stageRoot -Recurse -File -Filter 'vodka*.exe' -ErrorAction SilentlyContinue
if ($staleCoreExes) {
    throw "Unrebranded vodka*.exe found in staged output: $(($staleCoreExes | ForEach-Object { $_.FullName }) -join ', ')"
}
$strayLogs = Get-ChildItem -LiteralPath $stageRoot -Recurse -File -Filter '*.log' -ErrorAction SilentlyContinue
if ($strayLogs) {
    throw "Runtime log file(s) leaked into staged output: $(($strayLogs | ForEach-Object { $_.FullName }) -join ', ')"
}
foreach ($badDir in @('cores\pascal\meshemu\cache', 'cores\pascal\meshemu\dump', 'cores\pascal\meshemu\precache')) {
    if (Test-Path -LiteralPath (Join-Path $stageRoot $badDir)) {
        throw "Runtime meshemu cache/dump leaked into staged output: $badDir"
    }
}

function Test-DevBuildId([string]$ExePath, [string]$Pattern, [string]$Label) {
    $raw = [System.Text.Encoding]::ASCII.GetString([System.IO.File]::ReadAllBytes($ExePath))
    $m = [regex]::Match($raw, $Pattern)
    if (-not $m.Success) {
        Write-Warning "$Label build ID marker not found in $ExePath"
        return
    }
    $val = $m.Value
    if ($val -match '-dev;|[:=]dev;') {
        $msg = "$Label embeds a dev build ID ($val). Set TEQUILA_BUILD_ID / VODKA_BUILD_ID before release builds."
        if ($RequireReleaseBuildId) {
            throw $msg
        }
        Write-Warning $msg
    } else {
        Write-Host "    $Label build ID: $val"
    }
}
Test-DevBuildId (Join-Path $stageRoot 'rinphetamin-launcher.exe') 'TEQUILA-BUILD-ID:[^;]{1,80};' 'Launcher'
Test-DevBuildId (Join-Path $pascalDst 'rinphetamin-pascal.exe') 'VODKA-BUILD-ID:[^;]{1,80};' 'Pascal Core'
Test-DevBuildId (Join-Path $pascalDst 'rinphetamin-pascal-avx1.exe') 'VODKA-BUILD-ID:[^;]{1,80};' 'Pascal Core (AVX1)'

function New-CleanZip([string]$SourceDir, [string]$ZipPath) {
    if (Test-Path -LiteralPath $ZipPath) {
        Remove-Item -LiteralPath $ZipPath -Force
    }
    [System.IO.Compression.ZipFile]::CreateFromDirectory(
        $SourceDir,
        $ZipPath,
        [System.IO.Compression.CompressionLevel]::Optimal,
        $false
    )
}

Write-Host '[5/6] Packaging rs-studio-legacy-win64.zip (Standard Legacy/GTX Edition)...'
$stdZip = Join-Path $OutDir 'rs-studio-legacy-win64.zip'
New-CleanZip $stageRoot $stdZip
$stdHash = (Get-FileHash -LiteralPath $stdZip -Algorithm SHA256).Hash.ToLowerInvariant()
Set-Content -LiteralPath (Join-Path $OutDir 'SHA256SUMS.txt') -Value "$stdHash  rs-studio-legacy-win64.zip" -Encoding Ascii

if ($VietHoaDir -and (Test-Path -LiteralPath $VietHoaDir)) {
    Write-Host '[6/6] Packaging rs-studio-legacy-win64-viethoa.zip (All-in-One VN Legacy/GTX Edition)...'
    Copy-TreeClean $VietHoaDir (Join-Path $stageRoot 'packages\viethoa')
    $vnZip = Join-Path $OutDir 'rs-studio-legacy-win64-viethoa.zip'
    New-CleanZip $stageRoot $vnZip
    $vnHash = (Get-FileHash -LiteralPath $vnZip -Algorithm SHA256).Hash.ToLowerInvariant()
    Set-Content -LiteralPath (Join-Path $OutDir 'SHA256SUMS-viethoa.txt') -Value "$vnHash  rs-studio-legacy-win64-viethoa.zip" -Encoding Ascii
}

Remove-Item -LiteralPath $stageRoot -Recurse -Force
Write-Host 'Done! Release artifacts:'
Get-ChildItem -LiteralPath $OutDir -File | Select-Object Name, @{N='SizeMB';E={[math]::Round($_.Length / 1MB, 2)}} | Format-Table -AutoSize
