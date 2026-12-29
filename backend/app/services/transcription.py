from __future__ import annotations

import threading
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

import httpx

from app.config import MODELS_DIR
from app.services.audio import load_wav_mono
from app.services.diarization import DiarizedTurn

_model_lock = threading.Lock()
_cached_models: dict[str, Any] = {}


@dataclass
class TranscribedWord:
    word: str
    start: float
    end: float
    probability: float = 1.0


@dataclass
class TranscribedChunk:
    start: float
    end: float
    text: str
    confidence: float
    words: list[TranscribedWord] = field(default_factory=list)


@dataclass
class TranscriptionResult:
    language: str
    chunks: list[TranscribedChunk]


@dataclass
class AlignedSegment:
    speaker_index: int
    start_sec: float
    end_sec: float
    text: str
    confidence: float
    words: list[dict[str, Any]]


def is_model_cached(model_id: str) -> bool:
    """Check if a faster-whisper model directory exists locally."""
    if not MODELS_DIR.exists():
        return False
    slug = model_id.replace("/", "--")
    for p in MODELS_DIR.iterdir():
        name_l = p.name.lower()
        if slug.lower() in name_l and p.is_dir():
            if any(p.rglob("model.bin")):
                return True
    # Also check standard huggingface cache
    hf_cache = Path.home() / ".cache" / "huggingface" / "hub"
    if hf_cache.exists():
        for p in hf_cache.iterdir():
            name_l = p.name.lower()
            if f"faster-whisper-{model_id}".lower() in name_l and p.is_dir():
                if any(p.rglob("model.bin")):
                    return True
    return False


def get_whisper_model(model_size: str = "tiny") -> Any:
    from faster_whisper import WhisperModel

    with _model_lock:
        if model_size not in _cached_models:
            _cached_models[model_size] = WhisperModel(
                model_size,
                device="cpu",
                compute_type="int8",
                download_root=str(MODELS_DIR),
            )
        return _cached_models[model_size]


def transcribe_with_openai_compatible(
    wav_path: Path,
    api_url: str,
    api_key: str,
    model_name: str = "whisper-1",
    language: str = "auto",
) -> TranscriptionResult:
    url = api_url.rstrip("/")
    if not url.endswith("/audio/transcriptions"):
        url = f"{url}/audio/transcriptions"

    headers = {}
    if api_key:
        headers["Authorization"] = f"Bearer {api_key}"

    data: dict[str, Any] = {
        "model": model_name or "whisper-1",
        "response_format": "verbose_json",
    }
    if language and language != "auto":
        data["language"] = language

    with open(wav_path, "rb") as f:
        files = {"file": (wav_path.name, f, "audio/wav")}
        with httpx.Client(timeout=180.0) as client:
            resp = client.post(url, headers=headers, data=data, files=files)
            resp.raise_for_status()
            payload = resp.json()

    detected_lang = str(payload.get("language") or language or "en")
    chunks: list[TranscribedChunk] = []
    for seg in payload.get("segments", []):
        words = [
            TranscribedWord(
                word=str(w.get("word", "")),
                start=float(w.get("start", seg.get("start", 0.0))),
                end=float(w.get("end", seg.get("end", 0.0))),
                probability=float(w.get("probability", 1.0)),
            )
            for w in seg.get("words", [])
        ]
        chunks.append(
            TranscribedChunk(
                start=float(seg.get("start", 0.0)),
                end=float(seg.get("end", 0.0)),
                text=str(seg.get("text", "")).strip(),
                confidence=0.95,
                words=words,
            )
        )

    if not chunks and payload.get("text"):
        chunks.append(
            TranscribedChunk(
                start=0.0,
                end=0.0,
                text=str(payload["text"]).strip(),
                confidence=0.95,
                words=[],
            )
        )

    return TranscriptionResult(language=detected_lang, chunks=chunks)


