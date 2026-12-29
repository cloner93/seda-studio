#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PORT="${SEDA_PORT:-8765}"
HOST="${SEDA_HOST:-0.0.0.0}"

# Build native Rust + TinyASR engine if missing
if [ ! -f "$ROOT_DIR/engine/target/release/seda-engine" ] && command -v cargo >/dev/null 2>&1; then
  echo "Building native Rust + TinyASR engine..."
  (cd "$ROOT_DIR/engine" && cargo build --release)
fi

# Build frontend if dist does not exist
if [ ! -f "$ROOT_DIR/frontend/dist/index.html" ]; then
  echo "Building frontend PWA..."
  (cd "$ROOT_DIR/frontend" && npm install && npm run build)
fi

LAN_IP="$(ipconfig getifaddr en0 2>/dev/null || hostname -I 2>/dev/null | awk '{print $1}' || echo "localhost")"

echo ""
echo "====================================================="
echo "  Seda Studio | صدا استودیو"
echo "  Local URL : http://127.0.0.1:${PORT}"
echo "  Mobile/LAN: http://${LAN_IP}:${PORT}"
echo "====================================================="
echo ""

cd "$ROOT_DIR/backend"
exec .venv/bin/python -m uvicorn app.main:app --host "$HOST" --port "$PORT"
