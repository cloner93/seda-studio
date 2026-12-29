import { useEffect, useRef, useState } from 'react';
import { motion } from 'framer-motion';
import {
  Fingerprint,
  Microphone,
  Stop,
  Trash,
  UploadSimple,
} from '@phosphor-icons/react';
import { useAppPreferences } from '../i18n/I18nContext';
import { useAudioRecorder } from '../hooks/useAudioRecorder';
import { api, formatTime } from '../lib/api';
import { SPEAKER_COLORS, type Voiceprint } from '../types';

export function VoiceprintsView({
  onNotify,
}: {
  onNotify: (msg: string, tone?: 'success' | 'error' | 'info') => void;
}) {
  const { t } = useAppPreferences();
  const [voiceprints, setVoiceprints] = useState<Voiceprint[]>([]);
  const [name, setName] = useState('');
  const [role, setRole] = useState('');
  const [color, setColor] = useState(SPEAKER_COLORS[0]);
  const [busy, setBusy] = useState(false);
  const fileRef = useRef<HTMLInputElement | null>(null);
  const recorder = useAudioRecorder('fa');

  const load = async () => {
    try {
      const data = await api.listVoiceprints();
      setVoiceprints(data);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : 'Error', 'error');
    }
  };

  useEffect(() => {
    void load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const handleStopAndEnroll = async () => {
    if (!name.trim()) {
      onNotify(t('enrollNamePlaceholder'), 'error');
      return;
    }
    setBusy(true);
    try {
      const res = await recorder.stop();
      if (!res || res.blob.size < 200) {
        onNotify(t('processingFailed'), 'error');
        return;
      }
      const vp = await api.enrollVoiceprintAudio({
        file: res.blob,
        filename: res.filename,
        name: name.trim(),
        role: role.trim(),
        color,
      });
      setVoiceprints((prev) => [vp, ...prev]);
      setName('');
      setRole('');
      onNotify(t('enrollSuccess'), 'success');
    } catch (err) {
      onNotify(err instanceof Error ? err.message : 'Error', 'error');
    } finally {
      setBusy(false);
    }
  };

  const handleUploadSample = async (file: File) => {
    if (!name.trim()) {
      onNotify(t('enrollNamePlaceholder'), 'error');
      return;
    }
    setBusy(true);
    try {
      const vp = await api.enrollVoiceprintAudio({
        file,
        filename: file.name,
        name: name.trim(),
        role: role.trim(),
        color,
      });
      setVoiceprints((prev) => [vp, ...prev]);
      setName('');
      setRole('');
      onNotify(t('enrollSuccess'), 'success');
    } catch (err) {
      onNotify(err instanceof Error ? err.message : 'Error', 'error');
    } finally {
      setBusy(false);
    }
  };

  const handleDelete = async (id: string) => {
    if (!window.confirm(t('deleteVoiceprintConfirm'))) return;
    await api.deleteVoiceprint(id);
    setVoiceprints((prev) => prev.filter((v) => v.id !== id));
  };

  return (
    <div className="space-y-6">
      <div>
        <h2 className="text-2xl sm:text-3xl font-extrabold text-[var(--text-primary)]">
          {t('voiceprintsTitle')}
        </h2>
        <p className="text-sm text-[var(--text-muted)] mt-1">{t('voiceprintsSubtitle')}</p>
      </div>

      {/* Enroll New Card */}
      <section className="studio-card rounded-3xl p-5 sm:p-6 space-y-4">
        <div className="flex items-center gap-2 text-[var(--text-primary)]">
          <Fingerprint size={20} weight="fill" className="text-cyan-400" aria-hidden="true" />
          <h3 className="text-base font-bold">{t('enrollNewTitle')}</h3>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
          <input
            type="text"
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder={t('enrollNamePlaceholder')}
            className="px-4 py-2.5 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-sm text-[var(--text-primary)] outline-none focus:border-indigo-500"
          />
          <input
            type="text"
            value={role}
            onChange={(e) => setRole(e.target.value)}
            placeholder={t('enrollRolePlaceholder')}
            className="px-4 py-2.5 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-sm text-[var(--text-primary)] outline-none focus:border-indigo-500"
          />
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2">
            {SPEAKER_COLORS.map((c) => (
              <button
                key={c}
                type="button"
                aria-label={`Color ${c}`}
                onClick={() => setColor(c)}
                className={`w-6 h-6 rounded-full cursor-pointer transition-transform ${
                  color === c ? 'ring-2 ring-white scale-110' : 'opacity-70 hover:opacity-100'
                }`}
                style={{ backgroundColor: c }}
              />
            ))}
          </div>

          <div className="flex flex-wrap items-center gap-2.5">
            {recorder.isRecording ? (
              <button
                type="button"
                disabled={busy}
                onClick={() => void handleStopAndEnroll()}
                className="flex items-center gap-2 px-5 py-2.5 rounded-xl bg-rose-500 hover:bg-rose-600 text-white text-sm font-bold cursor-pointer"
              >
                <Stop size={16} weight="fill" aria-hidden="true" />
                <span>{t('stopSample')}</span>
                <span className="font-mono-tabular text-xs">{formatTime(recorder.durationSec)}</span>
              </button>
            ) : (
              <button
                type="button"
                disabled={busy}
                onClick={() => void recorder.start()}
                className="flex items-center gap-2 px-5 py-2.5 rounded-xl bg-gradient-to-r from-indigo-500 to-cyan-500 text-white text-sm font-bold cursor-pointer disabled:opacity-50"
              >
                <Microphone size={16} weight="fill" aria-hidden="true" />
                <span>{t('recordSample')}</span>
              </button>
            )}

            <input
              ref={fileRef}
              type="file"
              accept="audio/*"
              className="hidden"
              onChange={(e) => {
                const f = e.target.files?.[0];
                if (f) void handleUploadSample(f);
                e.target.value = '';
              }}
            />
            <button
              type="button"
              disabled={busy || recorder.isRecording}
              onClick={() => fileRef.current?.click()}
              className="flex items-center gap-2 px-4 py-2.5 rounded-xl bg-[var(--bg-elevated)] hover:bg-[var(--bg-card-hover)] text-[var(--text-primary)] text-sm font-semibold cursor-pointer disabled:opacity-50"
            >
              <UploadSimple size={16} aria-hidden="true" />
              <span>{t('uploadSample')}</span>
            </button>
          </div>
        </div>
      </section>

      {/* Voiceprints Grid */}
      {voiceprints.length === 0 ? (
        <div className="studio-card rounded-3xl p-10 text-center space-y-2">
          <Fingerprint size={36} className="text-[var(--text-muted)] mx-auto" aria-hidden="true" />
          <p className="text-sm text-[var(--text-muted)] max-w-md mx-auto">{t('emptyVoiceprints')}</p>
        </div>
      ) : (
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
          {voiceprints.map((vp, idx) => (
            <motion.div
              key={vp.id}
              initial={{ opacity: 0, y: 12 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: idx * 0.04 }}
              className="studio-card rounded-3xl p-5 flex items-center justify-between gap-3"
            >
              <div className="flex items-center gap-3.5 min-w-0">
                <div
                  className="w-12 h-12 rounded-2xl flex items-center justify-center text-white font-extrabold text-lg shrink-0"
                  style={{ backgroundColor: vp.color }}
                >
                  {vp.name.slice(0, 1)}
                </div>
                <div className="min-w-0">
                  <h4 className="text-sm font-bold text-[var(--text-primary)] truncate">{vp.name}</h4>
                  <p className="text-xs text-[var(--text-muted)] truncate">
                    {vp.role || t('navVoiceprints')}
                  </p>
                </div>
              </div>
              <button
                type="button"
                onClick={() => void handleDelete(vp.id)}
                aria-label="Delete voiceprint"
                className="p-2 rounded-xl text-[var(--text-muted)] hover:text-rose-400 hover:bg-rose-500/10 cursor-pointer"
              >
                <Trash size={17} aria-hidden="true" />
              </button>
            </motion.div>
          ))}
        </div>
      )}
    </div>
  );
}
