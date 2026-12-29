from __future__ import annotations

import json
import uuid
from typing import Any

from app.config import AUDIO_DIR, SPEAKER_PALETTE
from app.db import get_all_settings, get_db, utc_now_iso
from app.services.audio import convert_to_wav_16k
from app.services.insights import compute_session_insights
from app.services.rust_engine import run_rust_process, run_rust_rediarize
from app.services.tinyasr_models import (
    ensure_asr_model,
    get_core_path,
    is_core_file_cached,
    resolve_model_for_language,
)
from app.services.transcription import align_words_with_speakers, transcribe_with_openai_compatible


def _set_status(session_id: str, status: str, progress: int, message: str) -> None:
    with get_db() as conn:
        conn.execute(
            """
            UPDATE sessions
            SET status = ?, progress = ?, status_message = ?, updated_at = ?
            WHERE id = ?
            """,
            (status, int(progress), message, utc_now_iso(), session_id),
        )


def _load_voiceprints() -> list[dict[str, Any]]:
    with get_db() as conn:
        rows = conn.execute(
            "SELECT id, name, role, color, embedding_json FROM voiceprints"
        ).fetchall()
    out: list[dict[str, Any]] = []
    for row in rows:
        try:
            emb = json.loads(row["embedding_json"])
        except Exception:
            emb = []
        out.append(
            {
                "id": row["id"],
                "name": row["name"],
                "color": row["color"] or "",
                "embedding": emb,
            }
        )
    return out


def recompute_and_persist_insights(
    session_id: str,
    engine_meta: dict[str, Any] | None = None,
) -> None:
    with get_db() as conn:
        srow = conn.execute(
            "SELECT summary_json FROM sessions WHERE id = ?",
            (session_id,),
        ).fetchone()
        prev_summary: dict[str, Any] = {}
        if srow and srow["summary_json"]:
            try:
                prev_summary = json.loads(srow["summary_json"])
            except Exception:
                prev_summary = {}

        spk_rows = conn.execute(
            "SELECT id, display_name, color FROM session_speakers WHERE session_id = ? ORDER BY label ASC",
            (session_id,),
        ).fetchall()
        seg_rows = conn.execute(
            "SELECT id, speaker_id, start_sec, end_sec, text, is_bookmarked FROM segments WHERE session_id = ? ORDER BY start_sec ASC",
            (session_id,),
        ).fetchall()

        speakers = [dict(r) for r in spk_rows]
        segments = [dict(r) for r in seg_rows]
        insights, speaker_stats = compute_session_insights(speakers, segments)

        # Preserve Rust engine telemetry metadata
        if engine_meta:
            insights["engine"] = engine_meta.get("engine", "rust-tinyasr")
            insights["model_id"] = engine_meta.get("model_id")
            insights["timing_ms"] = engine_meta.get("timing_ms", {})
        else:
            insights["engine"] = prev_summary.get("engine", "rust-tinyasr")
            insights["model_id"] = prev_summary.get("model_id")
            insights["timing_ms"] = prev_summary.get("timing_ms", {})

        for st in speaker_stats:
            conn.execute(
                """
                UPDATE session_speakers
                SET talk_time_sec = ?, word_count = ?, segment_count = ?
                WHERE id = ?
                """,
                (st["talk_time_sec"], st["word_count"], st["segment_count"], st["id"]),
            )

        conn.execute(
            "UPDATE sessions SET summary_json = ?, updated_at = ? WHERE id = ?",
            (json.dumps(insights, ensure_ascii=False), utc_now_iso(), session_id),
        )


