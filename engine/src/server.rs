use std::collections::HashMap;
use std::fs::{self, File};
use std::io;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Multipart, Path as AxumPath, Query, Request, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use chrono::Utc;
use flate2::read::GzDecoder;
use rusqlite::{Connection, params};
use serde::Deserialize;
use serde_json::{Value, json};
use tinyasr::Vad;
use tower_http::cors::CorsLayer;
use tower_http::services::ServeFile;
use uuid::Uuid;

use crate::align::{AlignWordInput, align_words_with_turns};
use crate::asr::transcribe_samples;
use crate::audio::{decode_audio_any_to_16k_wav, extract_waveform_peaks, load_wav_16k_f32};
use crate::diarization::{VoiceprintInput, diarize_samples, extract_voiceprint};
use crate::features::safe_l2_normalize;
use crate::neural_speaker::NeuralSpeakerModel;
use crate::insights_export::{
    InsightSegmentInput, InsightSpeakerInput, SessionInsights, compute_session_insights,
    export_session_value,
};

const TINYASR_HF_BASE: &str = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models";

const SPEAKER_PALETTE: [&str; 8] = [
    "#06B6D4", "#8B5CF6", "#F59E0B", "#10B981", "#F43F5E", "#3B82F6", "#F97316", "#14B8A6",
];

#[derive(Clone)]
struct ModelCatalogEntry {
    id: &'static str,
    name: &'static str,
    filename: &'static str,
    remote_gz: &'static str,
    languages: &'static [&'static str],
    size_mb: u32,
    speed: &'static str,
    accuracy: &'static str,
    description_fa: &'static str,
    description_en: &'static str,
}

const MODELS_CATALOG: &[ModelCatalogEntry] = &[
    ModelCatalogEntry {
        id: "en-fa",
        name: "TinyASR Persian + English",
        filename: "en-fa.tzf",
        remote_gz: "en-fa.tzf.gz",
        languages: &["fa", "en"],
        size_mb: 29,
        speed: "ultra_fast",
        accuracy: "high",
        description_fa: "مدل دوزبانه فارسی و انگلیسی از تلگرام (پیش‌فرض، بسیار سریع با موتور راست)",
        description_en: "Bilingual Persian + English pack by Telegram (default, ultra-fast Rust SIMD)",
    },
    ModelCatalogEntry {
        id: "fa",
        name: "TinyASR Persian Specialist",
        filename: "fa.tzf",
        remote_gz: "fa.tzf.gz",
        languages: &["fa"],
        size_mb: 35,
        speed: "ultra_fast",
        accuracy: "very_high",
        description_fa: "مدل تخصصی زبان فارسی برای کلاس‌ها و جلسات فارسی با دقت بالا",
        description_en: "Dedicated Persian model optimized for Persian lectures and meetings",
    },
    ModelCatalogEntry {
        id: "en-es-it-pt",
        name: "TinyASR EN / ES / IT / PT",
        filename: "en-es-it-pt.tzf",
        remote_gz: "en-es-it-pt.tzf.gz",
        languages: &["en", "es", "it", "pt"],
        size_mb: 31,
        speed: "ultra_fast",
        accuracy: "high",
        description_fa: "بسته انگلیسی، اسپانیایی، ایتالیایی و پرتغالی",
        description_en: "English, Spanish, Italian, and Portuguese pack",
    },
    ModelCatalogEntry {
        id: "en-ru-uk",
        name: "TinyASR EN / RU / UK",
        filename: "en-ru-uk.tzf",
        remote_gz: "en-ru-uk.tzf.gz",
        languages: &["en", "ru", "uk"],
        size_mb: 32,
        speed: "ultra_fast",
        accuracy: "high",
        description_fa: "بسته انگلیسی، روسی و اوکراینی",
        description_en: "English, Russian, and Ukrainian pack",
    },
    ModelCatalogEntry {
        id: "ar",
        name: "TinyASR Arabic",
        filename: "ar.tzf",
        remote_gz: "ar.tzf.gz",
        languages: &["ar"],
        size_mb: 30,
        speed: "ultra_fast",
        accuracy: "high",
        description_fa: "مدل تخصصی زبان عربی",
        description_en: "Dedicated Arabic speech recognition model",
    },
    ModelCatalogEntry {
        id: "tr-az",
        name: "TinyASR Turkish / Azerbaijani",
        filename: "tr-az.tzf",
        remote_gz: "tr-az.tzf.gz",
        languages: &["tr", "az"],
        size_mb: 30,
        speed: "ultra_fast",
        accuracy: "high",
        description_fa: "بسته زبان‌های ترکی استانبولی و آذربایجانی",
        description_en: "Turkish and Azerbaijani language pack",
    },
    ModelCatalogEntry {
        id: "fr-de",
        name: "TinyASR French / German",
        filename: "fr-de.tzf",
        remote_gz: "fr-de.tzf.gz",
        languages: &["fr", "de"],
        size_mb: 31,
        speed: "ultra_fast",
        accuracy: "high",
        description_fa: "بسته زبان‌های فرانسوی و آلمانی",
        description_en: "French and German language pack",
    },
];

#[derive(Clone)]
pub struct ServerConfig {
    pub port: u16,
    pub data_dir: PathBuf,
    pub web_dir: PathBuf,
    pub models_dir: PathBuf,
    pub demo_wav_path: Option<PathBuf>,
}

#[derive(Clone)]
struct AppState {
    audio_dir: PathBuf,
    db_path: PathBuf,
    web_dir: PathBuf,
    models_dir: PathBuf,
    demo_wav_path: Option<PathBuf>,
    db_lock: Arc<Mutex<()>>,
    dl_state: Arc<Mutex<HashMap<String, String>>>,
    dl_lock: Arc<Mutex<()>>,
}

static SERVER_STARTED: OnceLock<()> = OnceLock::new();

fn utc_now_iso() -> String {
    Utc::now().to_rfc3339()
}

fn short_id() -> String {
    Uuid::new_v4().simple().to_string()[..12].to_string()
}

impl AppState {
    fn open_db(&self) -> Result<Connection, String> {
        if let Some(p) = self.db_path.parent() {
            let _ = fs::create_dir_all(p);
        }
        let conn = Connection::open(&self.db_path).map_err(|e| format!("DB open error: {e}"))?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")
            .map_err(|e| format!("DB pragma error: {e}"))?;
        Ok(conn)
    }

    fn init_db(&self) -> Result<(), String> {
        let _g = self.db_lock.lock().unwrap();
        let conn = self.open_db()?;
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS sessions (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                category TEXT NOT NULL DEFAULT 'meeting',
                language TEXT NOT NULL DEFAULT 'auto',
                detected_language TEXT DEFAULT NULL,
                status TEXT NOT NULL DEFAULT 'queued',
                progress INTEGER NOT NULL DEFAULT 0,
                status_message TEXT NOT NULL DEFAULT '',
                duration_sec REAL NOT NULL DEFAULT 0.0,
                audio_filename TEXT DEFAULT NULL,
                wav_filename TEXT DEFAULT NULL,
                waveform_json TEXT NOT NULL DEFAULT '[]',
                summary_json TEXT NOT NULL DEFAULT '{}',
                bookmarks_json TEXT NOT NULL DEFAULT '[]',
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS voiceprints (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                role TEXT NOT NULL DEFAULT '',
                color TEXT NOT NULL,
                embedding_json TEXT NOT NULL,
                sample_count INTEGER NOT NULL DEFAULT 1,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS session_speakers (
                id TEXT PRIMARY KEY,
                session_id TEXT NOT NULL,
                label TEXT NOT NULL,
                display_name TEXT NOT NULL,
                color TEXT NOT NULL,
                voiceprint_id TEXT DEFAULT NULL,
                embedding_json TEXT NOT NULL DEFAULT '[]',
                talk_time_sec REAL NOT NULL DEFAULT 0.0,
                word_count INTEGER NOT NULL DEFAULT 0,
                segment_count INTEGER NOT NULL DEFAULT 0,
                FOREIGN KEY (session_id) REFERENCES sessions(id) ON DELETE CASCADE,
                FOREIGN KEY (voiceprint_id) REFERENCES voiceprints(id) ON DELETE SET NULL
            );

            CREATE TABLE IF NOT EXISTS segments (
                id TEXT PRIMARY KEY,
                session_id TEXT NOT NULL,
                speaker_id TEXT NOT NULL,
                start_sec REAL NOT NULL,
                end_sec REAL NOT NULL,
                text TEXT NOT NULL,
                confidence REAL NOT NULL DEFAULT 1.0,
                is_bookmarked INTEGER NOT NULL DEFAULT 0,
                note TEXT NOT NULL DEFAULT '',
                words_json TEXT NOT NULL DEFAULT '[]',
                FOREIGN KEY (session_id) REFERENCES sessions(id) ON DELETE CASCADE,
                FOREIGN KEY (speaker_id) REFERENCES session_speakers(id) ON DELETE CASCADE
            );

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_segments_session_id ON segments(session_id);
            CREATE INDEX IF NOT EXISTS idx_speakers_session_id ON session_speakers(session_id);
            "#,
        )
        .map_err(|e| format!("DB schema error: {e}"))?;

        let defaults = [
            ("ui_language", "fa"),
            ("theme", "dark"),
            ("whisper_model", "en-fa"),
            ("default_language", "auto"),
            ("diarization_sensitivity", "0.5"),
            ("max_speakers", "8"),
            ("transcription_provider", "local"),
            ("external_api_url", ""),
            ("external_api_key", ""),
            ("external_api_model", "whisper-1"),
        ];
        for (k, v) in defaults {
            let _ = conn.execute(
                "INSERT OR IGNORE INTO settings (key, value) VALUES (?, ?)",
                params![k, v],
            );
        }
        Ok(())
    }

    fn get_settings(&self) -> HashMap<String, String> {
        let _g = self.db_lock.lock().unwrap();
        let mut map = HashMap::new();
        map.insert("ui_language".into(), "fa".into());
        map.insert("theme".into(), "dark".into());
        map.insert("whisper_model".into(), "en-fa".into());
        map.insert("default_language".into(), "auto".into());
        map.insert("diarization_sensitivity".into(), "0.5".into());
        map.insert("max_speakers".into(), "8".into());
        map.insert("transcription_provider".into(), "local".into());
        map.insert("external_api_url".into(), "".into());
        map.insert("external_api_key".into(), "".into());
        map.insert("external_api_model".into(), "whisper-1".into());
        if let Ok(conn) = self.open_db() {
            if let Ok(mut stmt) = conn.prepare("SELECT key, value FROM settings") {
                if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) {
                    for row in rows.flatten() {
                        map.insert(row.0, row.1);
                    }
                }
            }
        }
        map
    }

