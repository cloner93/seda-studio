from __future__ import annotations

from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

import librosa
import numpy as np
from scipy.spatial.distance import cdist
from sklearn.cluster import AgglomerativeClustering
from sklearn.metrics import silhouette_score

from app.config import SPEAKER_PALETTE
from app.services.audio import load_wav_mono


@dataclass
class DiarizedTurn:
    speaker_index: int
    start_sec: float
    end_sec: float


@dataclass
class DiarizedSpeaker:
    index: int
    label: str
    display_name: str
    color: str
    embedding: list[float] = field(default_factory=list)
    voiceprint_id: str | None = None


@dataclass
class DiarizationResult:
    turns: list[DiarizedTurn]
    speakers: list[DiarizedSpeaker]


def _safe_l2_normalize(vec: np.ndarray) -> np.ndarray:
    vec = np.nan_to_num(vec.astype(np.float64), nan=0.0, posinf=0.0, neginf=0.0)
    norm = float(np.linalg.norm(vec))
    if norm < 1e-9:
        return vec
    return vec / norm


def detect_speech_intervals(
    y: np.ndarray,
    sr: int,
    frame_ms: float = 25.0,
    hop_ms: float = 10.0,
    min_speech_sec: float = 0.25,
    bridge_gap_sec: float = 0.35,
) -> list[tuple[float, float]]:
    """Adaptive RMS + spectral energy VAD that extracts active speech regions."""
    if y.size == 0:
        return []

    duration = y.size / float(sr)
    frame_length = max(256, int(sr * frame_ms / 1000.0))
    hop_length = max(128, int(sr * hop_ms / 1000.0))

    if y.size < frame_length:
        peak = float(np.max(np.abs(y)))
        return [(0.0, duration)] if peak > 1e-3 else []

    rms = librosa.feature.rms(y=y, frame_length=frame_length, hop_length=hop_length)[0]
    if rms.size == 0 or float(np.max(rms)) < 1e-4:
        return []

    noise_floor = float(np.percentile(rms, 15))
    peak_rms = float(np.percentile(rms, 95))
    threshold = max(noise_floor * 2.2, peak_rms * 0.12, 0.004)

    active = rms >= threshold
    raw_intervals: list[tuple[float, float]] = []
    in_speech = False
    start_idx = 0

    for idx, is_active in enumerate(active):
        if is_active and not in_speech:
            in_speech = True
            start_idx = idx
        elif not is_active and in_speech:
            in_speech = False
            s_sec = (start_idx * hop_length) / float(sr)
            e_sec = min(duration, (idx * hop_length + frame_length) / float(sr))
            raw_intervals.append((s_sec, e_sec))

    if in_speech:
        s_sec = (start_idx * hop_length) / float(sr)
        raw_intervals.append((s_sec, duration))

    if not raw_intervals:
        return [(0.0, duration)]

    # Bridge short gaps inside natural speech pauses
    merged: list[tuple[float, float]] = [raw_intervals[0]]
    for s_sec, e_sec in raw_intervals[1:]:
        prev_s, prev_e = merged[-1]
        if s_sec - prev_e <= bridge_gap_sec:
            merged[-1] = (prev_s, max(prev_e, e_sec))
        else:
            merged.append((s_sec, e_sec))

    filtered = [(s, e) for s, e in merged if (e - s) >= min_speech_sec]
    if not filtered:
        # Keep the loudest/longest interval if speech was very brief
        longest = max(merged, key=lambda it: it[1] - it[0])
        return [longest]
    return filtered


