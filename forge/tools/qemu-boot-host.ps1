.# Optional host QEMU smoke (no Docker).
# Requires: Rust target x86_64-unknown-none, qemu-system-x86_64, and bash (WSL/Git Bash)
# for ISO packing — or use forge/tools/qemu-boot.ps1 (Docker) instead.
$ErrorActionPreference = "Stop"
$Root = Resolve-Path (Join-Path $PSScriptRoot "..\..")

$qemu = Get-Command qemu-system-x86_64 -ErrorAction SilentlyContinue
if (-not $qemu) {
    $candidates = @(
        "C:\Program Files\qemu\qemu-system-x86_64.exe",
        "C:\Program Files (x86)\qemu\qemu-system-x86_64.exe"
    )
    foreach ($c in $candidates) {
        if (Test-Path $c) {
            $env:Path = "$(Split-Path $c -Parent);$env:Path"
            $qemu = Get-Command qemu-system-x86_64 -ErrorAction SilentlyContinue
            break
        }
    }
}
if (-not $qemu) {
    Write-Host "qemu-system-x86_64 not on PATH."
    Write-Host "Install QEMU (winget install SoftwareFreedomConservancy.QEMU) or use:"
    Write-Host "  powershell -File forge/tools/qemu-boot.ps1"
    exit 2
}

$bash = Get-Command bash -ErrorAction SilentlyContinue
if (-not $bash) {
    Write-Host "bash not found; host ISO packing needs a Unix shell (WSL/Git Bash)."
    Write-Host "QEMU is available at: $($qemu.Source)"
    Write-Host "Fall back to Docker: powershell -File forge/tools/qemu-boot.ps1"
    exit 2
}

Set-Location $Root
& bash forge/tools/qemu-boot.sh
exit $LASTEXITCODE
