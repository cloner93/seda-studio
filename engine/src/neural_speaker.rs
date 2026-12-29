use std::f64::consts::PI;
use std::path::Path;

use rustfft::{FftPlanner, num_complex::Complex};
use tract_onnx::prelude::*;

use crate::features::safe_l2_normalize;

pub const NEURAL_EMBEDDING_DIM: usize = 256;
pub const NEURAL_WIN_FRAMES: usize = 180; // ~1.8s at 10ms hop

const N_FFT: usize = 512;
const FRAME_LEN: usize = 400; // 25ms at 16kHz
const HOP_LEN: usize = 160; // 10ms at 16kHz
const N_BINS: usize = N_FFT / 2 + 1;
const N_MELS: usize = 80;

type RunnableModel = SimplePlan<TypedFact, Box<dyn TypedOp>, Graph<TypedFact, Box<dyn TypedOp>>>;

pub struct NeuralSpeakerModel {
    plan: RunnableModel,
    mel_bank: Vec<Vec<f32>>,
    povey: Vec<f32>,
}

#[inline]
fn hz_to_kaldi_mel(hz: f64) -> f64 {
    1127.0 * (1.0 + hz / 700.0).ln()
}

#[inline]
fn kaldi_mel_to_hz(mel: f64) -> f64 {
    700.0 * ((mel / 1127.0).exp() - 1.0)
}

fn build_kaldi_mel_bank(sr: u32, n_mels: usize, low_freq: f64, high_freq: f64) -> Vec<Vec<f32>> {
    let low_mel = hz_to_kaldi_mel(low_freq);
    let high_mel = hz_to_kaldi_mel(high_freq);
    let mel_delta = (high_mel - low_mel) / (n_mels + 1) as f64;

    let mut bank = vec![vec![0.0f32; N_BINS]; n_mels];
    for m in 0..n_mels {
        let left_mel = low_mel + m as f64 * mel_delta;
        let center_mel = low_mel + (m + 1) as f64 * mel_delta;
        let right_mel = low_mel + (m + 2) as f64 * mel_delta;
        let left_hz = kaldi_mel_to_hz(left_mel);
        let center_hz = kaldi_mel_to_hz(center_mel);
        let right_hz = kaldi_mel_to_hz(right_mel);
        for k in 0..N_BINS {
            let f = (sr as f64 * k as f64) / N_FFT as f64;
            if f > left_hz && f < center_hz {
                bank[m][k] = ((f - left_hz) / (center_hz - left_hz)) as f32;
            } else if f >= center_hz && f < right_hz {
                bank[m][k] = ((right_hz - f) / (right_hz - center_hz)) as f32;
            }
        }
    }
    bank
}

impl NeuralSpeakerModel {
    pub fn load(path: &Path) -> Result<Self, String> {
        let raw_model = tract_onnx::onnx()
            .model_for_path(path)
            .map_err(|e| format!("Failed loading speaker ONNX {}: {e}", path.display()))?
            .with_input_fact(
                0,
                InferenceFact::dt_shape(
                    f32::datum_type(),
                    tvec!(1usize, NEURAL_WIN_FRAMES, N_MELS),
                ),
            )
            .map_err(|e| format!("Failed setting speaker ONNX input shape: {e}"))?
            .into_optimized()
            .map_err(|e| format!("Failed optimizing speaker ONNX: {e}"))?
            .into_runnable()
            .map_err(|e| format!("Failed building runnable speaker ONNX: {e}"))?;

        let povey: Vec<f32> = (0..FRAME_LEN)
            .map(|n| {
                let hann = 0.5 - 0.5 * (2.0 * PI * n as f64 / (FRAME_LEN - 1) as f64).cos();
                hann.max(0.0).powf(0.85) as f32
            })
            .collect();
        let mel_bank = build_kaldi_mel_bank(16_000, N_MELS, 20.0, 7600.0);

        Ok(Self {
            plan: raw_model,
            mel_bank,
            povey,
        })
    }

