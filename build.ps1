# Builds Sky and copies the result to Sky.exe next to this script.
#   .\build.ps1            build Sky.exe
#   .\build.ps1 test       run the tests
#   .\build.ps1 clippy     run the linter
param([ValidateSet('build', 'test', 'clippy')][string]$Task = 'build', [int]$Jobs = 0)

$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

# LLVM: clang-cl, lld-link and libclang.
$llvm = @("$env:ProgramFiles\LLVM\bin") | Where-Object { Test-Path "$_\clang-cl.exe" } | Select-Object -First 1
if (-not $llvm) { throw 'LLVM not found. Install it with: winget install LLVM.LLVM' }
$env:PATH = "$llvm;$env:PATH"
$env:LIBCLANG_PATH = $llvm

# Python 3.11+: Servo generates code with it. The Microsoft Store stub in WindowsApps does not count.
$candidates = @(Get-Command python.exe -All -ErrorAction SilentlyContinue | ForEach-Object { $_.Source }) +
    @(Get-ChildItem "$env:LOCALAPPDATA\Programs\Python\Python3*\python.exe",
        "$env:ProgramFiles\Python3*\python.exe",
        "$env:ProgramFiles\Blender Foundation\*\*\python\bin\python.exe" -ErrorAction SilentlyContinue |
        ForEach-Object { $_.FullName })
$python = $candidates | Where-Object { $_ -notlike '*\WindowsApps\*' } | Select-Object -First 1
if (-not $python) { throw 'Python not found. Install it with: winget install Python.Python.3.13' }
$env:PATH = "$(Split-Path $python);$env:PATH"

# Leave one core free so the PC stays usable during the long first build.
if ($Jobs -le 0) { $Jobs = [Math]::Max(1, [Environment]::ProcessorCount - 1) }

$ErrorActionPreference = 'Continue' # cargo reports progress on stderr
switch ($Task) {
    'build' { cargo build --release --locked --jobs $Jobs }
    'test' { cargo test --release --locked --jobs $Jobs }
    'clippy' { cargo clippy --release --locked --jobs $Jobs -- -D warnings }
}
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

if ($Task -eq 'build') {
    $ErrorActionPreference = 'Stop'
    # Windows can't overwrite a running program, but it can rename one. So a Sky that is open keeps
    # running as Sky.old.exe, and the next start uses the new version.
    if (Test-Path 'Sky.exe') {
        try {
            Remove-Item 'Sky.old.exe' -Force -ErrorAction Ignore
            Move-Item 'Sky.exe' 'Sky.old.exe' -Force
        } catch {
            Write-Host 'Could not replace Sky.exe. Close every Sky window and build again.'
            exit 1
        }
    }
    Copy-Item 'target\release\sky.exe' 'Sky.exe'
    Remove-Item 'Sky.old.exe' -Force -ErrorAction SilentlyContinue
    Write-Host "Built $PSScriptRoot\Sky.exe"
}
exit 0
