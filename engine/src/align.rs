use serde::{Deserialize, Serialize};

use crate::diarization::DiarizedTurn;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AlignWordInput {
    pub word: String,
    pub start: f64,
    pub end: f64,
    #[serde(default)]
    pub join: bool,
    #[serde(default = "default_prob")]
    pub probability: f64,
}

fn default_prob() -> f64 {
    0.96
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AlignedSegment {
    pub speaker_index: usize,
    pub start_sec: f64,
    pub end_sec: f64,
    pub text: String,
    pub confidence: f64,
    pub words: Vec<AlignWordInput>,
}

fn find_best_speaker(start: f64, end: f64, turns: &[DiarizedTurn]) -> usize {
    if turns.is_empty() {
        return 0;
    }
    let mut best_idx = 0usize;
    let mut best_overlap = -1.0f64;
    for turn in turns {
        let overlap = end.min(turn.end_sec) - start.max(turn.start_sec);
        if overlap > best_overlap {
            best_overlap = overlap;
            best_idx = turn.speaker_index;
        }
    }
    if best_overlap > 0.0 {
        return best_idx;
    }
    let mid = (start + end) / 2.0;
    turns
        .iter()
        .min_by(|a, b| {
            let da = (mid - a.start_sec).abs().min((mid - a.end_sec).abs());
            let db = (mid - b.start_sec).abs().min((mid - b.end_sec).abs());
            da.total_cmp(&db)
        })
        .map(|t| t.speaker_index)
        .unwrap_or(0)
}

fn join_words(words: &[AlignWordInput]) -> String {
    let mut out = String::new();
    for w in words {
        let trimmed = w.word.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !out.is_empty() && !w.join && !w.word.starts_with(' ') && !out.ends_with(' ') {
            out.push(' ');
        } else if !out.is_empty() && w.word.starts_with(' ') && !out.ends_with(' ') {
            out.push(' ');
        }
        out.push_str(trimmed);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

pub fn align_words_with_turns(
    words: &[AlignWordInput],
    turns: &[DiarizedTurn],
    max_pause_sec: f64,
) -> Vec<AlignedSegment> {
    if words.is_empty() {
        return Vec::new();
    }

    let mut segments = Vec::new();
    let mut cur_spk = find_best_speaker(words[0].start, words[0].end, turns);
    let mut cur_words: Vec<AlignWordInput> = vec![words[0].clone()];

    let flush = |spk: usize, buf: &[AlignWordInput], out: &mut Vec<AlignedSegment>| {
        if buf.is_empty() {
            return;
        }
        let text = join_words(buf);
        if text.is_empty() {
            return;
        }
        let start_sec = round3(buf[0].start);
        let end_sec = round3(buf.last().unwrap().end.max(buf[0].start + 0.05));
        let avg_prob = buf.iter().map(|w| w.probability).sum::<f64>() / buf.len() as f64;
        out.push(AlignedSegment {
            speaker_index: spk,
            start_sec,
            end_sec,
            text,
            confidence: round3(avg_prob.clamp(0.0, 1.0)),
            words: buf
                .iter()
                .map(|w| AlignWordInput {
                    word: if w.join {
                        w.word.clone()
                    } else {
                        format!(" {}", w.word.trim())
                    },
                    start: round3(w.start),
                    end: round3(w.end),
                    join: w.join,
                    probability: round3(w.probability),
                })
                .collect(),
        });
    };

    for w in words.iter().skip(1) {
        let spk = find_best_speaker(w.start, w.end, turns);
        let prev_end = cur_words.last().unwrap().end;
        let gap = w.start - prev_end;
        if spk == cur_spk && gap <= max_pause_sec {
            cur_words.push(w.clone());
        } else {
            flush(cur_spk, &cur_words, &mut segments);
            cur_spk = spk;
            cur_words = vec![w.clone()];
        }
    }
    flush(cur_spk, &cur_words, &mut segments);
    segments
}
