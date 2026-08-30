# Build Limine ISO and boot in QEMU via the Forge Docker sandbox.
# Expects Docker Desktop. Writes serial log under os/boot/build/.
$ErrorActionPreference = "Stop"
$Root = Resolve-Path (Join-Path $PSScriptRoot "..\..")
$Image = "valknut-forge-sandbox"

Write-Host "==> Ensuring sandbox image ($Image)"
docker build -t $Image (Join-Path $Root "forge\sandbox")

# Convert Windows path to Docker mount (Git Bash / Docker Desktop style)
$Mount = ($Root.Path -replace '\\', '/')
if ($Mount -match '^[A-Za-z]:') {
    $drive = $Mount.Substring(0, 1).ToLower()
    $Mount = "/$drive" + $Mount.Substring(2)
}

Write-Host "==> Running qemu-boot.sh in sandbox"
docker run --rm `
  -v "${Mount}:/workspace" `
  -w /workspace `
  $Image `
  bash forge/tools/qemu-boot.sh

exit $LASTEXITCODE