    fn set_session_status(&self, session_id: &str, status: &str, progress: i64, message: &str) {
        let _g = self.db_lock.lock().unwrap();
        if let Ok(conn) = self.open_db() {
            let _ = conn.execute(
                "UPDATE sessions SET status = ?, progress = ?, status_message = ?, updated_at = ? WHERE id = ?",
                params![status, progress, message, utc_now_iso(), session_id],
            );
        }
    }

    fn load_voiceprints(&self) -> Vec<VoiceprintInput> {
        let _g = self.db_lock.lock().unwrap();
        let mut out = Vec::new();
        if let Ok(conn) = self.open_db() {
            if let Ok(mut stmt) = conn.prepare("SELECT id, name, color, embedding_json FROM voiceprints") {
                if let Ok(rows) = stmt.query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                    ))
                }) {
                    for row in rows.flatten() {
                        let emb: Vec<f64> = serde_json::from_str(&row.3).unwrap_or_default();
                        out.push(VoiceprintInput {
                            id: row.0,
                            name: row.1,
                            color: row.2,
                            embedding: emb,
                        });
                    }
                }
            }
        }
        out
    }

    fn model_path(&self, model_id: &str) -> PathBuf {
        let fname = MODELS_CATALOG
            .iter()
            .find(|m| m.id == model_id)
            .map(|m| m.filename)
            .unwrap_or("en-fa.tzf");
        self.models_dir.join(fname)
    }

    fn is_model_cached(&self, model_id: &str) -> bool {
        fs::metadata(self.model_path(model_id))
            .map(|m| m.len() > 1_000_000)
            .unwrap_or(false)
    }

    fn is_core_cached(&self, filename: &str) -> bool {
        fs::metadata(self.models_dir.join(filename))
            .map(|m| m.len() > 100_000)
            .unwrap_or(false)
    }

    fn download_and_gunzip(&self, remote_gz: &str, dest: &Path) -> Result<PathBuf, String> {
        if fs::metadata(dest).map(|m| m.len() > 50_000).unwrap_or(false) {
            return Ok(dest.to_path_buf());
        }
        if let Some(p) = dest.parent() {
            fs::create_dir_all(p).map_err(|e| format!("Failed creating model dir: {e}"))?;
        }
        let url = format!("{TINYASR_HF_BASE}/{remote_gz}");
        let resp = ureq::get(&url)
            .call()
            .map_err(|e| format!("Download failed for {remote_gz}: {e}"))?;
        let tmp = dest.with_extension("tmp");
        {
            let mut decoder = GzDecoder::new(resp.into_reader());
            let mut out = File::create(&tmp).map_err(|e| format!("Failed creating tmp file: {e}"))?;
            io::copy(&mut decoder, &mut out).map_err(|e| format!("Decompression failed: {e}"))?;
        }
        fs::rename(&tmp, dest).map_err(|e| format!("Failed moving model file: {e}"))?;
        Ok(dest.to_path_buf())
    }

    fn ensure_core_files(&self) -> Result<(), String> {
        let _g = self.dl_lock.lock().unwrap();
        for (fname, gz) in [
            ("silero_vad.onnx", "silero_vad.onnx.gz"),
            ("tinylid.bin", "tinylid.bin.gz"),
            ("tinypar.tpar", "tinypar.tpar.gz"),
        ] {
            let dest = self.models_dir.join(fname);
            if !self.is_core_cached(fname) {
                self.download_and_gunzip(gz, &dest)?;
            }
        }
        Ok(())
    }

    fn ensure_model(&self, model_id: &str) -> Result<PathBuf, String> {
        self.ensure_core_files()?;
        let _g = self.dl_lock.lock().unwrap();
        let entry = MODELS_CATALOG
            .iter()
            .find(|m| m.id == model_id)
            .unwrap_or(&MODELS_CATALOG[0]);
        let dest = self.models_dir.join(entry.filename);
        if !self.is_model_cached(entry.id) {
            self.download_and_gunzip(entry.remote_gz, &dest)?;
        }
        Ok(dest)
    }

    fn resolve_model_id(&self, preferred: &str, requested_lang: &str) -> String {
        let lang = requested_lang.trim().to_ascii_lowercase();
        let pref = MODELS_CATALOG
            .iter()
            .find(|m| m.id == preferred)
            .unwrap_or(&MODELS_CATALOG[0]);
        if lang.is_empty() || lang == "auto" || pref.languages.contains(&lang.as_str()) {
            return pref.id.to_string();
        }
        if let Some(cached) = MODELS_CATALOG
            .iter()
            .find(|m| m.languages.contains(&lang.as_str()) && self.is_model_cached(m.id))
        {
            return cached.id.to_string();
        }
        if let Some(any_match) = MODELS_CATALOG
            .iter()
            .find(|m| m.languages.contains(&lang.as_str()))
        {
            return any_match.id.to_string();
        }
        pref.id.to_string()
    }

    fn recompute_insights(
        &self,
        session_id: &str,
        engine_meta: Option<(String, Option<String>, HashMap<String, f64>)>,
    ) {
        let _g = self.db_lock.lock().unwrap();
        let Ok(conn) = self.open_db() else { return };

        let prev_summary: Value = conn
            .query_row(
                "SELECT summary_json FROM sessions WHERE id = ?",
                params![session_id],
                |r| r.get::<_, String>(0),
            )
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_else(|| json!({}));

        let mut speakers = Vec::new();
        if let Ok(mut stmt) = conn.prepare(
            "SELECT id, display_name, color FROM session_speakers WHERE session_id = ? ORDER BY label ASC",
        ) {
            if let Ok(rows) = stmt.query_map(params![session_id], |r| {
                Ok(InsightSpeakerInput {
                    id: r.get(0)?,
                    display_name: r.get(1)?,
                    color: r.get(2)?,
                })
            }) {
                speakers = rows.flatten().collect();
            }
        }

        let mut segments = Vec::new();
        if let Ok(mut stmt) = conn.prepare(
            "SELECT id, speaker_id, start_sec, end_sec, text, is_bookmarked FROM segments WHERE session_id = ? ORDER BY start_sec ASC",
        ) {
            if let Ok(rows) = stmt.query_map(params![session_id], |r| {
                Ok(InsightSegmentInput {
                    id: r.get(0)?,
                    speaker_id: r.get(1)?,
                    start_sec: r.get(2)?,
                    end_sec: r.get(3)?,
                    text: r.get(4)?,
                    is_bookmarked: r.get::<_, i64>(5)? != 0,
                })
            }) {
                segments = rows.flatten().collect();
            }
        }

        let (engine, model_id, timing_ms) = engine_meta.unwrap_or_else(|| {
            let eng = prev_summary["engine"]
                .as_str()
                .unwrap_or("rust-tinyasr")
                .to_string();
            let mid = prev_summary["model_id"].as_str().map(|s| s.to_string());
            let tm: HashMap<String, f64> =
                serde_json::from_value(prev_summary["timing_ms"].clone()).unwrap_or_default();
            (eng, mid, tm)
        });

        let (insights, stats) =
            compute_session_insights(&speakers, &segments, engine, model_id, timing_ms);

        for st in stats {
            let _ = conn.execute(
                "UPDATE session_speakers SET talk_time_sec = ?, word_count = ?, segment_count = ? WHERE id = ?",
                params![st.talk_time_sec, st.word_count as i64, st.segment_count as i64, st.id],
            );
        }

        if let Ok(js) = serde_json::to_string(&insights) {
            let _ = conn.execute(
                "UPDATE sessions SET summary_json = ?, updated_at = ? WHERE id = ?",
                params![js, utc_now_iso(), session_id],
            );
        }
    }

    fn load_session_detail(&self, session_id: &str) -> Result<Value, StatusCode> {
        let _g = self.db_lock.lock().unwrap();
        let conn = self.open_db().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let srow = conn
            .query_row(
                "SELECT id, title, category, language, detected_language, status, progress, status_message, duration_sec, audio_filename, wav_filename, waveform_json, summary_json, bookmarks_json, created_at, updated_at FROM sessions WHERE id = ?",
                params![session_id],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, i64>(6)?,
                        r.get::<_, String>(7)?,
                        r.get::<_, f64>(8)?,
                        r.get::<_, Option<String>>(9)?,
                        r.get::<_, Option<String>>(10)?,
                        r.get::<_, String>(11)?,
                        r.get::<_, String>(12)?,
                        r.get::<_, String>(13)?,
                        r.get::<_, String>(14)?,
                        r.get::<_, String>(15)?,
                    ))
                },
            )
            .map_err(|_| StatusCode::NOT_FOUND)?;

        let mut spk_rows = Vec::new();
        if let Ok(mut stmt) = conn.prepare(
            "SELECT id, session_id, label, display_name, color, voiceprint_id, talk_time_sec, word_count, segment_count FROM session_speakers WHERE session_id = ? ORDER BY label ASC",
        ) {
            if let Ok(rows) = stmt.query_map(params![session_id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, Option<String>>(5)?,
                    r.get::<_, f64>(6)?,
                    r.get::<_, i64>(7)?,
                    r.get::<_, i64>(8)?,
                ))
            }) {
                spk_rows = rows.flatten().collect();
            }
        }

        let total_talk: f64 = spk_rows.iter().map(|r| r.6).sum();
        let mut spk_meta: HashMap<String, (String, String)> = HashMap::new();
        let mut speakers = Vec::new();
        for r in spk_rows {
            let ratio = if total_talk > 0.0 {
                ((r.6 / total_talk) * 10000.0).round() / 10000.0
            } else {
                0.0
            };
            let wpm = if r.6 > 2.0 {
                ((r.7 as f64 / (r.6 / 60.0)) * 10.0).round() / 10.0
            } else {
                0.0
            };
            spk_meta.insert(r.0.clone(), (r.3.clone(), r.4.clone()));
            speakers.push(json!({
                "id": r.0,
                "session_id": r.1,
                "label": r.2,
                "display_name": r.3,
                "color": r.4,
                "voiceprint_id": r.5,
                "talk_time_sec": (r.6 * 100.0).round() / 100.0,
                "talk_ratio": ratio,
                "word_count": r.7,
                "wpm": wpm,
                "segment_count": r.8,
            }));
        }

        let mut segments = Vec::new();
        if let Ok(mut stmt) = conn.prepare(
            "SELECT id, session_id, speaker_id, start_sec, end_sec, text, confidence, is_bookmarked, note, words_json FROM segments WHERE session_id = ? ORDER BY start_sec ASC",
        ) {
            if let Ok(rows) = stmt.query_map(params![session_id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, f64>(3)?,
                    r.get::<_, f64>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, f64>(6)?,
                    r.get::<_, i64>(7)?,
                    r.get::<_, String>(8)?,
                    r.get::<_, String>(9)?,
                ))
            }) {
                for r in rows.flatten() {
                    let (sname, scolor) = spk_meta
                        .get(&r.2)
                        .cloned()
                        .unwrap_or_else(|| ("Speaker".into(), "#06B6D4".into()));
                    let words: Value = serde_json::from_str(&r.9).unwrap_or_else(|_| json!([]));
                    segments.push(json!({
                        "id": r.0,
                        "session_id": r.1,
                        "speaker_id": r.2,
                        "speaker_name": sname,
                        "speaker_color": scolor,
                        "start_sec": r.3,
                        "end_sec": r.4,
                        "text": r.5,
                        "confidence": r.6,
                        "is_bookmarked": r.7 != 0,
                        "note": r.8,
                        "words": words,
                    }));
                }
            }
        }

        let waveform: Value = serde_json::from_str(&srow.11).unwrap_or_else(|_| json!([]));
        let insights: SessionInsights =
            serde_json::from_str(&srow.12).unwrap_or_default();
        let bookmarks: Value = serde_json::from_str(&srow.13).unwrap_or_else(|_| json!([]));
        let audio_url = if srow.10.is_some() || srow.9.is_some() {
            Some(format!("/api/sessions/{session_id}/audio"))
        } else {
            None
        };

        Ok(json!({
            "id": srow.0,
            "title": srow.1,
            "category": srow.2,
            "language": srow.3,
            "detected_language": srow.4,
            "status": srow.5,
            "progress": srow.6,
            "status_message": srow.7,
            "duration_sec": srow.8,
            "audio_url": audio_url,
            "waveform": waveform,
            "bookmarks": bookmarks,
            "speakers": speakers,
            "segments": segments,
            "insights": insights,
            "created_at": srow.14,
            "updated_at": srow.15,
        }))
    }
}

