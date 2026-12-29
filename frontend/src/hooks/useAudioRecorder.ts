import { useCallback, useEffect, useRef, useState } from 'react';
import type { BookmarkItem } from '../types';

export interface RecorderState {
  isRecording: boolean;
  isPaused: boolean;
  durationSec: number;
  level: number;
  spectrum: number[];
  bookmarks: BookmarkItem[];
  liveCaption: string;
  error: string | null;
}

const SPECTRUM_BINS = 48;
const TARGET_SR = 16000;

interface SpeechRecognitionInstance {
  continuous: boolean;
  interimResults: boolean;
  lang: string;
  onresult: ((event: { results: ArrayLike<{ 0: { transcript: string } }> }) => void) | null;
  onerror: (() => void) | null;
  start: () => void;
  stop: () => void;
}

function downsampleTo16k(chunks: Float32Array[], inputSampleRate: number): Float32Array {
  let totalLen = 0;
  for (const c of chunks) totalLen += c.length;
  if (totalLen === 0) return new Float32Array(0);

  const merged = new Float32Array(totalLen);
  let offset = 0;
  for (const c of chunks) {
    merged.set(c, offset);
    offset += c.length;
  }

  if (inputSampleRate === TARGET_SR) {
    return merged;
  }

  const ratio = inputSampleRate / TARGET_SR;
  const outLen = Math.max(1, Math.round(totalLen / ratio));
  const out = new Float32Array(outLen);
  for (let i = 0; i < outLen; i++) {
    const pos = i * ratio;
    const idx = Math.floor(pos);
    const frac = pos - idx;
    const s0 = merged[Math.min(idx, totalLen - 1)];
    const s1 = merged[Math.min(idx + 1, totalLen - 1)];
    out[i] = s0 + (s1 - s0) * frac;
  }
  return out;
}

function encodeWav16BitPcm(samples: Float32Array, sampleRate: number): Blob {
  const buffer = new ArrayBuffer(44 + samples.length * 2);
  const view = new DataView(buffer);

  const writeStr = (off: number, str: string) => {
    for (let i = 0; i < str.length; i++) {
      view.setUint8(off + i, str.charCodeAt(i));
    }
  };

  writeStr(0, 'RIFF');
  view.setUint32(4, 36 + samples.length * 2, true);
  writeStr(8, 'WAVE');
  writeStr(12, 'fmt ');
  view.setUint32(16, 16, true); // PCM chunk size
  view.setUint16(20, 1, true); // PCM format
  view.setUint16(22, 1, true); // Mono
  view.setUint32(24, sampleRate, true);
  view.setUint32(28, sampleRate * 2, true); // Byte rate
  view.setUint16(32, 2, true); // Block align
  view.setUint16(34, 16, true); // Bits per sample
  writeStr(36, 'data');
  view.setUint32(40, samples.length * 2, true);

  let pos = 44;
  for (let i = 0; i < samples.length; i++) {
    const s = Math.max(-1, Math.min(1, samples[i]));
    view.setInt16(pos, s < 0 ? s * 0x8000 : s * 0x7fff, true);
    pos += 2;
  }

  return new Blob([buffer], { type: 'audio/wav' });
}

