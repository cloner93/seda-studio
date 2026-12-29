from __future__ import annotations

import json
import re
import uuid
from pathlib import Path
from typing import Any

from fastapi import APIRouter, BackgroundTasks, File, Form, HTTPException, Query, UploadFile
from fastapi.responses import FileResponse, PlainTextResponse

from app.config import AUDIO_DIR
from app.db import get_db, utc_now_iso
from app.models import (
    BookmarkItem,
    DemoSessionRequest,
    RediarizeRequest,
    SegmentOut,
    SegmentUpdateRequest,
    SessionCreateRequest,
    SessionDetailOut,
    SessionInsights,
    SessionSummaryOut,
    SessionUpdateRequest,
    SpeakerOut,
)
from app.services.demo_audio import generate_demo_meeting_wav
from app.services.exporter import export_session
from app.services.pipeline import (
    process_session_job,
    recompute_and_persist_insights,
    rediarize_session_job,
)

router = APIRouter(prefix="/api/sessions", tags=["sessions"])


def _safe_filename(name: str) -> str:
    cleaned = re.sub(r"[^a-zA-Z0-9._\-\u0600-\u06FF ]+", "_", name).strip()
    return cleaned[:80] or "session"


def _load_session_detail(session_id: str) -> SessionDetailOut:
    with get_db() as conn:
        srow = conn.execute("SELECT * FROM sessions WHERE id = ?", (session_id,)).fetchone()
        if not srow:
            raise HTTPException(status_code=404, detail="Session not found")

        spk_rows = conn.execute(
            "SELECT * FROM session_speakers WHERE session_id = ? ORDER BY label ASC",
            (session_id,),
        ).fetchall()
        seg_rows = conn.execute(
            "SELECT * FROM segments WHERE session_id = ? ORDER BY start_sec ASC",
            (session_id,),
        ).fetchall()

    try:
        waveform = json.loads(srow["waveform_json"] or "[]")
    except Exception:
        waveform = []
    try:
        bookmarks_raw = json.loads(srow["bookmarks_json"] or "[]")
        bookmarks = [BookmarkItem(**b) for b in bookmarks_raw]
    except Exception:
        bookmarks = []
    try:
        insights_raw = json.loads(srow["summary_json"] or "{}")
    except Exception:
        insights_raw = {}

    total_talk = sum(float(r["talk_time_sec"] or 0.0) for r in spk_rows)
    spk_map: dict[str, dict[str, Any]] = {}
    speakers: list[SpeakerOut] = []
    for r in spk_rows:
        tt = float(r["talk_time_sec"] or 0.0)
        wc = int(r["word_count"] or 0)
        ratio = round(tt / total_talk, 4) if total_talk > 0 else 0.0
        wpm = round(wc / (tt / 60.0), 1) if tt > 2.0 else 0.0
        spk = SpeakerOut(
            id=r["id"],
            session_id=r["session_id"],
            label=r["label"],
            display_name=r["display_name"],
            color=r["color"],
            voiceprint_id=r["voiceprint_id"],
            talk_time_sec=round(tt, 2),
            talk_ratio=ratio,
            word_count=wc,
            wpm=wpm,
            segment_count=int(r["segment_count"] or 0),
        )
        speakers.append(spk)
        spk_map[spk.id] = {"name": spk.display_name, "color": spk.color}

    segments: list[SegmentOut] = []
    for r in seg_rows:
        try:
            words = json.loads(r["words_json"] or "[]")
        except Exception:
            words = []
        meta = spk_map.get(r["speaker_id"], {"name": "Speaker", "color": "#06B6D4"})
        segments.append(
            SegmentOut(
                id=r["id"],
                session_id=r["session_id"],
                speaker_id=r["speaker_id"],
                speaker_name=meta["name"],
                speaker_color=meta["color"],
                start_sec=float(r["start_sec"]),
                end_sec=float(r["end_sec"]),
                text=r["text"],
                confidence=float(r["confidence"] or 1.0),
                is_bookmarked=bool(r["is_bookmarked"]),
                note=r["note"] or "",
                words=words,
            )
        )

    audio_url = None
    if srow["wav_filename"] or srow["audio_filename"]:
        audio_url = f"/api/sessions/{session_id}/audio"

    return SessionDetailOut(
        id=srow["id"],
        title=srow["title"],
        category=srow["category"],
        language=srow["language"],
        detected_language=srow["detected_language"],
        status=srow["status"],
        progress=int(srow["progress"]),
        status_message=srow["status_message"] or "",
        duration_sec=float(srow["duration_sec"] or 0.0),
        audio_url=audio_url,
        waveform=waveform,
        bookmarks=bookmarks,
        speakers=speakers,
        segments=segments,
        insights=SessionInsights(**insights_raw) if insights_raw else SessionInsights(),
        created_at=srow["created_at"],
        updated_at=srow["updated_at"],
    )


