param(
    [ValidateSet('local','turbo','api')][string]$Mode = 'local',
    [string]$Model,
    [string]$ExistingPython = "$PSScriptRoot\.venv-turbo\Scripts\python.exe",
    [string]$Vocabulary = "$env:LOCALAPPDATA\CodexDictate\vocabulary.txt",
    [string[]]$CodexArgs = @()
)
$ErrorActionPreference = 'Stop'
$exe = "$PSScriptRoot\source\codex-rs\target\debug\codex.exe"
if (!(Test-Path $exe)) { throw 'Run build.ps1 first' }
$names = 'MODE','MODEL','NODE','WORKER','KEY','PYTHON','VOCAB'
$prior = @{}
foreach ($name in $names) { $prior[$name] = [Environment]::GetEnvironmentVariable("CODEX_DICTATE_$name") }
try {
    $env:CODEX_DICTATE_MODE = $Mode.ToLowerInvariant()
    if ($Mode -eq 'turbo') {
        if (!$Model) { $Model = "$PSScriptRoot\models\large-v3-turbo" }
        if (!(Test-Path -LiteralPath $ExistingPython) -or !(Test-Path -LiteralPath "$Model\model.bin")) {
            throw 'Run setup-turbo.ps1 or check -Model and -ExistingPython'
        }
        $env:CODEX_DICTATE_PYTHON = (Resolve-Path -LiteralPath $ExistingPython).Path
        $env:CODEX_DICTATE_MODEL = (Resolve-Path -LiteralPath $Model).Path
        $env:CODEX_DICTATE_VOCAB = [IO.Path]::GetFullPath($ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Vocabulary))
        $env:CODEX_DICTATE_WORKER = "$PSScriptRoot\src\turbo.py"
    } else {
        $env:CODEX_DICTATE_NODE = (Get-Command node.exe -CommandType Application | Select-Object -First 1).Source
        $env:CODEX_DICTATE_WORKER = "$PSScriptRoot\src\worker.mjs"
    }
    if ($Mode -ne 'api') { $env:CODEX_DICTATE_KEY = $null }
    if ($Mode -eq 'api') {
        Write-Host 'OpenAI API mode sends completed recordings to OpenAI and may incur charges.'
        if (!$env:CODEX_DICTATE_KEY) {
            $secret = Read-Host 'OpenAI transcription API key' -AsSecureString
            $env:CODEX_DICTATE_KEY = [Net.NetworkCredential]::new('', $secret).Password
            if (!$env:CODEX_DICTATE_KEY) { throw 'Missing API key' }
        }
    } elseif ($Mode -eq 'local') {
        if (!$Model) { $Model = "$PSScriptRoot\models\whisper-small.en" }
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
