"""Offline protocol tests. No microphone, weights or credentials required."""
import base64
import os
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

from src import turbo


class TurboTests(unittest.TestCase):
    def test_terms_are_literal_and_paths_stay_intact(self):
        text = "use github and c++ in src/github.py with github_cli"
        self.assertEqual(turbo.spell_names(text, "GitHub, C++"),
                         "use GitHub and C++ in src/github.py with github_cli")

    def test_missing_vocabulary_is_optional(self):
        with patch.dict(os.environ, {"CODEX_DICTATE_VOCAB": ""}):
            self.assertEqual(turbo.vocabulary(), "")

    def test_final_enables_beam_search_and_voice_detection(self):
        with TemporaryDirectory() as folder:
            path = Path(folder) / "vocabulary.txt"
            path.write_text("GitHub\nPython", encoding="utf-8")
            with patch.dict(os.environ, {"CODEX_DICTATE_VOCAB": str(path)}):
                for kind, final in [(b"preview", False), (b"final", True)]:
                    model = Mock()
                    model.transcribe.return_value = ([SimpleNamespace(text="github\npython")], None)
                    pcm = bytes(48000 * 2)
                    result = turbo.decode(b"48000 " + kind + b" " + base64.b64encode(pcm), model)
                    self.assertEqual(result, "GitHub Python")
                    args, options = model.transcribe.call_args
                    self.assertEqual(args[0].shape, (16000,))
                    self.assertEqual(options["hotwords"], "GitHub, Python")
                    self.assertEqual(options["beam_size"], 5 if final else 1)
                    self.assertEqual(options["vad_filter"], final)

    def test_invalid_audio_rejected(self):
        for request in (b"0 final AAA=", b"16000 invalid AAA=", b"16000 final AA=="):
            with self.assertRaises(ValueError):
                turbo.decode(request, None)

    def test_downsampling_rejects_aliases(self):
        import numpy as np
        t = np.arange(48000) / 48000
        def tone(hz):
            pcm = (16000 * np.sin(2 * np.pi * hz * t)).astype("<i2").tobytes()
            return turbo.prepare(pcm, 48000)[500:-500]
        self.assertLess(np.std(tone(12000)), np.std(tone(1000)) / 50)
