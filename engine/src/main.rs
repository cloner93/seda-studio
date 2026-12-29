use std::path::PathBuf;
use std::time::Instant;

use clap::{Parser, Subcommand};
use serde::{Deserialize, Serialize};
use tinyasr::Vad;

use seda_engine::align::{AlignWordInput, AlignedSegment, align_words_with_turns};
use seda_engine::asr::transcribe_samples;
use seda_engine::audio::{extract_waveform_peaks, load_wav_16k_f32};
use seda_engine::diarization::{
    DiarizedSpeaker, DiarizedTurn, VoiceprintInput, diarize_samples, extract_voiceprint,
};
use seda_engine::neural_speaker::NeuralSpeakerModel;
use seda_engine::server::{ServerConfig, start_server_blocking};

#[derive(Parser)]
#[command(name = "seda-engine", version = "1.0.0")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Full pipeline: waveform + Silero VAD + diarization + TinyLID/TinyASR + alignment
    Process {
        #[arg(long)]
        wav: PathBuf,
        #[arg(long)]
        asr_model: Option<PathBuf>,
        #[arg(long)]
        vad_model: Option<PathBuf>,
        #[arg(long)]
        speaker_model: Option<PathBuf>,
        #[arg(long)]
        lid_model: Option<PathBuf>,
        #[arg(long)]
        para_model: Option<PathBuf>,
        #[arg(long, default_value = "auto")]
        language: String,
        #[arg(long, default_value_t = 4)]
        beam: usize,
        #[arg(long)]
        num_speakers: Option<usize>,
        #[arg(long, default_value_t = 8)]
        max_speakers: usize,
        #[arg(long, default_value_t = 0.5)]
        sensitivity: f64,
        #[arg(long)]
        voiceprints_json: Option<PathBuf>,
        #[arg(long)]
        context_json: Option<PathBuf>,
        #[arg(long)]
        skip_asr: bool,
    },
    /// Fast re-diarization + word realignment without re-running ASR
    Rediarize {
        #[arg(long)]
        wav: PathBuf,
        #[arg(long)]
        vad_model: Option<PathBuf>,
        #[arg(long)]
        speaker_model: Option<PathBuf>,
        #[arg(long)]
        num_speakers: Option<usize>,
        #[arg(long, default_value_t = 8)]
        max_speakers: usize,
        #[arg(long, default_value_t = 0.5)]
        sensitivity: f64,
        #[arg(long)]
        voiceprints_json: Option<PathBuf>,
        #[arg(long)]
        words_json: Option<PathBuf>,
    },
    /// Extract a speaker voiceprint embedding from a WAV sample
    Voiceprint {
        #[arg(long)]
        wav: PathBuf,
        #[arg(long)]
        vad_model: Option<PathBuf>,
        #[arg(long)]
        speaker_model: Option<PathBuf>,
    },
    /// Run the standalone embedded HTTP server (same server used inside Android APK)
    Serve {
        #[arg(long, default_value_t = 8765)]
        port: u16,
        #[arg(long)]
        data_dir: PathBuf,
        #[arg(long)]
        web_dir: PathBuf,
        #[arg(long)]
        models_dir: PathBuf,
        #[arg(long)]
        demo_wav: Option<PathBuf>,
    },
}

#[derive(Serialize)]
struct TimingMs {
    audio_ms: f64,
    vad_diarization_ms: f64,
    asr_ms: f64,
    align_ms: f64,
    total_ms: f64,
}

#[derive(Serialize)]
struct ProcessOutput {
    engine: String,
    duration_sec: f64,
    waveform: Vec<f32>,
    language: String,
    speakers: Vec<DiarizedSpeaker>,
    turns: Vec<DiarizedTurn>,
    segments: Vec<AlignedSegment>,
    timing_ms: TimingMs,
}

#[derive(Serialize)]
struct VoiceprintOutput {
    embedding: Vec<f64>,
}

#[derive(Deserialize)]
struct RawWordsFile {
    words: Vec<AlignWordInput>,
}

fn load_vad(path: Option<&PathBuf>) -> Option<Vad> {
    let p = path?;
    if !p.exists() {
        return None;
    }
    let bytes = std::fs::read(p).ok()?;
    Vad::from_onnx(&bytes).ok()
}

fn load_speaker_model(path: Option<&PathBuf>) -> Option<NeuralSpeakerModel> {
    let p = path?;
    if !p.exists() {
        return None;
    }
    NeuralSpeakerModel::load(p).ok()
}