def _persist_rust_result(
    session_id: str,
    result: dict[str, Any],
    detected_language: str,
    segments: list[dict[str, Any]],
    model_id: str | None,
) -> None:
    duration = float(result.get("duration_sec", 0.0))
    waveform = result.get("waveform", [])
    speakers = result.get("speakers", [])

    with get_db() as conn:
        conn.execute("DELETE FROM segments WHERE session_id = ?", (session_id,))
        conn.execute("DELETE FROM session_speakers WHERE session_id = ?", (session_id,))

        spk_id_by_idx: dict[int, str] = {}
        for spk in speakers:
            spk_id = uuid.uuid4().hex[:12]
            spk_id_by_idx[int(spk["index"])] = spk_id
            conn.execute(
                """
                INSERT INTO session_speakers
                (id, session_id, label, display_name, color, voiceprint_id, embedding_json, talk_time_sec, word_count, segment_count)
                VALUES (?, ?, ?, ?, ?, ?, ?, 0, 0, 0)
                """,
                (
                    spk_id,
                    session_id,
                    spk["label"],
                    spk["display_name"],
                    spk["color"],
                    spk.get("voiceprint_id"),
                    json.dumps(spk.get("embedding", [])),
                ),
            )

        if not spk_id_by_idx:
            fallback_id = uuid.uuid4().hex[:12]
            spk_id_by_idx[0] = fallback_id
            conn.execute(
                """
                INSERT INTO session_speakers
                (id, session_id, label, display_name, color, voiceprint_id, embedding_json, talk_time_sec, word_count, segment_count)
                VALUES (?, ?, 'SPEAKER_01', 'گوینده ۱', ?, NULL, '[]', 0, 0, 0)
                """,
                (fallback_id, session_id, SPEAKER_PALETTE[0]),
            )

        for seg in segments:
            seg_id = uuid.uuid4().hex[:12]
            spk_id = spk_id_by_idx.get(int(seg["speaker_index"]), next(iter(spk_id_by_idx.values())))
            conn.execute(
                """
                INSERT INTO segments
                (id, session_id, speaker_id, start_sec, end_sec, text, confidence, is_bookmarked, note, words_json)
                VALUES (?, ?, ?, ?, ?, ?, ?, 0, '', ?)
                """,
                (
                    seg_id,
                    session_id,
                    spk_id,
                    float(seg["start_sec"]),
                    float(seg["end_sec"]),
                    str(seg["text"]),
                    float(seg.get("confidence", 0.96)),
                    json.dumps(seg.get("words", []), ensure_ascii=False),
                ),
            )

        conn.execute(
            """
            UPDATE sessions
            SET duration_sec = ?, waveform_json = ?, detected_language = ?, updated_at = ?
            WHERE id = ?
            """,
            (round(duration, 3), json.dumps(waveform), detected_language, utc_now_iso(), session_id),
        )

    recompute_and_persist_insights(
        session_id,
        engine_meta={
            "engine": result.get("engine", "rust-tinyasr"),
            "model_id": model_id,
            "timing_ms": result.get("timing_ms", {}),
        },
    )


def process_session_job(
    session_id: str,
    num_speakers: int | None = None,
    language: str | None = None,
    model_size: str | None = None,
    sensitivity: float | None = None,
) -> None:
    """Full end-to-end processing pipeline powered by native Rust + TelegramMessenger/TinyASR."""
    try:
        settings = get_all_settings()
        pref_model = model_size or settings.get("whisper_model", "en-fa")
        eff_sens = sensitivity if sensitivity is not None else float(settings.get("diarization_sensitivity", "0.5"))
        max_speakers = int(settings.get("max_speakers", "8"))
        provider = settings.get("transcription_provider", "local")
        ext_url = settings.get("external_api_url", "")
        ext_key = settings.get("external_api_key", "")
        ext_model = settings.get("external_api_model", "whisper-1")

        with get_db() as conn:
            row = conn.execute("SELECT * FROM sessions WHERE id = ?", (session_id,)).fetchone()
            if not row:
                return
            audio_filename = row["audio_filename"]
            wav_filename = row["wav_filename"]
            session_title = row["title"] or ""
            eff_language = language or row["language"] or settings.get("default_language", "auto")

        _set_status(session_id, "processing", 15, "در حال آماده‌سازی صدا با فرمت استاندارد...")

        if wav_filename and (AUDIO_DIR / wav_filename).exists():
            wav_path = AUDIO_DIR / wav_filename
        elif audio_filename and (AUDIO_DIR / audio_filename).exists():
            src_path = AUDIO_DIR / audio_filename
            wav_filename = f"{session_id}.wav"
            wav_path = AUDIO_DIR / wav_filename
            convert_to_wav_16k(src_path, wav_path)
            with get_db() as conn:
                conn.execute(
                    "UPDATE sessions SET wav_filename = ?, updated_at = ? WHERE id = ?",
                    (wav_filename, utc_now_iso(), session_id),
                )
        else:
            raise FileNotFoundError("Audio file for session not found.")

        voiceprints = _load_voiceprints()
        context_texts = [session_title] + [vp["name"] for vp in voiceprints[:12]]

        if provider == "openai_compatible" and ext_url.strip():
            _set_status(session_id, "processing", 40, "در حال تفکیک گویندگان با موتور راست...")
            vad_p = get_core_path("silero_vad.onnx") if is_core_file_cached("silero_vad.onnx") else None
            spk_p = get_core_path("speaker_embedding.onnx") if is_core_file_cached("speaker_embedding.onnx") else None
            rust_res = run_rust_process(
                wav_path=wav_path,
                vad_model_path=vad_p,
                speaker_model_path=spk_p,
                num_speakers=num_speakers,
                max_speakers=max_speakers,
                sensitivity=eff_sens,
                voiceprints=voiceprints,
                skip_asr=True,
            )
            _set_status(session_id, "processing", 75, "در حال تبدیل گفتار به متن از طریق سرویس ابری...")
            trans = transcribe_with_openai_compatible(
                wav_path=wav_path,
                api_url=ext_url.strip(),
                api_key=ext_key.strip(),
                model_name=ext_model.strip() or "whisper-1",
                language=eff_language,
            )
            # Re-align external API words with Rust diarized turns
            from app.services.diarization import DiarizedTurn

            turns = [
                DiarizedTurn(
                    speaker_index=int(t["speaker_index"]),
                    start_sec=float(t["start_sec"]),
                    end_sec=float(t["end_sec"]),
                )
                for t in rust_res.get("turns", [])
            ]
            aligned = align_words_with_speakers(trans.chunks, turns)
            segments_dicts = [
                {
                    "speaker_index": seg.speaker_index,
                    "start_sec": seg.start_sec,
                    "end_sec": seg.end_sec,
                    "text": seg.text,
                    "confidence": seg.confidence,
                    "words": seg.words,
                }
                for seg in aligned
            ]
            rust_res["engine"] = "rust-cloud"
            _persist_rust_result(session_id, rust_res, trans.language, segments_dicts, ext_model)
        else:
            target_model_id = resolve_model_for_language(pref_model, eff_language)
            _set_status(session_id, "processing", 32, f"در حال آماده‌سازی مدل TinyASR ({target_model_id})...")
            asr_path, core_paths = ensure_asr_model(target_model_id)

            _set_status(session_id, "processing", 62, "در حال تفکیک گویندگان و تبدیل گفتار به متن با موتور راست...")
            spk_p = get_core_path("speaker_embedding.onnx") if is_core_file_cached("speaker_embedding.onnx") else None
            rust_res = run_rust_process(
                wav_path=wav_path,
                asr_model_path=asr_path,
                vad_model_path=core_paths.get("silero_vad.onnx"),
                lid_model_path=core_paths.get("tinylid.bin"),
                para_model_path=core_paths.get("tinypar.tpar"),
                speaker_model_path=spk_p,
                language=eff_language,
                beam=4,
                num_speakers=num_speakers,
                max_speakers=max_speakers,
                sensitivity=eff_sens,
                voiceprints=voiceprints,
                context_texts=context_texts,
                skip_asr=False,
            )

            _set_status(session_id, "processing", 92, "در حال تحلیل جلسه و استخراج نکات کلیدی...")
            _persist_rust_result(
                session_id=session_id,
                result=rust_res,
                detected_language=rust_res.get("language", eff_language),
                segments=rust_res.get("segments", []),
                model_id=target_model_id,
            )

        _set_status(session_id, "completed", 100, "پردازش با موتور راست و TinyASR با موفقیت تکمیل شد.")
    except Exception as exc:
        _set_status(session_id, "failed", 0, f"خطا در پردازش: {exc}")


