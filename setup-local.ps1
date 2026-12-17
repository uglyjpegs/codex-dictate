# Optional, online setup. Inference subsequently uses local files only.
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    npm.cmd ci
    if ($LASTEXITCODE) { throw 'npm ci failed' }
    $revision = '482fb8ba081b6e906f92efe103622316b2a0cc69'
    $root = "$PSScriptRoot\models\whisper-small.en"
    New-Item -ItemType Directory -Force "$root\onnx" | Out-Null
    $hashes = @{
        'onnx/encoder_model.onnx' = '695836adae236d456605813b548bdab33df8924587e2252d7eba01cdfeb015b3'
        'onnx/decoder_model_merged_q4.onnx' = '86a8c61d69876771dda2717b6f7037deb4f55dbc54fac9d6c13520036e4ba88f'
    }
    $files = 'config.json','generation_config.json','preprocessor_config.json','tokenizer.json','tokenizer_config.json'
    foreach ($file in ($files + @($hashes.Keys))) {
        $dest = Join-Path $root $file
        if ((Test-Path $dest) -and (!$hashes[$file] -or (Get-FileHash $dest).Hash -eq $hashes[$file])) { continue }
        $url = "https://huggingface.co/onnx-community/whisper-small.en/resolve/$revision/$file"
        curl.exe --fail --location --retry 2 --output "$dest.part" $url
        if ($LASTEXITCODE) { throw "Download failed for $file" }
        if ($hashes[$file] -and (Get-FileHash "$dest.part").Hash -ne $hashes[$file]) { throw "Wrong checksum for $file" }
        Move-Item -LiteralPath "$dest.part" -Destination $dest -Force
    }
} finally { Pop-Location }
