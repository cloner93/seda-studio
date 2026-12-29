from __future__ import annotations

import json
import tempfile
import uuid
from pathlib import Path

import numpy as np
from fastapi import APIRouter, File, Form, HTTPException, UploadFile

from app.config import SPEAKER_PALETTE
from app.db import get_db, utc_now_iso
from app.models import (
    SessionDetailOut,
    SpeakerEnrollRequest,
    SpeakerMergeRequest,
    SpeakerUpdateRequest,
    VoiceprintOut,
    VoiceprintUpdateRequest,
)
from app.routers.sessions import _load_session_detail
from app.services.audio import convert_to_wav_16k
from app.services.pipeline import recompute_and_persist_insights
from app.services.rust_engine import run_rust_voiceprint
from app.services.tinyasr_models import get_core_path, is_core_file_cached

router = APIRouter(tags=["speakers"])


@router.patch("/api/sessions/{session_id}/speakers/{speaker_id}", response_model=SessionDetailOut)
def update_speaker(
    session_id: str,
    speaker_id: str,
    payload: SpeakerUpdateRequest,
) -> SessionDetailOut:
    with get_db() as conn:
        row = conn.execute(
            "SELECT id FROM session_speakers WHERE id = ? AND session_id = ?",
            (speaker_id, session_id),
        ).fetchone()
        if not row:
            raise HTTPException(status_code=404, detail="Speaker not found")
        if payload.display_name is not None and payload.display_name.strip():
            conn.execute(
                "UPDATE session_speakers SET display_name = ? WHERE id = ?",
                (payload.display_name.strip(), speaker_id),
            )
        if payload.color is not None and payload.color.strip():
            conn.execute(
                "UPDATE session_speakers SET color = ? WHERE id = ?",
                (payload.color.strip(), speaker_id),
            )
    recompute_and_persist_insights(session_id)
    return _load_session_detail(session_id)


@router.post("/api/sessions/{session_id}/speakers/merge", response_model=SessionDetailOut)
def merge_speakers(
    session_id: str,
    payload: SpeakerMergeRequest,
) -> SessionDetailOut:
    if payload.source_speaker_id == payload.target_speaker_id:
        raise HTTPException(status_code=400, detail="Source and target speaker must differ.")

    with get_db() as conn:
        src = conn.execute(
            "SELECT * FROM session_speakers WHERE id = ? AND session_id = ?",
            (payload.source_speaker_id, session_id),
        ).fetchone()
        tgt = conn.execute(
            "SELECT * FROM session_speakers WHERE id = ? AND session_id = ?",
            (payload.target_speaker_id, session_id),
        ).fetchone()
        if not src or not tgt:
            raise HTTPException(status_code=404, detail="Speaker not found")

        conn.execute(
            "UPDATE segments SET speaker_id = ? WHERE session_id = ? AND speaker_id = ?",
            (payload.target_speaker_id, session_id, payload.source_speaker_id),
        )

        # Blend embeddings weighted by segment counts
        try:
            e_src = np.array(json.loads(src["embedding_json"] or "[]"), dtype=np.float64)
            e_tgt = np.array(json.loads(tgt["embedding_json"] or "[]"), dtype=np.float64)
            if e_src.size > 0 and e_src.shape == e_tgt.shape:
                w_src = max(1, int(src["segment_count"] or 1))
                w_tgt = max(1, int(tgt["segment_count"] or 1))
                merged = (e_src * w_src + e_tgt * w_tgt) / float(w_src + w_tgt)
                norm = float(np.linalg.norm(merged))
                if norm > 1e-8:
                    merged = merged / norm
                conn.execute(
                    "UPDATE session_speakers SET embedding_json = ? WHERE id = ?",
                    (json.dumps(merged.tolist()), payload.target_speaker_id),
                )
        except Exception:
            pass

        conn.execute("DELETE FROM session_speakers WHERE id = ?", (payload.source_speaker_id,))

    recompute_and_persist_insights(session_id)
    return _load_session_detail(session_id)


@router.post("/api/sessions/{session_id}/speakers/{speaker_id}/enroll", response_model=VoiceprintOut)
def enroll_speaker_from_session(
    session_id: str,
    speaker_id: str,
    payload: SpeakerEnrollRequest,
) -> VoiceprintOut:
    with get_db() as conn:
        spk = conn.execute(
            "SELECT * FROM session_speakers WHERE id = ? AND session_id = ?",
            (speaker_id, session_id),
        ).fetchone()
        if not spk:
            raise HTTPException(status_code=404, detail="Speaker not found")
        emb_raw = json.loads(spk["embedding_json"] or "[]")
        if not emb_raw:
            raise HTTPException(status_code=400, detail="Speaker has no acoustic embedding to enroll.")

        vp_id = uuid.uuid4().hex[:12]
        color = payload.color or spk["color"] or SPEAKER_PALETTE[0]
        now = utc_now_iso()
        conn.execute(
            """
            INSERT INTO voiceprints (id, name, role, color, embedding_json, sample_count, created_at)
            VALUES (?, ?, ?, ?, ?, 1, ?)
            """,
            (vp_id, payload.name.strip(), payload.role.strip(), color, json.dumps(emb_raw), now),
        )
        conn.execute(
            "UPDATE session_speakers SET voiceprint_id = ?, display_name = ?, color = ? WHERE id = ?",
            (vp_id, payload.name.strip(), color, speaker_id),
        )

    recompute_and_persist_insights(session_id)
    return VoiceprintOut(
        id=vp_id,
        name=payload.name.strip(),
        role=payload.role.strip(),
        color=color,
        sample_count=1,
        created_at=now,
    )


