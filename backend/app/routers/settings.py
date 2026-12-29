from __future__ import annotations

import threading
from typing import Any

from fastapi import APIRouter, BackgroundTasks, HTTPException

from app.config import RUST_ENGINE_BIN, TINYASR_MODELS_CATALOG
from app.db import get_all_settings, update_settings_map
from app.models import ModelDownloadRequest, SettingsUpdateRequest
from app.services.audio import is_ffmpeg_available
from app.services.rust_engine import is_rust_engine_available
from app.services.tinyasr_models import (
    ensure_asr_model,
    is_core_file_cached,
    is_tinyasr_model_cached,
)

router = APIRouter(prefix="/api", tags=["settings"])

_download_state_lock = threading.Lock()
_download_state: dict[str, str] = {}  # model_id -> idle | downloading | ready | failed:<msg>


def _download_model_worker(model_id: str) -> None:
    with _download_state_lock:
        _download_state[model_id] = "downloading"
    try:
        ensure_asr_model(model_id)
        with _download_state_lock:
            _download_state[model_id] = "ready"
    except Exception as exc:
        with _download_state_lock:
            _download_state[model_id] = f"failed:{exc}"


@router.get("/health")
def health_check() -> dict[str, Any]:
    settings = get_all_settings()
    active_model = settings.get("whisper_model", "en-fa")
    return {
        "status": "ok",
        "app": "Seda Studio",
        "engine": "rust-tinyasr",
        "rust_binary": is_rust_engine_available(),
        "rust_path": str(RUST_ENGINE_BIN),
        "ffmpeg": is_ffmpeg_available(),
        "active_model": active_model,
        "active_model_cached": is_tinyasr_model_cached(active_model),
        "silero_vad_cached": is_core_file_cached("silero_vad.onnx"),
        "tinylid_cached": is_core_file_cached("tinylid.bin"),
        "provider": settings.get("transcription_provider", "local"),
    }


@router.get("/settings")
def get_settings() -> dict[str, Any]:
    raw = get_all_settings()
    return {
        "ui_language": raw["ui_language"],
        "theme": raw["theme"],
        "whisper_model": raw["whisper_model"],
        "default_language": raw["default_language"],
        "diarization_sensitivity": float(raw["diarization_sensitivity"]),
        "max_speakers": int(raw["max_speakers"]),
        "transcription_provider": raw["transcription_provider"],
        "external_api_url": raw["external_api_url"],
        "external_api_key_set": bool(raw["external_api_key"]),
        "external_api_model": raw["external_api_model"],
    }


@router.patch("/settings")
def patch_settings(payload: SettingsUpdateRequest) -> dict[str, Any]:
    updates: dict[str, str] = {}
    data = payload.model_dump(exclude_none=True)
    for k, v in data.items():
        updates[k] = str(v)
    if updates:
        update_settings_map(updates)
    return get_settings()


@router.get("/models")
def list_models() -> list[dict[str, Any]]:
    settings = get_all_settings()
    active = settings.get("whisper_model", "en-fa")
    out: list[dict[str, Any]] = []
    for item in TINYASR_MODELS_CATALOG:
        mid = item["id"]
        cached = is_tinyasr_model_cached(mid)
        with _download_state_lock:
            dl_state = _download_state.get(mid, "ready" if cached else "idle")
        out.append(
            {
                **item,
                "cached": cached,
                "active": mid == active,
                "download_status": dl_state,
            }
        )
    return out


@router.post("/models/download")
def download_model(payload: ModelDownloadRequest, background_tasks: BackgroundTasks) -> dict[str, str]:
    valid_ids = {m["id"] for m in TINYASR_MODELS_CATALOG}
    if payload.model_id not in valid_ids:
        raise HTTPException(status_code=400, detail="Unsupported TinyASR model ID.")
    with _download_state_lock:
        if _download_state.get(payload.model_id) == "downloading":
            return {"model_id": payload.model_id, "status": "downloading"}
        _download_state[payload.model_id] = "downloading"
    background_tasks.add_task(_download_model_worker, payload.model_id)
    return {"model_id": payload.model_id, "status": "downloading"}
