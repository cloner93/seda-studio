# Seda Studio | صدا استودیو

<div dir="rtl" style="text-align: right;">

دستیار هوشمند و چندپلتفرمی برای ضبط جلسات و کلاس‌های درس، تفکیک خودکار گویندگان، شناسایی اثر صدا و تبدیل سریع و آفلاین گفتار به متن با **موتور بومی راست** و مدل‌های **تلگرام**.

## ویژگی‌های کلیدی

- موتور بومی و فوق‌سریع راست برای پردازش صدا، تشخیص فعالیت گفتار، استخراج ویژگی صوتی، خوشه‌بندی گویندگان، شناسایی زبان و تبدیل گفتار به متن
- استفاده از بسته‌های کم‌حجم و پرسرعت مدل‌های گفتار تلگرام (حدود سی مگابایت برای هر بسته) با پشتیبانی تخصصی از فارسی و انگلیسی
- ضبط زنده با انیمیشن واکنش‌گرا به فرکانس صدا و نشانک‌گذاری لحظه‌ای
- آپلود فایل‌های صوتی و ویدیویی متنوع برای تحلیل آفلاین
- کتابخانه اثر صداها برای شناسایی خودکار افراد شناخته‌شده در جلسات بعدی
- ویرایش متن، تغییر نام و رنگ گوینده، ادغام گویندگان و تفکیک مجدد بدون نیاز به تبدیل دوباره متن
- خلاصه‌سازی نکات کلیدی، استخراج اقدامات، سؤالات، کلیدواژه‌ها و خروجی‌های چهارگانه
- رابط کاربری مدرن، انیمیشنی، دوزبانه (فارسی راست‌به‌چپ و انگلیسی چپ‌به‌راست) با تم تاریک و روشن
- قابل اجرا روی مک، ویندوز، لینوکس، اندروید و آیفون

</div>

---

## Architecture

- **Native Rust Engine (`engine/` -> `seda-engine`)**:
  - `TelegramMessenger/TinyASR` (`tinyasr` Rust crate, INT4 SIMD kernels, ~30 MB per language pack)
  - Neural **Silero VAD** (`silero_vad.onnx`) + **TinyLID** spoken language identification (`tinylid.bin`) + **TinyPar** paragraph segmentation (`tinypar.tpar`)
  - Pure-Rust DSP vocal-tract feature extraction (`rustfft`, Mel filterbank, 20 MFCC + 13 delta + YIN F0 pitch + spectral shape)
  - Average-linkage Agglomerative Clustering, silhouette auto-k selection, temporal smoothing, voiceprint matching, and word-to-speaker alignment
- **Backend (`backend/`)**: Thin Python 3.12 FastAPI API orchestrator + SQLite + Hugging Face TinyASR model downloader + `ffmpeg` conversion + exports + optional external OpenAI-compatible API fallback.
- **Frontend (`frontend/`)**: React 19 + TypeScript + Vite + Tailwind CSS v4 + Framer Motion + Phosphor Icons, installable as a cross-platform **PWA**.
- **Desktop Shell (`desktop/`)**: Optional Electron wrapper for macOS, Windows, and Linux.

## Quick Start

### macOS / Linux
```bash
chmod +x scripts/start.sh
./scripts/start.sh
```

### Windows (PowerShell)
```powershell
.\scripts\start.ps1
```

## Development & Tests

```bash
# Rust engine tests & optimized release build
cd engine && cargo test && cargo build --release

# Backend tests (uses compiled Rust engine + TinyASR en-fa pack)
cd backend && PYTHONPATH=. .venv/bin/pytest -v

# Frontend checks & build
cd frontend && npx tsc --noEmit && npm test -- --run && npm run build
```
