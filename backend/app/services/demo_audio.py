from __future__ import annotations

import shutil
import subprocess
import tempfile
from pathlib import Path

import numpy as np
import soundfile as sf


def _pick_two_distinct_macos_voices() -> tuple[str, str] | None:
    say_bin = shutil.which("say")
    if not say_bin:
        return None
    res = subprocess.run([say_bin, "-v", "?"], capture_output=True, text=True, check=False)
    if res.returncode != 0:
        return None

    available: list[str] = []
    for line in res.stdout.splitlines():
        if "en_" in line:
            name = line.split("en_")[0].strip()
            if name:
                available.append(name)

    if not available:
        return None

    preferred_female = ["Samantha", "Karen", "Moira", "Tessa", "Kathy", "Flo (English (US))"]
    preferred_male = ["Daniel", "Alex", "Reed (English (US))", "Eddy (English (US))", "Rishi", "Fred"]

    v1 = next((v for v in preferred_female if v in available), available[0])
    v2 = next((v for v in preferred_male if v in available and v != v1), None)
    if not v2:
        v2 = next((v for v in available if v != v1), None)
    if not v2:
        return None
    return v1, v2


def _synthesize_formant_turn(
    sr: int,
    duration_sec: float,
    f0: float,
    formants: tuple[float, float, float],
) -> np.ndarray:
    """Fallback formant-like synthetic voice signal when OS TTS is unavailable."""
    t = np.linspace(0, duration_sec, int(sr * duration_sec), endpoint=False)
    # Slow syllable amplitude modulation
    env = 0.55 + 0.45 * np.sin(2 * np.pi * 3.8 * t) ** 2
    sig = np.zeros_like(t)
    for k, amp in enumerate([1.0, 0.7, 0.45], start=1):
        f_mod = formants[k - 1]
        sig += amp * np.sin(2 * np.pi * f0 * k * t) * (0.6 + 0.4 * np.sin(2 * np.pi * (f_mod / 100.0) * t))
    sig = sig * env
    # Fade edges smoothly
    fade = min(int(0.05 * sr), sig.size // 4)
    if fade > 0:
        sig[:fade] *= np.linspace(0, 1, fade)
        sig[-fade:] *= np.linspace(1, 0, fade)
    peak = float(np.max(np.abs(sig))) or 1.0
    return (sig / peak * 0.65).astype(np.float32)


def generate_demo_meeting_wav(output_path: Path) -> Path:
    """
    Generate a realistic 2-speaker meeting recording (4+ alternating turns)
    using distinct macOS TTS voices when available, converted to 16kHz mono WAV.
    """
    output_path.parent.mkdir(parents=True, exist_ok=True)
    say_bin = shutil.which("say")
    ffmpeg_bin = shutil.which("ffmpeg")
    voices = _pick_two_distinct_macos_voices()

    turns_script = [
        (
            0,
            "Welcome everyone to today's product planning meeting. Let's review the mobile recording timeline and confirm the next milestone.",
        ),
        (
            1,
            "Thanks for organizing this. I think we should finish speaker diarization testing by Thursday. Should we also add subtitle export?",
        ),
        (
            0,
            "Yes, subtitle export is a great idea. Please prepare the demo audio and make sure the Persian interface supports right to left layout cleanly.",
        ),
        (
            1,
            "Sounds good! I will send the updated design review notes before our next meeting on Monday morning.",
        ),
    ]

    if say_bin and ffmpeg_bin and voices:
        v1, v2 = voices
        with tempfile.TemporaryDirectory() as tmp:
            tmp_dir = Path(tmp)
            wav_parts: list[np.ndarray] = []
            sr_target = 16000
            silence = np.zeros(int(sr_target * 0.7), dtype=np.float32)

            for idx, (spk, text) in enumerate(turns_script):
                aiff_path = tmp_dir / f"turn_{idx}.aiff"
                wav_part = tmp_dir / f"turn_{idx}.wav"
                voice_name = v1 if spk == 0 else v2
                rate = "175" if spk == 0 else "165"
                res = subprocess.run(
                    [say_bin, "-v", voice_name, "-r", rate, "-o", str(aiff_path), text],
                    capture_output=True,
                    text=True,
                    check=False,
                )
                if res.returncode != 0 or not aiff_path.exists():
                    continue
                subprocess.run(
                    [
                        ffmpeg_bin,
                        "-y",
                        "-i",
                        str(aiff_path),
                        "-ac",
                        "1",
                        "-ar",
                        str(sr_target),
                        "-c:a",
                        "pcm_s16le",
                        str(wav_part),
                    ],
                    capture_output=True,
                    check=False,
                )
                if wav_part.exists():
                    audio, _ = sf.read(str(wav_part), dtype="float32")
                    if audio.ndim > 1:
                        audio = np.mean(audio, axis=1)
                    wav_parts.append(audio)
                    wav_parts.append(silence)

            if len(wav_parts) >= 4:
                combined = np.concatenate(wav_parts)
                sf.write(str(output_path), combined, sr_target, subtype="PCM_16")
                return output_path

    # Fallback synthetic two-voice waveform
    sr = 16000
    pause = np.zeros(int(sr * 0.6), dtype=np.float32)
    parts = [
        _synthesize_formant_turn(sr, 3.0, 220.0, (550.0, 1800.0, 2800.0)),
        pause,
        _synthesize_formant_turn(sr, 3.0, 115.0, (320.0, 1100.0, 2200.0)),
        pause,
        _synthesize_formant_turn(sr, 3.0, 225.0, (560.0, 1850.0, 2850.0)),
        pause,
        _synthesize_formant_turn(sr, 3.0, 112.0, (310.0, 1080.0, 2180.0)),
    ]
    sf.write(str(output_path), np.concatenate(parts), sr, subtype="PCM_16")
    return output_path
