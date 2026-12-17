param([switch]$TestOnly)
$ErrorActionPreference = 'Stop'
function Invoke-Checked($App, [string[]]$Params) {
    & $App @Params
    if ($LASTEXITCODE) { throw "$App failed ($LASTEXITCODE)" }
}
$savedDebug = $env:CARGO_PROFILE_DEV_DEBUG
$savedIncremental = $env:CARGO_INCREMENTAL
$savedFetch = $env:CARGO_NET_GIT_FETCH_WITH_CLI
Push-Location $PSScriptRoot
try {
    $revision = '1009efd55b938f3e7c7e04d2ca19e4e54b2d389d'
    if (!(Test-Path source)) {
        Invoke-Checked git @('clone','--depth','1','--branch','rust-v0.178.0','https://github.com/openai/codex.git','source')
    }
    if ((git -C source rev-parse HEAD) -ne $revision) { throw 'Unexpected Codex revision' }
    if (!(Test-Path v8)) {
        $pin = '90a65f887a0c0f048f3784afbcb320b373c8a2e0'
        $archive = Join-Path $env:TEMP ("rusty-v8-" + [guid]::NewGuid() + ".tar.gz")
        Invoke-Checked curl.exe @('-fLsS',"https://codeload.github.com/openai-oss-forks/rusty_v8/tar.gz/$pin",'-o',$archive)
        New-Item -ItemType Directory v8 | Out-Null
        Invoke-Checked tar.exe @('-xzf',$archive,'--strip-components=1','-C','v8')
        Remove-Item -LiteralPath $archive
    }
    if (!(Test-Path v8/Cargo.toml)) { throw 'Incomplete v8 export' }
    if (git -C source diff --name-only -- codex-rs/tui/Cargo.toml) {
        Invoke-Checked git @('-C','source','apply','--reverse','--check','../integration.patch')
    } else {
        Invoke-Checked git @('-C','source','apply','../integration.patch')
    }
    Copy-Item src/capture.rs,src/dictation.rs source/codex-rs/tui/src/bottom_pane/chat_composer/
    Set-Location source/codex-rs
    $env:CARGO_PROFILE_DEV_DEBUG = '0'
    $env:CARGO_INCREMENTAL = '0'
    $env:CARGO_NET_GIT_FETCH_WITH_CLI = 'true'
    if ($TestOnly) {
        Invoke-Checked cargo @('test','--locked','-p','codex-tui','--lib','bottom_pane::chat_composer::dictation::')
    } else {
        Invoke-Checked cargo @('build','--locked','-p','codex-cli','--bin','codex')
    }
} finally {
    $env:CARGO_PROFILE_DEV_DEBUG = $savedDebug
    $env:CARGO_INCREMENTAL = $savedIncremental
    $env:CARGO_NET_GIT_FETCH_WITH_CLI = $savedFetch
    Pop-Location
}