fn process_session_bg(
    state: AppState,
    session_id: String,
    num_speakers: Option<usize>,
    requested_lang: String,
) {
    let result: Result<(), String> = (|| {
        let t_total = Instant::now();
        let settings = state.get_settings();
        let pref_model = settings
            .get("whisper_model")
            .cloned()
            .unwrap_or_else(|| "en-fa".into());
        let sensitivity: f64 = settings
            .get("diarization_sensitivity")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.5);
        let max_speakers: usize = settings
            .get("max_speakers")
            .and_then(|s| s.parse().ok())
            .unwrap_or(8);

        let (audio_fn, wav_fn, title) = {
            let _g = state.db_lock.lock().unwrap();
            let conn = state.open_db()?;
            conn.query_row(
                "SELECT audio_filename, wav_filename, title FROM sessions WHERE id = ?",
                params![session_id],
                |r| {
                    Ok((
                        r.get::<_, Option<String>>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                },
            )
            .map_err(|e| format!("Session not found: {e}"))?
        };

        state.set_session_status(&session_id, "processing", 15, "در حال آماده‌سازی صدا...");

        let t_audio = Instant::now();
        let (samples, sr, wav_filename) = if let Some(wf) = wav_fn.filter(|f| state.audio_dir.join(f).exists()) {
            let (s, r) = load_wav_16k_f32(&state.audio_dir.join(&wf))?;
            (s, r, wf)
        } else if let Some(af) = audio_fn.filter(|f| state.audio_dir.join(f).exists()) {
            let wf = format!("{session_id}.wav");
            let (s, r) = decode_audio_any_to_16k_wav(
                &state.audio_dir.join(&af),
                &state.audio_dir.join(&wf),
            )?;
            let _g = state.db_lock.lock().unwrap();
            let conn = state.open_db()?;
            let _ = conn.execute(
                "UPDATE sessions SET wav_filename = ?, updated_at = ? WHERE id = ?",
                params![wf, utc_now_iso(), session_id],
            );
            (s, r, wf)
        } else {
            return Err("Audio file not found.".into());
        };
        let _ = wav_filename;
        let duration_sec = ((samples.len() as f64 / sr as f64) * 1000.0).round() / 1000.0;
        let waveform = extract_waveform_peaks(&samples, 220);
        let audio_ms = (t_audio.elapsed().as_secs_f64() * 10000.0).round() / 10.0;

        let target_model_id = state.resolve_model_id(&pref_model, &requested_lang);
        state.set_session_status(
            &session_id,
            "processing",
            35,
            &format!("در حال آماده‌سازی مدل TinyASR ({target_model_id})..."),
        );
        let asr_path = state.ensure_model(&target_model_id)?;
        let vad_path = state.models_dir.join("silero_vad.onnx");
        let lid_path = state.models_dir.join("tinylid.bin");
        let para_path = state.models_dir.join("tinypar.tpar");
        let spk_model_path = state.models_dir.join("speaker_embedding.onnx");

        state.set_session_status(
            &session_id,
            "processing",
            58,
            "در حال تفکیک عصبی گویندگان و تبدیل گفتار به متن...",
        );

        let t_diar = Instant::now();
        let vad_obj = fs::read(&vad_path).ok().and_then(|b| Vad::from_onnx(&b).ok());
        let spk_model_obj = if spk_model_path.exists() {
            NeuralSpeakerModel::load(&spk_model_path).ok()
        } else {
            None
        };
        let voiceprints = state.load_voiceprints();
        let diar = diarize_samples(
            &samples,
            sr,
            vad_obj.as_ref(),
            spk_model_obj.as_ref(),
            num_speakers,
            max_speakers,
            sensitivity,
            &voiceprints,
        );
        let vad_diarization_ms = (t_diar.elapsed().as_secs_f64() * 10000.0).round() / 10.0;

        let mut context_texts = vec![title];
        for vp in voiceprints.iter().take(12) {
            context_texts.push(vp.name.clone());
        }

        let t_asr = Instant::now();
        let asr_res = transcribe_samples(
            &samples,
            &asr_path,
            &vad_path,
            Some(&lid_path),
            Some(&para_path),
            &requested_lang,
            4,
            &context_texts,
        )?;
        let asr_ms = (t_asr.elapsed().as_secs_f64() * 10000.0).round() / 10.0;

        let align_words: Vec<AlignWordInput> = asr_res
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
        let t_align = Instant::now();
        let aligned = align_words_with_turns(&align_words, &diar.turns, 1.8);
        let align_ms = (t_align.elapsed().as_secs_f64() * 10000.0).round() / 10.0;

        state.set_session_status(&session_id, "processing", 92, "در حال تحلیل و خلاصه‌سازی...");

        {
            let _g = state.db_lock.lock().unwrap();
            let conn = state.open_db()?;
            conn.execute("DELETE FROM segments WHERE session_id = ?", params![session_id])
                .map_err(|e| e.to_string())?;
            conn.execute("DELETE FROM session_speakers WHERE session_id = ?", params![session_id])
                .map_err(|e| e.to_string())?;

            let mut spk_ids: HashMap<usize, String> = HashMap::new();
            for spk in &diar.speakers {
                let sid = short_id();
                spk_ids.insert(spk.index, sid.clone());
                conn.execute(
                    "INSERT INTO session_speakers (id, session_id, label, display_name, color, voiceprint_id, embedding_json, talk_time_sec, word_count, segment_count) VALUES (?, ?, ?, ?, ?, ?, ?, 0, 0, 0)",
                    params![
                        sid,
                        session_id,
                        spk.label,
                        spk.display_name,
                        spk.color,
                        spk.voiceprint_id,
                        serde_json::to_string(&spk.embedding).unwrap_or_else(|_| "[]".into()),
                    ],
                )
                .map_err(|e| e.to_string())?;
            }

            let fallback = spk_ids.values().next().cloned().unwrap_or_else(|| {
                let fid = short_id();
                let _ = conn.execute(
                    "INSERT INTO session_speakers (id, session_id, label, display_name, color, voiceprint_id, embedding_json, talk_time_sec, word_count, segment_count) VALUES (?, ?, 'SPEAKER_01', 'گوینده ۱', ?, NULL, '[]', 0, 0, 0)",
                    params![fid, session_id, SPEAKER_PALETTE[0]],
                );
                fid
            });

            for seg in &aligned {
                let target_spk = spk_ids.get(&seg.speaker_index).cloned().unwrap_or_else(|| fallback.clone());
                conn.execute(
                    "INSERT INTO segments (id, session_id, speaker_id, start_sec, end_sec, text, confidence, is_bookmarked, note, words_json) VALUES (?, ?, ?, ?, ?, ?, ?, 0, '', ?)",
                    params![
                        short_id(),
                        session_id,
                        target_spk,
                        seg.start_sec,
                        seg.end_sec,
                        seg.text,
                        seg.confidence,
                        serde_json::to_string(&seg.words).unwrap_or_else(|_| "[]".into()),
                    ],
                )
                .map_err(|e| e.to_string())?;
            }

            conn.execute(
                "UPDATE sessions SET duration_sec = ?, waveform_json = ?, detected_language = ?, updated_at = ? WHERE id = ?",
                params![
                    duration_sec,
                    serde_json::to_string(&waveform).unwrap_or_else(|_| "[]".into()),
                    asr_res.language,
                    utc_now_iso(),
                    session_id,
                ],
            )
            .map_err(|e| e.to_string())?;
        }

        let mut timing = HashMap::new();
        timing.insert("audio_ms".into(), audio_ms);
        timing.insert("vad_diarization_ms".into(), vad_diarization_ms);
        timing.insert("asr_ms".into(), asr_ms);
        timing.insert("align_ms".into(), align_ms);
        timing.insert("total_ms".into(), (t_total.elapsed().as_secs_f64() * 10000.0).round() / 10.0);

        state.recompute_insights(
            &session_id,
            Some(("rust-tinyasr".into(), Some(target_model_id), timing)),
        );
        state.set_session_status(&session_id, "completed", 100, "پردازش با موفقیت تکمیل شد.");
        Ok(())
    })();

    if let Err(err) = result {
        state.set_session_status(&session_id, "failed", 0, &format!("خطا در پردازش: {err}"));
    }
}

fn rediarize_bg(
    state: AppState,
    session_id: String,
    num_speakers: Option<usize>,
    sensitivity: f64,
) {
    let result: Result<(), String> = (|| {
        let t_total = Instant::now();
        let settings = state.get_settings();
        let max_speakers: usize = settings
            .get("max_speakers")
            .and_then(|s| s.parse().ok())
            .unwrap_or(8);

        let (wav_fn, raw_words) = {
            let _g = state.db_lock.lock().unwrap();
            let conn = state.open_db()?;
            let wf: Option<String> = conn
                .query_row(
                    "SELECT wav_filename FROM sessions WHERE id = ?",
                    params![session_id],
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())?;
            let wf = wf.ok_or("WAV audio not found")?;
            let mut words = Vec::new();
            let mut stmt = conn
                .prepare("SELECT start_sec, end_sec, text, confidence, words_json FROM segments WHERE session_id = ? ORDER BY start_sec ASC")
                .map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map(params![session_id], |r| {
                    Ok((
                        r.get::<_, f64>(0)?,
                        r.get::<_, f64>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, f64>(3)?,
                        r.get::<_, String>(4)?,
                    ))
                })
                .map_err(|e| e.to_string())?;
            for r in rows.flatten() {
                let parsed: Vec<AlignWordInput> = serde_json::from_str(&r.4).unwrap_or_default();
                if parsed.is_empty() {
                    words.push(AlignWordInput {
                        word: r.2,
                        start: r.0,
                        end: r.1,
                        join: false,
                        probability: r.3,
                    });
                } else {
                    words.extend(parsed);
                }
            }
            (wf, words)
        };

        let (samples, sr) = load_wav_16k_f32(&state.audio_dir.join(&wav_fn))?;
        let vad_path = state.models_dir.join("silero_vad.onnx");
        let spk_model_path = state.models_dir.join("speaker_embedding.onnx");
        let vad_obj = fs::read(&vad_path).ok().and_then(|b| Vad::from_onnx(&b).ok());
        let spk_model_obj = if spk_model_path.exists() {
            NeuralSpeakerModel::load(&spk_model_path).ok()
        } else {
            None
        };
        let voiceprints = state.load_voiceprints();
        let diar = diarize_samples(
            &samples,
            sr,
            vad_obj.as_ref(),
            spk_model_obj.as_ref(),
            num_speakers,
            max_speakers,
            sensitivity,
            &voiceprints,
        );
        let aligned = align_words_with_turns(&raw_words, &diar.turns, 1.8);

        {
            let _g = state.db_lock.lock().unwrap();
            let conn = state.open_db()?;
            conn.execute("DELETE FROM segments WHERE session_id = ?", params![session_id])
                .map_err(|e| e.to_string())?;
            conn.execute("DELETE FROM session_speakers WHERE session_id = ?", params![session_id])
                .map_err(|e| e.to_string())?;

            let mut spk_ids = HashMap::new();
            for spk in &diar.speakers {
                let sid = short_id();
                spk_ids.insert(spk.index, sid.clone());
                conn.execute(
                    "INSERT INTO session_speakers (id, session_id, label, display_name, color, voiceprint_id, embedding_json, talk_time_sec, word_count, segment_count) VALUES (?, ?, ?, ?, ?, ?, ?, 0, 0, 0)",
                    params![
                        sid,
                        session_id,
                        spk.label,
                        spk.display_name,
                        spk.color,
                        spk.voiceprint_id,
                        serde_json::to_string(&spk.embedding).unwrap_or_else(|_| "[]".into()),
                    ],
                )
                .map_err(|e| e.to_string())?;
            }
            let fallback = spk_ids.values().next().cloned().unwrap_or_default();
            for seg in &aligned {
                let target = spk_ids.get(&seg.speaker_index).cloned().unwrap_or_else(|| fallback.clone());
                conn.execute(
                    "INSERT INTO segments (id, session_id, speaker_id, start_sec, end_sec, text, confidence, is_bookmarked, note, words_json) VALUES (?, ?, ?, ?, ?, ?, ?, 0, '', ?)",
                    params![
                        short_id(),
                        session_id,
                        target,
                        seg.start_sec,
                        seg.end_sec,
                        seg.text,
                        seg.confidence,
                        serde_json::to_string(&seg.words).unwrap_or_else(|_| "[]".into()),
                    ],
                )
                .map_err(|e| e.to_string())?;
            }
        }

        let mut timing = HashMap::new();
        timing.insert("total_ms".into(), (t_total.elapsed().as_secs_f64() * 10000.0).round() / 10.0);
        state.recompute_insights(&session_id, Some(("rust-tinyasr".into(), settings.get("whisper_model").cloned(), timing)));
        state.set_session_status(&session_id, "completed", 100, "تفکیک مجدد با موفقیت انجام شد.");
        Ok(())
    })();

    if let Err(err) = result {
        state.set_session_status(&session_id, "failed", 0, &format!("خطا در تفکیک مجدد: {err}"));
    }
}

// ---------- Handlers ----------

async fn health_handler(State(state): State<AppState>) -> Json<Value> {
    let s = state.get_settings();
    let active = s.get("whisper_model").cloned().unwrap_or_else(|| "en-fa".into());
    Json(json!({
        "status": "ok",
        "app": "Seda Studio",
        "engine": "rust-tinyasr",
        "rust_binary": true,
        "ffmpeg": false,
        "active_model": active,
        "active_model_cached": state.is_model_cached(&active),
        "silero_vad_cached": state.is_core_cached("silero_vad.onnx"),
        "tinylid_cached": state.is_core_cached("tinylid.bin"),
        "neural_diarization": state.models_dir.join("speaker_embedding.onnx").exists(),
        "provider": s.get("transcription_provider").cloned().unwrap_or_else(|| "local".into()),
    }))
}

async fn get_settings_handler(State(state): State<AppState>) -> Json<Value> {
    let s = state.get_settings();
    Json(json!({
        "ui_language": s.get("ui_language").cloned().unwrap_or_else(|| "fa".into()),
        "theme": s.get("theme").cloned().unwrap_or_else(|| "dark".into()),
        "whisper_model": s.get("whisper_model").cloned().unwrap_or_else(|| "en-fa".into()),
        "default_language": s.get("default_language").cloned().unwrap_or_else(|| "auto".into()),
        "diarization_sensitivity": s.get("diarization_sensitivity").and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.5),
        "max_speakers": s.get("max_speakers").and_then(|v| v.parse::<i64>().ok()).unwrap_or(8),
        "transcription_provider": s.get("transcription_provider").cloned().unwrap_or_else(|| "local".into()),
        "external_api_url": s.get("external_api_url").cloned().unwrap_or_default(),
        "external_api_key_set": !s.get("external_api_key").map(|k| k.is_empty()).unwrap_or(true),
        "external_api_model": s.get("external_api_model").cloned().unwrap_or_else(|| "whisper-1".into()),
    }))
}