def extract_speaker_embedding(audio_chunk: np.ndarray, sr: int = 16000) -> np.ndarray:
    """
    Extract an L2-normalized vocal-tract acoustic embedding combining:
    - 20 MFCC means + 20 MFCC stds (excluding c0 energy dominance by scaling down)
    - 13 delta-MFCC means
    - Pitch statistics (F0 median, IQR, voiced ratio) via YIN
    - Spectral shape (centroid, bandwidth, rolloff, flatness)
    - 6 log-mel band energy ratios
    """
    y = np.asarray(audio_chunk, dtype=np.float32)
    y = np.nan_to_num(y, nan=0.0, posinf=0.0, neginf=0.0)

    # Normalize chunk energy so loudness differences don't masquerade as different speakers
    rms = float(np.sqrt(np.mean(y**2))) if y.size else 0.0
    if rms < 1e-5 or y.size < 512:
        return np.zeros(69, dtype=np.float64)
    y = y / max(rms, 1e-4)
    y = np.clip(y, -10.0, 10.0)

    # Pad very short chunks so delta/fft calls never crash
    min_samples = max(2048, int(sr * 0.25))
    if y.size < min_samples:
        y = np.pad(y, (0, min_samples - y.size))

    n_fft = 512
    hop_length = 160

    mfcc = librosa.feature.mfcc(y=y, sr=sr, n_mfcc=20, n_fft=n_fft, hop_length=hop_length)
    mfcc_mean = np.mean(mfcc, axis=1)
    mfcc_std = np.std(mfcc, axis=1)
    # Dampen c0 (loudness proxy) and emphasize vocal-tract formants (c1..c19)
    mfcc_mean[0] *= 0.15
    mfcc_std[0] *= 0.15
    mfcc_mean_scaled = mfcc_mean / 45.0
    mfcc_std_scaled = mfcc_std / 30.0

    # Delta MFCC
    if mfcc.shape[1] >= 9:
        delta = librosa.feature.delta(mfcc[:13], width=9)
        delta_mean = np.mean(delta, axis=1) / 15.0
    elif mfcc.shape[1] >= 3:
        w = mfcc.shape[1] if mfcc.shape[1] % 2 == 1 else mfcc.shape[1] - 1
        delta = librosa.feature.delta(mfcc[:13], width=max(3, w))
        delta_mean = np.mean(delta, axis=1) / 15.0
    else:
        delta_mean = np.zeros(13, dtype=np.float64)

    # Pitch (F0) via YIN
    try:
        f0 = librosa.yin(y, fmin=65, fmax=420, sr=sr, frame_length=1024, hop_length=256)
        valid_f0 = f0[np.isfinite(f0) & (f0 > 68) & (f0 < 410)]
        if valid_f0.size >= 3:
            f0_med = float(np.median(valid_f0))
            f0_iqr = float(np.percentile(valid_f0, 75) - np.percentile(valid_f0, 25))
            voiced_ratio = float(valid_f0.size) / max(1.0, float(f0.size))
            # Express pitch in semitones relative to 110 Hz so perceptual distance matches
            f0_med_feat = np.log2(max(f0_med, 65.0) / 110.0) * 1.4
            f0_iqr_feat = min(f0_iqr / 120.0, 2.0) * 0.4
        else:
            f0_med_feat = 0.0
            f0_iqr_feat = 0.0
            voiced_ratio = 0.0
    except Exception:
        f0_med_feat = 0.0
        f0_iqr_feat = 0.0
        voiced_ratio = 0.0

    # Spectral shape
    nyq = sr / 2.0
    centroid = float(np.mean(librosa.feature.spectral_centroid(y=y, sr=sr, n_fft=n_fft, hop_length=hop_length))) / nyq
    bandwidth = float(np.mean(librosa.feature.spectral_bandwidth(y=y, sr=sr, n_fft=n_fft, hop_length=hop_length))) / nyq
    rolloff = float(np.mean(librosa.feature.spectral_rolloff(y=y, sr=sr, n_fft=n_fft, hop_length=hop_length))) / nyq
    flatness = float(np.mean(librosa.feature.spectral_flatness(y=y, n_fft=n_fft, hop_length=hop_length)))

    # 6 log-mel band energy ratios
    mel = librosa.feature.melspectrogram(y=y, sr=sr, n_fft=n_fft, hop_length=hop_length, n_mels=24, fmin=60, fmax=7600)
    log_mel = np.log1p(mel)
    band_means = np.mean(log_mel, axis=1)
    bands_6 = np.array([float(np.mean(band_means[i * 4 : (i + 1) * 4])) for i in range(6)], dtype=np.float64)
    band_sum = float(np.sum(np.abs(bands_6))) + 1e-6
    bands_6 = (bands_6 / band_sum) * 2.5

    vec = np.concatenate(
        [
            mfcc_mean_scaled * 1.15,  # 20
            mfcc_std_scaled * 0.55,   # 20
            delta_mean * 0.45,        # 13
            np.array(
                [
                    f0_med_feat,      # pitch identity (strong speaker cue)
                    f0_iqr_feat,
                    voiced_ratio * 0.4,
                    centroid * 1.6,
                    bandwidth * 1.2,
                    rolloff * 1.2,
                    flatness * 0.8,
                ],
                dtype=np.float64,
            ),                        # 7 -> total 60
            bands_6 * 0.9,            # 6 -> total 66
            np.array([f0_med_feat * 0.8, centroid * 0.8, mfcc_mean_scaled[1] * 0.8], dtype=np.float64),  # 3 -> 69
        ]
    )
    return _safe_l2_normalize(vec)