fn load_voiceprints(path: Option<&PathBuf>) -> Result<Vec<VoiceprintInput>, String> {
    let Some(p) = path else {
        return Ok(Vec::new());
    };
    if !p.exists() {
        return Ok(Vec::new());
    }
    let raw = std::fs::read_to_string(p).map_err(|e| format!("Failed reading voiceprints: {e}"))?;
    serde_json::from_str(&raw).map_err(|e| format!("Invalid voiceprints JSON: {e}"))
}

fn load_context(path: Option<&PathBuf>) -> Result<Vec<String>, String> {
    let Some(p) = path else {
        return Ok(Vec::new());
    };
    if !p.exists() {
        return Ok(Vec::new());
    }
    let raw = std::fs::read_to_string(p).map_err(|e| format!("Failed reading context JSON: {e}"))?;
    serde_json::from_str(&raw).map_err(|e| format!("Invalid context JSON: {e}"))
}

fn run() -> Result<(), String> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Process {
            wav,
            asr_model,
            vad_model,
            speaker_model,
            lid_model,
            para_model,
            language,
            beam,
            num_speakers,
            max_speakers,
            sensitivity,
            voiceprints_json,
            context_json,
            skip_asr,
        } => {
            let t_total = Instant::now();

            let t_audio = Instant::now();
            let (samples, sr) = load_wav_16k_f32(&wav)?;
            let duration_sec = ((samples.len() as f64 / sr as f64) * 1000.0).round() / 1000.0;
            let waveform = extract_waveform_peaks(&samples, 220);
            let audio_ms = t_audio.elapsed().as_secs_f64() * 1000.0;

            let t_diar = Instant::now();
            let vad = load_vad(vad_model.as_ref());
            let spk_model = load_speaker_model(speaker_model.as_ref());
            let voiceprints = load_voiceprints(voiceprints_json.as_ref())?;
            let diar = diarize_samples(
                &samples,
                sr,
                vad.as_ref(),
                spk_model.as_ref(),
                num_speakers,
                max_speakers,
                sensitivity,
                &voiceprints,
            );
            let vad_diarization_ms = t_diar.elapsed().as_secs_f64() * 1000.0;

            let (detected_lang, words, asr_ms) = if skip_asr {
                (language.clone(), Vec::new(), 0.0)
            } else {
                let asr_p = asr_model.ok_or("--asr-model is required unless --skip-asr is set")?;
                let vad_p = vad_model.ok_or("--vad-model is required unless --skip-asr is set")?;
                let context_texts = load_context(context_json.as_ref())?;
                let t_asr = Instant::now();
                let res = transcribe_samples(
                    &samples,
                    &asr_p,
                    &vad_p,
                    lid_model.as_deref(),
                    para_model.as_deref(),
                    &language,
                    beam,
                    &context_texts,
                )?;
                let elapsed = t_asr.elapsed().as_secs_f64() * 1000.0;
                let align_words: Vec<AlignWordInput> = res
                    .words
                    .into_iter()
                    .map(|w| AlignWordInput {
                        word: w.text,
                        start: w.start,
                        end: w.end,
                        join: w.join,
                        probability: 0.96,
                    })
                    .collect();
                (res.language, align_words, elapsed)
            };

            let t_align = Instant::now();
            let segments = align_words_with_turns(&words, &diar.turns, 1.8);
            let align_ms = t_align.elapsed().as_secs_f64() * 1000.0;

            let output = ProcessOutput {
                engine: "rust-tinyasr".to_string(),
                duration_sec,
                waveform,
                language: detected_lang,
                speakers: diar.speakers,
                turns: diar.turns,
                segments,
                timing_ms: TimingMs {
                    audio_ms: (audio_ms * 10.0).round() / 10.0,
                    vad_diarization_ms: (vad_diarization_ms * 10.0).round() / 10.0,
                    asr_ms: (asr_ms * 10.0).round() / 10.0,
                    align_ms: (align_ms * 10.0).round() / 10.0,
                    total_ms: (t_total.elapsed().as_secs_f64() * 10000.0).round() / 10.0,
                },
            };
            println!(
                "{}",
                serde_json::to_string(&output).map_err(|e| format!("JSON encode error: {e}"))?
            );
            Ok(())
        }
        Commands::Rediarize {
            wav,
            vad_model,
            speaker_model,
            num_speakers,
            max_speakers,
            sensitivity,
            voiceprints_json,
            words_json,
        } => {
            let t_total = Instant::now();
            let t_audio = Instant::now();
            let (samples, sr) = load_wav_16k_f32(&wav)?;
            let duration_sec = ((samples.len() as f64 / sr as f64) * 1000.0).round() / 1000.0;
            let waveform = extract_waveform_peaks(&samples, 220);
            let audio_ms = t_audio.elapsed().as_secs_f64() * 1000.0;

            let t_diar = Instant::now();
            let vad = load_vad(vad_model.as_ref());
            let spk_model = load_speaker_model(speaker_model.as_ref());
            let voiceprints = load_voiceprints(voiceprints_json.as_ref())?;
            let diar = diarize_samples(
                &samples,
                sr,
                vad.as_ref(),
                spk_model.as_ref(),
                num_speakers,
                max_speakers,
                sensitivity,
                &voiceprints,
            );
            let vad_diarization_ms = t_diar.elapsed().as_secs_f64() * 1000.0;

            let t_align = Instant::now();
            let segments = if let Some(wp) = words_json.filter(|p| p.exists()) {
                let raw = std::fs::read_to_string(&wp)
                    .map_err(|e| format!("Failed reading words JSON: {e}"))?;
                let parsed: RawWordsFile = serde_json::from_str(&raw)
                    .map_err(|e| format!("Invalid words JSON: {e}"))?;
                align_words_with_turns(&parsed.words, &diar.turns, 1.8)
            } else {
                Vec::new()
            };
            let align_ms = t_align.elapsed().as_secs_f64() * 1000.0;

            let output = ProcessOutput {
                engine: "rust-tinyasr".to_string(),
                duration_sec,
                waveform,
                language: String::new(),
                speakers: diar.speakers,
                turns: diar.turns,
                segments,
                timing_ms: TimingMs {
                    audio_ms: (audio_ms * 10.0).round() / 10.0,
                    vad_diarization_ms: (vad_diarization_ms * 10.0).round() / 10.0,
                    asr_ms: 0.0,
                    align_ms: (align_ms * 10.0).round() / 10.0,
                    total_ms: (t_total.elapsed().as_secs_f64() * 10000.0).round() / 10.0,
                },
            };
            println!(
                "{}",
                serde_json::to_string(&output).map_err(|e| format!("JSON encode error: {e}"))?
            );
            Ok(())
        }
        Commands::Voiceprint { wav, vad_model, speaker_model } => {
            let (samples, sr) = load_wav_16k_f32(&wav)?;
            let vad = load_vad(vad_model.as_ref());
            let spk_model = load_speaker_model(speaker_model.as_ref());
            let embedding = extract_voiceprint(&samples, sr, vad.as_ref(), spk_model.as_ref())?;
            println!(
                "{}",
                serde_json::to_string(&VoiceprintOutput { embedding })
                    .map_err(|e| format!("JSON encode error: {e}"))?
            );
            Ok(())
        }
        Commands::Serve {
            port,
            data_dir,
            web_dir,
            models_dir,
            demo_wav,
        } => start_server_blocking(ServerConfig {
            port,
            data_dir,
            web_dir,
            models_dir,
            demo_wav_path: demo_wav,
        }),
    }
}