async fn patch_settings_handler(
    State(state): State<AppState>,
    Json(payload): Json<Value>,
) -> Json<Value> {
    if let Some(obj) = payload.as_object() {
        let _g = state.db_lock.lock().unwrap();
        if let Ok(conn) = state.open_db() {
            for (k, v) in obj {
                let val_str = match v {
                    Value::String(s) => s.clone(),
                    Value::Number(n) => n.to_string(),
                    Value::Bool(b) => b.to_string(),
                    _ => continue,
                };
                let _ = conn.execute(
                    "INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![k, val_str],
                );
            }
        }
    }
    get_settings_handler(State(state)).await
}

async fn list_models_handler(State(state): State<AppState>) -> Json<Value> {
    let s = state.get_settings();
    let active = s.get("whisper_model").cloned().unwrap_or_else(|| "en-fa".into());
    let dl_map = state.dl_state.lock().unwrap().clone();
    let items: Vec<Value> = MODELS_CATALOG
        .iter()
        .map(|m| {
            let cached = state.is_model_cached(m.id);
            let dl = dl_map
                .get(m.id)
                .cloned()
                .unwrap_or_else(|| if cached { "ready".into() } else { "idle".into() });
            json!({
                "id": m.id,
                "name": m.name,
                "languages": m.languages,
                "size_mb": m.size_mb,
                "speed": m.speed,
                "accuracy": m.accuracy,
                "description_fa": m.description_fa,
                "description_en": m.description_en,
                "cached": cached,
                "active": m.id == active,
                "download_status": dl,
            })
        })
        .collect();
    Json(Value::Array(items))
}