@router.get("", response_model=list[SessionSummaryOut])
def list_sessions(
    q: str = Query(default="", description="Search in titles and spoken transcript text"),
    category: str = Query(default="all", description="Filter by category"),
) -> list[SessionSummaryOut]:
    query_text = q.strip().lower()
    cat_filter = category.strip().lower()

    with get_db() as conn:
        if cat_filter and cat_filter != "all":
            rows = conn.execute(
                "SELECT * FROM sessions WHERE category = ? ORDER BY created_at DESC",
                (cat_filter,),
            ).fetchall()
        else:
            rows = conn.execute("SELECT * FROM sessions ORDER BY created_at DESC").fetchall()

        results: list[SessionSummaryOut] = []
        for row in rows:
            sid = row["id"]
            spk_rows = conn.execute(
                "SELECT color FROM session_speakers WHERE session_id = ? ORDER BY label ASC",
                (sid,),
            ).fetchall()
            seg_rows = conn.execute(
                "SELECT text FROM segments WHERE session_id = ? ORDER BY start_sec ASC",
                (sid,),
            ).fetchall()

            joined_text = " ".join(r["text"] for r in seg_rows)
            if query_text:
                title_hit = query_text in row["title"].lower()
                text_hit = query_text in joined_text.lower()
                if not title_hit and not text_hit:
                    continue

            snippet = ""
            if seg_rows:
                if query_text and query_text in joined_text.lower():
                    idx = joined_text.lower().find(query_text)
                    start = max(0, idx - 35)
                    end = min(len(joined_text), idx + len(query_text) + 75)
                    snippet = joined_text[start:end].strip()
                else:
                    snippet = joined_text[:115].strip()
                if len(joined_text) > 115 and not snippet.endswith("..."):
                    snippet = f"{snippet}..."

            results.append(
                SessionSummaryOut(
                    id=sid,
                    title=row["title"],
                    category=row["category"],
                    language=row["language"],
                    detected_language=row["detected_language"],
                    status=row["status"],
                    progress=int(row["progress"]),
                    status_message=row["status_message"] or "",
                    duration_sec=float(row["duration_sec"] or 0.0),
                    speaker_count=len(spk_rows),
                    speaker_colors=[r["color"] for r in spk_rows[:6]],
                    segment_count=len(seg_rows),
                    snippet=snippet,
                    created_at=row["created_at"],
                    updated_at=row["updated_at"],
                )
            )
    return results


@router.post("", response_model=SessionSummaryOut)
def create_session(payload: SessionCreateRequest) -> SessionSummaryOut:
    session_id = uuid.uuid4().hex[:12]
    now = utc_now_iso()
    with get_db() as conn:
        conn.execute(
            """
            INSERT INTO sessions
            (id, title, category, language, status, progress, status_message, created_at, updated_at)
            VALUES (?, ?, ?, ?, 'queued', 0, 'آماده برای دریافت فایل صوتی', ?, ?)
            """,
            (session_id, payload.title.strip() or "جلسه جدید", payload.category, payload.language, now, now),
        )
    return SessionSummaryOut(
        id=session_id,
        title=payload.title.strip() or "جلسه جدید",
        category=payload.category,
        language=payload.language,
        status="queued",
        progress=0,
        status_message="آماده برای دریافت فایل صوتی",
        duration_sec=0.0,
        created_at=now,
        updated_at=now,
    )


