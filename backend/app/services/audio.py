from __future__ import annotations

import shutil
import subprocess
from pathlib import Path

import numpy as np
import soundfile as sf


def is_ffmpeg_available() -> bool:
    return shutil.which("ffmpeg") is not None


def convert_to_wav_16k(input_path: Path, output_path: Path) -> Path:
    """Convert any audio/video container to mono 16kHz 16-bit PCM WAV using ffmpeg."""
    output_path.parent.mkdir(parents=True, exist_ok=True)
    ffmpeg = shutil.which("ffmpeg")
    if not ffmpeg:
        raise RuntimeError("ffmpeg is not installed on this system.")

    cmd = [
        ffmpeg,
        "-y",
        "-i",
        str(input_path),
        "-vn",
        "-ac",
        "1",
        "-ar",
        "16000",
        "-c:a",
        "pcm_s16le",
        str(output_path),
    ]
    result = subprocess.run(
        cmd,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        check=False,
    )
    if result.returncode != 0 or not output_path.exists():
        raise RuntimeError(f"Audio conversion failed: {result.stderr[-500:]}")
    return output_path


def get_audio_duration(wav_path: Path) -> float:
    info = sf.info(str(wav_path))
    return float(info.duration)


def load_wav_mono(wav_path: Path, target_sr: int = 16000) -> tuple[np.ndarray, int]:
    y, sr = sf.read(str(wav_path), dtype="float32", always_2d=False)
    if y.ndim > 1:
        y = np.mean(y, axis=1)
    if sr != target_sr:
        import librosa

        y = librosa.resample(y, orig_sr=sr, target_sr=target_sr)
        sr = target_sr
    return np.asarray(y, dtype=np.float32), sr


def extract_waveform_peaks(wav_path: Path, num_bins: int = 220) -> list[float]:
    """Compute normalized [0..1] amplitude peaks for waveform rendering."""
    y, _ = load_wav_mono(wav_path)
    if y.size == 0:
        return [0.0] * num_bins

    y = np.abs(y)
    # Pad so we can reshape cleanly or slice evenly
    if y.size < num_bins:
        peaks = np.pad(y, (0, num_bins - y.size))
    else:
        edges = np.linspace(0, y.size, num_bins + 1, dtype=int)
        peaks = np.array(
            [
                float(np.percentile(y[edges[i] : edges[i + 1]], 92))
                if edges[i + 1] > edges[i]
                else 0.0
                for i in range(num_bins)
            ],
            dtype=np.float32,
        )

    max_val = float(np.max(peaks)) if peaks.size else 0.0
    if max_val > 1e-6:
        peaks = peaks / max_val
    return [round(float(np.clip(v, 0.02 if max_val > 1e-4 else 0.0, 1.0)), 4) for v in peaks]