def transcribe_audio(
    wav_path: Path,
    language: str = "auto",
    model_size: str = "tiny",
    provider: str = "local",
    external_api_url: str = "",
    external_api_key: str = "",
    external_api_model: str = "whisper-1",
) -> TranscriptionResult:
    if provider == "openai_compatible" and external_api_url.strip():
        return transcribe_with_openai_compatible(
            wav_path=wav_path,
            api_url=external_api_url.strip(),
            api_key=external_api_key.strip(),
            model_name=external_api_model.strip() or "whisper-1",
            language=language,
        )

    model = get_whisper_model(model_size)
    lang_arg = None if not language or language == "auto" else language
    audio_array, _ = load_wav_mono(wav_path, target_sr=16000)

    def _run(use_vad: bool) -> tuple[list[TranscribedChunk], str]:
        segments_iter, info = model.transcribe(
            audio_array,
            language=lang_arg,
            word_timestamps=True,
            vad_filter=use_vad,
            beam_size=1 if model_size in ("tiny", "base") else 3,
        )
        chunks: list[TranscribedChunk] = []
        for seg in segments_iter:
            text = seg.text.strip()
            if not text:
                continue
            words: list[TranscribedWord] = []
            if seg.words:
                for w in seg.words:
                    words.append(
                        TranscribedWord(
                            word=w.word,
                            start=float(w.start),
                            end=float(w.end),
                            probability=float(getattr(w, "probability", 1.0)),
                        )
                    )
            avg_prob = 1.0
            if words:
                avg_prob = sum(w.probability for w in words) / len(words)
            chunks.append(
                TranscribedChunk(
                    start=float(seg.start),
                    end=float(seg.end),
                    text=text,
                    confidence=round(float(max(0.0, min(1.0, avg_prob))), 3),
                    words=words,
                )
            )
        return chunks, str(info.language or lang_arg or "en")

    chunks, detected_lang = _run(use_vad=True)
    if not chunks:
        # Quiet recordings can occasionally be filtered completely by Silero VAD
        chunks, detected_lang = _run(use_vad=False)

    return TranscriptionResult(language=detected_lang, chunks=chunks)


def _find_best_speaker(start: float, end: float, turns: list[DiarizedTurn]) -> int:
    if not turns:
        return 0
    best_idx = 0
    best_overlap = -1.0
    for turn in turns:
        overlap = min(end, turn.end_sec) - max(start, turn.start_sec)
        if overlap > best_overlap:
            best_overlap = overlap
            best_idx = turn.speaker_index
    if best_overlap > 0.0:
        return best_idx

    # Otherwise assign to nearest turn by midpoint distance
    mid = (start + end) / 2.0
    nearest = min(
        turns,
        key=lambda t: min(abs(mid - t.start_sec), abs(mid - t.end_sec)),
    )
    return nearest.speaker_index


def _join_word_tokens(words: list[dict[str, Any]]) -> str:
    joined = "".join(str(w.get("word", "")) for w in words).strip()
    if not joined:
        return ""
    # Normalize repeated spaces while preserving leading-space tokenization
    return " ".join(joined.split())


def align_words_with_speakers(
    chunks: list[TranscribedChunk],
    turns: list[DiarizedTurn],
) -> list[AlignedSegment]:
    """Align Whisper words (or segments) to diarized speaker turns and merge consecutive speech."""
    if not chunks:
        return []

    word_items: list[tuple[int, dict[str, Any]]] = []
    for chunk in chunks:
        if chunk.words:
            for w in chunk.words:
                spk_idx = _find_best_speaker(w.start, w.end, turns)
                word_items.append(
                    (
                        spk_idx,
                        {
                            "word": w.word,
                            "start": round(float(w.start), 3),
                            "end": round(float(w.end), 3),
                            "probability": round(float(w.probability), 3),
                        },
                    )
                )
        else:
            spk_idx = _find_best_speaker(chunk.start, chunk.end, turns)
            word_items.append(
                (
                    spk_idx,
                    {
                        "word": f" {chunk.text}",
                        "start": round(float(chunk.start), 3),
                        "end": round(float(chunk.end), 3),
                        "probability": round(float(chunk.confidence), 3),
                    },
                )
            )

    return align_raw_word_dicts(word_items)


def align_raw_word_dicts(
    word_items: list[tuple[int, dict[str, Any]]],
    max_pause_sec: float = 1.8,
) -> list[AlignedSegment]:
    if not word_items:
        return []

    aligned: list[AlignedSegment] = []
    cur_spk = word_items[0][0]
    cur_words: list[dict[str, Any]] = [word_items[0][1]]

    def _flush() -> None:
        if not cur_words:
            return
        text = _join_word_tokens(cur_words)
        if not text:
            return
        start_s = float(cur_words[0]["start"])
        end_s = max(start_s + 0.05, float(cur_words[-1]["end"]))
        probs = [float(w.get("probability", 1.0)) for w in cur_words]
        aligned.append(
            AlignedSegment(
                speaker_index=cur_spk,
                start_sec=round(start_s, 3),
                end_sec=round(end_s, 3),
                text=text,
                confidence=round(sum(probs) / len(probs), 3),
                words=list(cur_words),
            )
        )

    for spk_idx, w in word_items[1:]:
        prev_end = float(cur_words[-1]["end"])
        gap = float(w["start"]) - prev_end
        if spk_idx == cur_spk and gap <= max_pause_sec:
            cur_words.append(w)
        else:
            _flush()
            cur_spk = spk_idx
            cur_words = [w]

    _flush()
    return aligned