@router.post("/upload", response_model=SessionSummaryOut)
async def upload_session_audio(
    background_tasks: BackgroundTasks,
    file: UploadFile = File(...),
    title: str = Form(default=""),
    category: str = Form(default="meeting"),
    language: str = Form(default="auto"),
    num_speakers: str = Form(default=""),
    sensitivity: str = Form(default=""),
    bookmarks_json: str = Form(default="[]"),
) -> SessionSummaryOut:
    session_id = uuid.uuid4().hex[:12]
    orig_name = file.filename or "recording.webm"
    ext = Path(orig_name).suffix.lower() or ".webm"
    if ext not in (".wav", ".mp3", ".m4a", ".webm", ".ogg", ".flac", ".aac", ".mp4", ".mkv", ".mov", ".opus"):
        ext = ".webm"

    audio_filename = f"{session_id}_src{ext}"
    dest_path = AUDIO_DIR / audio_filename

    content = await file.read()
    if not content:
        raise HTTPException(status_code=400, detail="Uploaded audio file is empty.")
    dest_path.write_bytes(content)

    eff_title = title.strip() or Path(orig_name).stem or "جلسه جدید"
    if category not in ("class", "meeting", "interview", "note"):
        category = "meeting"

    try:
        parsed_bm = json.loads(bookmarks_json or "[]")
        if not isinstance(parsed_bm, list):
            parsed_bm = []
    except Exception:
        parsed_bm = []

    parsed_num_speakers: int | None = None
    if num_speakers.strip().isdigit():
        val = int(num_speakers.strip())
        if 1 <= val <= 12:
            parsed_num_speakers = val

    parsed_sens: float | None = None
    if sensitivity.strip():
        try:
            s_val = float(sensitivity.strip())
            if 0.1 <= s_val <= 0.9:
                parsed_sens = s_val
        except ValueError:
            pass

    now = utc_now_iso()
    with get_db() as conn:
        conn.execute(
            """
            INSERT INTO sessions
            (id, title, category, language, status, progress, status_message, audio_filename, bookmarks_json, created_at, updated_at)
            VALUES (?, ?, ?, ?, 'queued', 5, 'در صف پردازش هوش مصنوعی...', ?, ?, ?, ?)
            """,
            (
                session_id,
                eff_title,
                category,
                language or "auto",
                audio_filename,
                json.dumps(parsed_bm, ensure_ascii=False),
                now,
                now,
            ),
        )

    background_tasks.add_task(
        process_session_job,
        session_id=session_id,
        num_speakers=parsed_num_speakers,
        language=language or "auto",
        sensitivity=parsed_sens,
    )

    return SessionSummaryOut(
        id=session_id,
        title=eff_title,
        category=category,
        language=language or "auto",
        status="queued",
        progress=5,
        status_message="در صف پردازش هوش مصنوعی...",
        duration_sec=0.0,
        created_at=now,
        updated_at=now,
    )


@router.post("/demo", response_model=SessionSummaryOut)
def create_demo_session(
    background_tasks: BackgroundTasks,
    payload: DemoSessionRequest | None = None,
) -> SessionSummaryOut:
    req = payload or DemoSessionRequest()
    session_id = uuid.uuid4().hex[:12]
    wav_filename = f"{session_id}.wav"
    wav_path = AUDIO_DIR / wav_filename
    generate_demo_meeting_wav(wav_path)

    title = req.title or "جلسه نمونه تیم محصول (چندنفره)"
    now = utc_now_iso()
    with get_db() as conn:
        conn.execute(
            """
            INSERT INTO sessions
            (id, title, category, language, status, progress, status_message, audio_filename, wav_filename, created_at, updated_at)
            VALUES (?, ?, ?, ?, 'queued', 8, 'در حال آماده‌سازی جلسه نمونه...', ?, ?, ?, ?)
            """,
            (session_id, title, req.category, "en", wav_filename, wav_filename, now, now),
        )

    background_tasks.add_task(
        process_session_job,
        session_id=session_id,
        num_speakers=None,
        language="en",
    )

    return SessionSummaryOut(
        id=session_id,
        title=title,
        category=req.category,
        language="en",
        status="queued",
        progress=8,
        status_message="در حال آماده‌سازی جلسه نمونه...",
        duration_sec=0.0,
        created_at=now,
        updated_at=now,
    )


@router.get("/{session_id}", response_model=SessionDetailOut)
def get_session(session_id: str) -> SessionDetailOut:
    return _load_session_detail(session_id)


@router.patch("/{session_id}", response_model=SessionDetailOut)
def update_session(session_id: str, payload: SessionUpdateRequest) -> SessionDetailOut:
    with get_db() as conn:
        row = conn.execute("SELECT id FROM sessions WHERE id = ?", (session_id,)).fetchone()
        if not row:
            raise HTTPException(status_code=404, detail="Session not found")
        if payload.title is not None:
            conn.execute(
                "UPDATE sessions SET title = ?, updated_at = ? WHERE id = ?",
                (payload.title.strip() or "جلسه بدون عنوان", utc_now_iso(), session_id),
            )
        if payload.category is not None:
            conn.execute(
                "UPDATE sessions SET category = ?, updated_at = ? WHERE id = ?",
                (payload.category, utc_now_iso(), session_id),
            )
    return _load_session_detail(session_id)


