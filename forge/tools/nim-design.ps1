# Thin wrapper — prefer Python client for reliable JSON.
#   powershell -File forge/tools/nim-design.ps1 -PromptFile docs/roadmap/prompts/design-next.md
param(
    [string]$Prompt = "",
    [string]$PromptFile = "",
    [int]$MaxTokens = 4096
)

$ErrorActionPreference = "Stop"
$Root = Resolve-Path (Join-Path $PSScriptRoot "..\..")
$py = Join-Path $PSScriptRoot "nim_design.py"
$args = @($py, "--max-tokens", "$MaxTokens")
if ($PromptFile) {
    $args += @("--prompt-file", $PromptFile)
} elseif ($Prompt) {
    $args += @("--prompt", $Prompt)
} else {
    Write-Error "Provide -Prompt or -PromptFile"
}
Set-Location $Root
& python @args
exit $LASTEXITCODE
