use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

const STOP_WORDS: &[&str] = &[
    // English
    "the", "and", "for", "that", "this", "with", "you", "are", "was", "were",
    "have", "has", "had", "not", "but", "what", "all", "can", "will", "just",
    "about", "from", "they", "them", "their", "your", "our", "out", "into",
    "also", "very", "more", "some", "would", "could", "should", "there", "here",
    "when", "where", "which", "who", "how", "been", "being", "than", "then",
    "let", "lets", "like", "know", "think", "okay", "yes", "yeah", "well",
    "going", "good", "great", "need", "make", "sure", "next", "before", "after",
    // Persian
    "این", "آن", "است", "هست", "بود", "باشد", "شد", "شود", "شده", "می", "های",
    "برای", "با", "از", "به", "در", "که", "را", "و", "یا", "اما", "ولی", "اگر",
    "چون", "تا", "بر", "روی", "زیر", "هم", "نیز", "باید", "نباید", "کرد", "کنیم",
    "کند", "کنید", "کردیم", "دارد", "داریم", "دارند", "داشت", "می‌شود", "می‌کند",
    "من", "تو", "او", "ما", "شما", "آنها", "اینها", "یک", "دو", "سه", "خیلی",
    "بسیار", "فقط", "چند", "همه", "هیچ", "بله", "خوب", "الان", "بعد", "قبل",
];

const ACTION_MARKERS: &[&str] = &[
    "باید", "تکلیف", "امتحان", "جلسه بعد", "مهلت", "ددلاین", "پیشنهاد",
    "بفرست", "آماده", "انجام", "پیگیری", "قرار شد", "نکته مهم", "مرور",
    "should", "need to", "action item", "deadline", "homework", "exam",
    "next meeting", "by friday", "by monday", "by thursday", "follow up",
    "make sure", "let's", "we will", "please send", "prepare", "review",
];

