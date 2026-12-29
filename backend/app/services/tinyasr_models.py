from __future__ import annotations

import gzip
import shutil
import threading
from pathlib import Path
from typing import Any

import httpx

from app.config import (
    TINYASR_CORE_FILES,
    TINYASR_HF_BASE,
    TINYASR_MODELS_CATALOG,
    TINYASR_MODELS_DIR,
)

_dl_lock = threading.Lock()


def get_catalog_entry(model_id: str) -> dict[str, Any] | None:
    for item in TINYASR_MODELS_CATALOG:
        if item["id"] == model_id:
            return item
    return None


def get_model_path(model_id: str) -> Path:
    entry = get_catalog_entry(model_id)
    filename = entry["filename"] if entry else f"{model_id}.tzf"
    return TINYASR_MODELS_DIR / filename


def get_core_path(filename: str) -> Path:
    return TINYASR_MODELS_DIR / filename


def is_tinyasr_model_cached(model_id: str) -> bool:
    p = get_model_path(model_id)
    return p.exists() and p.stat().st_size > 1_000_000


def is_core_file_cached(filename: str) -> bool:
    p = get_core_path(filename)
    return p.exists() and p.stat().st_size > 100_000


def are_core_files_cached() -> bool:
    return is_core_file_cached("silero_vad.onnx") and is_core_file_cached("tinylid.bin")


def download_and_gunzip(remote_gz_name: str, local_path: Path) -> Path:
    """Download a .gz model file from TelegramMessenger/TinyASR and atomically decompress it."""
    local_path.parent.mkdir(parents=True, exist_ok=True)
    if local_path.exists() and local_path.stat().st_size > 50_000:
        return local_path

    url = f"{TINYASR_HF_BASE}/{remote_gz_name}"
    gz_tmp = local_path.with_suffix(local_path.suffix + ".gz.tmp")
    out_tmp = local_path.with_suffix(local_path.suffix + ".tmp")

    try:
        with httpx.Client(follow_redirects=True, timeout=300.0) as client:
            with client.stream("GET", url) as resp:
                resp.raise_for_status()
                with open(gz_tmp, "wb") as f:
                    for chunk in resp.iter_bytes(chunk_size=1024 * 128):
                        f.write(chunk)

        with gzip.open(gz_tmp, "rb") as src, open(out_tmp, "wb") as dst:
            shutil.copyfileobj(src, dst)

        out_tmp.replace(local_path)
        return local_path
    finally:
        for tmp in (gz_tmp, out_tmp):
            if tmp.exists():
                try:
                    tmp.unlink()
                except OSError:
                    pass


def ensure_core_files() -> dict[str, Path]:
    with _dl_lock:
        paths: dict[str, Path] = {}
        for filename, remote_gz in TINYASR_CORE_FILES.items():
            dest = get_core_path(filename)
            if not is_core_file_cached(filename):
                download_and_gunzip(remote_gz, dest)
            paths[filename] = dest
        return paths


def ensure_asr_model(model_id: str) -> tuple[Path, dict[str, Path]]:
    """Ensure the requested TinyASR model pack and core files are downloaded locally."""
    entry = get_catalog_entry(model_id) or TINYASR_MODELS_CATALOG[0]
    core_paths = ensure_core_files()
    with _dl_lock:
        model_path = get_model_path(entry["id"])
        if not is_tinyasr_model_cached(entry["id"]):
            download_and_gunzip(entry["remote_gz"], model_path)
    return model_path, core_paths


def resolve_model_for_language(preferred_model_id: str, requested_lang: str) -> str:
    """Pick the best TinyASR pack matching the requested language."""
    pref = get_catalog_entry(preferred_model_id) or TINYASR_MODELS_CATALOG[0]
    lang = (requested_lang or "auto").strip().lower()
    if lang == "auto" or lang in pref["languages"]:
        return pref["id"]

    # Prefer an already-cached pack that supports the language
    for item in TINYASR_MODELS_CATALOG:
        if lang in item["languages"] and is_tinyasr_model_cached(item["id"]):
            return item["id"]

    # Otherwise pick the first catalog pack that supports it
    for item in TINYASR_MODELS_CATALOG:
        if lang in item["languages"]:
            return item["id"]

    return pref["id"]