#[derive(Deserialize)]
struct DownloadReq {
    model_id: String,
}

async fn download_model_handler(
    State(state): State<AppState>,
    Json(req): Json<DownloadReq>,
) -> Result<Json<Value>, StatusCode> {
    if !MODELS_CATALOG.iter().any(|m| m.id == req.model_id) {
        return Err(StatusCode::BAD_REQUEST);
    }
    {
        let mut dl = state.dl_state.lock().unwrap();
        if dl.get(&req.model_id).map(|s| s.as_str()) == Some("downloading") {
            return Ok(Json(json!({ "model_id": req.model_id, "status": "downloading" })));
        }
        dl.insert(req.model_id.clone(), "downloading".into());
    }
    let st = state.clone();
    let mid = req.model_id.clone();
    std::thread::spawn(move || {
        let res = st.ensure_model(&mid);
        let mut dl = st.dl_state.lock().unwrap();
        match res {
            Ok(_) => { dl.insert(mid, "ready".into()); }
            Err(e) => { dl.insert(mid, format!("failed:{e}")); }
        }
    });
    Ok(Json(json!({ "model_id": req.model_id, "status": "downloading" })))
}

#[derive(Deserialize)]
struct ListSessionsQuery {
    #[serde(default)]
    q: String,
    #[serde(default = "default_all")]
    category: String,
}

fn default_all() -> String {
    "all".into()
}

async fn list_sessions_handler(
    State(state): State<AppState>,
    Query(query): Query<ListSessionsQuery>,
) -> Json<Value> {
    let q = query.q.trim().to_lowercase();
    let cat = query.category.trim().to_lowercase();
    let _g = state.db_lock.lock().unwrap();
    let Ok(conn) = state.open_db() else { return Json(json!([])) };

    let mut out = Vec::new();
    let sql = if !cat.is_empty() && cat != "all" {
        "SELECT id, title, category, language, detected_language, status, progress, status_message, duration_sec, created_at, updated_at FROM sessions WHERE category = ?1 ORDER BY created_at DESC"
    } else {
        "SELECT id, title, category, language, detected_language, status, progress, status_message, duration_sec, created_at, updated_at FROM sessions ORDER BY created_at DESC"
    };

    let mut stmt = match conn.prepare(sql) {
        Ok(s) => s,
        Err(_) => return Json(json!([])),
    };
    let rows: Vec<_> = if !cat.is_empty() && cat != "all" {
        stmt.query_map(params![cat], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, f64>(8)?,
                r.get::<_, String>(9)?,
                r.get::<_, String>(10)?,
            ))
        })
        .ok()
        .map(|it| it.flatten().collect())
        .unwrap_or_default()
    } else {
        stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, f64>(8)?,
                r.get::<_, String>(9)?,
                r.get::<_, String>(10)?,
            ))
        })
        .ok()
        .map(|it| it.flatten().collect())
        .unwrap_or_default()
    };

    for row in rows {
        let mut colors = Vec::new();
        if let Ok(mut spk_st) = conn.prepare(
            "SELECT color FROM session_speakers WHERE session_id = ? ORDER BY label ASC",
        ) {
            if let Ok(it) = spk_st.query_map(params![row.0], |r| r.get::<_, String>(0)) {
                colors = it.flatten().collect();
            }
        }
        let mut seg_texts = Vec::new();
        if let Ok(mut seg_st) = conn.prepare(
            "SELECT text FROM segments WHERE session_id = ? ORDER BY start_sec ASC",
        ) {
            if let Ok(it) = seg_st.query_map(params![row.0], |r| r.get::<_, String>(0)) {
                seg_texts = it.flatten().collect();
            }
        }
        let joined = seg_texts.join(" ");
        if !q.is_empty() && !row.1.to_lowercase().contains(&q) && !joined.to_lowercase().contains(&q) {
            continue;
        }
        let snippet: String = if joined.chars().count() > 115 {
            format!("{}...", joined.chars().take(115).collect::<String>().trim())
        } else {
            joined
        };
        out.push(json!({
            "id": row.0,
            "title": row.1,
            "category": row.2,
            "language": row.3,
            "detected_language": row.4,
            "status": row.5,
            "progress": row.6,
            "status_message": row.7,
            "duration_sec": row.8,
            "speaker_count": colors.len(),
            "speaker_colors": colors.into_iter().take(6).collect::<Vec<_>>(),
            "segment_count": seg_texts.len(),
            "snippet": snippet,
            "created_at": row.9,
            "updated_at": row.10,
        }));
    }
    Json(Value::Array(out))
}

