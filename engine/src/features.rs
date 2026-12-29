use std::f64::consts::PI;

use rustfft::{FftPlanner, num_complex::Complex};

pub const EMBEDDING_DIM: usize = 69;

const N_FFT: usize = 512;
const HOP: usize = 160;
const N_BINS: usize = N_FFT / 2 + 1;
const N_MELS: usize = 40;
const N_MFCC: usize = 20;

#[inline]
pub fn safe_l2_normalize(vec: &mut [f64]) {
    let mut sum_sq = 0.0f64;
    for v in vec.iter_mut() {
        if !v.is_finite() {
            *v = 0.0;
        }
        sum_sq += (*v) * (*v);
    }
    let norm = sum_sq.sqrt();
    if norm > 1e-9 {
        for v in vec.iter_mut() {
            *v /= norm;
        }
    }
}

#[inline]
fn hz_to_mel(hz: f64) -> f64 {
    2595.0 * (1.0 + hz / 700.0).log10()
}

#[inline]
fn mel_to_hz(mel: f64) -> f64 {
    700.0 * (10.0f64.powf(mel / 2595.0) - 1.0)
}

fn build_mel_filterbank(sr: u32, n_mels: usize, fmin: f64, fmax: f64) -> Vec<Vec<f64>> {
    let min_mel = hz_to_mel(fmin);
    let max_mel = hz_to_mel(fmax);
    let mut mel_pts = Vec::with_capacity(n_mels + 2);
    for i in 0..=(n_mels + 1) {
        mel_pts.push(mel_to_hz(min_mel + (max_mel - min_mel) * (i as f64 / (n_mels + 1) as f64)));
    }
    let bin_freqs: Vec<f64> = (0..N_BINS)
        .map(|k| (sr as f64 * k as f64) / N_FFT as f64)
        .collect();

    let mut bank = vec![vec![0.0f64; N_BINS]; n_mels];
    for m in 0..n_mels {
        let f_left = mel_pts[m];
        let f_center = mel_pts[m + 1];
        let f_right = mel_pts[m + 2];
        for (k, &f) in bin_freqs.iter().enumerate() {
            if f >= f_left && f <= f_center && (f_center - f_left) > 1e-9 {
                bank[m][k] = (f - f_left) / (f_center - f_left);
            } else if f > f_center && f <= f_right && (f_right - f_center) > 1e-9 {
                bank[m][k] = (f_right - f) / (f_right - f_center);
            }
        }
    }
    bank
}

fn build_dct_matrix(n_mfcc: usize, n_mels: usize) -> Vec<Vec<f64>> {
    let scale0 = (1.0 / n_mels as f64).sqrt();
    let scale = (2.0 / n_mels as f64).sqrt();
    (0..n_mfcc)
        .map(|c| {
            let s = if c == 0 { scale0 } else { scale };
            (0..n_mels)
                .map(|m| s * (PI * c as f64 * (m as f64 + 0.5) / n_mels as f64).cos())
                .collect()
        })
        .collect()
}