fn main() {
    if let Err(err) = run() {
        eprintln!("{err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use super::*;
    use seda_engine::features::estimate_pitch_features;

    fn synth_voice(sr: u32, dur_sec: f64, f0: f64, formants: (f64, f64, f64)) -> Vec<f32> {
        let n = (sr as f64 * dur_sec) as usize;
        let mut sig = vec![0.0f64; n];
        for i in 0..n {
            let t = i as f64 / sr as f64;
            let env = 0.5 + 0.5 * (2.0 * PI * 3.5 * t).sin().powi(2);
            let mut val = 0.0;
            for k in 1..20 {
                let freq = f0 * k as f64;
                if freq >= sr as f64 / 2.0 - 100.0 {
                    break;
                }
                let mut gain = 0.0;
                for fm in [formants.0, formants.1, formants.2] {
                    gain += (-((freq - fm) / 220.0).powi(2)).exp();
                }
                val += gain * (1.0 / (k as f64).powf(0.45)) * (2.0 * PI * freq * t + 0.1 * k as f64).sin();
            }
            sig[i] = val * env;
        }
        let peak = sig.iter().fold(0.0f64, |m, v| m.max(v.abs())).max(1e-6);
        sig.into_iter().map(|v| (v / peak * 0.65) as f32).collect()
    }

    #[test]
    fn yin_pitch_distinguishes_voices() {
        let sr = 16_000;
        let low = synth_voice(sr, 2.0, 120.0, (320.0, 1020.0, 2150.0));
        let high = synth_voice(sr, 2.0, 240.0, (640.0, 1980.0, 3050.0));
        let (p_low, _, v_low) = estimate_pitch_features(&low, sr);
        let (p_high, _, v_high) = estimate_pitch_features(&high, sr);
        assert!(v_low > 0.5 && v_high > 0.5);
        assert!(p_high > p_low + 0.8, "p_low={p_low}, p_high={p_high}");
    }

    #[test]
    fn single_speaker_stays_one_cluster() {
        let sr = 16_000;
        let mut s = synth_voice(sr, 4.0, 140.0, (420.0, 1200.0, 2400.0));
        s.extend(vec![0.0f32; sr as usize / 2]);
        s.extend(synth_voice(sr, 4.0, 142.0, (425.0, 1210.0, 2410.0)));
        let res = diarize_samples(&s, sr, None, None, None, 8, 0.5, &[]);
        assert_eq!(res.speakers.len(), 1);
    }

    #[test]
    fn two_speakers_separated_cleanly() {
        let sr = 16_000;
        let s1 = synth_voice(sr, 3.2, 230.0, (620.0, 1950.0, 3000.0));
        let s2 = synth_voice(sr, 3.2, 108.0, (320.0, 1020.0, 2150.0));
        let pause = vec![0.0f32; (sr as f64 * 0.6) as usize];
        let mut audio = Vec::new();
        audio.extend(&s1);
        audio.extend(&pause);
        audio.extend(&s2);
        audio.extend(&pause);
        audio.extend(&s1);
        audio.extend(&pause);
        audio.extend(&s2);
        let res = diarize_samples(&audio, sr, None, None, None, 8, 0.5, &[]);
        assert_eq!(res.speakers.len(), 2);
        assert!(res.turns.len() >= 3);
    }

    #[test]
    fn three_speakers_explicit_count() {
        let sr = 16_000;
        let s1 = synth_voice(sr, 2.5, 255.0, (700.0, 2200.0, 3200.0));
        let s2 = synth_voice(sr, 2.5, 165.0, (480.0, 1500.0, 2550.0));
        let s3 = synth_voice(sr, 2.5, 98.0, (290.0, 920.0, 1950.0));
        let pause = vec![0.0f32; sr as usize / 2];
        let mut audio = Vec::new();
        audio.extend(&s1);
        audio.extend(&pause);
        audio.extend(&s2);
        audio.extend(&pause);
        audio.extend(&s3);
        audio.extend(&pause);
        audio.extend(&s1);
        let res = diarize_samples(&audio, sr, None, None, Some(3), 8, 0.6, &[]);
        assert_eq!(res.speakers.len(), 3);
    }

    #[test]
    fn voiceprint_matches_speaker() {
        let sr = 16_000;
        let s1 = synth_voice(sr, 3.0, 235.0, (640.0, 1980.0, 3050.0));
        let s2 = synth_voice(sr, 3.0, 110.0, (315.0, 1000.0, 2100.0));
        let pause = vec![0.0f32; (sr as f64 * 0.6) as usize];
        let emb = extract_voiceprint(&s1, sr, None, None).unwrap();
        let mut audio = Vec::new();
        audio.extend(&s1);
        audio.extend(&pause);
        audio.extend(&s2);
        audio.extend(&pause);
        audio.extend(&s1);
        let vp = VoiceprintInput {
            id: "vp-1".to_string(),
            name: "سارا".to_string(),
            color: "#C53055".to_string(),
            embedding: emb,
        };
        let res = diarize_samples(&audio, sr, None, None, Some(2), 8, 0.5, &[vp]);
        assert!(res.speakers.iter().any(|s| s.display_name == "سارا"));
    }

    #[test]
    fn align_handles_join_and_speaker_switches() {
        let turns = vec![
            DiarizedTurn { speaker_index: 0, start_sec: 0.0, end_sec: 2.0 },
            DiarizedTurn { speaker_index: 1, start_sec: 2.2, end_sec: 4.0 },
        ];
        let words = vec![
            AlignWordInput { word: "Hello".into(), start: 0.1, end: 0.5, join: false, probability: 0.99 },
            AlignWordInput { word: ",".into(), start: 0.5, end: 0.6, join: true, probability: 0.99 },
            AlignWordInput { word: "team".into(), start: 0.7, end: 1.1, join: false, probability: 0.99 },
            AlignWordInput { word: "Thanks!".into(), start: 2.3, end: 2.8, join: false, probability: 0.99 },
        ];
        let aligned = align_words_with_turns(&words, &turns, 1.8);
        assert_eq!(aligned.len(), 2);
        assert_eq!(aligned[0].text, "Hello, team");
        assert_eq!(aligned[0].speaker_index, 0);
        assert_eq!(aligned[1].text, "Thanks!");
        assert_eq!(aligned[1].speaker_index, 1);
    }
}