def _extract_windows(
    y: np.ndarray,
    sr: int,
    intervals: list[tuple[float, float]],
    win_sec: float = 1.5,
    hop_sec: float = 0.75,
) -> list[tuple[float, float, np.ndarray]]:
    windows: list[tuple[float, float, np.ndarray]] = []
    for start_s, end_s in intervals:
        dur = end_s - start_s
        if dur <= win_sec * 1.1:
            s_idx = max(0, int(start_s * sr))
            e_idx = min(y.size, int(end_s * sr))
            emb = extract_speaker_embedding(y[s_idx:e_idx], sr)
            if np.linalg.norm(emb) > 1e-6:
                windows.append((start_s, end_s, emb))
        else:
            t = start_s
            while t + 0.55 < end_s:
                w_end = min(end_s, t + win_sec)
                s_idx = max(0, int(t * sr))
                e_idx = min(y.size, int(w_end * sr))
                emb = extract_speaker_embedding(y[s_idx:e_idx], sr)
                if np.linalg.norm(emb) > 1e-6:
                    windows.append((t, w_end, emb))
                if w_end >= end_s:
                    break
                t += hop_sec
    return windows


def _smooth_labels(labels: list[int], radius: int = 1) -> list[int]:
    if len(labels) < 3:
        return labels
    smoothed = list(labels)
    for i in range(len(labels)):
        lo = max(0, i - radius)
        hi = min(len(labels), i + radius + 1)
        window = labels[lo:hi]
        counts: dict[int, int] = {}
        for lbl in window:
            counts[lbl] = counts.get(lbl, 0) + 1
        # Keep original label on ties
        best_lbl = labels[i]
        best_count = counts.get(best_lbl, 0)
        for lbl, cnt in counts.items():
            if cnt > best_count:
                best_lbl = lbl
                best_count = cnt
        smoothed[i] = best_lbl
    return smoothed


def _match_voiceprints(
    speakers: list[DiarizedSpeaker],
    voiceprints: list[dict[str, Any]],
    similarity_threshold: float = 0.84,
) -> None:
    if not speakers or not voiceprints:
        return

    candidates: list[tuple[float, int, dict[str, Any]]] = []
    for spk_idx, spk in enumerate(speakers):
        if not spk.embedding:
            continue
        spk_vec = _safe_l2_normalize(np.array(spk.embedding, dtype=np.float64))
        for vp in voiceprints:
            vp_raw = vp.get("embedding")
            if not vp_raw:
                continue
            vp_vec = _safe_l2_normalize(np.array(vp_raw, dtype=np.float64))
            if vp_vec.shape != spk_vec.shape:
                continue
            sim = float(np.dot(spk_vec, vp_vec))
            if sim >= similarity_threshold:
                candidates.append((sim, spk_idx, vp))

    # Greedy 1-to-1 best match
    candidates.sort(key=lambda item: item[0], reverse=True)
    used_speakers: set[int] = set()
    used_vps: set[str] = set()
    for _, spk_idx, vp in candidates:
        vp_id = str(vp["id"])
        if spk_idx in used_speakers or vp_id in used_vps:
            continue
        used_speakers.add(spk_idx)
        used_vps.add(vp_id)
        speakers[spk_idx].voiceprint_id = vp_id
        speakers[spk_idx].display_name = str(vp["name"])
        if vp.get("color"):
            speakers[spk_idx].color = str(vp["color"])