async fn upload_session_handler(
    State(state): State<AppState>,
    mut mp: Multipart,
) -> Result<Json<Value>, (StatusCode, String)> {
    let mut file_bytes: Option<Vec<u8>> = None;
    let mut filename = "recording.wav".to_string();
    let mut title = String::new();
    let mut category = "meeting".to_string();
    let mut language = "auto".to_string();
    let mut num_speakers: Option<usize> = None;
    let mut bookmarks_json = "[]".to_string();

    while let Some(field) = mp.next_field().await.map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))? {
        let name = field.name().unwrap_or("").to_string();
        match name.as_str() {
            "file" => {
                if let Some(fn_str) = field.file_name() {
                    if !fn_str.is_empty() {
                        filename = fn_str.to_string();
                    }
                }
                let data = field.bytes().await.map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
                file_bytes = Some(data.to_vec());
            }
            "title" => title = field.text().await.unwrap_or_default(),
            "category" => category = field.text().await.unwrap_or_else(|_| "meeting".into()),
            "language" => language = field.text().await.unwrap_or_else(|_| "auto".into()),
            "num_speakers" => {
                let txt = field.text().await.unwrap_or_default();
                num_speakers = txt.trim().parse::<usize>().ok().filter(|&v| (1..=12).contains(&v));
            }
            "bookmarks_json" => bookmarks_json = field.text().await.unwrap_or_else(|_| "[]".into()),
            _ => {}
        }
    }

    let bytes = file_bytes.filter(|b| !b.is_empty()).ok_or((StatusCode::BAD_REQUEST, "Empty audio file".into()))?;
    let sid = short_id();
    let ext = Path::new(&filename)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_else(|| "wav".into());
    let audio_fn = format!("{sid}_src.{ext}");
    fs::write(state.audio_dir.join(&audio_fn), &bytes)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    if !matches!(category.as_str(), "class" | "meeting" | "interview" | "note") {
        category = "meeting".into();
    }
    let eff_title = if title.trim().is_empty() {
        Path::new(&filename)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("جلسه جدید")
            .to_string()
    } else {
        title.trim().to_string()
    };
    let now = utc_now_iso();
    {
        let _g = state.db_lock.lock().unwrap();
        let conn = state.open_db().map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;
        conn.execute(
            "INSERT INTO sessions (id, title, category, language, status, progress, status_message, audio_filename, bookmarks_json, created_at, updated_at) VALUES (?, ?, ?, ?, 'queued', 5, 'در صف پردازش هوش مصنوعی...', ?, ?, ?, ?)",
            params![sid, eff_title, category, language, audio_fn, bookmarks_json, now, now],
        )
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    }

    let st = state.clone();
    let sid_bg = sid.clone();
    let lang_bg = language.clone();
    std::thread::spawn(move || process_session_bg(st, sid_bg, num_speakers, lang_bg));

    Ok(Json(json!({
        "id": sid,
        "title": eff_title,
        "category": category,
        "language": language,
        "status": "queued",
        "progress": 5,
        "status_message": "در صف پردازش هوش مصنوعی...",
        "duration_sec": 0.0,
        "speaker_count": 0,
        "speaker_colors": [],
        "segment_count": 0,
        "snippet": "",
        "created_at": now,
        "updated_at": now,
    })))
}

async fn demo_session_handler(
    State(state): State<AppState>,
    body: Option<Json<Value>>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let demo_src = state
        .demo_wav_path
        .clone()
        .filter(|p| p.exists())
        .ok_or((StatusCode::NOT_FOUND, "Bundled demo_meeting.wav not found".into()))?;

    let req = body.map(|b| b.0).unwrap_or_else(|| json!({}));
    let title = req["title"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("جلسه نمونه تیم محصول (چندنفره)")
        .to_string();
    let category = req["category"].as_str().unwrap_or("meeting").to_string();

    let sid = short_id();
    let wav_fn = format!("{sid}.wav");
    fs::copy(&demo_src, state.audio_dir.join(&wav_fn))
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let now = utc_now_iso();
    {
        let _g = state.db_lock.lock().unwrap();
        let conn = state.open_db().map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;
        conn.execute(
            "INSERT INTO sessions (id, title, category, language, status, progress, status_message, audio_filename, wav_filename, created_at, updated_at) VALUES (?, ?, ?, 'en', 'queued', 8, 'در حال آماده‌سازی جلسه نمونه...', ?, ?, ?, ?)",
            params![sid, title, category, wav_fn, wav_fn, now, now],
        )
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    }

    let st = state.clone();
    let sid_bg = sid.clone();
    std::thread::spawn(move || process_session_bg(st, sid_bg, None, "en".into()));

    Ok(Json(json!({
        "id": sid,
        "title": title,
        "category": category,
        "language": "en",
        "status": "queued",
        "progress": 8,
        "status_message": "در حال آماده‌سازی جلسه نمونه...",
        "duration_sec": 0.0,
        "speaker_count": 0,
        "speaker_colors": [],
        "segment_count": 0,
        "snippet": "",
        "created_at": now,
        "updated_at": now,
    })))
}

async fn get_session_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, StatusCode> {
    Ok(Json(state.load_session_detail(&id)?))
}

async fn patch_session_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    {
        let _g = state.db_lock.lock().unwrap();
        let conn = state.open_db().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        if let Some(t) = body["title"].as_str() {
            let _ = conn.execute(
                "UPDATE sessions SET title = ?, updated_at = ? WHERE id = ?",
                params![t.trim(), utc_now_iso(), id],
            );
        }
        if let Some(c) = body["category"].as_str() {
            let _ = conn.execute(
                "UPDATE sessions SET category = ?, updated_at = ? WHERE id = ?",
                params![c, utc_now_iso(), id],
            );
        }
    }
    Ok(Json(state.load_session_detail(&id)?))
}

async fn delete_session_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, StatusCode> {
    let files = {
        let _g = state.db_lock.lock().unwrap();
        let conn = state.open_db().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let row = conn
            .query_row(
                "SELECT audio_filename, wav_filename FROM sessions WHERE id = ?",
                params![id],
                |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, Option<String>>(1)?)),
            )
            .map_err(|_| StatusCode::NOT_FOUND)?;
        let _ = conn.execute("DELETE FROM sessions WHERE id = ?", params![id]);
        row
    };
    for fname in [files.0, files.1].into_iter().flatten() {
        let _ = fs::remove_file(state.audio_dir.join(fname));
    }
    Ok(Json(json!({ "deleted": true, "id": id })))
}

async fn stream_audio_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    req: Request<Body>,
) -> Result<Response, StatusCode> {
    let path = {
        let _g = state.db_lock.lock().unwrap();
        let conn = state.open_db().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let (wf, af) = conn
            .query_row(
                "SELECT wav_filename, audio_filename FROM sessions WHERE id = ?",
                params![id],
                |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, Option<String>>(1)?)),
            )
            .map_err(|_| StatusCode::NOT_FOUND)?;
        if let Some(w) = wf.filter(|f| state.audio_dir.join(f).exists()) {
            state.audio_dir.join(w)
        } else if let Some(a) = af.filter(|f| state.audio_dir.join(f).exists()) {
            state.audio_dir.join(a)
        } else {
            return Err(StatusCode::NOT_FOUND);
        }
    };
    let svc = ServeFile::new(path);
    match tower::ServiceExt::oneshot(svc, req).await {
        Ok(res) => Ok(res.into_response()),
        Err(_) => Err(StatusCode::INTERNAL_SERVER_ERROR),
    }
}

