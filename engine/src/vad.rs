use tinyasr::{Vad, VadState};

const SILERO_CHUNK: usize = 512;

/// Detect speech intervals using neural Silero VAD (`tinyasr::Vad`).
/// Falls back to adaptive RMS energy VAD on non-silent audio if Silero returns nothing
/// (for example, on synthetic formant test signals).
pub fn detect_speech_intervals(
    samples: &[f32],
    sr: u32,
    vad: Option<&Vad>,
) -> Vec<(f64, f64)> {
    if samples.is_empty() || sr == 0 {
        return Vec::new();
    }
    let duration = samples.len() as f64 / sr as f64;

    if let Some(silero) = vad {
        let intervals = detect_silero(samples, sr, silero, duration);
        let covered: f64 = intervals.iter().map(|(s, e)| (e - s).max(0.0)).sum();
        let rms = (samples.iter().map(|&v| v * v).sum::<f32>() / samples.len() as f32).sqrt();
        // Keep neural Silero VAD intervals unless it missed >85% of a clearly audible signal (e.g. synthetic/reverberant audio)
        if !intervals.is_empty() && !(duration >= 2.0 && covered < duration * 0.15 && rms > 0.02) {
            return intervals;
        }
    }

    // Fallback: adaptive energy VAD when Silero is absent or found 0 speech on non-silent audio
    let rms = (samples.iter().map(|&v| v * v).sum::<f32>() / samples.len() as f32).sqrt();
    if rms > 0.004 {
        let energy = detect_energy(samples, sr, duration);
        if !energy.is_empty() {
            return energy;
        }
    }

    if rms > 0.001 {
        vec![(0.0, duration)]
    } else {
        Vec::new()
    }
}

fn detect_silero(samples: &[f32], sr: u32, vad: &Vad, duration: f64) -> Vec<(f64, f64)> {
    let on_thresh = 0.45f32;
    let off_thresh = 0.30f32;
    let pad_sec = 0.08f64;
    let bridge_gap_sec = 0.35f64;
    let min_speech_sec = 0.25f64;

    let mut state = VadState::new();
    let mut raw: Vec<(f64, f64)> = Vec::new();
    let mut in_speech = false;
    let mut start_sec = 0.0f64;

    let mut pos = 0usize;
    let mut chunk_buf = [0.0f32; SILERO_CHUNK];
    while pos < samples.len() {
        let end = (pos + SILERO_CHUNK).min(samples.len());
        let len = end - pos;
        chunk_buf[..len].copy_from_slice(&samples[pos..end]);
        if len < SILERO_CHUNK {
            chunk_buf[len..].fill(0.0);
        }
        let prob = vad.chunk(&mut state, &chunk_buf);
        let t_sec = pos as f64 / sr as f64;
        if !in_speech && prob >= on_thresh {
            in_speech = true;
            start_sec = (t_sec - pad_sec).max(0.0);
        } else if in_speech && prob <= off_thresh {
            in_speech = false;
            let e_sec = (t_sec + SILERO_CHUNK as f64 / sr as f64 + pad_sec).min(duration);
            raw.push((start_sec, e_sec));
        }
        pos += SILERO_CHUNK;
    }

    if in_speech {
        raw.push((start_sec, duration));
    }

    merge_and_filter(raw, bridge_gap_sec, min_speech_sec)
}

fn detect_energy(samples: &[f32], sr: u32, duration: f64) -> Vec<(f64, f64)> {
    let frame_len = ((sr as f64 * 0.025) as usize).max(256);
    let hop_len = ((sr as f64 * 0.010) as usize).max(128);
    if samples.len() < frame_len {
        let peak = samples.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        return if peak > 1e-3 { vec![(0.0, duration)] } else { Vec::new() };
    }

    let mut rms_vals = Vec::with_capacity(samples.len() / hop_len + 1);
    let mut pos = 0usize;
    while pos + frame_len <= samples.len() {
        let frame = &samples[pos..pos + frame_len];
        let sum_sq: f32 = frame.iter().map(|&v| v * v).sum();
        rms_vals.push((sum_sq / frame_len as f32).sqrt());
        pos += hop_len;
    }
    if rms_vals.is_empty() {
        return Vec::new();
    }

    let mut sorted = rms_vals.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let noise_floor = sorted[((sorted.len() - 1) as f64 * 0.05).round() as usize];
    let p95 = sorted[((sorted.len() - 1) as f64 * 0.95).round() as usize];
    if p95 < 1e-4 {
        return Vec::new();
    }
    // Cap noise-floor multiplier so continuous speech (>85% active) never raises the gate above speech
    let threshold = (noise_floor * 2.2).min(p95 * 0.28).max(p95 * 0.12).max(0.004);

    let mut raw: Vec<(f64, f64)> = Vec::new();
    let mut in_speech = false;
    let mut start_idx = 0usize;
    for (i, &r) in rms_vals.iter().enumerate() {
        if r >= threshold && !in_speech {
            in_speech = true;
            start_idx = i;
        } else if r < threshold && in_speech {
            in_speech = false;
            let s = (start_idx * hop_len) as f64 / sr as f64;
            let e = ((i * hop_len + frame_len) as f64 / sr as f64).min(duration);
            raw.push((s, e));
        }
    }
    if in_speech {
        let s = (start_idx * hop_len) as f64 / sr as f64;
        raw.push((s, duration));
    }

    merge_and_filter(raw, 0.35, 0.25)
}

fn merge_and_filter(raw: Vec<(f64, f64)>, bridge_gap_sec: f64, min_speech_sec: f64) -> Vec<(f64, f64)> {
    if raw.is_empty() {
        return Vec::new();
    }
    let mut merged = vec![raw[0]];
    for (s, e) in raw.into_iter().skip(1) {
        let last = merged.last_mut().unwrap();
        if s - last.1 <= bridge_gap_sec {
            last.1 = last.1.max(e);
        } else {
            merged.push((s, e));
        }
    }
    let filtered: Vec<(f64, f64)> = merged
        .iter()
        .copied()
        .filter(|(s, e)| (e - s) >= min_speech_sec)
        .collect();
    if filtered.is_empty() {
        let longest = merged
            .into_iter()
            .max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0)))
            .unwrap();
        vec![longest]
    } else {
        filtered
    }
}
