# Codex Dictate — voice input for Codex CLI in Windows Terminal

**Codex Dictate keeps the familiar Codex CLI interface and adds optional push-to-talk speech-to-text.** It runs as a separate Windows build, so your official Codex installation and usual `codex` command stay unchanged.

Type as usual, or hold **Space** to dictate and release to transcribe. Edit the prompt and press **Enter** to send. Press **F6** to toggle dictation. For a compatible NVIDIA GPU, try **Whisper Large v3 Turbo** with faster-whisper and CUDA.

![Codex CLI voice input in Windows Terminal. Hold Space to dictate, release to transcribe, then edit the prompt before pressing Enter.](docs/dictation.gif)

*Illustrated demo of local Whisper dictation. API mode transcribes after you release Space and skips the live preview.*

This community build is based on OpenAI Codex 0.178.0 for Windows x64. Dictation works inside its Codex prompt in Windows Terminal. It does not type into other shells, WSL or other applications.

## Which transcription mode should I use?

| Mode | Best fit | What happens to audio |
|---|---|---|
| **Turbo** (`-Mode turbo`) | English dictation on an NVIDIA GPU with CUDA 12 and FP16 support | Local previews and final transcription |
| **Small** (`-Mode local`, default) | Existing WebGPU installations or a smaller model download | Local previews and final transcription |
| **API** (`-Mode api`) | No local GPU required, [additional languages](https://developers.openai.com/api/docs/guides/speech-to-text/) | One upload to OpenAI on release, [API charges](https://openai.com/api/pricing/) may apply |

All three modes return an editable draft. Local modes keep audio on your machine after setup. Sending the draft to Codex still uses your normal account and connection.

### Upgrade an existing checkout to Turbo

Close the custom CLI first. In Developer PowerShell, from the repository root, run the following with Python 3.11 x64 and the Windows Python launcher installed.

```powershell
git pull --ff-only
.\build.ps1
.\setup-turbo.ps1
.\dictate.ps1 -Mode turbo
```

Run the first three commands once for this upgrade. After that, use the last command from the checkout or [set up a PowerShell shortcut](#start-voice-input-from-any-project-in-powershell). Existing Small and API users can keep using their previous launch commands. If you downloaded an older ZIP, extract the new source into a fresh folder and follow the installation steps below.

## Install on Windows

Use a short folder path without spaces for the build, such as `C:\dev\codex-dictate`. Clone this repository using the GitHub **Code** menu or extract its source ZIP. In Windows Terminal, open **Developer PowerShell for Visual Studio** in that directory. Install these prerequisites first.

- [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/) with Desktop development with C++, MSVC x64 and a Windows SDK
- [Git for Windows](https://git-scm.com/download/win), [Rust via rustup](https://rustup.rs/) with the stable MSVC toolchain
- For Turbo, [Python 3.11 x64](https://www.python.org/downloads/windows/) with the Windows py launcher and a compatible NVIDIA driver. For Small or API, [Node.js](https://nodejs.org/) 22 or newer with npm
- Windows curl and tar, a working default microphone and desktop microphone access

### 1. Build the CLI once

Review the scripts before running them. If local scripts are disabled and your organization permits it, open a temporary shell with `powershell.exe -NoProfile -ExecutionPolicy RemoteSigned` and run the following commands inside it. Close that shell when done. Downloaded ZIP files may carry an Internet zone marker. Use a trusted Git clone if that prevents execution.

```powershell
.\build.ps1
```

For an isolated build shell you can also run `powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File .\build.ps1`. The first build downloads the pinned Codex source, a Windows-compatible export of the pinned Rust V8 dependency, and Cargo dependencies. Allow time and several GB of disk space. The script applies [the integration patch](integration.patch) and copies the Rust modules from [src](src). Treat the generated `source` and `v8` directories as build inputs. Keep contributions in the top-level repo.

### 2A. Run Whisper Large v3 Turbo on NVIDIA

```powershell
.\setup-turbo.ps1
.\dictate.ps1 -Mode turbo
```

The setup creates a private Python environment under `.venv-turbo`, installs the [dependencies](requirements-turbo.txt), downloads the [CTranslate2 model](https://huggingface.co/mobiuslabsgmbh/faster-whisper-large-v3-turbo) and verifies every model file with SHA-256. Allow several GB for the environment, CUDA libraries and 1.62 GB model. The setup finishes by running the GPU encoder without opening your microphone.

The first take loads the model. After a successful take, the worker stays ready for another 60 seconds, then exits to free GPU memory. One Windows test on an 8 GB RTX 2070 showed about 1.8 GiB of additional GPU memory in use after transcription. This measurement is not a peak or a minimum requirement.

Turbo filters and resamples the microphone signal to 16 kHz. Previews use a fast first pass. The final pass uses voice activity detection and a beam width of five. Audio stays local and no API key is needed.

**Optional vocabulary**

Create `%LOCALAPPDATA%\CodexDictate\vocabulary.txt` outside the checkout. Add technical terms on separate lines or separate them with commas. Turbo reads the first 512 characters on each request. It uses them as recognition hints and applies the spelling of matched terms. For example, try `GitHub, PowerShell, TypeScript`. To disable hints, remove the file. Keep secrets out of it.

**Reuse an existing environment**

Pass `-ExistingPython` and `-Model` to both scripts with the paths to a compatible Python executable and the pinned model directory. Setup skips pip when you supply an interpreter. That environment must already provide the required packages and CUDA libraries.

### 2B. Run Whisper Small with WebGPU

```powershell
.\setup-local.ps1
.\dictate.ps1
```

Setup installs locked npm dependencies and downloads about 590 MB of [Whisper Small English ONNX files](https://huggingface.co/onnx-community/whisper-small.en). It verifies both model weights with SHA-256. For an existing compatible model, run `npm.cmd ci` and use `.\dictate.ps1 -Model 'C:\models\whisper-small.en'`. The folder needs tokenizer and configuration files plus `onnx/encoder_model.onnx` and `onnx/decoder_model_merged_q4.onnx`.

### 2C. Run with an OpenAI API key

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
    param([ValidateSet('local','turbo','api')][string]$Mode = 'local')
    & 'C:\dev\codex-dictate\dictate.ps1' -Mode $Mode -CodexArgs $args
}
```

Run `Start-CodexDictation -Mode turbo` for Turbo, `Start-CodexDictation` for Small or `Start-CodexDictation -Mode api` for cloud transcription. To resume a chat, use `Start-CodexDictation -Mode local resume`. Remove the function to undo the shortcut.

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
| Turbo fails to load | Re-run `.\setup-turbo.ps1` to test CUDA. Check the NVIDIA driver and free GPU memory. If the GPU is incompatible, use Small or API. |
| Small transcription fails | Check GPU drivers, WebGPU support, installed npm dependencies and both ONNX files. The API option works without local weights. |
| API authentication or quota error | Check project permissions, billing and limits. The worker does not retry recordings. |
| Build fails or patch conflicts | Use an x64 developer shell, a short path and a fresh checkout of this kit. Check that Cargo can download dependencies. |
| PowerShell blocks scripts | Review the scripts and follow your organization's execution policy. |

## Development and verification

```powershell
node --test tests/api.test.mjs
.\.venv-turbo\Scripts\python.exe -m unittest discover -s tests -p test_turbo.py
.\build.ps1 -TestOnly
```

The Node tests use fake responses. They require no API key. The Rust tests exercise prompt behavior. For a manual check, dictate between existing words, cancel another take, then verify that a short Space tap works. In API mode use a non-sensitive phrase and check your project usage.

The Rust composer handles keys and focus. CPAL captures mono PCM. Turbo receives native-rate audio through a pipe to Python. Small and API use a Node worker with 16 kHz audio. Only the offline modes receive previews. The worker returns a single line of text for insertion. No global keyboard listener, clipboard injection or audio file is required.

[Apache 2.0](LICENSE) · [Upstream notices](NOTICE) · [OpenAI Codex](https://github.com/openai/codex). Independent community modification. Model weights and external dependencies are distributed separately under their own terms.
