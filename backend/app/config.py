from __future__ import annotations

import os
from pathlib import Path

BASE_DIR = Path(__file__).resolve().parent.parent.parent
DATA_DIR = Path(os.environ.get("SEDA_DATA_DIR", BASE_DIR / "data"))
AUDIO_DIR = DATA_DIR / "audio"
DB_DIR = DATA_DIR / "db"
MODELS_DIR = DATA_DIR / "models"
TINYASR_MODELS_DIR = MODELS_DIR / "tinyasr"
DB_PATH = DB_DIR / "seda.db"
FRONTEND_DIST_DIR = BASE_DIR / "frontend" / "dist"

RUST_ENGINE_BIN = BASE_DIR / "engine" / "target" / "release" / (
    "seda-engine.exe" if os.name == "nt" else "seda-engine"
)

TINYASR_HF_BASE = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models"

for _d in (DATA_DIR, AUDIO_DIR, DB_DIR, MODELS_DIR, TINYASR_MODELS_DIR):
    _d.mkdir(parents=True, exist_ok=True)

# 8 accessible, visually distinct speaker colors
SPEAKER_PALETTE = [
    "#06B6D4",  # Cyan
    "#8B5CF6",  # Violet
    "#F59E0B",  # Amber
    "#10B981",  # Emerald
    "#F43F5E",  # Rose
    "#3B82F6",  # Blue
    "#F97316",  # Orange
    "#14B8A6",  # Teal
]

DEFAULT_SETTINGS: dict[str, str] = {
    "ui_language": "fa",
    "theme": "dark",
    "whisper_model": "en-fa",
    "default_language": "auto",
    "diarization_sensitivity": "0.5",
    "max_speakers": "8",
    "transcription_provider": "local",  # local | openai_compatible
    "external_api_url": "",
    "external_api_key": "",
    "external_api_model": "whisper-1",
}

TINYASR_CORE_FILES: dict[str, str] = {
    "silero_vad.onnx": "silero_vad.onnx.gz",
    "tinylid.bin": "tinylid.bin.gz",
    "tinypar.tpar": "tinypar.tpar.gz",
}

TINYASR_MODELS_CATALOG = [
    {
        "id": "en-fa",
        "name": "TinyASR Persian + English",
        "filename": "en-fa.tzf",
        "remote_gz": "en-fa.tzf.gz",
        "languages": ["fa", "en"],
        "size_mb": 29,
        "speed": "ultra_fast",
        "accuracy": "high",
        "description_fa": "مدل دوزبانه فارسی و انگلیسی از تلگرام (پیش‌فرض، بسیار سریع با موتور راست)",
        "description_en": "Bilingual Persian + English pack by Telegram (default, ultra-fast Rust SIMD)",
    },
    {
        "id": "fa",
        "name": "TinyASR Persian Specialist",
        "filename": "fa.tzf",
        "remote_gz": "fa.tzf.gz",
        "languages": ["fa"],
        "size_mb": 35,
        "speed": "ultra_fast",
        "accuracy": "very_high",
        "description_fa": "مدل تخصصی زبان فارسی برای کلاس‌ها و جلسات فارسی با دقت بالا",
        "description_en": "Dedicated Persian model optimized for Persian lectures and meetings",
    },
    {
        "id": "en-es-it-pt",
        "name": "TinyASR EN / ES / IT / PT",
        "filename": "en-es-it-pt.tzf",
        "remote_gz": "en-es-it-pt.tzf.gz",
        "languages": ["en", "es", "it", "pt"],
        "size_mb": 31,
        "speed": "ultra_fast",
        "accuracy": "high",
        "description_fa": "بسته انگلیسی، اسپانیایی، ایتالیایی و پرتغالی",
        "description_en": "English, Spanish, Italian, and Portuguese pack",
    },
    {
        "id": "en-ru-uk",
        "name": "TinyASR EN / RU / UK",
        "filename": "en-ru-uk.tzf",
        "remote_gz": "en-ru-uk.tzf.gz",
        "languages": ["en", "ru", "uk"],
        "size_mb": 32,
        "speed": "ultra_fast",
        "accuracy": "high",
        "description_fa": "بسته انگلیسی، روسی و اوکراینی",
        "description_en": "English, Russian, and Ukrainian pack",
    },
    {
        "id": "ar",
        "name": "TinyASR Arabic",
        "filename": "ar.tzf",
        "remote_gz": "ar.tzf.gz",
        "languages": ["ar"],
        "size_mb": 30,
        "speed": "ultra_fast",
        "accuracy": "high",
        "description_fa": "مدل تخصصی زبان عربی",
        "description_en": "Dedicated Arabic speech recognition model",
    },
    {
        "id": "tr-az",
        "name": "TinyASR Turkish / Azerbaijani",
        "filename": "tr-az.tzf",
        "remote_gz": "tr-az.tzf.gz",
        "languages": ["tr", "az"],
        "size_mb": 30,
        "speed": "ultra_fast",
        "accuracy": "high",
        "description_fa": "بسته زبان‌های ترکی استانبولی و آذربایجانی",
        "description_en": "Turkish and Azerbaijani language pack",
    },
    {
        "id": "fr-de",
        "name": "TinyASR French / German",
        "filename": "fr-de.tzf",
        "remote_gz": "fr-de.tzf.gz",
        "languages": ["fr", "de"],
        "size_mb": 31,
        "speed": "ultra_fast",
        "accuracy": "high",
        "description_fa": "بسته زبان‌های فرانسوی و آلمانی",
        "description_en": "French and German language pack",
    },
]

LEGACY_MODEL_IDS = {"tiny", "base", "small", "medium", "large-v3-turbo"}