@router.get("/api/voiceprints", response_model=list[VoiceprintOut])
def list_voiceprints() -> list[VoiceprintOut]:
    with get_db() as conn:
        rows = conn.execute(
            "SELECT id, name, role, color, sample_count, created_at FROM voiceprints ORDER BY created_at DESC"
        ).fetchall()
    return [VoiceprintOut(**dict(r)) for r in rows]


@router.post("/api/voiceprints/enroll-audio", response_model=VoiceprintOut)
async def enroll_voiceprint_from_audio(
    file: UploadFile = File(...),
    name: str = Form(...),
    role: str = Form(default=""),
    color: str = Form(default=""),
) -> VoiceprintOut:
    cleaned_name = name.strip()
    if not cleaned_name:
        raise HTTPException(status_code=400, detail="Name is required.")

    raw_bytes = await file.read()
    if not raw_bytes:
        raise HTTPException(status_code=400, detail="Audio file is empty.")

    ext = Path(file.filename or "sample.webm").suffix.lower() or ".webm"
    with tempfile.TemporaryDirectory() as tmp:
        src = Path(tmp) / f"sample{ext}"
        wav = Path(tmp) / "sample.wav"
        src.write_bytes(raw_bytes)
        convert_to_wav_16k(src, wav)
        vad_p = get_core_path("silero_vad.onnx") if is_core_file_cached("silero_vad.onnx") else None
        spk_p = get_core_path("speaker_embedding.onnx") if is_core_file_cached("speaker_embedding.onnx") else None
        embedding = run_rust_voiceprint(wav, vad_model_path=vad_p, speaker_model_path=spk_p)

    vp_id = uuid.uuid4().hex[:12]
    now = utc_now_iso()
    with get_db() as conn:
        count = conn.execute("SELECT COUNT(*) FROM voiceprints").fetchone()[0]
        eff_color = color.strip() or SPEAKER_PALETTE[count % len(SPEAKER_PALETTE)]
        conn.execute(
            """
            INSERT INTO voiceprints (id, name, role, color, embedding_json, sample_count, created_at)
            VALUES (?, ?, ?, ?, ?, 1, ?)
            """,
            (vp_id, cleaned_name, role.strip(), eff_color, json.dumps(embedding), now),
        )

    return VoiceprintOut(
        id=vp_id,
        name=cleaned_name,
        role=role.strip(),
        color=eff_color,
        sample_count=1,
        created_at=now,
    )


@router.patch("/api/voiceprints/{voiceprint_id}", response_model=VoiceprintOut)
def update_voiceprint(voiceprint_id: str, payload: VoiceprintUpdateRequest) -> VoiceprintOut:
    with get_db() as conn:
        row = conn.execute("SELECT * FROM voiceprints WHERE id = ?", (voiceprint_id,)).fetchone()
        if not row:
            raise HTTPException(status_code=404, detail="Voiceprint not found")
        new_name = payload.name.strip() if payload.name and payload.name.strip() else row["name"]
        new_role = payload.role.strip() if payload.role is not None else row["role"]
        new_color = payload.color.strip() if payload.color and payload.color.strip() else row["color"]
        conn.execute(
            "UPDATE voiceprints SET name = ?, role = ?, color = ? WHERE id = ?",
            (new_name, new_role, new_color, voiceprint_id),
        )
    return VoiceprintOut(
        id=voiceprint_id,
        name=new_name,
        role=new_role,
        color=new_color,
        sample_count=int(row["sample_count"]),
        created_at=row["created_at"],
    )


@router.delete("/api/voiceprints/{voiceprint_id}")
def delete_voiceprint(voiceprint_id: str) -> dict[str, str | bool]:
    with get_db() as conn:
        row = conn.execute("SELECT id FROM voiceprints WHERE id = ?", (voiceprint_id,)).fetchone()
        if not row:
            raise HTTPException(status_code=404, detail="Voiceprint not found")
        conn.execute("DELETE FROM voiceprints WHERE id = ?", (voiceprint_id,))
    return {"deleted": True, "id": voiceprint_id}