@router.delete("/{session_id}")
def delete_session(session_id: str) -> dict[str, Any]:
    with get_db() as conn:
        row = conn.execute(
            "SELECT audio_filename, wav_filename FROM sessions WHERE id = ?",
            (session_id,),
        ).fetchone()
        if not row:
            raise HTTPException(status_code=404, detail="Session not found")
        audio_f = row["audio_filename"]
        wav_f = row["wav_filename"]
        conn.execute("DELETE FROM sessions WHERE id = ?", (session_id,))

    for fname in (audio_f, wav_f):
        if fname:
            p = AUDIO_DIR / fname
            if p.exists():
                try:
                    p.unlink()
                except OSError:
                    pass
    return {"deleted": True, "id": session_id}


@router.get("/{session_id}/audio")
def stream_session_audio(session_id: str) -> FileResponse:
    with get_db() as conn:
        row = conn.execute(
            "SELECT wav_filename, audio_filename FROM sessions WHERE id = ?",
            (session_id,),
        ).fetchone()
        if not row:
            raise HTTPException(status_code=404, detail="Session not found")

    if row["wav_filename"] and (AUDIO_DIR / row["wav_filename"]).exists():
        return FileResponse(AUDIO_DIR / row["wav_filename"], media_type="audio/wav")
    if row["audio_filename"] and (AUDIO_DIR / row["audio_filename"]).exists():
        return FileResponse(AUDIO_DIR / row["audio_filename"])
    raise HTTPException(status_code=404, detail="Audio file not found")


@router.post("/{session_id}/rediarize", response_model=SessionDetailOut)
def rediarize_session(
    session_id: str,
    payload: RediarizeRequest,
    background_tasks: BackgroundTasks,
) -> SessionDetailOut:
    detail = _load_session_detail(session_id)
    with get_db() as conn:
        conn.execute(
            "UPDATE sessions SET status = 'processing', progress = 30, status_message = 'در حال آغاز تفکیک مجدد...', updated_at = ? WHERE id = ?",
            (utc_now_iso(), session_id),
        )
    background_tasks.add_task(
        rediarize_session_job,
        session_id=session_id,
        num_speakers=payload.num_speakers,
        sensitivity=payload.sensitivity,
    )
    detail.status = "processing"
    detail.progress = 30
    detail.status_message = "در حال آغاز تفکیک مجدد..."
    return detail


@router.patch("/{session_id}/segments/{segment_id}", response_model=SessionDetailOut)
def update_segment(
    session_id: str,
    segment_id: str,
    payload: SegmentUpdateRequest,
) -> SessionDetailOut:
    with get_db() as conn:
        row = conn.execute(
            "SELECT id FROM segments WHERE id = ? AND session_id = ?",
            (segment_id, session_id),
        ).fetchone()
        if not row:
            raise HTTPException(status_code=404, detail="Segment not found")

        if payload.speaker_id is not None:
            spk = conn.execute(
                "SELECT id FROM session_speakers WHERE id = ? AND session_id = ?",
                (payload.speaker_id, session_id),
            ).fetchone()
            if not spk:
                raise HTTPException(status_code=404, detail="Target speaker not found in session")
            conn.execute(
                "UPDATE segments SET speaker_id = ? WHERE id = ?",
                (payload.speaker_id, segment_id),
            )
        if payload.text is not None:
            conn.execute(
                "UPDATE segments SET text = ? WHERE id = ?",
                (payload.text.strip(), segment_id),
            )
        if payload.is_bookmarked is not None:
            conn.execute(
                "UPDATE segments SET is_bookmarked = ? WHERE id = ?",
                (1 if payload.is_bookmarked else 0, segment_id),
            )
        if payload.note is not None:
            conn.execute(
                "UPDATE segments SET note = ? WHERE id = ?",
                (payload.note.strip(), segment_id),
            )

    recompute_and_persist_insights(session_id)
    return _load_session_detail(session_id)


@router.get("/{session_id}/export")
def export_session_endpoint(
    session_id: str,
    format: str = Query(default="md", alias="format"),
    download: bool = Query(default=False),
) -> PlainTextResponse:
    detail = _load_session_detail(session_id)
    content, media_type, ext = export_session(detail.model_dump(), format)
    headers = {}
    if download:
        fname = f"{_safe_filename(detail.title)}.{ext}"
        headers["Content-Disposition"] = f'attachment; filename="seda-session.{ext}"'
        headers["X-Suggested-Filename"] = fname.encode("ascii", "ignore").decode("ascii") or f"seda-session.{ext}"
    return PlainTextResponse(content=content, media_type=media_type, headers=headers)