def diarize_audio(
    wav_path: Path,
    num_speakers: int | None = None,
    max_speakers: int = 8,
    sensitivity: float = 0.5,
    voiceprints: list[dict[str, Any]] | None = None,
) -> DiarizationResult:
    """
    Offline speaker diarization with adaptive VAD, sliding acoustic embeddings,
    single-speaker variance gate, silhouette-selected Agglomerative Clustering,
    temporal smoothing, and optional voiceprint recognition.
    """
    y, sr = load_wav_mono(wav_path)
    duration = y.size / float(sr) if sr else 0.0
    if y.size == 0 or duration < 0.1:
        return DiarizationResult(
            turns=[DiarizedTurn(speaker_index=0, start_sec=0.0, end_sec=max(duration, 0.1))],
            speakers=[
                DiarizedSpeaker(
                    index=0,
                    label="SPEAKER_01",
                    display_name="گوینده ۱",
                    color=SPEAKER_PALETTE[0],
                    embedding=[],
                )
            ],
        )

    intervals = detect_speech_intervals(y, sr)
    if not intervals:
        intervals = [(0.0, duration)]

    windows = _extract_windows(y, sr, intervals)
    if len(windows) < 2:
        emb = windows[0][2].tolist() if windows else extract_speaker_embedding(y, sr).tolist()
        speaker = DiarizedSpeaker(
            index=0,
            label="SPEAKER_01",
            display_name="گوینده ۱",
            color=SPEAKER_PALETTE[0],
            embedding=emb,
        )
        speakers = [speaker]
        if voiceprints:
            _match_voiceprints(speakers, voiceprints)
        return DiarizationResult(
            turns=[DiarizedTurn(speaker_index=0, start_sec=intervals[0][0], end_sec=intervals[-1][1])],
            speakers=speakers,
        )

    embeddings = np.vstack([w[2] for w in windows])
    n_windows = embeddings.shape[0]
    dist_matrix = np.clip(cdist(embeddings, embeddings, metric="cosine"), 0.0, 2.0)

    # Single-speaker gate when speaker count is auto
    upper_tri = dist_matrix[np.triu_indices(n_windows, k=1)]
    p90_dist = float(np.percentile(upper_tri, 90)) if upper_tri.size else 0.0
    # Higher sensitivity => lower threshold => easier to split speakers
    sensitivity = float(np.clip(sensitivity, 0.1, 0.9))
    single_speaker_threshold = 0.18 - (sensitivity - 0.5) * 0.18  # range ~0.108 .. 0.252

    if num_speakers == 1 or (num_speakers is None and p90_dist < single_speaker_threshold):
        labels = [0] * n_windows
    else:
        if num_speakers is not None:
            best_k = max(2, min(int(num_speakers), n_windows))
            clustering = AgglomerativeClustering(
                n_clusters=best_k,
                metric="precomputed",
                linkage="average",
            )
            labels = clustering.fit_predict(dist_matrix).tolist()
        else:
            max_k = max(2, min(int(max_speakers), n_windows - 1, 8))
            best_k = 2
            best_score = -1.0
            best_labels: list[int] | None = None

            for k in range(2, max_k + 1):
                clustering = AgglomerativeClustering(
                    n_clusters=k,
                    metric="precomputed",
                    linkage="average",
                )
                cand = clustering.fit_predict(dist_matrix)
                if len(set(cand)) < 2:
                    continue
                try:
                    sil = float(silhouette_score(dist_matrix, cand, metric="precomputed"))
                except Exception:
                    continue
                # Mild parsimony penalty so we don't over-split into tiny noisy clusters
                adjusted = sil - 0.025 * (k - 2)
                # Penalize degenerate single-window clusters slightly
                counts = np.bincount(cand)
                if int(np.min(counts)) == 1 and n_windows >= 8:
                    adjusted -= 0.08
                if adjusted > best_score:
                    best_score = adjusted
                    best_k = k
                    best_labels = cand.tolist()

            if best_labels is None:
                labels = [0] * n_windows
            else:
                labels = best_labels

    # Smooth isolated single-window flips
    labels = _smooth_labels(labels, radius=1)

    # Relabel speakers in order of first appearance
    order_map: dict[int, int] = {}
    remapped: list[int] = []
    for lbl in labels:
        if lbl not in order_map:
            order_map[lbl] = len(order_map)
        remapped.append(order_map[lbl])

    # Build turns by merging overlapping/adjacent same-speaker windows
    raw_turns: list[DiarizedTurn] = []
    for (s_sec, e_sec, _), spk_idx in zip(windows, remapped):
        if raw_turns and raw_turns[-1].speaker_index == spk_idx and s_sec - raw_turns[-1].end_sec < 0.65:
            raw_turns[-1].end_sec = max(raw_turns[-1].end_sec, e_sec)
        else:
            # Trim overlap at midpoint when speaker switches
            if raw_turns and s_sec < raw_turns[-1].end_sec:
                mid = (raw_turns[-1].end_sec + s_sec) / 2.0
                raw_turns[-1].end_sec = max(raw_turns[-1].start_sec + 0.05, mid)
                s_sec = min(e_sec - 0.05, mid)
            raw_turns.append(DiarizedTurn(speaker_index=spk_idx, start_sec=s_sec, end_sec=e_sec))

    # Compute L2-normalized centroid embedding for each speaker
    n_speakers = max(remapped) + 1
    speakers: list[DiarizedSpeaker] = []
    for idx in range(n_speakers):
        spk_embs = [emb for (_, _, emb), lbl in zip(windows, remapped) if lbl == idx]
        centroid = _safe_l2_normalize(np.mean(np.vstack(spk_embs), axis=0)) if spk_embs else np.zeros(69)
        fa_digits = "۰۱۲۳۴۵۶۷۸۹"
        num_str = str(idx + 1).translate(str.maketrans("0123456789", fa_digits))
        speakers.append(
            DiarizedSpeaker(
                index=idx,
                label=f"SPEAKER_{idx + 1:02d}",
                display_name=f"گوینده {num_str}",
                color=SPEAKER_PALETTE[idx % len(SPEAKER_PALETTE)],
                embedding=centroid.tolist(),
            )
        )

    if voiceprints:
        _match_voiceprints(speakers, voiceprints)

    return DiarizationResult(turns=raw_turns, speakers=speakers)


def extract_voiceprint_from_wav(wav_path: Path) -> list[float]:
    """Extract a clean voiceprint embedding from an enrollment audio clip."""
    y, sr = load_wav_mono(wav_path)
    if y.size == 0:
        raise ValueError("Audio file is empty.")
    intervals = detect_speech_intervals(y, sr)
    if not intervals:
        intervals = [(0.0, y.size / float(sr))]
    windows = _extract_windows(y, sr, intervals, win_sec=1.5, hop_sec=0.75)
    if not windows:
        emb = extract_speaker_embedding(y, sr)
    else:
        emb = _safe_l2_normalize(np.mean(np.vstack([w[2] for w in windows]), axis=0))
    if np.linalg.norm(emb) < 1e-6:
        raise ValueError("Could not extract speech features from audio.")
    return emb.tolist()
