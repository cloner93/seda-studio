import { useEffect, useRef } from 'react';

interface VoiceOrbCanvasProps {
  isRecording: boolean;
  isPaused: boolean;
  level: number;
  spectrum: number[];
  theme: 'dark' | 'light';
}

/**
 * 60fps HTML5 Canvas reactive acoustic orb with pulsing harmonic rings
 * and a mirrored 48-bar equalizer driven by real-time mic FFT data.
 */
export function VoiceOrbCanvas({ isRecording, isPaused, level, spectrum, theme }: VoiceOrbCanvasProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const stateRef = useRef({ isRecording, isPaused, level, spectrum, theme });
  stateRef.current = { isRecording, isPaused, level, spectrum, theme };

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const prefersReduced =
      typeof window !== 'undefined' &&
      window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;

    let rafId = 0;
    let t = 0;
    let smoothLevel = 0;

    const draw = () => {
      const { isRecording: rec, isPaused: paused, level: lvl, spectrum: spec, theme: th } = stateRef.current;
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      const width = canvas.clientWidth || 320;
      const height = canvas.clientHeight || 220;
      if (canvas.width !== Math.floor(width * dpr) || canvas.height !== Math.floor(height * dpr)) {
        canvas.width = Math.floor(width * dpr);
        canvas.height = Math.floor(height * dpr);
      }

      ctx.save();
      ctx.scale(dpr, dpr);
      ctx.clearRect(0, 0, width, height);

      if (!prefersReduced) {
        t += rec && !paused ? 0.045 : 0.018;
      }

      const targetLevel = rec && !paused ? Math.max(0.08, lvl) : 0.04;
      smoothLevel += (targetLevel - smoothLevel) * 0.22;

      const cx = width / 2;
      const cy = height / 2 - 8;
      const baseR = Math.min(width, height) * 0.24;
      const breathe = prefersReduced ? 0 : Math.sin(t * 1.4) * (rec ? 5 : 3);
      const radius = baseR + breathe + smoothLevel * 22;

      // Ambient outer radial halo
      const halo = ctx.createRadialGradient(cx, cy, radius * 0.25, cx, cy, radius * 2.1);
      if (rec && !paused) {
        halo.addColorStop(0, 'rgba(239, 68, 68, 0.30)');
        halo.addColorStop(0.5, 'rgba(99, 102, 241, 0.16)');
        halo.addColorStop(1, 'rgba(6, 182, 212, 0)');
      } else if (th === 'light') {
        halo.addColorStop(0, 'rgba(79, 70, 229, 0.20)');
        halo.addColorStop(0.55, 'rgba(8, 145, 178, 0.10)');
        halo.addColorStop(1, 'rgba(8, 145, 178, 0)');
      } else {
        halo.addColorStop(0, 'rgba(99, 102, 241, 0.30)');
        halo.addColorStop(0.55, 'rgba(6, 182, 212, 0.12)');
        halo.addColorStop(1, 'rgba(6, 182, 212, 0)');
      }
      ctx.beginPath();
      ctx.arc(cx, cy, radius * 2.1, 0, Math.PI * 2);
      ctx.fillStyle = halo;
      ctx.fill();

      // Pulsing harmonic rings
      const rings = 3;
      for (let i = 0; i < rings; i++) {
        const ringPhase = (t * 0.6 + i * 0.33) % 1;
        const r = radius + (rec && !paused ? ringPhase * 46 + smoothLevel * 12 : i * 16 + 8);
        const alpha = rec && !paused ? (1 - ringPhase) * 0.42 : (0.16 - i * 0.04);
        ctx.beginPath();
        ctx.arc(cx, cy, r, 0, Math.PI * 2);
        ctx.strokeStyle =
          rec && !paused
            ? `rgba(239, 68, 68, ${alpha.toFixed(3)})`
            : `rgba(99, 102, 241, ${alpha.toFixed(3)})`;
        ctx.lineWidth = rec && !paused ? 2 : 1.25;
        ctx.stroke();
      }

      // Organic orb core using subtle wave perturbation
      ctx.beginPath();
      const steps = 64;
      for (let i = 0; i <= steps; i++) {
        const angle = (i / steps) * Math.PI * 2;
        const wave = prefersReduced
          ? 0
          : Math.sin(angle * 3 + t * 2) * (3 + smoothLevel * 10) +
            Math.cos(angle * 5 - t * 1.5) * (2 + smoothLevel * 6);
        const pr = radius + wave * 0.5;
        const x = cx + Math.cos(angle) * pr;
        const y = cy + Math.sin(angle) * pr;
        if (i === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.closePath();

      const orbGrad = ctx.createLinearGradient(cx - radius, cy - radius, cx + radius, cy + radius);
      if (rec && !paused) {
        orbGrad.addColorStop(0, '#F43F5E');
        orbGrad.addColorStop(0.5, '#EC4899');
        orbGrad.addColorStop(1, '#6366F1');
      } else if (paused) {
        orbGrad.addColorStop(0, '#F59E0B');
        orbGrad.addColorStop(1, '#6366F1');
      } else {
        orbGrad.addColorStop(0, '#4F46E5');
        orbGrad.addColorStop(0.55, '#6366F1');
        orbGrad.addColorStop(1, '#06B6D4');
      }
      ctx.fillStyle = orbGrad;
      ctx.fill();

      // Inner specular sheen
      const sheen = ctx.createRadialGradient(cx - radius * 0.3, cy - radius * 0.3, 4, cx, cy, radius);
      sheen.addColorStop(0, 'rgba(255,255,255,0.42)');
      sheen.addColorStop(0.45, 'rgba(255,255,255,0.06)');
      sheen.addColorStop(1, 'rgba(0,0,0,0)');
      ctx.fillStyle = sheen;
      ctx.fill();

      // Center crisp waveform icon inside orb
      const barCount = 5;
      const barGap = 6;
      const barW = 4;
      const startX = cx - ((barCount - 1) * (barW + barGap)) / 2 - barW / 2;
      for (let b = 0; b < barCount; b++) {
        const idx = Math.floor((b / barCount) * Math.min(20, spec.length));
        const specAmp = rec && !paused ? spec[idx] || 0 : 0.2;
        const idlePulse = prefersReduced ? 0.5 : 0.45 + 0.35 * Math.sin(t * 2.5 + b * 0.9);
        const h = (rec && !paused ? 10 + specAmp * 34 : 10 + idlePulse * 14);
        ctx.fillStyle = 'rgba(255,255,255,0.95)';
        ctx.beginPath();
        ctx.roundRect(startX + b * (barW + barGap), cy - h / 2, barW, h, 999);
        ctx.fill();
      }

      // Bottom mirrored 48-bar equalizer strip
      const eqY = height - 22;
      const eqWidth = Math.min(width - 24, 420);
      const eqBars = 48;
      const eqStep = eqWidth / eqBars;
      const eqStartX = cx - eqWidth / 2;
      for (let i = 0; i < eqBars; i++) {
        const mirrored = Math.abs(i - eqBars / 2) / (eqBars / 2);
        const specIdx = Math.min(spec.length - 1, Math.floor(mirrored * spec.length));
        const rawAmp = rec && !paused ? spec[specIdx] || 0 : 0;
        const idleWave = prefersReduced ? 0.1 : 0.08 + 0.07 * Math.sin(t * 1.8 + i * 0.35);
        const barH = Math.max(3, (rec && !paused ? rawAmp * 26 + 3 : idleWave * 20));
        ctx.fillStyle =
          rec && !paused
            ? i % 2 === 0
              ? 'rgba(244, 63, 94, 0.85)'
              : 'rgba(129, 140, 248, 0.8)'
            : th === 'light'
              ? 'rgba(79, 70, 229, 0.35)'
              : 'rgba(129, 140, 248, 0.40)';
        ctx.beginPath();
        ctx.roundRect(eqStartX + i * eqStep, eqY - barH / 2, Math.max(2, eqStep * 0.52), barH, 999);
        ctx.fill();
      }

      ctx.restore();
      if (!prefersReduced) {
        rafId = requestAnimationFrame(draw);
      }
    };

    draw();
    return () => {
      if (rafId) cancelAnimationFrame(rafId);
    };
  }, []);

  return (
    <canvas
      ref={canvasRef}
      className="w-full h-[210px] sm:h-[240px] block"
      aria-label="Audio level visualizer"
    />
  );
}