async fn rediarize_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let mut detail = state.load_session_detail(&id)?;
    let num_speakers = body["num_speakers"].as_u64().map(|n| n as usize);
    let sensitivity = body["sensitivity"].as_f64().unwrap_or(0.5);
    state.set_session_status(&id, "processing", 30, "در حال آغاز تفکیک مجدد...");
    let st = state.clone();
    let sid_bg = id.clone();
    std::thread::spawn(move || rediarize_bg(st, sid_bg, num_speakers, sensitivity));
    detail["status"] = json!("processing");
    detail["progress"] = json!(30);
    detail["status_message"] = json!("در حال آغاز تفکیک مجدد...");
    Ok(Json(detail))
}

async fn patch_segment_handler(
    State(state): State<AppState>,
    AxumPath((sid, seg_id)): AxumPath<(String, String)>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    {
        let _g = state.db_lock.lock().unwrap();
        let conn = state.open_db().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        if let Some(spk) = body["speaker_id"].as_str() {
            let _ = conn.execute(
                "UPDATE segments SET speaker_id = ? WHERE id = ? AND session_id = ?",
                params![spk, seg_id, sid],
            );
        }
        if let Some(txt) = body["text"].as_str() {
            let _ = conn.execute(
                "UPDATE segments SET text = ? WHERE id = ? AND session_id = ?",
                params![txt.trim(), seg_id, sid],
            );
        }
        if let Some(bm) = body["is_bookmarked"].as_bool() {
            let _ = conn.execute(
                "UPDATE segments SET is_bookmarked = ? WHERE id = ? AND session_id = ?",
                params![if bm { 1 } else { 0 }, seg_id, sid],
            );
        }
        if let Some(note) = body["note"].as_str() {
            let _ = conn.execute(
                "UPDATE segments SET note = ? WHERE id = ? AND session_id = ?",
                params![note.trim(), seg_id, sid],
            );
        }
    }
    state.recompute_insights(&sid, None);
    Ok(Json(state.load_session_detail(&sid)?))
}

#[derive(Deserialize)]
struct ExportQuery {
    #[serde(default = "default_md")]
    format: String,
}

fn default_md() -> String {
    "md".into()
}

async fn export_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Query(q): Query<ExportQuery>,
) -> Result<Response, StatusCode> {
    let detail = state.load_session_detail(&id)?;
    let (content, media_type) = export_session_value(&detail, &q.format);
    Ok(Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, media_type)
        .body(Body::from(content))
        .unwrap())
}

async fn patch_speaker_handler(
    State(state): State<AppState>,
    AxumPath((sid, spk_id)): AxumPath<(String, String)>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    {
        let _g = state.db_lock.lock().unwrap();
        let conn = state.open_db().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        if let Some(name) = body["display_name"].as_str().filter(|s| !s.trim().is_empty()) {
            let _ = conn.execute(
                "UPDATE session_speakers SET display_name = ? WHERE id = ? AND session_id = ?",
                params![name.trim(), spk_id, sid],
            );
        }
        if let Some(color) = body["color"].as_str().filter(|s| !s.trim().is_empty()) {
            let _ = conn.execute(
                "UPDATE session_speakers SET color = ? WHERE id = ? AND session_id = ?",
                params![color.trim(), spk_id, sid],
            );
        }
    }
    state.recompute_insights(&sid, None);
    Ok(Json(state.load_session_detail(&sid)?))
}

async fn merge_speakers_handler(
    State(state): State<AppState>,
    AxumPath(sid): AxumPath<String>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let src_id = body["source_speaker_id"].as_str().ok_or(StatusCode::BAD_REQUEST)?;
    let tgt_id = body["target_speaker_id"].as_str().ok_or(StatusCode::BAD_REQUEST)?;
    if src_id == tgt_id {
        return Err(StatusCode::BAD_REQUEST);
    }
    {
        let _g = state.db_lock.lock().unwrap();
        let conn = state.open_db().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let src: (String, i64) = conn
            .query_row(
                "SELECT embedding_json, segment_count FROM session_speakers WHERE id = ? AND session_id = ?",
                params![src_id, sid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|_| StatusCode::NOT_FOUND)?;
        let tgt: (String, i64) = conn
            .query_row(
                "SELECT embedding_json, segment_count FROM session_speakers WHERE id = ? AND session_id = ?",
                params![tgt_id, sid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|_| StatusCode::NOT_FOUND)?;

        let _ = conn.execute(
            "UPDATE segments SET speaker_id = ? WHERE session_id = ? AND speaker_id = ?",
            params![tgt_id, sid, src_id],
        );

        let e_src: Vec<f64> = serde_json::from_str(&src.0).unwrap_or_default();
        let e_tgt: Vec<f64> = serde_json::from_str(&tgt.0).unwrap_or_default();
        if !e_src.is_empty() && e_src.len() == e_tgt.len() {
            let ws = src.1.max(1) as f64;
            let wt = tgt.1.max(1) as f64;
            let mut merged: Vec<f64> = e_src
                .iter()
                .zip(e_tgt.iter())
                .map(|(a, b)| (a * ws + b * wt) / (ws + wt))
                .collect();
            safe_l2_normalize(&mut merged);
            let _ = conn.execute(
                "UPDATE session_speakers SET embedding_json = ? WHERE id = ?",
                params![serde_json::to_string(&merged).unwrap_or_else(|_| "[]".into()), tgt_id],
            );
        }
        let _ = conn.execute("DELETE FROM session_speakers WHERE id = ?", params![src_id]);
    }
    state.recompute_insights(&sid, None);
    Ok(Json(state.load_session_detail(&sid)?))
}

async fn enroll_speaker_handler(
    State(state): State<AppState>,
    AxumPath((sid, spk_id)): AxumPath<(String, String)>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let name = body["name"].as_str().unwrap_or("").trim().to_string();
    let role = body["role"].as_str().unwrap_or("").trim().to_string();
    if name.is_empty() {
        return Err(StatusCode::BAD_REQUEST);
    }
    let vp_id = short_id();
    let now = utc_now_iso();
    let color: String;
    {
        let _g = state.db_lock.lock().unwrap();
        let conn = state.open_db().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let (emb_json, spk_color): (String, String) = conn
            .query_row(
                "SELECT embedding_json, color FROM session_speakers WHERE id = ? AND session_id = ?",
                params![spk_id, sid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|_| StatusCode::NOT_FOUND)?;
        color = body["color"]
            .as_str()
            .filter(|c| !c.trim().is_empty())
            .unwrap_or(&spk_color)
            .to_string();
        let _ = conn.execute(
            "INSERT INTO voiceprints (id, name, role, color, embedding_json, sample_count, created_at) VALUES (?, ?, ?, ?, ?, 1, ?)",
            params![vp_id, name, role, color, emb_json, now],
        );
        let _ = conn.execute(
            "UPDATE session_speakers SET voiceprint_id = ?, display_name = ?, color = ? WHERE id = ?",
            params![vp_id, name, color, spk_id],
        );
    }
    state.recompute_insights(&sid, None);
    Ok(Json(json!({
        "id": vp_id,
        "name": name,
        "role": role,
        "color": color,
        "sample_count": 1,
        "created_at": now,
    })))
}

async fn list_voiceprints_handler(State(state): State<AppState>) -> Json<Value> {
    let _g = state.db_lock.lock().unwrap();
    let mut out = Vec::new();
    if let Ok(conn) = state.open_db() {
        if let Ok(mut stmt) = conn.prepare(
            "SELECT id, name, role, color, sample_count, created_at FROM voiceprints ORDER BY created_at DESC",
        ) {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok(json!({
                    "id": r.get::<_, String>(0)?,
                    "name": r.get::<_, String>(1)?,
                    "role": r.get::<_, String>(2)?,
                    "color": r.get::<_, String>(3)?,
                    "sample_count": r.get::<_, i64>(4)?,
                    "created_at": r.get::<_, String>(5)?,
                }))
            }) {
                out = rows.flatten().collect();
            }
        }
    }
    Json(Value::Array(out))
}

async fn enroll_voiceprint_audio_handler(
    State(state): State<AppState>,
    mut mp: Multipart,
) -> Result<Json<Value>, (StatusCode, String)> {
    let mut file_bytes = None;
    let mut filename = "sample.wav".to_string();
    let mut name = String::new();
    let mut role = String::new();
    let mut color = String::new();

    while let Some(field) = mp.next_field().await.map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))? {
        match field.name().unwrap_or("") {
            "file" => {
                if let Some(f) = field.file_name() {
                    filename = f.to_string();
                }
                file_bytes = Some(field.bytes().await.map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?.to_vec());
            }
            "name" => name = field.text().await.unwrap_or_default(),
            "role" => role = field.text().await.unwrap_or_default(),
            "color" => color = field.text().await.unwrap_or_default(),
            _ => {}
        }
    }

    let name = name.trim().to_string();
    if name.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "Name is required".into()));
    }
    let bytes = file_bytes.filter(|b| !b.is_empty()).ok_or((StatusCode::BAD_REQUEST, "Audio file is empty".into()))?;
    let ext = Path::new(&filename).extension().and_then(|e| e.to_str()).unwrap_or("wav");
    let src_tmp = state.audio_dir.join(format!("vp_{}.{}", short_id(), ext));
    let wav_tmp = state.audio_dir.join(format!("vp_{}.wav", short_id()));
    fs::write(&src_tmp, &bytes).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    let decoded = decode_audio_any_to_16k_wav(&src_tmp, &wav_tmp);
    let _ = fs::remove_file(&src_tmp);
    let _ = fs::remove_file(&wav_tmp);
    let (samples, sr) = decoded.map_err(|e| (StatusCode::BAD_REQUEST, e))?;

    let vad_obj = fs::read(state.models_dir.join("silero_vad.onnx"))
        .ok()
        .and_then(|b| Vad::from_onnx(&b).ok());
    let spk_model_path = state.models_dir.join("speaker_embedding.onnx");
    let spk_model_obj = if spk_model_path.exists() {
        NeuralSpeakerModel::load(&spk_model_path).ok()
    } else {
        None
    };
    let emb = extract_voiceprint(&samples, sr, vad_obj.as_ref(), spk_model_obj.as_ref())
        .map_err(|e| (StatusCode::BAD_REQUEST, e))?;

    let vp_id = short_id();
    let now = utc_now_iso();
    let eff_color: String;
    {
        let _g = state.db_lock.lock().unwrap();
        let conn = state.open_db().map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM voiceprints", [], |r| r.get(0))
            .unwrap_or(0);
        eff_color = if color.trim().is_empty() {
            SPEAKER_PALETTE[(count as usize) % SPEAKER_PALETTE.len()].to_string()
        } else {
            color.trim().to_string()
        };
        conn.execute(
            "INSERT INTO voiceprints (id, name, role, color, embedding_json, sample_count, created_at) VALUES (?, ?, ?, ?, ?, 1, ?)",
            params![
                vp_id,
                name,
                role.trim(),
                eff_color,
                serde_json::to_string(&emb).unwrap_or_else(|_| "[]".into()),
                now,
            ],
        )
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    }

    Ok(Json(json!({
        "id": vp_id,
        "name": name,
        "role": role.trim(),
        "color": eff_color,
        "sample_count": 1,
        "created_at": now,
    })))
}

