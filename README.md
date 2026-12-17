# Codex Dictate — voice input for Codex CLI in Windows Terminal

**Codex Dictate keeps the familiar Codex CLI interface and adds optional push-to-talk speech-to-text.** It runs as a separate Windows build, so your official Codex installation and usual `codex` command stay unchanged.

Type as usual, or hold **Space** to dictate and release to transcribe. Edit the prompt and press **Enter** to send. Press **F6** to toggle dictation. Choose offline English Whisper on your GPU or the OpenAI transcription API.

![Codex CLI voice input in Windows Terminal. Hold Space to dictate, release to transcribe, then edit the prompt before pressing Enter.](docs/dictation.gif)

*Illustrated demo of local Whisper dictation. API mode transcribes after you release Space and skips the live preview.*

This community build is based on OpenAI Codex 0.178.0 for Windows x64. Dictation works inside its Codex prompt in Windows Terminal. It does not type into other shells, WSL or other applications.

## Which transcription mode should I use?

| | Local Whisper (default) | OpenAI API |
|---|---|---|
| Audio | Processed on your machine | Sent to OpenAI on release |
| Requirements | WebGPU, Transformers.js and Whisper Small English | Internet and an OpenAI API key |
| Preview while speaking | Yes, recent audio | No |
| Transcription costs | No API charges | [API pricing](https://openai.com/api/pricing/) |
| Language | English | [Supported languages](https://developers.openai.com/api/docs/guides/speech-to-text/) |

Both modes put text in an editable draft. Sending that draft to Codex uses your normal Codex account and connection. Local transcription keeps microphone audio offline after setup.

## Install on Windows

Use a short folder path without spaces for the build, such as `C:\dev\codex-dictate`. Clone this repository using the GitHub **Code** menu or extract its source ZIP. In Windows Terminal, open **Developer PowerShell for Visual Studio** in that directory. Install these prerequisites first.

- [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/) with Desktop development with C++, MSVC x64 and a Windows SDK
- [Git for Windows](https://git-scm.com/download/win), [Rust via rustup](https://rustup.rs/) with the stable MSVC toolchain, [Node.js](https://nodejs.org/) 22 or newer with npm
- Windows curl and tar, a working default microphone and desktop microphone access

### 1. Build the CLI once

Review the scripts before running them. If local scripts are disabled and your organization permits it, open a temporary shell with `powershell.exe -NoProfile -ExecutionPolicy RemoteSigned` and run the following commands inside it. Close that shell when done. Downloaded ZIP files may carry an Internet zone marker. Use a trusted Git clone if that prevents execution.

```powershell
.\build.ps1
```

For an isolated build shell you can also run `powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File .\build.ps1`. The first build downloads the pinned Codex source, a Windows-compatible export of the pinned Rust V8 dependency, and Cargo dependencies. Allow time and several GB of disk space. The script applies [the integration patch](integration.patch) and copies the Rust modules from [src](src). Treat the generated `source` and `v8` directories as build inputs. Keep contributions in the top-level repo.

### 2A. Run offline Whisper dictation

```powershell
.\setup-local.ps1
.\dictate.ps1
```

Setup installs locked npm dependencies and downloads about 590 MB of [Whisper Small English ONNX files](https://huggingface.co/onnx-community/whisper-small.en). It verifies both model weights with SHA-256. For an existing compatible model, run `npm.cmd ci` and use `.\dictate.ps1 -Model 'D:\models\whisper-small.en'`. The folder needs tokenizer and configuration files plus `onnx/encoder_model.onnx` and `onnx/decoder_model_merged_q4.onnx`.

### 2B. Run with an OpenAI API key

Skip local setup. From the repository root run

```powershell
.\dictate.ps1 -Mode api
```

Enter a [project API key](https://platform.openai.com/api-keys) at the masked prompt. The launcher also accepts an existing `CODEX_DICTATE_KEY` environment variable. Codex sign-in is separate. The worker sends one WAV file to [OpenAI audio transcriptions](https://developers.openai.com/api/docs/guides/speech-to-text/) using `gpt-4o-mini-transcribe`. There is no automatic fallback between providers.

**Privacy.** Use a restricted key and trusted projects. The key is available in the session process environment and may be visible to child processes. The launcher restores the prior environment on exit. Never put a key in your profile, screenshots, issues or Git. Press Esc before release to prevent an upload. Cancelling after release cannot recall a request already sent.

## Start voice input from any project in PowerShell

Add this function to your PowerShell profile (`$PROFILE`), changing the path to your checkout. Reopen the terminal. The launcher preserves the directory you are working in.

```powershell
function Start-CodexDictation {
    param([ValidateSet('local','api')][string]$Mode = 'local')
    & 'C:\dev\codex-dictate\dictate.ps1' -Mode $Mode -CodexArgs $args
}
```

Run `Start-CodexDictation` for local mode or `Start-CodexDictation -Mode api` for cloud transcription. To resume a chat, use `Start-CodexDictation -Mode local resume`. Remove the function to undo the shortcut.

## How to dictate a prompt

1. Open the ordinary Codex chat prompt. Hold Space for 300 ms and wait for **Listening**. Check the displayed provider.
2. Speak for up to two minutes. Release Space. Local mode may take several seconds to load the model.
3. Review the draft. Press Enter to send it. A quick tap still types a space.

**Esc** cancels a take. **F6** toggles dictation for the current composer. Avoid switching tabs mid-recording. Focus loss cancels when the terminal reports it. Dictation is disabled during paste bursts, in popups and in shell mode.

## Troubleshooting

| Symptom | Check |
|---|---|
| Space only types spaces | Start through the launcher, press F6 and retry in the main prompt. |
| No audio packets | Check Windows Sound input and desktop microphone permissions. For Remote Desktop, enable recording from the local computer before reconnecting. |
| Local transcription fails | Check GPU drivers, WebGPU support, installed npm dependencies and both ONNX files. The API option works without local weights. |
| API authentication or quota error | Check project permissions, billing and limits. The worker does not retry recordings. |
| Build fails or patch conflicts | Use an x64 developer shell, a short path and a fresh checkout of this kit. Check that Cargo can download dependencies. |
| PowerShell blocks scripts | Review the scripts and follow your organization's execution policy. |

## Development and verification

```powershell
node --test tests/api.test.mjs
.\build.ps1 -TestOnly
```

The Node tests use fake responses. They require no API key. The Rust tests exercise prompt behavior. For a manual check, dictate between existing words, cancel another take, then verify that a short Space tap works. In API mode use a non-sensitive phrase and check your project usage.

The Rust composer handles keys and focus. CPAL captures default input and produces 16 kHz mono PCM. A Node worker reads audio through a pipe. Only local mode receives previews. The worker returns a single line of text for insertion. No global keyboard listener, clipboard injection or audio file is required.

[Apache 2.0](LICENSE) · [Upstream notices](NOTICE) · [OpenAI Codex](https://github.com/openai/codex). Independent community modification. Model weights and external dependencies are distributed separately under their own terms.
