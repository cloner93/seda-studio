from __future__ import annotations

from pathlib import Path

import numpy as np
import soundfile as sf

from app.services.rust_engine import run_rust_process, run_rust_voiceprint
from app.services.tinyasr_models import get_core_path, is_core_file_cached


def _synth_voice(sr: int, duration_sec: float, f0: float, formants: tuple[float, float, float]) -> np.ndarray:
    t = np.linspace(0, duration_sec, int(sr * duration_sec), endpoint=False)
    env = 0.5 + 0.5 * np.sin(2 * np.pi * 3.5 * t) ** 2
    sig = np.zeros_like(t)
    for k in range(1, 20):
        freq = f0 * k
        if freq >= sr / 2 - 100:
            break
        gain = 0.0
        for fm in formants:
            gain += np.exp(-((freq - fm) / 220.0) ** 2)
        sig += gain * (1.0 / (k**0.45)) * np.sin(2 * np.pi * freq * t + 0.1 * k)
    sig *= env
    peak = float(np.max(np.abs(sig))) or 1.0
    return (sig / peak * 0.65).astype(np.float32)


def _vad_path() -> Path | None:
    return get_core_path("silero_vad.onnx") if is_core_file_cached("silero_vad.onnx") else None


def test_single_speaker_stays_one_cluster(tmp_path: Path) -> None:
    sr = 16000
    a = _synth_voice(sr, 4.0, 140.0, (420.0, 1200.0, 2400.0))
    b = _synth_voice(sr, 4.0, 142.0, (425.0, 1210.0, 2410.0))
    pause = np.zeros(int(sr * 0.5), dtype=np.float32)
    wav = tmp_path / "single.wav"
    sf.write(str(wav), np.concatenate([a, pause, b]), sr, subtype="PCM_16")

    res = run_rust_process(wav_path=wav, vad_model_path=_vad_path(), skip_asr=True)
    assert len(res["speakers"]) == 1
    assert len(res["turns"]) >= 1
    assert res["engine"] == "rust-tinyasr"


def test_two_speakers_are_separated_cleanly(tmp_path: Path) -> None:
    sr = 16000
    s1 = _synth_voice(sr, 3.2, 230.0, (620.0, 1950.0, 3000.0))
    s2 = _synth_voice(sr, 3.2, 108.0, (320.0, 1020.0, 2150.0))
    pause = np.zeros(int(sr * 0.6), dtype=np.float32)
    wav = tmp_path / "two_speakers.wav"
    sf.write(str(wav), np.concatenate([s1, pause, s2, pause, s1, pause, s2]), sr, subtype="PCM_16")

    res = run_rust_process(wav_path=wav, vad_model_path=_vad_path(), skip_asr=True)
    assert len(res["speakers"]) == 2
    assert len(res["turns"]) >= 3


def test_three_speakers_explicit_count(tmp_path: Path) -> None:
    sr = 16000
    s1 = _synth_voice(sr, 2.5, 255.0, (700.0, 2200.0, 3200.0))
    s2 = _synth_voice(sr, 2.5, 165.0, (480.0, 1500.0, 2550.0))
    s3 = _synth_voice(sr, 2.5, 98.0, (290.0, 920.0, 1950.0))
    pause = np.zeros(int(sr * 0.5), dtype=np.float32)
    wav = tmp_path / "three_speakers.wav"
    sf.write(str(wav), np.concatenate([s1, pause, s2, pause, s3, pause, s1]), sr, subtype="PCM_16")

    res = run_rust_process(
        wav_path=wav,
        vad_model_path=_vad_path(),
        num_speakers=3,
        sensitivity=0.6,
        skip_asr=True,
    )
    assert len(res["speakers"]) == 3


def test_voiceprint_matching_recognizes_speaker(tmp_path: Path) -> None:
    sr = 16000
    s1 = _synth_voice(sr, 3.0, 235.0, (640.0, 1980.0, 3050.0))
    s2 = _synth_voice(sr, 3.0, 110.0, (315.0, 1000.0, 2100.0))
    pause = np.zeros(int(sr * 0.6), dtype=np.float32)

    vp_wav = tmp_path / "sara.wav"
    sf.write(str(vp_wav), s1, sr, subtype="PCM_16")
    sara_emb = run_rust_voiceprint(vp_wav, vad_model_path=_vad_path())

    meet_wav = tmp_path / "meet.wav"
    sf.write(str(meet_wav), np.concatenate([s1, pause, s2, pause, s1]), sr, subtype="PCM_16")

    res = run_rust_process(
        wav_path=meet_wav,
        vad_model_path=_vad_path(),
        num_speakers=2,
        voiceprints=[{"id": "vp-1", "name": "سارا", "color": "#F43F5E", "embedding": sara_emb}],
        skip_asr=True,
    )
    matched_names = [s["display_name"] for s in res["speakers"]]
    assert "سارا" in matched_names
