import { useEffect, useRef } from 'react';
import { FastForward, Pause, Play, Rewind } from '@phosphor-icons/react';
import { useAppPreferences } from '../i18n/I18nContext';
import { formatTime } from '../lib/api';
import type { TranscriptSegment } from '../types';

interface SpeakerWaveformPlayerProps {
  waveform: number[];
  segments: TranscriptSegment[];
  currentTime: number;
  duration: number;
  isPlaying: boolean;
  playbackRate: number;
  onTogglePlay: () => void;
  onSeek: (sec: number) => void;
  onSkip: (delta: number) => void;
  onRateChange: (rate: number) => void;
}

const RATES = [0.75, 1, 1.25, 1.5, 2];

/**
 * Interactive speaker-color-coded audio waveform timeline player.
 */
export function SpeakerWaveformPlayer({
  waveform,
  segments,
  currentTime,
  duration,
  isPlaying,
  playbackRate,
  onTogglePlay,
  onSeek,
  onSkip,
  onRateChange,
}: SpeakerWaveformPlayerProps) {
  const { t, theme } = useAppPreferences();
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const width = canvas.clientWidth || 640;
    const height = canvas.clientHeight || 76;
    canvas.width = Math.floor(width * dpr);
    canvas.height = Math.floor(height * dpr);

    ctx.save();
    ctx.scale(dpr, dpr);
    ctx.clearRect(0, 0, width, height);

    const bins = waveform.length > 0 ? waveform : Array(120).fill(0.15);
    const barStep = width / bins.length;
    const barW = Math.max(1.8, barStep * 0.62);
    const midY = height / 2;
    const safeDur = Math.max(duration, 0.01);
    const playRatio = Math.min(1, Math.max(0, currentTime / safeDur));

    const findColorAtTime = (sec: number): string => {
      for (const seg of segments) {
        if (sec >= seg.start_sec && sec <= seg.end_sec) {
          return seg.speaker_color;
        }
      }
      return theme === 'dark' ? '#475569' : '#94A3B8';
    };

    for (let i = 0; i < bins.length; i++) {
      const ratio = i / bins.length;
      const tSec = ratio * safeDur;
      const amp = Math.max(0.08, Math.min(1, bins[i]));
      const h = amp * (height - 14);
      const x = i * barStep + (barStep - barW) / 2;
      const color = findColorAtTime(tSec);

      ctx.globalAlpha = ratio <= playRatio ? 0.98 : 0.36;
      ctx.fillStyle = color;
      ctx.beginPath();
      ctx.roundRect(x, midY - h / 2, barW, h, 999);
      ctx.fill();
    }

    // Playhead line
    ctx.globalAlpha = 1;
    const headX = playRatio * width;
    ctx.strokeStyle = theme === 'dark' ? '#F8FAFC' : '#0F172A';
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.moveTo(headX, 4);
    ctx.lineTo(headX, height - 4);
    ctx.stroke();

    ctx.restore();
  }, [waveform, segments, currentTime, duration, theme]);

  const handleCanvasClick = (e: React.MouseEvent<HTMLCanvasElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    const ratio = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
    onSeek(ratio * duration);
  };

  return (
    <div className="studio-card rounded-3xl p-4 sm:p-5 space-y-3" dir="ltr">
      <div className="flex items-center gap-3">
        <button
          type="button"
          onClick={onTogglePlay}
          aria-label={isPlaying ? t('pause') : t('play')}
          className="w-11 h-11 rounded-2xl bg-indigo-500 hover:bg-indigo-600 text-white flex items-center justify-center shrink-0 shadow-lg shadow-indigo-500/30 transition-colors cursor-pointer"
        >
          {isPlaying ? (
            <Pause size={20} weight="fill" aria-hidden="true" />
          ) : (
            <Play size={20} weight="fill" aria-hidden="true" />
          )}
        </button>

        <button
          type="button"
          onClick={() => onSkip(-5)}
          aria-label="Rewind 5 seconds"
          className="w-9 h-9 rounded-xl bg-[var(--bg-elevated)] hover:bg-[var(--bg-card-hover)] text-[var(--text-secondary)] flex items-center justify-center shrink-0 cursor-pointer"
        >
          <Rewind size={16} aria-hidden="true" />
        </button>

        <div className="flex-1 min-w-0">
          <canvas
            ref={canvasRef}
            onClick={handleCanvasClick}
            className="w-full h-[68px] cursor-pointer block rounded-xl"
            aria-label="Speaker colored audio waveform timeline"
          />
        </div>

        <button
          type="button"
          onClick={() => onSkip(5)}
          aria-label="Forward 5 seconds"
          className="w-9 h-9 rounded-xl bg-[var(--bg-elevated)] hover:bg-[var(--bg-card-hover)] text-[var(--text-secondary)] flex items-center justify-center shrink-0 cursor-pointer"
        >
          <FastForward size={16} aria-hidden="true" />
        </button>
      </div>

      <div className="flex items-center justify-between text-xs px-1">
        <div className="font-mono-tabular text-[var(--text-secondary)] flex items-center gap-1.5">
          <span className="text-[var(--text-primary)] font-semibold">{formatTime(currentTime)}</span>
          <span className="text-[var(--text-muted)]">/</span>
          <span>{formatTime(duration)}</span>
        </div>

        <div className="flex items-center gap-1">
          {RATES.map((rate) => (
            <button
              key={rate}
              type="button"
              onClick={() => onRateChange(rate)}
              className={`px-2 py-1 rounded-lg font-mono-tabular text-[11px] font-semibold cursor-pointer transition-colors ${
                playbackRate === rate
                  ? 'bg-indigo-500/20 text-indigo-400'
                  : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
              }`}
            >
              {rate}x
            </button>
          ))}
        </div>
      </div>
    </div>
  );
}
