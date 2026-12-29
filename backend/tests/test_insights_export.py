from __future__ import annotations

from app.services.exporter import export_session
from app.services.insights import compute_session_insights


def test_persian_and_english_insights_extraction() -> None:
    speakers = [
        {"id": "s1", "display_name": "استاد رضایی", "color": "#06B6D4"},
        {"id": "s2", "display_name": "مریم", "color": "#8B5CF6"},
    ]
    segments = [
        {
            "id": "seg1",
            "speaker_id": "s1",
            "speaker_name": "استاد رضایی",
            "start_sec": 0.0,
            "end_sec": 8.0,
            "text": "برای جلسه بعد باید فصل سوم الگوریتم‌ها را مرور کنید و تکلیف شماره دو را بفرستید.",
            "is_bookmarked": True,
        },
        {
            "id": "seg2",
            "speaker_id": "s2",
            "speaker_name": "مریم",
            "start_sec": 8.5,
            "end_sec": 13.5,
            "text": "آیا تاریخ امتحان میان‌ترم تغییر کرده است؟",
            "is_bookmarked": False,
        },
        {
            "id": "seg3",
            "speaker_id": "s1",
            "speaker_name": "استاد رضایی",
            "start_sec": 14.0,
            "end_sec": 20.0,
            "text": "We should prepare the slide deck before Friday deadline. Any questions?",
            "is_bookmarked": False,
        },
    ]

    insights, stats = compute_session_insights(speakers, segments)
    assert insights["total_words"] > 20
    assert len(insights["action_items"]) >= 2
    assert len(insights["questions"]) >= 2
    assert len(insights["summary_bullets"]) >= 1
    assert len(stats) == 2
    assert round(sum(s["talk_ratio"] for s in stats), 2) == 1.0


def test_all_export_formats() -> None:
    sample_session = {
        "id": "abc",
        "title": "کلاس الگوریتم",
        "category": "class",
        "language": "fa",
        "detected_language": "fa",
        "duration_sec": 20.0,
        "speakers": [{"id": "s1", "display_name": "استاد", "color": "#06B6D4"}],
        "segments": [
            {
                "id": "seg1",
                "speaker_name": "استاد",
                "start_sec": 1.0,
                "end_sec": 5.2,
                "text": "سلام به همه دانشجویان عزیز.",
                "is_bookmarked": True,
                "note": "مهم",
            }
        ],
        "insights": {
            "summary_bullets": ["استاد: سلام به همه دانشجویان عزیز."],
            "action_items": [],
            "questions": [],
        },
    }

    md, md_type, md_ext = export_session(sample_session, "md")
    assert md_ext == "md" and "markdown" in md_type
    assert "# کلاس الگوریتم" in md and "سلام به همه دانشجویان عزیز." in md

    txt, _, txt_ext = export_session(sample_session, "txt")
    assert txt_ext == "txt" and "[00:01] استاد:" in txt

    srt, _, srt_ext = export_session(sample_session, "srt")
    assert srt_ext == "srt" and "00:00:01,000 --> 00:00:05,200" in srt

    js, js_type, js_ext = export_session(sample_session, "json")
    assert js_ext == "json" and "json" in js_type and "کلاس الگوریتم" in js