/// Fast pure-Rust YIN pitch estimator returning (f0_median_feat, f0_iqr_feat, voiced_ratio).
pub fn estimate_pitch_features(y: &[f32], sr: u32) -> (f64, f64, f64) {
    let frame_len = 1024usize;
    let hop = 256usize;
    if y.len() < frame_len {
        return (0.0, 0.0, 0.0);
    }
    let tau_min = (sr as f64 / 420.0).floor().max(2.0) as usize;
    let tau_max = (sr as f64 / 65.0).ceil().min((frame_len / 2) as f64) as usize;
    let threshold = 0.15f64;

    let mut f0_voiced: Vec<f64> = Vec::new();
    let mut total_frames = 0usize;
    let mut d = vec![0.0f64; tau_max + 1];
    let mut cmnd = vec![0.0f64; tau_max + 1];

    let mut pos = 0usize;
    while pos + frame_len <= y.len() {
        total_frames += 1;
        let frame = &y[pos..pos + frame_len];
        let win = frame_len - tau_max;

        // Difference function
        d[0] = 0.0;
        for tau in 1..=tau_max {
            let mut sum = 0.0f64;
            for j in 0..win {
                let diff = frame[j] as f64 - frame[j + tau] as f64;
                sum += diff * diff;
            }
            d[tau] = sum;
        }

        // Cumulative mean normalized difference
        cmnd[0] = 1.0;
        let mut running = 0.0f64;
        for tau in 1..=tau_max {
            running += d[tau];
            cmnd[tau] = if running > 1e-12 {
                d[tau] * tau as f64 / running
            } else {
                1.0
            };
        }

        // Absolute threshold search
        let mut found_tau: Option<usize> = None;
        let mut tau = tau_min;
        while tau <= tau_max {
            if cmnd[tau] < threshold {
                while tau + 1 <= tau_max && cmnd[tau + 1] < cmnd[tau] {
                    tau += 1;
                }
                found_tau = Some(tau);
                break;
            }
            tau += 1;
        }

        if let Some(best) = found_tau {
            // Parabolic interpolation for sub-sample precision
            let refined = if best > 1 && best < tau_max {
                let s0 = cmnd[best - 1];
                let s1 = cmnd[best];
                let s2 = cmnd[best + 1];
                let denom = 2.0 * (2.0 * s1 - s2 - s0);
                if denom.abs() > 1e-9 {
                    best as f64 + (s2 - s0) / denom
                } else {
                    best as f64
                }
            } else {
                best as f64
            };
            let f0 = sr as f64 / refined;
            if f0.is_finite() && f0 > 68.0 && f0 < 410.0 {
                f0_voiced.push(f0);
            }
        }
        pos += hop;
    }

    if f0_voiced.len() < 3 || total_frames == 0 {
        return (0.0, 0.0, 0.0);
    }

    f0_voiced.sort_by(|a, b| a.total_cmp(b));
    let n = f0_voiced.len();
    let f0_med = f0_voiced[n / 2];
    let p25 = f0_voiced[((n - 1) as f64 * 0.25).round() as usize];
    let p75 = f0_voiced[((n - 1) as f64 * 0.75).round() as usize];
    let iqr = (p75 - p25).max(0.0);
    let voiced_ratio = n as f64 / total_frames as f64;

    let f0_med_feat = (f0_med.max(65.0) / 110.0).log2() * 1.4;
    let f0_iqr_feat = (iqr / 120.0).min(2.0) * 0.4;
    (f0_med_feat, f0_iqr_feat, voiced_ratio)
}

