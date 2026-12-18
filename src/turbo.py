"""Offline English Turbo worker. Each request carries rate, kind and PCM16."""
import base64
import math
import os
from pathlib import Path
import re
import sys

os.environ["HF_HUB_OFFLINE"] = "1"
os.environ["OMP_NUM_THREADS"] = "2"


def cuda_paths():
    # Keep directory handles alive until the last inference finishes.
    handles = []
    if sys.platform == "win32":
        root = Path(sys.prefix) / "Lib/site-packages/nvidia"
        for component in ("cublas", "cudnn", "cuda_runtime", "nvrtc"):
            folder = root / component / "bin"
            if folder.is_dir():
                os.environ["PATH"] = str(folder) + os.pathsep + os.environ["PATH"]
                handles.append(os.add_dll_directory(str(folder)))
    return handles


def prepare(pcm, rate):
    import numpy as np
    from scipy.signal import butter, resample_poly, sosfilt

    audio = np.frombuffer(pcm, dtype="<i2").astype(np.float32) / 32768
    if rate != 16000:
        divisor = math.gcd(rate, 16000)
        audio = resample_poly(audio, 16000 // divisor, rate // divisor)
    highpass = butter(2, 65, btype="highpass", fs=16000, output="sos")
    audio = sosfilt(highpass, audio).astype(np.float32)
    peak = float(np.max(np.abs(audio)))
    audio *= min(4, 0.9 / max(peak, 0.001))
    return audio


def vocabulary():
    path = os.environ.get("CODEX_DICTATE_VOCAB")
    if not path or not Path(path).is_file():
        return ""
    with open(path, encoding="utf-8-sig") as f:
        return ", ".join(filter(None, (x.strip() for x in re.split(r"[,\r\n]", f.read(512)))))


def spell_names(text, hints):
    for name in filter(None, hints.split(", ")):
        # Treat terms literally and leave paths and identifiers alone.
        pattern = r"(?<![\w./\\-])" + re.escape(name) + r"(?![\w/\\-]|\.\w)"
        text = re.sub(pattern, lambda _: name, text, flags=re.IGNORECASE)
    return text


def decode(line, model):
    rate, kind, payload = line.split(maxsplit=2)
    rate = int(rate)
    if kind not in (b"preview", b"final") or not 8000 <= rate <= 384000:
        raise ValueError("Invalid audio request")
    pcm = base64.b64decode(payload.strip(), validate=True)
    if not pcm or len(pcm) % 2 or len(pcm) > 240 * rate:
        raise ValueError("Invalid PCM size")
    hints = vocabulary()
    final = kind == b"final"
    segments, _ = model.transcribe(
        prepare(pcm, rate), language="en", beam_size=5 if final else 1,
        temperature=0, hotwords=hints or None, condition_on_previous_text=False,
        vad_filter=final, vad_parameters=dict(threshold=0.35, min_silence_duration_ms=650,
                                             speech_pad_ms=350, min_speech_duration_ms=100),
    )
    text = re.sub(r"[\x00-\x1f\x7f-\x9f]", " ", "".join(s.text for s in segments))
    return spell_names(" ".join(text.split()), hints)


def main():
    handles = cuda_paths()
    from faster_whisper import WhisperModel

    sys.stdout.reconfigure(encoding="utf-8")
    model = WhisperModel(os.environ["CODEX_DICTATE_MODEL"], device="cuda",
                         compute_type="float16", local_files_only=True)
    if sys.argv[1:] == ["--check"]:
        import numpy as np
        # Force a real GPU encoder call without touching the microphone.
        model.encode(np.zeros((128, 3000), dtype=np.float32))
        print("Turbo CUDA encoder ready")
        return
    print("READY", flush=True)
    for line in sys.stdin.buffer:
        print("TEXT " + decode(line, model), flush=True)
        del line


if __name__ == "__main__":
    main()
