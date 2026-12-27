<#
.SYNOPSIS
Merges LLVM PGO .profraw recordings from instrumented rinphetamin.exe training runs into a single .profdata file.
.DESCRIPTION
Requires Rust's llvm-tools component (`rustup component add llvm-tools`).
Workflow:
  1. Build instrumented binary:
     .\scripts\build-release.ps1 -Lto thin -SkipInstaller -PgoGenerateDir .\pgo-raw
  2. Run a representative 3-5 minute gameplay session (profile counters flush every 30s via --cfg pgo_flush).
  3. Merge profiles:
     .\scripts\pgo-merge.ps1 -InputDir .\pgo-raw -OutputFile .\pgo.profdata
  4. Build optimized Fat-LTO + PGO release:
     .\scripts\build-release.ps1 -Lto fat -SkipInstaller -PgoProfile .\pgo.profdata
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$InputDir,
    [string]$OutputFile = 'pgo.profdata'
)

$ErrorActionPreference = 'Stop'
$InputDir = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($InputDir)
$OutputFile = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutputFile)

if (-not (Test-Path -LiteralPath $InputDir -PathType Container)) {
    throw "Input directory '$InputDir' does not exist."
}
$rawFiles = @(Get-ChildItem -LiteralPath $InputDir -Filter '*.profraw' -File)
if ($rawFiles.Count -eq 0) {
    throw "No .profraw files found in '$InputDir'. Run an instrumented build (-PgoGenerateDir) first."
}

$sysroot = (& rustc --print sysroot).Trim()
if ($LASTEXITCODE -ne 0 -or -not $sysroot) {
    throw 'Could not locate rustc sysroot.'
}
$llvmProfdata = Get-ChildItem -LiteralPath (Join-Path $sysroot 'lib\rustlib') -Filter 'llvm-profdata.exe' -Recurse -File -ErrorAction SilentlyContinue |
    Select-Object -First 1 -ExpandProperty FullName
if (-not $llvmProfdata) {
    $cmd = Get-Command llvm-profdata.exe -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($cmd) { $llvmProfdata = $cmd.Source }
}
if (-not $llvmProfdata) {
    throw "llvm-profdata.exe not found. Install it with: rustup component add llvm-tools"
}

$outParent = Split-Path -Parent $OutputFile
if ($outParent) { New-Item -ItemType Directory -Path $outParent -Force | Out-Null }

Write-Host "Merging $($rawFiles.Count) .profraw files with $llvmProfdata -> $OutputFile"
& $llvmProfdata merge -o $OutputFile ($rawFiles | ForEach-Object { $_.FullName })
if ($LASTEXITCODE -ne 0) {
    throw "llvm-profdata merge failed with exit code $LASTEXITCODE."
}
$bytes = (Get-Item -LiteralPath $OutputFile).Length
Write-Host ("Done: {0} ({1:N0} bytes). Build with:`n  .\scripts\build-release.ps1 -Lto fat -SkipInstaller -PgoProfile `"{0}`"" -f $OutputFile, $bytes)
