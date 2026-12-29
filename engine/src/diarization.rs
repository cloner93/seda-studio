use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use tinyasr::Vad;

use crate::features::{EMBEDDING_DIM, extract_speaker_embedding, safe_l2_normalize};
use crate::neural_speaker::NeuralSpeakerModel;
use crate::vad::detect_speech_intervals;

// Soft editorial accent hex colors matching Flutter pastel palettes
const SPEAKER_PALETTE: [&str; 8] = [
    "#1D7A58", "#6B46C1", "#B7791F", "#1E6FA8", "#C53055", "#3D7A36", "#C05621", "#0E7490",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VoiceprintInput {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub color: String,
    pub embedding: Vec<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DiarizedTurn {
    pub speaker_index: usize,
    pub start_sec: f64,
    pub end_sec: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DiarizedSpeaker {
    pub index: usize,
    pub label: String,
    pub display_name: String,
    pub color: String,
    pub embedding: Vec<f64>,
    pub voiceprint_id: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DiarizationResult {
    pub turns: Vec<DiarizedTurn>,
    pub speakers: Vec<DiarizedSpeaker>,
    pub neural: bool,
}

fn to_persian_digits(n: usize) -> String {
    let digits = ['۰', '۱', '۲', '۳', '۴', '۵', '۶', '۷', '۸', '۹'];
    n.to_string()
        .chars()
        .map(|c| c.to_digit(10).map(|d| digits[d as usize]).unwrap_or(c))
        .collect()
}

fn cosine_distance(a: &[f64], b: &[f64]) -> f64 {
    let dot: f64 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    (1.0 - dot).clamp(0.0, 2.0)
}

fn vec_norm(v: &[f64]) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

fn extract_windows(
    samples: &[f32],
    sr: u32,
    intervals: &[(f64, f64)],
    speaker_model: Option<&NeuralSpeakerModel>,
    win_sec: f64,
    hop_sec: f64,
) -> Vec<(f64, f64, Vec<f64>)> {
    let embed = |chunk: &[f32]| -> Vec<f64> {
        if let Some(model) = speaker_model {
            if let Ok(e) = model.extract_embedding(chunk) {
                if vec_norm(&e) > 1e-6 {
                    return e;
                }
            }
        }
        extract_speaker_embedding(chunk, sr)
    };

    let mut windows = Vec::new();
    for &(s_sec, e_sec) in intervals {
        let dur = e_sec - s_sec;
        if dur <= win_sec * 1.15 {
            let si = ((s_sec * sr as f64) as usize).min(samples.len());
            let ei = ((e_sec * sr as f64) as usize).min(samples.len());
            if ei > si && (ei - si) >= (sr as f64 * 0.25) as usize {
                let emb = embed(&samples[si..ei]);
                if vec_norm(&emb) > 1e-6 {
                    windows.push((s_sec, e_sec, emb));
                }
            }
        } else {
            let mut t = s_sec;
            while t < e_sec {
                let mut w_start = t;
                let mut w_end = t + win_sec;
                if w_end >= e_sec {
                    w_end = e_sec;
                    // Anchor final window to full `win_sec` length so short trailing tails never create noisy outlier embeddings
                    w_start = (e_sec - win_sec).max(s_sec);
                }
                let si = ((w_start * sr as f64) as usize).min(samples.len());
                let ei = ((w_end * sr as f64) as usize).min(samples.len());
                if ei > si && (ei - si) >= (sr as f64 * 0.45) as usize {
                    let emb = embed(&samples[si..ei]);
                    if vec_norm(&emb) > 1e-6 {
                        windows.push((w_start, w_end, emb));
                    }
                }
                if w_end >= e_sec {
                    break;
                }
                t += hop_sec;
            }
        }
    }
    windows
}

/// Average-linkage Agglomerative Clustering with fixed speaker count `k`.
fn agglomerative_fixed_k(dist: &[Vec<f64>], k: usize) -> Vec<usize> {
    let n = dist.len();
    if n == 0 {
        return Vec::new();
    }
    let target_k = k.max(1).min(n);
    let mut clusters: Vec<Vec<usize>> = (0..n).map(|i| vec![i]).collect();

    while clusters.len() > target_k {
        let mut best_i = 0usize;
        let mut best_j = 1usize;
        let mut best_d = f64::INFINITY;
        for i in 0..clusters.len() {
            for j in (i + 1)..clusters.len() {
                let avg = cluster_avg_dist(dist, &clusters[i], &clusters[j]);
                if avg < best_d {
                    best_d = avg;
                    best_i = i;
                    best_j = j;
                }
            }
        }
        let merged = clusters.remove(best_j);
        clusters[best_i].extend(merged);
    }

    clusters_to_labels(n, clusters)
}

/// Average-linkage Agglomerative Clustering stopping when minimum pair distance exceeds `threshold`.
/// Accurately detects 1, 2, 3, 4, 5+ real speakers even with imbalanced talk time!
fn agglomerative_threshold(dist: &[Vec<f64>], threshold: f64, max_clusters: usize) -> Vec<usize> {
    let n = dist.len();
    if n == 0 {
        return Vec::new();
    }
    let mut clusters: Vec<Vec<usize>> = (0..n).map(|i| vec![i]).collect();

    loop {
        if clusters.len() <= 1 {
            break;
        }
        let mut best_i = 0usize;
        let mut best_j = 1usize;
        let mut best_d = f64::INFINITY;
        for i in 0..clusters.len() {
            for j in (i + 1)..clusters.len() {
                let avg = cluster_avg_dist(dist, &clusters[i], &clusters[j]);
                if avg < best_d {
                    best_d = avg;
                    best_i = i;
                    best_j = j;
                }
            }
        }
        if best_d > threshold && clusters.len() <= max_clusters {
            break;
        }
        let merged = clusters.remove(best_j);
        clusters[best_i].extend(merged);
    }

    // Absorb tiny 1-window noise outliers if close to a multi-window cluster
    if clusters.len() > 2 && n >= 6 {
        let mut absorb_pairs: Vec<(usize, usize)> = Vec::new();
        for (i, c) in clusters.iter().enumerate() {
            if c.len() == 1 {
                let mut best_target = None;
                let mut best_d = threshold * 1.18;
                for (j, other) in clusters.iter().enumerate() {
                    if i == j || other.len() < 2 {
                        continue;
                    }
                    let d = cluster_avg_dist(dist, c, other);
                    if d < best_d {
                        best_d = d;
                        best_target = Some(j);
                    }
                }
                if let Some(t) = best_target {
                    absorb_pairs.push((i, t));
                }
            }
        }
        // Apply absorption without index invalidation
        let mut reassigned: Vec<usize> = clusters_to_labels(n, clusters);
        for (src_cid, tgt_cid) in absorb_pairs {
            for lbl in &mut reassigned {
                if *lbl == src_cid {
                    *lbl = tgt_cid;
                }
            }
        }
        return reassigned;
    }

    clusters_to_labels(n, clusters)
}

#[inline]
fn cluster_avg_dist(dist: &[Vec<f64>], a: &[usize], b: &[usize]) -> f64 {
    let mut sum = 0.0f64;
    for &x in a {
        for &y in b {
            sum += dist[x][y];
        }
    }
    sum / (a.len() * b.len()) as f64
}

fn clusters_to_labels(n: usize, clusters: Vec<Vec<usize>>) -> Vec<usize> {
    let mut labels = vec![0usize; n];
    for (cid, members) in clusters.into_iter().enumerate() {
        for idx in members {
            labels[idx] = cid;
        }
    }
    labels
}

fn silhouette_score(dist: &[Vec<f64>], labels: &[usize]) -> f64 {
    let n = labels.len();
    if n < 3 {
        return 0.0;
    }
    let mut counts: HashMap<usize, usize> = HashMap::new();
    for &l in labels {
        *counts.entry(l).or_insert(0) += 1;
    }
    if counts.len() < 2 {
        return -1.0;
    }

    let mut total = 0.0f64;
    for i in 0..n {
        let ci = labels[i];
        let mut intra_sum = 0.0f64;
        let mut intra_cnt = 0usize;
        let mut inter_sums: HashMap<usize, (f64, usize)> = HashMap::new();
        for j in 0..n {
            if i == j {
                continue;
            }
            let cj = labels[j];
            if cj == ci {
                intra_sum += dist[i][j];
                intra_cnt += 1;
            } else {
                let entry = inter_sums.entry(cj).or_insert((0.0, 0));
                entry.0 += dist[i][j];
                entry.1 += 1;
            }
        }
        let a = if intra_cnt > 0 { intra_sum / intra_cnt as f64 } else { 0.0 };
        let b = inter_sums
            .values()
            .map(|&(s, c)| s / c as f64)
            .fold(f64::INFINITY, f64::min);
        let denom = a.max(b);
        total += if denom > 1e-12 && intra_cnt > 0 { (b - a) / denom } else { 0.0 };
    }
    total / n as f64
}

fn smooth_labels(labels: &[usize], radius: usize) -> Vec<usize> {
    if labels.len() < 3 {
        return labels.to_vec();
    }
    let mut out = labels.to_vec();
    for i in 0..labels.len() {
        let lo = i.saturating_sub(radius);
        let hi = (i + radius + 1).min(labels.len());
        let mut counts: HashMap<usize, usize> = HashMap::new();
        for &l in &labels[lo..hi] {
            *counts.entry(l).or_insert(0) += 1;
        }
        let mut best_l = labels[i];
        let mut best_c = *counts.get(&best_l).unwrap_or(&0);
        for (l, c) in counts {
            if c > best_c {
                best_l = l;
                best_c = c;
            }
        }
        out[i] = best_l;
    }
    out
}

fn match_voiceprints(
    speakers: &mut [DiarizedSpeaker],
    voiceprints: &[VoiceprintInput],
    threshold: f64,
) {
    if speakers.is_empty() || voiceprints.is_empty() {
        return;
    }
    let mut candidates: Vec<(f64, usize, usize)> = Vec::new();
    for (si, spk) in speakers.iter().enumerate() {
        if spk.embedding.is_empty() {
            continue;
        }
        let mut sv = spk.embedding.clone();
        safe_l2_normalize(&mut sv);
        for (vi, vp) in voiceprints.iter().enumerate() {
            if vp.embedding.len() != sv.len() {
                continue;
            }
            let mut vv = vp.embedding.clone();
            safe_l2_normalize(&mut vv);
            let sim: f64 = sv.iter().zip(vv.iter()).map(|(a, b)| a * b).sum();
            if sim >= threshold {
                candidates.push((sim, si, vi));
            }
        }
    }
    candidates.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut used_s = HashSet::new();
    let mut used_v = HashSet::new();
    for (_, si, vi) in candidates {
        let vp = &voiceprints[vi];
        if used_s.contains(&si) || used_v.contains(&vp.id) {
            continue;
        }
        used_s.insert(si);
        used_v.insert(vp.id.clone());
        speakers[si].voiceprint_id = Some(vp.id.clone());
        speakers[si].display_name = vp.name.clone();
        if !vp.color.trim().is_empty() {
            speakers[si].color = vp.color.clone();
        }
    }
}

/// Assign short utterance windows (`< 1.25s`) to the nearest reliable cluster centroid,
/// applying a small temporal continuity bonus for adjacent reliable turns within 1.2s.
fn assign_short_windows(
    windows: &[(f64, f64, Vec<f64>)],
    reliable_idx: &[usize],
    reliable_labels: &[usize],
    short_idx: &[usize],
) -> Vec<usize> {
    let n = windows.len();
    let mut raw_labels = vec![0usize; n];
    let mut max_cid = 0usize;
    for (&ri, &lbl) in reliable_idx.iter().zip(reliable_labels.iter()) {
        raw_labels[ri] = lbl;
        if lbl > max_cid {
            max_cid = lbl;
        }
    }

    let dim = windows[reliable_idx[0]].2.len();
    let n_clusters = max_cid + 1;
    let mut centroids = vec![vec![0.0f64; dim]; n_clusters];
    let mut counts = vec![0usize; n_clusters];
    for (&ri, &lbl) in reliable_idx.iter().zip(reliable_labels.iter()) {
        let emb = &windows[ri].2;
        if emb.len() == dim {
            for (c, &v) in centroids[lbl].iter_mut().zip(emb.iter()) {
                *c += v;
            }
            counts[lbl] += 1;
        }
    }
    for cid in 0..n_clusters {
        if counts[cid] > 0 {
            for c in &mut centroids[cid] {
                *c /= counts[cid] as f64;
            }
            safe_l2_normalize(&mut centroids[cid]);
        }
    }

    for &si in short_idx {
        let (s_start, s_end, ref emb) = windows[si];
        let mut prev_rel: Option<(f64, usize)> = None;
        let mut next_rel: Option<(f64, usize)> = None;
        for (&ri, &lbl) in reliable_idx.iter().zip(reliable_labels.iter()) {
            let (rs, re, _) = windows[ri];
            if re <= s_start {
                let gap = s_start - re;
                if prev_rel.map(|(g, _)| gap < g).unwrap_or(true) {
                    prev_rel = Some((gap, lbl));
                }
            } else if rs >= s_end {
                let gap = rs - s_end;
                if next_rel.map(|(g, _)| gap < g).unwrap_or(true) {
                    next_rel = Some((gap, lbl));
                }
            }
        }
        let adj_prev = prev_rel.filter(|(g, _)| *g <= 1.2).map(|(_, l)| l);
        let adj_next = next_rel.filter(|(g, _)| *g <= 1.2).map(|(_, l)| l);

        let mut best_cid = 0usize;
        let mut best_score = f64::INFINITY;
        for cid in 0..n_clusters {
            if counts[cid] == 0 {
                continue;
            }
            let d = if emb.len() == dim {
                cosine_distance(emb, &centroids[cid])
            } else {
                1.0
            };
            let bonus = if adj_prev == Some(cid) || adj_next == Some(cid) {
                0.04
            } else {
                0.0
            };
            let score = d - bonus;
            if score < best_score {
                best_score = score;
                best_cid = cid;
            }
        }
        raw_labels[si] = best_cid;
    }

    raw_labels
}

pub fn diarize_samples(
    samples: &[f32],
    sr: u32,
    vad: Option<&Vad>,
    speaker_model: Option<&NeuralSpeakerModel>,
    num_speakers: Option<usize>,
    max_speakers: usize,
    sensitivity: f64,
    voiceprints: &[VoiceprintInput],
) -> DiarizationResult {
    let is_neural = speaker_model.is_some();
    let duration = if sr > 0 { samples.len() as f64 / sr as f64 } else { 0.0 };
    if samples.is_empty() || duration < 0.1 {
        return DiarizationResult {
            turns: vec![DiarizedTurn {
                speaker_index: 0,
                start_sec: 0.0,
                end_sec: duration.max(0.1),
            }],
            speakers: vec![DiarizedSpeaker {
                index: 0,
                label: "SPEAKER_01".to_string(),
                display_name: "گوینده ۱".to_string(),
                color: SPEAKER_PALETTE[0].to_string(),
                embedding: vec![],
                voiceprint_id: None,
            }],
            neural: is_neural,
        };
    }

    let mut intervals = detect_speech_intervals(samples, sr, vad);
    if intervals.is_empty() {
        intervals.push((0.0, duration));
    }

    let (win_sec, hop_sec) = if is_neural { (1.8, 0.9) } else { (1.5, 0.75) };
    let windows = extract_windows(samples, sr, &intervals, speaker_model, win_sec, hop_sec);

    if windows.len() < 2 {
        let emb = if let Some((_, _, e)) = windows.first() {
            e.clone()
        } else if let Some(m) = speaker_model {
            m.extract_embedding(samples).unwrap_or_else(|_| extract_speaker_embedding(samples, sr))
        } else {
            extract_speaker_embedding(samples, sr)
        };
        let mut speakers = vec![DiarizedSpeaker {
            index: 0,
            label: "SPEAKER_01".to_string(),
            display_name: "گوینده ۱".to_string(),
            color: SPEAKER_PALETTE[0].to_string(),
            embedding: emb,
            voiceprint_id: None,
        }];
        let vp_thresh = if is_neural { 0.65 } else { 0.84 };
        match_voiceprints(&mut speakers, voiceprints, vp_thresh);
        return DiarizationResult {
            turns: vec![DiarizedTurn {
                speaker_index: 0,
                start_sec: intervals[0].0,
                end_sec: intervals[intervals.len() - 1].1,
            }],
            speakers,
            neural: is_neural,
        };
    }

    let n = windows.len();
    let mut dist = vec![vec![0.0f64; n]; n];
    let mut upper = Vec::with_capacity(n * (n - 1) / 2);
    for i in 0..n {
        for j in (i + 1)..n {
            let d = cosine_distance(&windows[i].2, &windows[j].2);
            dist[i][j] = d;
            dist[j][i] = d;
            upper.push(d);
        }
    }
    upper.sort_by(|a, b| a.total_cmp(b));
    let p90_dist = if upper.is_empty() {
        0.0
    } else {
        upper[((upper.len() - 1) as f64 * 0.90).round() as usize]
    };

    let sens = sensitivity.clamp(0.1, 0.9);
    let raw_labels: Vec<usize> = if num_speakers == Some(1) {
        vec![0usize; n]
    } else if let Some(forced_k) = num_speakers {
        agglomerative_fixed_k(&dist, forced_k.max(2).min(n))
    } else if is_neural {
        // Calibrated on WeSpeaker ResNet34-LM 256-d embeddings with full 1.8s windows:
        // same speaker avg-dist ~0.08..0.22, same-gender diff speaker ~0.32..0.46, cross-gender ~0.80+
        let threshold = 0.36 - (sens - 0.5) * 0.20; // ~0.28 .. 0.44 (default 0.36)
        let max_c = max_speakers.clamp(2, 12);
        let mut reliable_idx = Vec::new();
        let mut short_idx = Vec::new();
        for (idx, &(s_sec, e_sec, _)) in windows.iter().enumerate() {
            if e_sec - s_sec >= 1.25 {
                reliable_idx.push(idx);
            } else {
                short_idx.push(idx);
            }
        }
        if reliable_idx.len() >= 2 && !short_idx.is_empty() {
            let rn = reliable_idx.len();
            let mut r_dist = vec![vec![0.0f64; rn]; rn];
            for i in 0..rn {
                for j in (i + 1)..rn {
                    let d = dist[reliable_idx[i]][reliable_idx[j]];
                    r_dist[i][j] = d;
                    r_dist[j][i] = d;
                }
            }
            let r_labels = agglomerative_threshold(&r_dist, threshold, max_c);
            assign_short_windows(&windows, &reliable_idx, &r_labels, &short_idx)
        } else {
            agglomerative_threshold(&dist, threshold, max_c)
        }
    } else {
        // Legacy 69-d acoustic fallback
        let single_speaker_threshold = 0.14 - (sens - 0.5) * 0.14;
        if p90_dist < single_speaker_threshold {
            vec![0usize; n]
        } else {
            let max_k = max_speakers.min(n - 1).min(8).max(2);
            let mut best_score = -1.0f64;
            let mut best_labels: Option<Vec<usize>> = None;
            for k in 2..=max_k {
                let cand = agglomerative_fixed_k(&dist, k);
                let uniq: HashSet<usize> = cand.iter().copied().collect();
                if uniq.len() < 2 {
                    continue;
                }
                let mut adjusted = silhouette_score(&dist, &cand) - 0.025 * (k - 2) as f64;
                let mut counts: HashMap<usize, usize> = HashMap::new();
                for &l in &cand {
                    *counts.entry(l).or_insert(0) += 1;
                }
                if n >= 8 && counts.values().copied().min().unwrap_or(0) == 1 {
                    adjusted -= 0.08;
                }
                if adjusted > best_score {
                    best_score = adjusted;
                    best_labels = Some(cand);
                }
            }
            best_labels.unwrap_or_else(|| vec![0usize; n])
        }
    };

    let smoothed = smooth_labels(&raw_labels, 1);

    // Relabel speakers in order of first appearance
    let mut order_map: HashMap<usize, usize> = HashMap::new();
    let mut remapped = Vec::with_capacity(n);
    for lbl in smoothed {
        let next_id = order_map.len();
        let mapped = *order_map.entry(lbl).or_insert(next_id);
        remapped.push(mapped);
    }

    // Merge contiguous/nearby turns
    let mut turns: Vec<DiarizedTurn> = Vec::new();
    for (&(mut s_sec, e_sec, _), &spk_idx) in windows.iter().zip(remapped.iter()) {
        if let Some(last) = turns.last_mut() {
            if last.speaker_index == spk_idx && s_sec - last.end_sec < 0.65 {
                last.end_sec = last.end_sec.max(e_sec);
                continue;
            }
            if s_sec < last.end_sec {
                let mid = (last.end_sec + s_sec) / 2.0;
                last.end_sec = mid.max(last.start_sec + 0.05);
                s_sec = mid.min(e_sec - 0.05);
            }
        }
        turns.push(DiarizedTurn {
            speaker_index: spk_idx,
            start_sec: s_sec,
            end_sec: e_sec,
        });
    }

    let dim = windows[0].2.len().max(EMBEDDING_DIM);
    let n_speakers = remapped.iter().copied().max().unwrap_or(0) + 1;
    let mut speakers = Vec::with_capacity(n_speakers);
    for idx in 0..n_speakers {
        let mut centroid = vec![0.0f64; dim];
        let mut count = 0usize;
        for ((_, _, emb), &lbl) in windows.iter().zip(remapped.iter()) {
            if lbl == idx && emb.len() == dim {
                for (c, &v) in centroid.iter_mut().zip(emb.iter()) {
                    *c += v;
                }
                count += 1;
            }
        }
        if count > 0 {
            for c in &mut centroid {
                *c /= count as f64;
            }
            safe_l2_normalize(&mut centroid);
        }
        speakers.push(DiarizedSpeaker {
            index: idx,
            label: format!("SPEAKER_{:02}", idx + 1),
            display_name: format!("گوینده {}", to_persian_digits(idx + 1)),
            color: SPEAKER_PALETTE[idx % SPEAKER_PALETTE.len()].to_string(),
            embedding: centroid,
            voiceprint_id: None,
        });
    }

    let vp_thresh = if is_neural { 0.65 } else { 0.84 };
    match_voiceprints(&mut speakers, voiceprints, vp_thresh);
    DiarizationResult {
        turns,
        speakers,
        neural: is_neural,
    }
}

pub fn extract_voiceprint(
    samples: &[f32],
    sr: u32,
    vad: Option<&Vad>,
    speaker_model: Option<&NeuralSpeakerModel>,
) -> Result<Vec<f64>, String> {
    if samples.is_empty() {
        return Err("Audio file is empty.".to_string());
    }
    let mut intervals = detect_speech_intervals(samples, sr, vad);
    if intervals.is_empty() {
        intervals.push((0.0, samples.len() as f64 / sr as f64));
    }
    let (win_sec, hop_sec) = if speaker_model.is_some() { (1.8, 0.9) } else { (1.5, 0.75) };
    let windows = extract_windows(samples, sr, &intervals, speaker_model, win_sec, hop_sec);
    let mut emb = if windows.is_empty() {
        if let Some(m) = speaker_model {
            m.extract_embedding(samples).unwrap_or_else(|_| extract_speaker_embedding(samples, sr))
        } else {
            extract_speaker_embedding(samples, sr)
        }
    } else {
        let dim = windows[0].2.len();
        let mut avg = vec![0.0f64; dim];
        let mut count = 0usize;
        for (_, _, w) in &windows {
            if w.len() == dim {
                for (a, &v) in avg.iter_mut().zip(w.iter()) {
                    *a += v;
                }
                count += 1;
            }
        }
        if count > 0 {
            for a in &mut avg {
                *a /= count as f64;
            }
        }
        safe_l2_normalize(&mut avg);
        avg
    };
    safe_l2_normalize(&mut emb);
    if vec_norm(&emb) < 1e-6 {
        return Err("Could not extract speech features from audio.".to_string());
    }
    Ok(emb)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_noisy_utterance_attaches_to_nearest_reliable_cluster() {
        let windows = vec![
            (0.0, 2.0, vec![1.0, 0.0, 0.0, 0.0]),
            (2.2, 2.8, vec![0.75, 0.05, 0.65, 0.0]), // short noisy greeting near speaker 0
            (3.2, 5.2, vec![0.0, 1.0, 0.0, 0.0]),
            (5.5, 6.0, vec![0.0, 0.72, 0.0, 0.69]), // short noisy interjection near speaker 1
        ];
        let reliable_idx = vec![0usize, 2usize];
        let reliable_labels = vec![0usize, 1usize];
        let short_idx = vec![1usize, 3usize];

        let labels = assign_short_windows(&windows, &reliable_idx, &reliable_labels, &short_idx);
        assert_eq!(labels, vec![0, 0, 1, 1]);
    }
}
