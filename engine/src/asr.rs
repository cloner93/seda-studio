use std::path::Path;

use serde::{Deserialize, Serialize};
use tinyasr::{DEFAULT_BEAM, Files, Models, Transcription, lid};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AsrWord {
    pub text: String,
    pub start: f64,
    pub end: f64,
    pub join: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AsrResult {
    pub language: String,
    pub words: Vec<AsrWord>,
}

fn match_lang_code(available: &[&str], requested: &str) -> Option<String> {
    let req = requested.trim().to_ascii_lowercase().replace('_', "-");
    if req.is_empty() || req == "auto" {
        return None;
    }
    for &code in available {
        let c = code.to_ascii_lowercase().replace('_', "-");
        if c == req {
            return Some(code.to_string());
        }
    }
    for &code in available {
        let base = code.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase();
        if base == req {
            return Some(code.to_string());
        }
    }
    None
}

pub fn transcribe_samples(
    samples: &[f32],
    asr_path: &Path,
    vad_path: &Path,
    lid_path: Option<&Path>,
    para_path: Option<&Path>,
    requested_lang: &str,
    beam: usize,
    context_texts: &[String],
) -> Result<AsrResult, String> {
    let mut models = Models::load_file(asr_path, vad_path)
        .map_err(|e| format!("Failed to load TinyASR model: {e}"))?;

    if let Some(p) = para_path {
        if p.exists() {
            let _ = models.set_para_file(Some(p));
        }
    }

    let threads = std::thread::available_parallelism()
        .map(|n| n.get().min(6))
        .unwrap_or(4);
    models.set_threads(threads);

    let langs = models.langs();
    if langs.is_empty() {
        return Err("TinyASR model exposes no languages.".to_string());
    }

    let selected_lang = if let Some(exact) = match_lang_code(&langs, requested_lang) {
        exact
    } else if langs.len() == 1 {
        langs[0].to_string()
    } else if let Some(lid_p) = lid_path.filter(|p| p.exists()) {
        // Use TinyLID spoken language identification on the speech found by Silero VAD
        let mut lid_model = lid::Model::from_file(lid_p)
            .map_err(|e| format!("Failed to load TinyLID model: {e}"))?;
        if let Ok(vad_bytes) = std::fs::read(vad_path) {
            let _ = lid_model.set_vad(&vad_bytes);
        }
        lid_model.set_threads(threads.min(4));
        match lid_model.detect(samples, &langs) {
            Some((detected, _prob)) => detected,
            None => langs[0].to_string(),
        }
    } else {
        langs[0].to_string()
    };

    let eff_beam = if beam == 0 { DEFAULT_BEAM } else { beam };
    let mut tx = Transcription::new(&models, &selected_lang, eff_beam)
        .map_err(|e| format!("TinyASR init error for lang '{selected_lang}': {e}"))?;

    if !context_texts.is_empty() {
        let weighted: Vec<(&str, f32)> = context_texts
            .iter()
            .filter(|s| !s.trim().is_empty())
            .enumerate()
            .map(|(i, s)| (s.as_str(), if i == 0 { 1.8 } else { 1.2 }))
            .collect();
        if !weighted.is_empty() {
            tx.set_context(&weighted, 0.0);
        }
    }

    // Stream in 4-second chunks for low memory usage
    for chunk in samples.chunks(16_000 * 4) {
        tx.push(chunk);
    }
    tx.finish();

    let mut words = Vec::new();
    for piece in tx {
        for w in piece {
            if !w.text.is_empty() {
                words.push(AsrWord {
                    text: w.text,
                    start: w.start as f64,
                    end: (w.end as f64).max(w.start as f64 + 0.02),
                    join: w.join,
                });
            }
        }
    }

    // Ensure tinyasr::Files stays referenced only if needed elsewhere
    let _ = std::mem::size_of::<Files<'_>>();

    Ok(AsrResult {
        language: selected_lang,
        words,
    })
}
