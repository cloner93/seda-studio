from __future__ import annotations

import re
from collections import Counter
from typing import Any

# Common Persian & English stop words for clean keyword extraction
STOP_WORDS = {
    # English
    "the", "and", "for", "that", "this", "with", "you", "are", "was", "were",
    "have", "has", "had", "not", "but", "what", "all", "can", "will", "just",
    "about", "from", "they", "them", "their", "your", "our", "out", "into",
    "also", "very", "more", "some", "would", "could", "should", "there", "here",
    "when", "where", "which", "who", "how", "been", "being", "than", "then",
    "let", "lets", "like", "know", "think", "okay", "yes", "yeah", "well",
    "going", "good", "great", "need", "make", "sure", "next", "before", "after",
    # Persian
    "این", "آن", "است", "هست", "بود", "باشد", "شد", "شود", "شده", "می", "های",
    "برای", "با", "از", "به", "در", "که", "را", "و", "یا", "اما", "ولی", "اگر",
    "چون", "تا", "بر", "روی", "زیر", "هم", "نیز", "باید", "نباید", "کرد", "کنیم",
    "کند", "کنید", "کردیم", "دارد", "داریم", "دارند", "داشت", "می‌شود", "می‌کند",
    "من", "تو", "او", "ما", "شما", "آنها", "اینها", "یک", "دو", "سه", "خیلی",
    "بسیار", "فقط", "چند", "همه", "هیچ", "بله", "خوب", "الان", "بعد", "قبل",
}

ACTION_MARKERS = (
    "باید", "تکلیف", "امتحان", "جلسه بعد", "مهلت", "ددلاین", "پیشنهاد",
    "بفرست", "آماده", "انجام", "پیگیری", "قرار شد", "نکته مهم", "مرور",
    "should", "need to", "action item", "deadline", "homework", "exam",
    "next meeting", "by friday", "by monday", "by thursday", "follow up",
    "make sure", "let's", "we will", "please send", "prepare", "review",
)

QUESTION_WORDS_FA = ("آیا", "چرا", "چطور", "چگونه", "کجا", "کدام", "چند", "کی ")


def _count_words(text: str) -> int:
    tokens = [t for t in re.split(r"\s+", text.strip()) if t]
    return len(tokens)


def compute_session_insights(
    speakers: list[dict[str, Any]],
    segments: list[dict[str, Any]],
) -> tuple[dict[str, Any], list[dict[str, Any]]]:
    """
    Compute per-speaker statistics and offline Persian/English insights:
    summary highlights, detected questions, action items, and top keywords.
    Returns (insights_dict, updated_speaker_stats_list).
    """
    spk_map: dict[str, dict[str, Any]] = {
        s["id"]: {
            "id": s["id"],
            "display_name": s["display_name"],
            "color": s["color"],
            "talk_time_sec": 0.0,
            "word_count": 0,
            "segment_count": 0,
        }
        for s in speakers
    }

    total_talk_time = 0.0
    total_words = 0
    keyword_counter: Counter[str] = Counter()
    questions: list[dict[str, Any]] = []
    action_items: list[dict[str, Any]] = []
    highlight_candidates: list[tuple[float, str]] = []

    for seg in segments:
        spk_id = seg["speaker_id"]
        text = str(seg.get("text", "")).strip()
        dur = max(0.0, float(seg.get("end_sec", 0.0)) - float(seg.get("start_sec", 0.0)))
        wc = _count_words(text)
        total_talk_time += dur
        total_words += wc

        spk_info = spk_map.get(spk_id)
        spk_name = spk_info["display_name"] if spk_info else "Unknown"
        if spk_info:
            spk_info["talk_time_sec"] += dur
            spk_info["word_count"] += wc
            spk_info["segment_count"] += 1

        lower_text = text.lower()
        # Extract keywords
        for raw_tok in re.findall(r"[\w\u0600-\u06FF]+", lower_text):
            if len(raw_tok) >= 3 and raw_tok not in STOP_WORDS and not raw_tok.isdigit():
                keyword_counter[raw_tok] += 1

        # Questions
        is_question = "?" in text or "؟" in text or any(q in text for q in QUESTION_WORDS_FA)
        if is_question and len(questions) < 12:
            questions.append(
                {
                    "type": "question",
                    "text": text,
                    "speaker_name": spk_name,
                    "start_sec": float(seg.get("start_sec", 0.0)),
                    "segment_id": seg.get("id"),
                }
            )

        # Action items
        is_action = any(marker in lower_text for marker in ACTION_MARKERS)
        if is_action and len(action_items) < 12:
            action_items.append(
                {
                    "type": "action",
                    "text": text,
                    "speaker_name": spk_name,
                    "start_sec": float(seg.get("start_sec", 0.0)),
                    "segment_id": seg.get("id"),
                }
            )

        # Summary candidate scoring (informative length + action/question bonus)
        if wc >= 5:
            score = min(wc, 40) / 40.0
            if is_action:
                score += 0.5
            if seg.get("is_bookmarked"):
                score += 1.0
            highlight_candidates.append((score, f"{spk_name}: {text}"))

    highlight_candidates.sort(key=lambda item: item[0], reverse=True)
    summary_bullets: list[str] = []
    seen: set[str] = set()
    for _, line in highlight_candidates:
        if line not in seen:
            seen.add(line)
            summary_bullets.append(line if len(line) <= 180 else f"{line[:177]}...")
        if len(summary_bullets) >= 4:
            break

    speaker_stats: list[dict[str, Any]] = []
    for s in speakers:
        st = spk_map[s["id"]]
        tt = round(st["talk_time_sec"], 2)
        ratio = round((tt / total_talk_time) if total_talk_time > 0.0 else 0.0, 4)
        wpm = round((st["word_count"] / (tt / 60.0)) if tt > 2.0 else 0.0, 1)
        st_out = {
            "id": s["id"],
            "display_name": s["display_name"],
            "color": s["color"],
            "talk_time_sec": tt,
            "talk_ratio": ratio,
            "word_count": st["word_count"],
            "wpm": wpm,
            "segment_count": st["segment_count"],
        }
        speaker_stats.append(st_out)

    insights = {
        "summary_bullets": summary_bullets,
        "questions": questions,
        "action_items": action_items,
        "keywords": [k for k, _ in keyword_counter.most_common(10)],
        "total_words": total_words,
        "speaker_stats": speaker_stats,
    }
    return insights, speaker_stats
