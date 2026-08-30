# Host stub check for os/kernel (Phase 0 / Windows).
$ErrorActionPreference = 'Stop'
$Root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
Set-Location (Join-Path $Root 'os\kernel')
cargo test
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo run --quiet --bin valknut-kernel-stub
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
