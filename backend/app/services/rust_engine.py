from __future__ import annotations

import json
import subprocess
import tempfile
from pathlib import Path
from typing import Any

from app.config import RUST_ENGINE_BIN


def is_rust_engine_available() -> bool:
    return RUST_ENGINE_BIN.exists() and RUST_ENGINE_BIN.is_file()


def _invoke_rust(args: list[str]) -> dict[str, Any]:
    if not is_rust_engine_available():
        raise RuntimeError(
            f"Rust engine binary not found at {RUST_ENGINE_BIN}. Build with `cd engine && cargo build --release`."
        )
    proc = subprocess.run(
        [str(RUST_ENGINE_BIN), *args],
        capture_output=True,
        text=True,
        check=False,
    )
    if proc.returncode != 0:
        err = (proc.stderr or proc.stdout or "Unknown Rust engine error").strip()
        raise RuntimeError(f"Rust engine failed: {err[-800:]}")
    try:
        return json.loads(proc.stdout)
    except json.JSONDecodeError as exc:
        raise RuntimeError(f"Invalid JSON from Rust engine: {exc}") from exc


def run_rust_process(
    wav_path: Path,
    asr_model_path: Path | None = None,
    vad_model_path: Path | None = None,
    lid_model_path: Path | None = None,
    para_model_path: Path | None = None,
    speaker_model_path: Path | None = None,
    language: str = "auto",
    beam: int = 4,
    num_speakers: int | None = None,
    max_speakers: int = 8,
    sensitivity: float = 0.5,
    voiceprints: list[dict[str, Any]] | None = None,
    context_texts: list[str] | None = None,
    skip_asr: bool = False,
) -> dict[str, Any]:
    with tempfile.TemporaryDirectory() as tmp:
        tmp_dir = Path(tmp)
        args = [
            "process",
            "--wav",
            str(wav_path),
            "--language",
            language or "auto",
            "--beam",
            str(beam),
            "--max-speakers",
            str(max_speakers),
            "--sensitivity",
            str(sensitivity),
        ]
        if asr_model_path:
            args.extend(["--asr-model", str(asr_model_path)])
        if vad_model_path and vad_model_path.exists():
            args.extend(["--vad-model", str(vad_model_path)])
        if lid_model_path and lid_model_path.exists():
            args.extend(["--lid-model", str(lid_model_path)])
        if para_model_path and para_model_path.exists():
            args.extend(["--para-model", str(para_model_path)])
        if speaker_model_path and speaker_model_path.exists():
            args.extend(["--speaker-model", str(speaker_model_path)])
        if num_speakers is not None:
            args.extend(["--num-speakers", str(num_speakers)])
        if skip_asr:
            args.append("--skip-asr")

        if voiceprints:
            vp_file = tmp_dir / "voiceprints.json"
            vp_file.write_text(json.dumps(voiceprints, ensure_ascii=False), encoding="utf-8")
            args.extend(["--voiceprints-json", str(vp_file)])

        if context_texts:
            ctx_file = tmp_dir / "context.json"
            ctx_file.write_text(json.dumps(context_texts, ensure_ascii=False), encoding="utf-8")
            args.extend(["--context-json", str(ctx_file)])

        return _invoke_rust(args)


def run_rust_rediarize(
    wav_path: Path,
    vad_model_path: Path | None = None,
    speaker_model_path: Path | None = None,
    num_speakers: int | None = None,
    max_speakers: int = 8,
    sensitivity: float = 0.5,
    voiceprints: list[dict[str, Any]] | None = None,
    words: list[dict[str, Any]] | None = None,
) -> dict[str, Any]:
    with tempfile.TemporaryDirectory() as tmp:
        tmp_dir = Path(tmp)
        args = [
            "rediarize",
            "--wav",
            str(wav_path),
            "--max-speakers",
            str(max_speakers),
            "--sensitivity",
            str(sensitivity),
        ]
        if vad_model_path and vad_model_path.exists():
            args.extend(["--vad-model", str(vad_model_path)])
        if speaker_model_path and speaker_model_path.exists():
            args.extend(["--speaker-model", str(speaker_model_path)])
        if num_speakers is not None:
            args.extend(["--num-speakers", str(num_speakers)])
        if voiceprints:
            vp_file = tmp_dir / "voiceprints.json"
            vp_file.write_text(json.dumps(voiceprints, ensure_ascii=False), encoding="utf-8")
            args.extend(["--voiceprints-json", str(vp_file)])
        if words is not None:
            w_file = tmp_dir / "words.json"
            w_file.write_text(json.dumps({"words": words}, ensure_ascii=False), encoding="utf-8")
            args.extend(["--words-json", str(w_file)])

        return _invoke_rust(args)


def run_rust_voiceprint(
    wav_path: Path,
    vad_model_path: Path | None = None,
    speaker_model_path: Path | None = None,
) -> list[float]:
    args = ["voiceprint", "--wav", str(wav_path)]
    if vad_model_path and vad_model_path.exists():
        args.extend(["--vad-model", str(vad_model_path)])
    if speaker_model_path and speaker_model_path.exists():
        args.extend(["--speaker-model", str(speaker_model_path)])
    result = _invoke_rust(args)
    emb = result.get("embedding")
    if not isinstance(emb, list) or not emb:
        raise RuntimeError("Rust engine returned empty voiceprint embedding.")
    return emb
