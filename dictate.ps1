param(
    [ValidateSet('local','api')][string]$Mode = 'local',
    [string]$Model = "$PSScriptRoot\models\whisper-small.en",
    [string[]]$CodexArgs = @()
)
$ErrorActionPreference = 'Stop'
$exe = "$PSScriptRoot\source\codex-rs\target\debug\codex.exe"
if (!(Test-Path $exe)) { throw 'Run build.ps1 first' }
$names = 'MODE','MODEL','NODE','WORKER','KEY'
$prior = @{}
foreach ($name in $names) { $prior[$name] = [Environment]::GetEnvironmentVariable("CODEX_DICTATE_$name") }
try {
    $env:CODEX_DICTATE_MODE = $Mode.ToLowerInvariant()
    $env:CODEX_DICTATE_NODE = (Get-Command node.exe -CommandType Application | Select-Object -First 1).Source
    $env:CODEX_DICTATE_WORKER = "$PSScriptRoot\src\worker.mjs"
    if ($Mode -eq 'api') {
        Write-Host 'OpenAI API mode sends completed recordings to OpenAI and may incur charges.'
        if (!$env:CODEX_DICTATE_KEY) {
            $secret = Read-Host 'OpenAI transcription API key' -AsSecureString
            $env:CODEX_DICTATE_KEY = [Net.NetworkCredential]::new('', $secret).Password
            if (!$env:CODEX_DICTATE_KEY) { throw 'Missing API key' }
        }
    } else {
        $env:CODEX_DICTATE_KEY = $null
        if (!(Test-Path "$Model\onnx\decoder_model_merged_q4.onnx") -or
            !(Test-Path "$PSScriptRoot\node_modules\@huggingface\transformers")) {
            throw 'Run setup-local.ps1 or check -Model and npm ci'
        }
        $env:CODEX_DICTATE_MODEL = (Resolve-Path -LiteralPath $Model).Path.Replace('\','/')
    }
    & $exe @CodexArgs
} finally {
    foreach ($name in $names) { [Environment]::SetEnvironmentVariable("CODEX_DICTATE_$name", $prior[$name]) }
}