export function useAudioRecorder(language: string = 'fa') {
  const [isRecording, setIsRecording] = useState(false);
  const [isPaused, setIsPaused] = useState(false);
  const [durationSec, setDurationSec] = useState(0);
  const [level, setLevel] = useState(0);
  const [spectrum, setSpectrum] = useState<number[]>(() => Array(SPECTRUM_BINS).fill(0));
  const [bookmarks, setBookmarks] = useState<BookmarkItem[]>([]);
  const [liveCaption, setLiveCaption] = useState('');
  const [error, setError] = useState<string | null>(null);

  const mediaRecorderRef = useRef<MediaRecorder | null>(null);
  const streamRef = useRef<MediaStream | null>(null);
  const audioCtxRef = useRef<AudioContext | null>(null);
  const analyserRef = useRef<AnalyserNode | null>(null);
  const processorRef = useRef<ScriptProcessorNode | null>(null);
  const pcmChunksRef = useRef<Float32Array[]>([]);
  const inputSampleRateRef = useRef<number>(48000);
  const isPausedRef = useRef(false);
  const rafRef = useRef<number | null>(null);
  const timerRef = useRef<number | null>(null);
  const chunksRef = useRef<Blob[]>([]);
  const recognitionRef = useRef<SpeechRecognitionInstance | null>(null);
  const elapsedRef = useRef(0);

  const cleanup = useCallback(() => {
    if (rafRef.current) cancelAnimationFrame(rafRef.current);
    if (timerRef.current) window.clearInterval(timerRef.current);
    rafRef.current = null;
    timerRef.current = null;

    if (recognitionRef.current) {
      try {
        recognitionRef.current.stop();
      } catch {
        // ignore
      }
      recognitionRef.current = null;
    }

    if (processorRef.current) {
      try {
        processorRef.current.disconnect();
        processorRef.current.onaudioprocess = null;
      } catch {
        // ignore
      }
      processorRef.current = null;
    }

    if (streamRef.current) {
      streamRef.current.getTracks().forEach((t) => t.stop());
      streamRef.current = null;
    }

    if (audioCtxRef.current && audioCtxRef.current.state !== 'closed') {
      audioCtxRef.current.close().catch(() => {});
      audioCtxRef.current = null;
    }
    analyserRef.current = null;
    isPausedRef.current = false;
    setLevel(0);
    setSpectrum(Array(SPECTRUM_BINS).fill(0));
  }, []);

  useEffect(() => () => cleanup(), [cleanup]);

  const startVisualizer = useCallback(() => {
    const analyser = analyserRef.current;
    if (!analyser) return;
    const data = new Uint8Array(analyser.frequencyBinCount);

    const tick = () => {
      if (!analyserRef.current) return;
      analyserRef.current.getByteFrequencyData(data);
      const step = Math.max(1, Math.floor(data.length / SPECTRUM_BINS));
      const nextBins: number[] = [];
      let sum = 0;
      for (let i = 0; i < SPECTRUM_BINS; i++) {
        let val = 0;
        for (let j = 0; j < step; j++) {
          val += data[i * step + j] || 0;
        }
        const norm = Math.min(1, val / (step * 255));
        nextBins.push(norm);
        sum += norm;
      }
      setSpectrum(nextBins);
      setLevel(Math.min(1, (sum / SPECTRUM_BINS) * 1.9));
      rafRef.current = requestAnimationFrame(tick);
    };
    rafRef.current = requestAnimationFrame(tick);
  }, []);

  const start = useCallback(async () => {
    setError(null);
    setBookmarks([]);
    setLiveCaption('');
    setDurationSec(0);
    elapsedRef.current = 0;
    chunksRef.current = [];
    pcmChunksRef.current = [];
    isPausedRef.current = false;

    try {
      const stream = await navigator.mediaDevices.getUserMedia({
        audio: {
          echoCancellation: true,
          noiseSuppression: true,
          autoGainControl: true,
        },
      });
      streamRef.current = stream;

      const AudioCtx =
        window.AudioContext ||
        (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
      const ctx = new AudioCtx();
      if (ctx.state === 'suspended') {
        await ctx.resume().catch(() => {});
      }
      inputSampleRateRef.current = ctx.sampleRate || 48000;
      const source = ctx.createMediaStreamSource(stream);
      const analyser = ctx.createAnalyser();
      analyser.fftSize = 256;
      analyser.smoothingTimeConstant = 0.78;
      source.connect(analyser);

      // Capture raw mono PCM via ScriptProcessorNode -> zero-gain node (no echo)
      if (typeof ctx.createScriptProcessor === 'function') {
        const processor = ctx.createScriptProcessor(4096, 1, 1);
        const zeroGain = ctx.createGain();
        zeroGain.gain.value = 0;
        processor.onaudioprocess = (ev) => {
          if (isPausedRef.current) return;
          const ch = ev.inputBuffer.getChannelData(0);
          if (ch && ch.length > 0) {
            pcmChunksRef.current.push(new Float32Array(ch));
          }
        };
        source.connect(processor);
        processor.connect(zeroGain);
        zeroGain.connect(ctx.destination);
        processorRef.current = processor;
      }

      audioCtxRef.current = ctx;
      analyserRef.current = analyser;
      startVisualizer();

      // Keep MediaRecorder as automatic fallback
      if (typeof MediaRecorder !== 'undefined') {
        try {
          const mimeOptions = [
            'audio/webm;codecs=opus',
            'audio/webm',
            'audio/mp4',
            'audio/ogg;codecs=opus',
          ];
          const supportedMime = mimeOptions.find((m) => MediaRecorder.isTypeSupported(m));
          const recorder = supportedMime
            ? new MediaRecorder(stream, { mimeType: supportedMime })
            : new MediaRecorder(stream);
          recorder.ondataavailable = (ev) => {
            if (ev.data && ev.data.size > 0) chunksRef.current.push(ev.data);
          };
          recorder.start(250);
          mediaRecorderRef.current = recorder;
        } catch {
          mediaRecorderRef.current = null;
        }
      }

      timerRef.current = window.setInterval(() => {
        if (!isPausedRef.current) {
          elapsedRef.current += 0.2;
          setDurationSec(elapsedRef.current);
        }
      }, 200);

      // Optional live preview caption using Web Speech API (gracefully skipped if unsupported)
      const w = window as unknown as {
        SpeechRecognition?: new () => SpeechRecognitionInstance;
        webkitSpeechRecognition?: new () => SpeechRecognitionInstance;
      };
      const SR = w.SpeechRecognition || w.webkitSpeechRecognition;
      if (SR) {
        try {
          const sr = new SR();
          sr.continuous = true;
          sr.interimResults = true;
          sr.lang = language === 'en' ? 'en-US' : 'fa-IR';
          sr.onresult = (ev) => {
            const len = ev.results.length;
            const latest = ev.results[len - 1]?.[0]?.transcript || '';
            setLiveCaption(latest);
          };
          sr.onerror = () => {};
          sr.start();
          recognitionRef.current = sr;
        } catch {
          // Live preview is optional
        }
      }

      setIsRecording(true);
      setIsPaused(false);
    } catch {
      cleanup();
      setError('micPermissionError');
    }
  }, [cleanup, language, startVisualizer]);

  const togglePause = useCallback(() => {
    const nextPaused = !isPausedRef.current;
    isPausedRef.current = nextPaused;
    setIsPaused(nextPaused);
    const rec = mediaRecorderRef.current;
    if (rec) {
      try {
        if (nextPaused && rec.state === 'recording') rec.pause();
        else if (!nextPaused && rec.state === 'paused') rec.resume();
      } catch {
        // ignore
      }
    }
  }, []);

  const addBookmark = useCallback(() => {
    setBookmarks((prev) => [
      ...prev,
      { time_sec: Number(elapsedRef.current.toFixed(2)), label: `Bookmark #${prev.length + 1}` },
    ]);
  }, []);

  const stop = useCallback((): Promise<{ blob: Blob; filename: string; bookmarks: BookmarkItem[] } | null> => {
    return new Promise((resolve) => {
      const finalBookmarks = [...bookmarks];
      const capturedPcm = pcmChunksRef.current;
      const capturedRate = inputSampleRateRef.current;
      pcmChunksRef.current = [];

      const finalize = (fallbackBlob: Blob | null, fallbackMime: string) => {
        // Prefer native 16kHz 16-bit PCM WAV for zero-overhead decoding on Android/desktop
        if (capturedPcm.length > 0) {
          const samples16k = downsampleTo16k(capturedPcm, capturedRate);
          if (samples16k.length > 400) {
            const wavBlob = encodeWav16BitPcm(samples16k, TARGET_SR);
            cleanup();
            setIsRecording(false);
            setIsPaused(false);
            resolve({ blob: wavBlob, filename: 'recording.wav', bookmarks: finalBookmarks });
            return;
          }
        }

        if (fallbackBlob && fallbackBlob.size > 0) {
          const ext = fallbackMime.includes('mp4') ? 'm4a' : fallbackMime.includes('ogg') ? 'ogg' : 'webm';
          cleanup();
          setIsRecording(false);
          setIsPaused(false);
          resolve({ blob: fallbackBlob, filename: `recording.${ext}`, bookmarks: finalBookmarks });
          return;
        }

        cleanup();
        setIsRecording(false);
        setIsPaused(false);
        resolve(null);
      };

      const rec = mediaRecorderRef.current;
      mediaRecorderRef.current = null;
      if (rec && rec.state !== 'inactive') {
        const mime = rec.mimeType || 'audio/webm';
        rec.onstop = () => {
          const blob = new Blob(chunksRef.current, { type: mime });
          finalize(blob, mime);
        };
        rec.stop();
      } else {
        finalize(null, 'audio/webm');
      }
    });
  }, [bookmarks, cleanup]);

  return {
    isRecording,
    isPaused,
    durationSec,
    level,
    spectrum,
    bookmarks,
    liveCaption,
    error,
    start,
    togglePause,
    addBookmark,
    stop,
  };
}