const QUESTION_WORDS_FA: &[&str] = &["آیا", "چرا", "چطور", "چگونه", "کجا", "کدام", "چند", "کی "];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InsightSpeakerInput {
    pub id: String,
    pub display_name: String,
    pub color: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InsightSegmentInput {
    pub id: String,
    pub speaker_id: String,
    pub start_sec: f64,
    pub end_sec: f64,
    pub text: String,
    pub is_bookmarked: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ActionOrQuestionItem {
    #[serde(rename = "type")]
    pub kind: String,
    pub text: String,
    pub speaker_name: String,
    pub start_sec: f64,
    pub segment_id: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpeakerStat {
    pub id: String,
    pub display_name: String,
    pub color: String,
    pub talk_time_sec: f64,
    pub talk_ratio: f64,
    pub word_count: usize,
    pub wpm: f64,
    pub segment_count: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct SessionInsights {
    pub summary_bullets: Vec<String>,
    pub questions: Vec<ActionOrQuestionItem>,
    pub action_items: Vec<ActionOrQuestionItem>,
    pub keywords: Vec<String>,
    pub total_words: usize,
    pub speaker_stats: Vec<SpeakerStat>,
    #[serde(default = "default_engine")]
    pub engine: String,
    #[serde(default)]
    pub model_id: Option<String>,
    #[serde(default)]
    pub timing_ms: HashMap<String, f64>,
}

fn default_engine() -> String {
    "rust-tinyasr".to_string()
}

pub fn compute_session_insights(
    speakers: &[InsightSpeakerInput],
    segments: &[InsightSegmentInput],
    engine: String,
    model_id: Option<String>,
    timing_ms: HashMap<String, f64>,
) -> (SessionInsights, Vec<SpeakerStat>) {
    let stop_set: HashSet<&str> = STOP_WORDS.iter().copied().collect();
    let mut spk_map: HashMap<&str, SpeakerStat> = speakers
        .iter()
        .map(|s| {
            (
                s.id.as_str(),
                SpeakerStat {
                    id: s.id.clone(),
                    display_name: s.display_name.clone(),
                    color: s.color.clone(),
                    talk_time_sec: 0.0,
                    talk_ratio: 0.0,
                    word_count: 0,
                    wpm: 0.0,
                    segment_count: 0,
                },
            )
        })
        .collect();

    let mut total_talk_time = 0.0f64;
    let mut total_words = 0usize;
    let mut kw_counts: HashMap<String, usize> = HashMap::new();
    let mut questions: Vec<ActionOrQuestionItem> = Vec::new();
    let mut action_items: Vec<ActionOrQuestionItem> = Vec::new();
    let mut highlights: Vec<(f64, String)> = Vec::new();

    for seg in segments {
        let text = seg.text.trim();
        let dur = (seg.end_sec - seg.start_sec).max(0.0);
        let wc = text.split_whitespace().count();
        total_talk_time += dur;
        total_words += wc;

        let spk_name = if let Some(st) = spk_map.get_mut(seg.speaker_id.as_str()) {
            st.talk_time_sec += dur;
            st.word_count += wc;
            st.segment_count += 1;
            st.display_name.clone()
        } else {
            "Speaker".to_string()
        };

        let lower = text.to_lowercase();
        for token in lower.split(|c: char| !c.is_alphanumeric() && c != '\u{200c}') {
            let tok = token.trim();
            if tok.chars().count() >= 3
                && !stop_set.contains(tok)
                && !tok.chars().all(|c| c.is_ascii_digit())
            {
                *kw_counts.entry(tok.to_string()).or_insert(0) += 1;
            }
        }

        let is_question = text.contains('?')
            || text.contains('؟')
            || QUESTION_WORDS_FA.iter().any(|q| text.contains(q));
        if is_question && questions.len() < 12 {
            questions.push(ActionOrQuestionItem {
                kind: "question".to_string(),
                text: text.to_string(),
                speaker_name: spk_name.clone(),
                start_sec: seg.start_sec,
                segment_id: Some(seg.id.clone()),
            });
        }

        let is_action = ACTION_MARKERS.iter().any(|m| lower.contains(m));
        if is_action && action_items.len() < 12 {
            action_items.push(ActionOrQuestionItem {
                kind: "action".to_string(),
                text: text.to_string(),
                speaker_name: spk_name.clone(),
                start_sec: seg.start_sec,
                segment_id: Some(seg.id.clone()),
            });
        }

        if wc >= 5 {
            let mut score = (wc.min(40) as f64) / 40.0;
            if is_action {
                score += 0.5;
            }
            if seg.is_bookmarked {
                score += 1.0;
            }
            highlights.push((score, format!("{spk_name}: {text}")));
        }
    }

    highlights.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut summary_bullets = Vec::new();
    let mut seen = HashSet::new();
    for (_, line) in highlights {
        if seen.insert(line.clone()) {
            let clipped = if line.chars().count() <= 180 {
                line
            } else {
                let mut s: String = line.chars().take(177).collect();
                s.push_str("...");
                s
            };
            summary_bullets.push(clipped);
        }
        if summary_bullets.len() >= 4 {
            break;
        }
    }

    let mut kw_vec: Vec<(String, usize)> = kw_counts.into_iter().collect();
    kw_vec.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let keywords: Vec<String> = kw_vec.into_iter().take(10).map(|(k, _)| k).collect();

    let mut speaker_stats = Vec::with_capacity(speakers.len());
    for s in speakers {
        if let Some(st) = spk_map.get(s.id.as_str()) {
            let tt = (st.talk_time_sec * 100.0).round() / 100.0;
            let ratio = if total_talk_time > 0.0 {
                ((tt / total_talk_time) * 10000.0).round() / 10000.0
            } else {
                0.0
            };
            let wpm = if tt > 2.0 {
                ((st.word_count as f64 / (tt / 60.0)) * 10.0).round() / 10.0
            } else {
                0.0
            };
            speaker_stats.push(SpeakerStat {
                id: st.id.clone(),
                display_name: st.display_name.clone(),
                color: st.color.clone(),
                talk_time_sec: tt,
                talk_ratio: ratio,
                word_count: st.word_count,
                wpm,
                segment_count: st.segment_count,
            });
        }
    }

    let insights = SessionInsights {
        summary_bullets,
        questions,
        action_items,
        keywords,
        total_words,
        speaker_stats: speaker_stats.clone(),
        engine,
        model_id,
        timing_ms,
    };
    (insights, speaker_stats)
}

pub fn format_mmss(seconds: f64) -> String {
    let total = seconds.max(0.0).round() as u64;
    let hrs = total / 3600;
    let mins = (total % 3600) / 60;
    let secs = total % 60;
    if hrs > 0 {
        format!("{hrs:02}:{mins:02}:{secs:02}")
    } else {
        format!("{mins:02}:{secs:02}")
    }
}

pub fn format_srt(seconds: f64) -> String {
    let ms_total = (seconds.max(0.0) * 1000.0).round() as u64;
    let hrs = ms_total / 3_600_000;
    let rem = ms_total % 3_600_000;
    let mins = rem / 60_000;
    let rem = rem % 60_000;
    let secs = rem / 1000;
    let ms = rem % 1000;
    format!("{hrs:02}:{mins:02}:{secs:02},{ms:03}")
}

pub fn export_session_value(detail: &serde_json::Value, fmt: &str) -> (String, &'static str) {
    match fmt.to_ascii_lowercase().as_str() {
        "md" | "markdown" => (export_markdown(detail), "text/markdown; charset=utf-8"),
        "txt" => (export_txt(detail), "text/plain; charset=utf-8"),
        "srt" => (export_srt(detail), "application/x-subrip; charset=utf-8"),
        _ => (
            serde_json::to_string_pretty(detail).unwrap_or_else(|_| "{}".to_string()),
            "application/json; charset=utf-8",
        ),
    }
}

fn export_markdown(d: &serde_json::Value) -> String {
    let title = d["title"].as_str().unwrap_or("Session");
    let category = d["category"].as_str().unwrap_or("meeting");
    let dur = d["duration_sec"].as_f64().unwrap_or(0.0);
    let lang = d["detected_language"]
        .as_str()
        .or_else(|| d["language"].as_str())
        .unwrap_or("auto");
    let spk_len = d["speakers"].as_array().map(|a| a.len()).unwrap_or(0);

    let mut lines = vec![
        format!("# {title}"),
        String::new(),
        format!("- **Category:** {category}"),
        format!("- **Duration:** {}", format_mmss(dur)),
        format!("- **Language:** {lang}"),
        format!("- **Speakers:** {spk_len}"),
        String::new(),
    ];

    if let Some(bullets) = d["insights"]["summary_bullets"].as_array() {
        if !bullets.is_empty() {
            lines.push("## Summary".to_string());
            lines.push(String::new());
            for b in bullets {
                if let Some(s) = b.as_str() {
                    lines.push(format!("- {s}"));
                }
            }
            lines.push(String::new());
        }
    }

    if let Some(actions) = d["insights"]["action_items"].as_array() {
        if !actions.is_empty() {
            lines.push("## Action Items".to_string());
            lines.push(String::new());
            for item in actions {
                let ts = format_mmss(item["start_sec"].as_f64().unwrap_or(0.0));
                let spk = item["speaker_name"].as_str().unwrap_or("");
                let txt = item["text"].as_str().unwrap_or("");
                lines.push(format!("- [ ] [{ts}] **{spk}:** {txt}"));
            }
            lines.push(String::new());
        }
    }

    if let Some(questions) = d["insights"]["questions"].as_array() {
        if !questions.is_empty() {
            lines.push("## Questions".to_string());
            lines.push(String::new());
            for item in questions {
                let ts = format_mmss(item["start_sec"].as_f64().unwrap_or(0.0));
                let spk = item["speaker_name"].as_str().unwrap_or("");
                let txt = item["text"].as_str().unwrap_or("");
                lines.push(format!("- [{ts}] **{spk}:** {txt}"));
            }
            lines.push(String::new());
        }
    }

    lines.push("## Transcript".to_string());
    lines.push(String::new());
    if let Some(segs) = d["segments"].as_array() {
        for seg in segs {
            let ts = format_mmss(seg["start_sec"].as_f64().unwrap_or(0.0));
            let spk = seg["speaker_name"].as_str().unwrap_or("Speaker");
            let star = if seg["is_bookmarked"].as_bool().unwrap_or(false) {
                " ★"
            } else {
                ""
            };
            lines.push(format!("**[{ts}] {spk}{star}**"));
            lines.push(seg["text"].as_str().unwrap_or("").to_string());
            if let Some(note) = seg["note"].as_str().filter(|n| !n.is_empty()) {
                lines.push(format!("> Note: {note}"));
            }
            lines.push(String::new());
        }
    }
    lines.join("\n")
}

fn export_txt(d: &serde_json::Value) -> String {
    let title = d["title"].as_str().unwrap_or("Session");
    let dur = d["duration_sec"].as_f64().unwrap_or(0.0);
    let mut lines = vec![
        title.to_string(),
        "=".repeat(title.chars().count().max(12)),
        format!("Duration: {}", format_mmss(dur)),
        String::new(),
    ];
    if let Some(segs) = d["segments"].as_array() {
        for seg in segs {
            let ts = format_mmss(seg["start_sec"].as_f64().unwrap_or(0.0));
            let spk = seg["speaker_name"].as_str().unwrap_or("Speaker");
            let txt = seg["text"].as_str().unwrap_or("");
            lines.push(format!("[{ts}] {spk}: {txt}"));
            if let Some(note) = seg["note"].as_str().filter(|n| !n.is_empty()) {
                lines.push(format!("    Note: {note}"));
            }
        }
    }
    lines.join("\n") + "\n"
}

fn export_srt(d: &serde_json::Value) -> String {
    let mut blocks = Vec::new();
    if let Some(segs) = d["segments"].as_array() {
        for (idx, seg) in segs.iter().enumerate() {
            let s = seg["start_sec"].as_f64().unwrap_or(0.0);
            let e = seg["end_sec"].as_f64().unwrap_or(s + 0.5).max(s + 0.5);
            let spk = seg["speaker_name"].as_str().unwrap_or("Speaker");
            let txt = seg["text"].as_str().unwrap_or("").trim();
            blocks.push(format!(
                "{}\n{} --> {}\n{}: {}",
                idx + 1,
                format_srt(s),
                format_srt(e),
                spk,
                txt
            ));
        }
    }
    blocks.join("\n\n") + "\n"
}
