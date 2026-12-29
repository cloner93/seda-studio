from __future__ import annotations

import json
from typing import Any


def format_timestamp_mmss(seconds: float) -> str:
    total = max(0, int(round(seconds)))
    hrs = total // 3600
    mins = (total % 3600) // 60
    secs = total % 60
    if hrs > 0:
        return f"{hrs:02d}:{mins:02d}:{secs:02d}"
    return f"{mins:02d}:{secs:02d}"


def format_timestamp_srt(seconds: float) -> str:
    ms_total = max(0, int(round(seconds * 1000)))
    hrs = ms_total // 3_600_000
    rem = ms_total % 3_600_000
    mins = rem // 60_000
    rem = rem % 60_000
    secs = rem // 1000
    ms = rem % 1000
    return f"{hrs:02d}:{mins:02d}:{secs:02d},{ms:03d}"


def export_markdown(session: dict[str, Any]) -> str:
    lines: list[str] = [
        f"# {session['title']}",
        "",
        f"- **Category:** {session.get('category', 'meeting')}",
        f"- **Duration:** {format_timestamp_mmss(session.get('duration_sec', 0))}",
        f"- **Language:** {session.get('detected_language') or session.get('language', 'auto')}",
        f"- **Speakers:** {len(session.get('speakers', []))}",
        "",
    ]

    insights = session.get("insights") or {}
    if insights.get("summary_bullets"):
        lines.append("## Summary")
        lines.append("")
        for bullet in insights["summary_bullets"]:
            lines.append(f"- {bullet}")
        lines.append("")

    if insights.get("action_items"):
        lines.append("## Action Items")
        lines.append("")
        for item in insights["action_items"]:
            ts = format_timestamp_mmss(item.get("start_sec", 0))
            lines.append(f"- [ ] [{ts}] **{item.get('speaker_name', '')}:** {item.get('text', '')}")
        lines.append("")

    if insights.get("questions"):
        lines.append("## Questions")
        lines.append("")
        for item in insights["questions"]:
            ts = format_timestamp_mmss(item.get("start_sec", 0))
            lines.append(f"- [{ts}] **{item.get('speaker_name', '')}:** {item.get('text', '')}")
        lines.append("")

    lines.append("## Transcript")
    lines.append("")
    for seg in session.get("segments", []):
        ts = format_timestamp_mmss(seg.get("start_sec", 0))
        star = " ★" if seg.get("is_bookmarked") else ""
        lines.append(f"**[{ts}] {seg.get('speaker_name', 'Speaker')}{star}**")
        lines.append(seg.get("text", ""))
        if seg.get("note"):
            lines.append(f"> Note: {seg['note']}")
        lines.append("")

    return "\n".join(lines).strip() + "\n"


def export_txt(session: dict[str, Any]) -> str:
    lines: list[str] = [
        session["title"],
        "=" * max(12, len(session["title"])),
        f"Duration: {format_timestamp_mmss(session.get('duration_sec', 0))}",
        "",
    ]
    for seg in session.get("segments", []):
        ts = format_timestamp_mmss(seg.get("start_sec", 0))
        lines.append(f"[{ts}] {seg.get('speaker_name', 'Speaker')}: {seg.get('text', '')}")
        if seg.get("note"):
            lines.append(f"    Note: {seg['note']}")
    return "\n".join(lines).strip() + "\n"


def export_srt(session: dict[str, Any]) -> str:
    blocks: list[str] = []
    for idx, seg in enumerate(session.get("segments", []), start=1):
        start_ts = format_timestamp_srt(seg.get("start_sec", 0))
        end_ts = format_timestamp_srt(max(seg.get("end_sec", 0), seg.get("start_sec", 0) + 0.5))
        spk = seg.get("speaker_name", "Speaker")
        text = seg.get("text", "").strip()
        blocks.append(f"{idx}\n{start_ts} --> {end_ts}\n{spk}: {text}")
    return "\n\n".join(blocks).strip() + "\n"


def export_json(session: dict[str, Any]) -> str:
    return json.dumps(session, ensure_ascii=False, indent=2)


def export_session(session: dict[str, Any], fmt: str) -> tuple[str, str, str]:
    """Return (content, media_type, extension)."""
    fmt_l = fmt.lower().strip()
    if fmt_l in ("md", "markdown"):
        return export_markdown(session), "text/markdown; charset=utf-8", "md"
    if fmt_l == "txt":
        return export_txt(session), "text/plain; charset=utf-8", "txt"
    if fmt_l == "srt":
        return export_srt(session), "application/x-subrip; charset=utf-8", "srt"
    return export_json(session), "application/json; charset=utf-8", "json"
