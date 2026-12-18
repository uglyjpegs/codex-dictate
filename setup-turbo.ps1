param(
    [string]$Model = "$PSScriptRoot\models\large-v3-turbo",
    [string]$ExistingPython
)
$ErrorActionPreference = 'Stop'
$python = "$PSScriptRoot\.venv-turbo\Scripts\python.exe"
if ($ExistingPython) {
    $python = (Resolve-Path -LiteralPath $ExistingPython).Path
} else {
    if (!(Test-Path -LiteralPath $python)) {
        py.exe -3.11 -m venv "$PSScriptRoot\.venv-turbo"
        if ($LASTEXITCODE) { throw 'Install Python 3.11 x64 and the Windows py launcher' }
    }
    & $python -I -m pip install --only-binary=:all: -r "$PSScriptRoot\requirements-turbo.txt"
    if ($LASTEXITCODE) { throw 'Turbo dependency setup failed' }
}
$revision = '0a363e9161cbc7ed1431c9597a8ceaf0c4f78fcf'
$hashes = @{
    'config.json' = 'B0253EA6C0D3BEA6B1E19E91A02ACFD3B53F4467362EFCB5A3E6B16C9B3A9B7E'
    'model.bin' = 'E76620F83D5F5B69EFD3D87E3DC180C1BD21DF9FBEBACFD4335E5E1EFCC018DA'
    'preprocessor_config.json' = '7CCC62C6F2765AF1F3B46C00C9B5894426835A05021C8B9C01EECB6DFB542711'
    'tokenizer.json' = '297B13372AC43916285644FB9687ADD3CC62EE2A1ADB60DA3DC25CC94C1871FD'
    'vocabulary.json' = 'C69260F2AB26D659B7C398F9A2B2B48ED0DF16C3B47D7326782FD9CBA71690C1'
}
New-Item -ItemType Directory -Force -Path $Model | Out-Null
foreach ($file in $hashes.Keys) {
    $dest = Join-Path $Model $file
    if (Test-Path -LiteralPath $dest) {
        if ((Get-FileHash -LiteralPath $dest).Hash -eq $hashes[$file]) { continue }
        throw "Unexpected file $dest. Choose an empty model folder."
    }
    $url = "https://huggingface.co/mobiuslabsgmbh/faster-whisper-large-v3-turbo/resolve/$revision/$file"
    curl.exe -fL --retry 2 --output "$dest.part" $url
    if ($LASTEXITCODE) { throw "Download failed for $file" }
    if ((Get-FileHash -LiteralPath "$dest.part").Hash -ne $hashes[$file]) { throw "Wrong checksum for $file" }
    Move-Item -LiteralPath "$dest.part" -Destination $dest
}
$prior = $env:CODEX_DICTATE_MODEL
try {
    $env:CODEX_DICTATE_MODEL = (Resolve-Path -LiteralPath $Model).Path
    & $python -I "$PSScriptRoot\src\turbo.py" --check
    if ($LASTEXITCODE) { throw 'Turbo check failed. Check the NVIDIA driver and CUDA libraries.' }
} finally {
    $env:CODEX_DICTATE_MODEL = $prior
}