/// Extract an L2-normalized 69-d vocal-tract acoustic embedding in pure Rust:
/// - 20 MFCC means + 20 MFCC stds (c0 damped)
/// - 13 delta-MFCC means
/// - 3 pitch features (YIN F0 median semitones, IQR, voiced ratio)
/// - 4 spectral shape features (centroid, bandwidth, rolloff, flatness)
/// - 6 log-mel band energy ratios
/// - 3 weighted identity anchors (pitch, centroid, MFCC1)
pub fn extract_speaker_embedding(audio_chunk: &[f32], sr: u32) -> Vec<f64> {
    if audio_chunk.len() < 512 {
        return vec![0.0; EMBEDDING_DIM];
    }

    let rms = (audio_chunk.iter().map(|&v| (v as f64) * (v as f64)).sum::<f64>()
        / audio_chunk.len() as f64)
        .sqrt();
    if !rms.is_finite() || rms < 1e-5 {
        return vec![0.0; EMBEDDING_DIM];
    }

    // RMS normalize & mild pre-emphasis to sharpen vocal-tract formants
    let min_len = ((sr as f64 * 0.25) as usize).max(2048);
    let scale = 1.0 / rms.max(1e-4);
    let mut y = Vec::with_capacity(audio_chunk.len().max(min_len));
    for &s in audio_chunk {
        let v = if s.is_finite() { (s as f64 * scale).clamp(-10.0, 10.0) } else { 0.0 };
        y.push(v as f32);
    }
    if y.len() < min_len {
        y.resize(min_len, 0.0);
    }

    let (f0_med_feat, f0_iqr_feat, voiced_ratio) = estimate_pitch_features(&y, sr);

    // Build FFT & filterbank
    let mut planner = FftPlanner::<f64>::new();
    let fft = planner.plan_fft_forward(N_FFT);
    let hann: Vec<f64> = (0..N_FFT)
        .map(|n| 0.5 * (1.0 - (2.0 * PI * n as f64 / (N_FFT - 1) as f64).cos()))
        .collect();
    let mel_bank = build_mel_filterbank(sr, N_MELS, 60.0, (sr as f64 / 2.0 - 200.0).min(7600.0));
    let dct = build_dct_matrix(N_MFCC, N_MELS);
    let bin_freqs: Vec<f64> = (0..N_BINS)
        .map(|k| (sr as f64 * k as f64) / N_FFT as f64)
        .collect();

    let mut mfcc_frames: Vec<[f64; N_MFCC]> = Vec::new();
    let mut band_acc = [0.0f64; 6];
    let mut centroid_acc = 0.0f64;
    let mut bw_acc = 0.0f64;
    let mut rolloff_acc = 0.0f64;
    let mut flatness_acc = 0.0f64;
    let mut buf = vec![Complex::new(0.0, 0.0); N_FFT];
    let mut mag = vec![0.0f64; N_BINS];
    let mut power = vec![0.0f64; N_BINS];
    let mut log_mel = [0.0f64; N_MELS];

    let mut pos = 0usize;
    while pos + N_FFT <= y.len() {
        for i in 0..N_FFT {
            let cur = y[pos + i] as f64;
            let prev = if pos + i > 0 { y[pos + i - 1] as f64 } else { 0.0 };
            let pre = cur - 0.97 * prev;
            buf[i] = Complex::new(pre * hann[i], 0.0);
        }
        fft.process(&mut buf);

        let mut mag_sum = 0.0f64;
        let mut pow_sum = 0.0f64;
        let mut log_mag_sum = 0.0f64;
        for k in 0..N_BINS {
            let re = buf[k].re;
            let im = buf[k].im;
            let p = re * re + im * im;
            let m = p.sqrt();
            power[k] = p;
            mag[k] = m;
            mag_sum += m;
            pow_sum += p;
            log_mag_sum += (m + 1e-10).ln();
        }

        // Spectral shape
        let nyq = sr as f64 / 2.0;
        let cent = if mag_sum > 1e-10 {
            bin_freqs.iter().zip(mag.iter()).map(|(f, m)| f * m).sum::<f64>() / mag_sum
        } else {
            0.0
        };
        let bw = if mag_sum > 1e-10 {
            (bin_freqs
                .iter()
                .zip(mag.iter())
                .map(|(f, m)| (f - cent).powi(2) * m)
                .sum::<f64>()
                / mag_sum)
                .sqrt()
        } else {
            0.0
        };
        let target_pow = 0.85 * pow_sum;
        let mut cum_pow = 0.0f64;
        let mut roll = 0.0f64;
        for k in 0..N_BINS {
            cum_pow += power[k];
            if cum_pow >= target_pow {
                roll = bin_freqs[k];
                break;
            }
        }
        let arith_mean = (mag_sum / N_BINS as f64).max(1e-10);
        let geom_mean = (log_mag_sum / N_BINS as f64).exp();
        let flat = (geom_mean / arith_mean).clamp(0.0, 1.0);

        centroid_acc += cent / nyq;
        bw_acc += bw / nyq;
        rolloff_acc += roll / nyq;
        flatness_acc += flat;

        // Mel energies -> log -> DCT MFCC
        for m in 0..N_MELS {
            let mut e = 0.0f64;
            for k in 0..N_BINS {
                let w = mel_bank[m][k];
                if w > 0.0 {
                    e += w * power[k];
                }
            }
            log_mel[m] = (e + 1e-8).ln();
        }
        for b in 0..6 {
            let s = b * (N_MELS / 6);
            let e = ((b + 1) * (N_MELS / 6)).min(N_MELS);
            let avg = log_mel[s..e].iter().sum::<f64>() / (e - s).max(1) as f64;
            band_acc[b] += avg.max(-10.0) + 10.0;
        }

        let mut mfcc = [0.0f64; N_MFCC];
        for c in 0..N_MFCC {
            let mut acc = 0.0f64;
            for m in 0..N_MELS {
                acc += dct[c][m] * log_mel[m];
            }
            mfcc[c] = acc;
        }
        mfcc_frames.push(mfcc);
        pos += HOP;
    }

    let n_frames = mfcc_frames.len();
    if n_frames == 0 {
        return vec![0.0; EMBEDDING_DIM];
    }

    let mut mfcc_mean = [0.0f64; N_MFCC];
    for f in &mfcc_frames {
        for c in 0..N_MFCC {
            mfcc_mean[c] += f[c];
        }
    }
    for c in 0..N_MFCC {
        mfcc_mean[c] /= n_frames as f64;
    }

    let mut mfcc_std = [0.0f64; N_MFCC];
    for f in &mfcc_frames {
        for c in 0..N_MFCC {
            let d = f[c] - mfcc_mean[c];
            mfcc_std[c] += d * d;
        }
    }
    for c in 0..N_MFCC {
        mfcc_std[c] = (mfcc_std[c] / n_frames as f64).sqrt();
    }

    // Dampen c0 (loudness proxy)
    mfcc_mean[0] *= 0.15;
    mfcc_std[0] *= 0.15;

    // 13 delta-MFCC means
    let mut delta_mean = [0.0f64; 13];
    if n_frames >= 3 {
        let half = 2usize.min((n_frames - 1) / 2);
        let denom: f64 = 2.0 * (1..=half).map(|k| (k * k) as f64).sum::<f64>();
        for t in 0..n_frames {
            for c in 0..13 {
                let mut num = 0.0f64;
                for k in 1..=half {
                    let plus = (t + k).min(n_frames - 1);
                    let minus = t.saturating_sub(k);
                    num += k as f64 * (mfcc_frames[plus][c] - mfcc_frames[minus][c]);
                }
                delta_mean[c] += num / denom;
            }
        }
        for c in 0..13 {
            delta_mean[c] /= n_frames as f64;
        }
    }

    let nf = n_frames as f64;
    let centroid = centroid_acc / nf;
    let bandwidth = bw_acc / nf;
    let rolloff = rolloff_acc / nf;
    let flatness = flatness_acc / nf;

    let mut bands_6 = [0.0f64; 6];
    let mut band_sum = 1e-6;
    for b in 0..6 {
        bands_6[b] = band_acc[b] / nf;
        band_sum += bands_6[b].abs();
    }
    for b in 0..6 {
        bands_6[b] = (bands_6[b] / band_sum) * 2.5;
    }

    let mut vec = Vec::with_capacity(EMBEDDING_DIM);
    for c in 0..N_MFCC {
        vec.push((mfcc_mean[c] / 14.0) * 1.15);
    }
    for c in 0..N_MFCC {
        vec.push((mfcc_std[c] / 8.0) * 0.55);
    }
    for c in 0..13 {
        vec.push((delta_mean[c] / 4.0) * 0.45);
    }
    vec.push(f0_med_feat);
    vec.push(f0_iqr_feat);
    vec.push(voiced_ratio * 0.4);
    vec.push(centroid * 1.6);
    vec.push(bandwidth * 1.2);
    vec.push(rolloff * 1.2);
    vec.push(flatness * 0.8);
    for b in 0..6 {
        vec.push(bands_6[b] * 0.9);
    }
    vec.push(f0_med_feat * 0.8);
    vec.push(centroid * 0.8);
    vec.push((mfcc_mean[1] / 14.0) * 0.8);

    debug_assert_eq!(vec.len(), EMBEDDING_DIM);
    safe_l2_normalize(&mut vec);
    vec
}