def rediarize_session_job(
    session_id: str,
    num_speakers: int | None = None,
    sensitivity: float = 0.5,
) -> None:
    """Re-run diarization only in Rust and re-align existing words without re-running ASR."""
    try:
        settings = get_all_settings()
        max_speakers = int(settings.get("max_speakers", "8"))

        with get_db() as conn:
            row = conn.execute("SELECT wav_filename, detected_language FROM sessions WHERE id = ?", (session_id,)).fetchone()
            if not row or not row["wav_filename"]:
                raise FileNotFoundError("Processed WAV audio not found.")
            wav_path = AUDIO_DIR / row["wav_filename"]
            if not wav_path.exists():
                raise FileNotFoundError("WAV file missing on disk.")
            detected_lang = row["detected_language"] or "auto"

            seg_rows = conn.execute(
                "SELECT start_sec, end_sec, text, confidence, words_json FROM segments WHERE session_id = ? ORDER BY start_sec ASC",
                (session_id,),
            ).fetchall()

        _set_status(session_id, "processing", 45, "در حال تفکیک مجدد گویندگان با موتور راست...")
        voiceprints = _load_voiceprints()

        raw_words: list[dict[str, Any]] = []
        for srow in seg_rows:
            try:
                words = json.loads(srow["words_json"] or "[]")
            except Exception:
                words = []
            if not words:
                words = [
                    {
                        "word": srow["text"],
                        "start": float(srow["start_sec"]),
                        "end": float(srow["end_sec"]),
                        "join": False,
                        "probability": float(srow["confidence"] or 0.96),
                    }
                ]
            for w in words:
                raw_words.append(
                    {
                        "word": str(w.get("word", "")),
                        "start": float(w.get("start", srow["start_sec"])),
                        "end": float(w.get("end", srow["end_sec"])),
                        "join": bool(w.get("join", False)),
                        "probability": float(w.get("probability", 0.96)),
                    }
                )

        vad_p = get_core_path("silero_vad.onnx") if is_core_file_cached("silero_vad.onnx") else None
        spk_p = get_core_path("speaker_embedding.onnx") if is_core_file_cached("speaker_embedding.onnx") else None
        rust_res = run_rust_rediarize(
            wav_path=wav_path,
            vad_model_path=vad_p,
            speaker_model_path=spk_p,
            num_speakers=num_speakers,
            max_speakers=max_speakers,
            sensitivity=sensitivity,
            voiceprints=voiceprints,
            words=raw_words,
        )

        _persist_rust_result(
            session_id=session_id,
            result=rust_res,
            detected_language=detected_lang,
            segments=rust_res.get("segments", []),
            model_id=settings.get("whisper_model", "en-fa"),
        )
        _set_status(session_id, "completed", 100, "تفکیک مجدد با موفقیت انجام شد.")
    except Exception as exc:
        _set_status(session_id, "failed", 0, f"خطا در تفکیک مجدد: {exc}")