    /// Compute Kaldi-compatible 80-dim log-mel filterbank with per-window global CMN
    /// shaped as flat `[NEURAL_WIN_FRAMES * N_MELS]`.
    fn compute_fbank80_fixed(&self, audio_chunk: &[f32]) -> Vec<f32> {
        let needed_samples = (NEURAL_WIN_FRAMES - 1) * HOP_LEN + FRAME_LEN;
        let mut y = Vec::with_capacity(needed_samples);
        if audio_chunk.is_empty() {
            y.resize(needed_samples, 0.0);
        } else if audio_chunk.len() >= needed_samples {
            // Center-crop slightly if longer than window
            let start = (audio_chunk.len() - needed_samples) / 2;
            y.extend_from_slice(&audio_chunk[start..start + needed_samples]);
        } else {
            // Repeat short speech chunk to avoid diluting voiceprint with zero silence
            while y.len() < needed_samples {
                let take = (needed_samples - y.len()).min(audio_chunk.len());
                y.extend_from_slice(&audio_chunk[..take]);
            }
        }

        // Convert to Kaldi scale ([-32768, 32768])
        for s in &mut y {
            *s = if s.is_finite() { (*s * 32768.0).clamp(-32768.0, 32768.0) } else { 0.0 };
        }

        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(N_FFT);
        let mut buf = vec![Complex::new(0.0f32, 0.0f32); N_FFT];
        let mut power = vec![0.0f32; N_BINS];
        let mut feats = vec![0.0f32; NEURAL_WIN_FRAMES * N_MELS];
        let mut mean = [0.0f64; N_MELS];

        for frame_idx in 0..NEURAL_WIN_FRAMES {
            let pos = frame_idx * HOP_LEN;
            // Remove DC offset per frame
            let frame_mean = y[pos..pos + FRAME_LEN].iter().sum::<f32>() / FRAME_LEN as f32;
            let mut prev = y[pos] - frame_mean;
            for i in 0..FRAME_LEN {
                let cur = y[pos + i] - frame_mean;
                let pre = if i == 0 { cur * 0.03 } else { cur - 0.97 * prev };
                prev = cur;
                buf[i] = Complex::new(pre * self.povey[i], 0.0);
            }
            for i in FRAME_LEN..N_FFT {
                buf[i] = Complex::new(0.0, 0.0);
            }
            fft.process(&mut buf);

            for k in 0..N_BINS {
                power[k] = buf[k].re * buf[k].re + buf[k].im * buf[k].im;
            }

            let row_off = frame_idx * N_MELS;
            for m in 0..N_MELS {
                let mut e = 0.0f32;
                let weights = &self.mel_bank[m];
                for k in 0..N_BINS {
                    let w = weights[k];
                    if w > 0.0 {
                        e += w * power[k];
                    }
                }
                let val = e.max(1.1920929e-7).ln();
                feats[row_off + m] = val;
                mean[m] += val as f64;
            }
        }

        // Per-utterance / per-window Cepstral Mean Normalization (CMN)
        for m in 0..N_MELS {
            mean[m] /= NEURAL_WIN_FRAMES as f64;
        }
        for frame_idx in 0..NEURAL_WIN_FRAMES {
            let row_off = frame_idx * N_MELS;
            for m in 0..N_MELS {
                feats[row_off + m] -= mean[m] as f32;
            }
        }
        feats
    }

    pub fn extract_embedding(&self, audio_chunk: &[f32]) -> Result<Vec<f64>, String> {
        if audio_chunk.len() < 1600 {
            return Ok(vec![0.0; NEURAL_EMBEDDING_DIM]);
        }
        let rms = (audio_chunk.iter().map(|&v| v * v).sum::<f32>() / audio_chunk.len() as f32).sqrt();
        if !rms.is_finite() || rms < 1e-4 {
            return Ok(vec![0.0; NEURAL_EMBEDDING_DIM]);
        }

        let feats = self.compute_fbank80_fixed(audio_chunk);
        let tensor: Tensor = tract_ndarray::Array3::from_shape_vec(
            (1, NEURAL_WIN_FRAMES, N_MELS),
            feats,
        )
        .map_err(|e| format!("Tensor shape error: {e}"))?
        .into();

        let outputs = self
            .plan
            .run(tvec!(tensor.into()))
            .map_err(|e| format!("Speaker ONNX inference failed: {e}"))?;
        let out_slice = outputs[0]
            .to_array_view::<f32>()
            .map_err(|e| format!("Speaker ONNX output decode error: {e}"))?;

        let mut emb: Vec<f64> = out_slice.iter().map(|&v| v as f64).collect();
        safe_l2_normalize(&mut emb);
        Ok(emb)
    }
}
