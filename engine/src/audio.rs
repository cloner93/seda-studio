use std::fs::File;
use std::path::Path;

use hound::{SampleFormat, WavSpec, WavWriter};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// Load a WAV file and return mono f32 samples in [-1.0, 1.0] resampled to 16 kHz if needed.
pub fn load_wav_16k_f32(path: &Path) -> Result<(Vec<f32>, u32), String> {
    let mut reader = hound::WavReader::open(path)
        .map_err(|e| format!("Failed to open WAV {}: {e}", path.display()))?;
    let spec = reader.spec();
    let channels = spec.channels.max(1) as usize;
    let src_sr = spec.sample_rate;

    let interleaved: Vec<f32> = match (spec.sample_format, spec.bits_per_sample) {
        (SampleFormat::Float, 32) => reader
            .samples::<f32>()
            .collect::<Result<Vec<f32>, _>>()
            .map_err(|e| format!("WAV float decode error: {e}"))?,
        (SampleFormat::Int, 16) => reader
            .samples::<i16>()
            .map(|s| s.map(|v| v as f32 / 32768.0))
            .collect::<Result<Vec<f32>, _>>()
            .map_err(|e| format!("WAV i16 decode error: {e}"))?,
        (SampleFormat::Int, 24) => reader
            .samples::<i32>()
            .map(|s| s.map(|v| v as f32 / 8_388_608.0))
            .collect::<Result<Vec<f32>, _>>()
            .map_err(|e| format!("WAV i24 decode error: {e}"))?,
        (SampleFormat::Int, 32) => reader
            .samples::<i32>()
            .map(|s| s.map(|v| v as f32 / 2_147_483_648.0))
            .collect::<Result<Vec<f32>, _>>()
            .map_err(|e| format!("WAV i32 decode error: {e}"))?,
        (SampleFormat::Int, 8) => reader
            .samples::<i8>()
            .map(|s| s.map(|v| v as f32 / 128.0))
            .collect::<Result<Vec<f32>, _>>()
            .map_err(|e| format!("WAV i8 decode error: {e}"))?,
        (fmt, bits) => {
            return Err(format!("Unsupported WAV format: {fmt:?} {bits}-bit"));
        }
    };

    let mut mono = Vec::with_capacity(interleaved.len() / channels + 1);
    for frame in interleaved.chunks(channels) {
        let sum: f32 = frame.iter().copied().sum();
        mono.push((sum / frame.len() as f32).clamp(-1.0, 1.0));
    }

    if src_sr != 16_000 && !mono.is_empty() {
        return Ok((resample_linear(&mono, src_sr, 16_000), 16_000));
    }

    Ok((mono, 16_000))
}

fn resample_linear(mono: &[f32], src_sr: u32, dst_sr: u32) -> Vec<f32> {
    if src_sr == dst_sr || mono.is_empty() {
        return mono.to_vec();
    }
    let ratio = src_sr as f64 / dst_sr as f64;
    let new_len = ((mono.len() as f64) / ratio).round().max(1.0) as usize;
    let mut resampled = Vec::with_capacity(new_len);
    for i in 0..new_len {
        let pos = i as f64 * ratio;
        let idx = pos.floor() as usize;
        let frac = (pos - idx as f64) as f32;
        let s0 = mono[idx.min(mono.len() - 1)];
        let s1 = mono[(idx + 1).min(mono.len() - 1)];
        resampled.push(s0 + (s1 - s0) * frac);
    }
    resampled
}

/// Decode any supported audio container (WAV, MP3, M4A/MP4/AAC, OGG, FLAC) into a mono 16kHz PCM16 WAV file
/// using pure-Rust `symphonia` (no external ffmpeg binary needed).
pub fn decode_audio_any_to_16k_wav(input_path: &Path, output_wav_path: &Path) -> Result<(Vec<f32>, u32), String> {
    // Fast path for standard WAV files
    if input_path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("wav"))
    {
        if let Ok((samples, sr)) = load_wav_16k_f32(input_path) {
            write_wav_16k_pcm16(output_wav_path, &samples)?;
            return Ok((samples, sr));
        }
    }

    let file = File::open(input_path)
        .map_err(|e| format!("Failed to open audio file {}: {e}", input_path.display()))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = input_path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())
        .map_err(|e| format!("Unsupported or invalid audio format: {e}"))?;
    let mut format = probed.format;

    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| "No decodable audio track found.".to_string())?;
    let track_id = track.id;
    let src_sr = track.codec_params.sample_rate.unwrap_or(16_000);

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Audio codec initialization failed: {e}"))?;

    let mut mono: Vec<f32> = Vec::new();
    let mut actual_sr = src_sr;

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymphoniaError::IoError(err)) if err.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(SymphoniaError::ResetRequired) => break,
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(_) => break,
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(_) => break,
        };

        let spec = *decoded.spec();
        actual_sr = spec.rate;
        let channels = spec.channels.count().max(1);
        let mut sbuf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        sbuf.copy_interleaved_ref(decoded);
        let samples = sbuf.samples();
        for frame in samples.chunks(channels) {
            let sum: f32 = frame.iter().copied().sum();
            mono.push((sum / frame.len() as f32).clamp(-1.0, 1.0));
        }
    }

    if mono.is_empty() {
        return Err("Decoded audio contained zero samples.".to_string());
    }

    let resampled = resample_linear(&mono, actual_sr, 16_000);
    write_wav_16k_pcm16(output_wav_path, &resampled)?;
    Ok((resampled, 16_000))
}

pub fn write_wav_16k_pcm16(path: &Path, samples: &[f32]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Failed creating WAV dir: {e}"))?;
    }
    let spec = WavSpec {
        channels: 1,
        sample_rate: 16_000,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };
    let mut writer = WavWriter::create(path, spec)
        .map_err(|e| format!("Failed creating WAV {}: {e}", path.display()))?;
    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let i16_val = if clamped < 0.0 {
            (clamped * 32768.0) as i16
        } else {
            (clamped * 32767.0) as i16
        };
        writer
            .write_sample(i16_val)
            .map_err(|e| format!("Failed writing WAV sample: {e}"))?;
    }
    writer
        .finalize()
        .map_err(|e| format!("Failed finalizing WAV: {e}"))
}

/// Extract normalized [0..1] amplitude peaks (92nd percentile per bin) for waveform display.
pub fn extract_waveform_peaks(samples: &[f32], num_bins: usize) -> Vec<f32> {
    if num_bins == 0 {
        return Vec::new();
    }
    if samples.is_empty() {
        return vec![0.0; num_bins];
    }

    let mut peaks = Vec::with_capacity(num_bins);
    let n = samples.len();
    for i in 0..num_bins {
        let start = (i * n) / num_bins;
        let end = (((i + 1) * n) / num_bins).max(start + 1).min(n);
        if start >= end {
            peaks.push(0.0);
            continue;
        }
        let mut bin: Vec<f32> = samples[start..end].iter().map(|v| v.abs()).collect();
        let rank = ((bin.len() - 1) as f32 * 0.92).round() as usize;
        bin.select_nth_unstable_by(rank, |a, b| a.total_cmp(b));
        peaks.push(bin[rank]);
    }

    let max_val = peaks.iter().copied().fold(0.0f32, f32::max);
    if max_val <= 1e-6 {
        return vec![0.0; num_bins];
    }

    peaks
        .into_iter()
        .map(|v| {
            let norm = (v / max_val).clamp(if max_val > 1e-4 { 0.02 } else { 0.0 }, 1.0);
            (norm * 10_000.0).round() / 10_000.0
        })
        .collect()
}