async fn patch_voiceprint_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, StatusCode> {
    let _g = state.db_lock.lock().unwrap();
    let conn = state.open_db().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let row: (String, String, String, i64, String) = conn
        .query_row(
            "SELECT name, role, color, sample_count, created_at FROM voiceprints WHERE id = ?",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .map_err(|_| StatusCode::NOT_FOUND)?;
    let name = body["name"].as_str().filter(|s| !s.trim().is_empty()).unwrap_or(&row.0).trim().to_string();
    let role = body["role"].as_str().unwrap_or(&row.1).trim().to_string();
    let color = body["color"].as_str().filter(|s| !s.trim().is_empty()).unwrap_or(&row.2).trim().to_string();
    let _ = conn.execute(
        "UPDATE voiceprints SET name = ?, role = ?, color = ? WHERE id = ?",
        params![name, role, color, id],
    );
    Ok(Json(json!({
        "id": id,
        "name": name,
        "role": role,
        "color": color,
        "sample_count": row.3,
        "created_at": row.4,
    })))
}

async fn delete_voiceprint_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, StatusCode> {
    let _g = state.db_lock.lock().unwrap();
    let conn = state.open_db().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let changed = conn
        .execute("DELETE FROM voiceprints WHERE id = ?", params![id])
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if changed == 0 {
        return Err(StatusCode::NOT_FOUND);
    }
    Ok(Json(json!({ "deleted": true, "id": id })))
}

async fn spa_fallback_handler(
    State(state): State<AppState>,
    req: Request<Body>,
) -> Response {
    let raw_path = req.uri().path().trim_start_matches('/');
    if raw_path.starts_with("api/") {
        return (StatusCode::NOT_FOUND, "Not found").into_response();
    }
    let candidate = state.web_dir.join(raw_path);
    if !raw_path.is_empty() && candidate.exists() && candidate.is_file() {
        let svc = ServeFile::new(candidate);
        return match tower::ServiceExt::oneshot(svc, req).await {
            Ok(res) => res.into_response(),
            Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, "Static error").into_response(),
        };
    }
    let index = state.web_dir.join("index.html");
    let svc = ServeFile::new(index);
    match tower::ServiceExt::oneshot(svc, req).await {
        Ok(res) => res.into_response(),
        Err(_) => (StatusCode::NOT_FOUND, "Frontend bundle missing").into_response(),
    }
}

pub fn start_server_blocking(config: ServerConfig) -> Result<(), String> {
    let audio_dir = config.data_dir.join("audio");
    let db_path = config.data_dir.join("db").join("seda.db");
    fs::create_dir_all(&audio_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&config.models_dir).map_err(|e| e.to_string())?;

    let state = AppState {
        audio_dir,
        db_path,
        web_dir: config.web_dir,
        models_dir: config.models_dir,
        demo_wav_path: config.demo_wav_path,
        db_lock: Arc::new(Mutex::new(())),
        dl_state: Arc::new(Mutex::new(HashMap::new())),
        dl_lock: Arc::new(Mutex::new(())),
    };
    state.init_db()?;

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("Tokio runtime error: {e}"))?;

    rt.block_on(async move {
        let app = Router::new()
            .route("/api/health", get(health_handler))
            .route("/api/settings", get(get_settings_handler).patch(patch_settings_handler))
            .route("/api/models", get(list_models_handler))
            .route("/api/models/download", post(download_model_handler))
            .route("/api/sessions", get(list_sessions_handler))
            .route("/api/sessions/upload", post(upload_session_handler))
            .route("/api/sessions/demo", post(demo_session_handler))
            .route(
                "/api/sessions/{id}",
                get(get_session_handler)
                    .patch(patch_session_handler)
                    .delete(delete_session_handler),
            )
            .route("/api/sessions/{id}/audio", get(stream_audio_handler))
            .route("/api/sessions/{id}/rediarize", post(rediarize_handler))
            .route("/api/sessions/{sid}/segments/{seg_id}", patch(patch_segment_handler))
            .route("/api/sessions/{id}/export", get(export_handler))
            .route("/api/sessions/{sid}/speakers/{spk_id}", patch(patch_speaker_handler))
            .route("/api/sessions/{sid}/speakers/merge", post(merge_speakers_handler))
            .route("/api/sessions/{sid}/speakers/{spk_id}/enroll", post(enroll_speaker_handler))
            .route("/api/voiceprints", get(list_voiceprints_handler))
            .route("/api/voiceprints/enroll-audio", post(enroll_voiceprint_audio_handler))
            .route(
                "/api/voiceprints/{id}",
                patch(patch_voiceprint_handler).delete(delete_voiceprint_handler),
            )
            .fallback(spa_fallback_handler)
            .layer(DefaultBodyLimit::max(250 * 1024 * 1024))
            .layer(CorsLayer::permissive())
            .with_state(state);

        let addr = SocketAddr::from(([127, 0, 0, 1], config.port));
        let listener = tokio::net::TcpListener::bind(addr)
            .await
            .map_err(|e| format!("Bind failed on {addr}: {e}"))?;
        axum::serve(listener, app)
            .await
            .map_err(|e| format!("Server error: {e}"))
    })
}

pub fn spawn_server_background(config: ServerConfig) -> i32 {
    if SERVER_STARTED.get().is_some() {
        return 0;
    }
    let _ = SERVER_STARTED.set(());
    std::thread::Builder::new()
        .name("seda-http".to_string())
        .spawn(move || {
            if let Err(err) = start_server_blocking(config) {
                eprintln!("seda-engine server error: {err}");
            }
        })
        .map(|_| 0)
        .unwrap_or(-1)
}
