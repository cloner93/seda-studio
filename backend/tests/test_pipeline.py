from __future__ import annotations

from fastapi.testclient import TestClient

from app.db import init_db
from app.main import app


def test_end_to_end_demo_session_pipeline() -> None:
    init_db()
    with TestClient(app) as client:
        # Health check confirms native Rust + TinyASR engine
        health = client.get("/api/health")
        assert health.status_code == 200
        h = health.json()
        assert h["status"] == "ok"
        assert h["engine"] == "rust-tinyasr"
        assert h["rust_binary"] is True
        assert h["active_model"] == "en-fa"
        assert h["active_model_cached"] is True

        # Create & process multi-speaker demo meeting via Rust + TinyASR (en-fa)
        resp = client.post("/api/sessions/demo", json={"title": "Demo Product Sync", "category": "meeting"})
        assert resp.status_code == 200
        session_id = resp.json()["id"]

        detail_resp = client.get(f"/api/sessions/{session_id}")
        assert detail_resp.status_code == 200
        detail = detail_resp.json()
        assert detail["status"] == "completed", detail["status_message"]
        assert detail["duration_sec"] > 5.0
        assert len(detail["waveform"]) == 220
        assert len(detail["speakers"]) >= 2, f"Expected >=2 speakers, got {detail['speakers']}"
        assert len(detail["segments"]) >= 2, f"Expected >=2 segments, got {detail['segments']}"

        # Verify real TinyASR transcription accuracy & Rust telemetry
        full_text = " ".join(seg["text"] for seg in detail["segments"]).lower()
        assert "welcome" in full_text or "meeting" in full_text, f"Unexpected transcript: {full_text}"
        assert detail["insights"]["engine"] == "rust-tinyasr"
        assert detail["insights"]["timing_ms"].get("total_ms", 0) > 0

        # Verify audio streaming works
        audio_resp = client.get(f"/api/sessions/{session_id}/audio")
        assert audio_resp.status_code == 200
        assert len(audio_resp.content) > 10000

        # Rename first speaker
        spk0_id = detail["speakers"][0]["id"]
        spk1_id = detail["speakers"][1]["id"]
        upd = client.patch(
            f"/api/sessions/{session_id}/speakers/{spk0_id}",
            json={"display_name": "دکتر احمدی", "color": "#F59E0B"},
        )
        assert upd.status_code == 200
        assert any(s["display_name"] == "دکتر احمدی" for s in upd.json()["speakers"])

        # Bookmark & note first segment
        seg0_id = detail["segments"][0]["id"]
        seg_upd = client.patch(
            f"/api/sessions/{session_id}/segments/{seg0_id}",
            json={"is_bookmarked": True, "note": "تصمیم کلیدی"},
        )
        assert seg_upd.status_code == 200
        assert seg_upd.json()["segments"][0]["is_bookmarked"] is True

        # Search transcript text across sessions
        sample_word = detail["segments"][0]["text"].split()[0].strip(".,!?")
        search_resp = client.get("/api/sessions", params={"q": sample_word})
        assert search_resp.status_code == 200
        assert any(s["id"] == session_id for s in search_resp.json())

        # Re-diarize via Rust without re-running ASR
        re_resp = client.post(
            f"/api/sessions/{session_id}/rediarize",
            json={"num_speakers": 2, "sensitivity": 0.55},
        )
        assert re_resp.status_code == 200
        after_re = client.get(f"/api/sessions/{session_id}").json()
        assert after_re["status"] == "completed", after_re["status_message"]
        assert len(after_re["speakers"]) == 2

        # Enroll voiceprint from session speaker
        new_spk0 = after_re["speakers"][0]["id"]
        new_spk1 = after_re["speakers"][1]["id"]
        vp_resp = client.post(
            f"/api/sessions/{session_id}/speakers/{new_spk0}/enroll",
            json={"name": "دکتر احمدی", "role": "مدیر محصول"},
        )
        assert vp_resp.status_code == 200
        vp_id = vp_resp.json()["id"]

        # Merge speakers
        merge_resp = client.post(
            f"/api/sessions/{session_id}/speakers/merge",
            json={"source_speaker_id": new_spk1, "target_speaker_id": new_spk0},
        )
        assert merge_resp.status_code == 200
        assert len(merge_resp.json()["speakers"]) == 1

        # Export Markdown & SRT
        md_resp = client.get(f"/api/sessions/{session_id}/export", params={"format": "md"})
        assert md_resp.status_code == 200
        assert "دکتر احمدی" in md_resp.text

        srt_resp = client.get(f"/api/sessions/{session_id}/export", params={"format": "srt"})
        assert srt_resp.status_code == 200
        assert "-->" in srt_resp.text

        # Cleanup
        assert client.delete(f"/api/voiceprints/{vp_id}").status_code == 200
        assert client.delete(f"/api/sessions/{session_id}").status_code == 200
