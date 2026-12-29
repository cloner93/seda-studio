import { useState } from 'react';
import { motion } from 'framer-motion';
import { Fingerprint, GitMerge, X } from '@phosphor-icons/react';
import { useAppPreferences } from '../i18n/I18nContext';
import { SPEAKER_COLORS, type Speaker } from '../types';

interface SpeakerManagerModalProps {
  speakers: Speaker[];
  onClose: () => void;
  onUpdateSpeaker: (speakerId: string, body: { display_name?: string; color?: string }) => Promise<void>;
  onMergeSpeakers: (sourceId: string, targetId: string) => Promise<void>;
  onEnrollSpeaker: (speakerId: string, name: string, role: string, color: string) => Promise<void>;
}

export function SpeakerManagerModal({
  speakers,
  onClose,
  onUpdateSpeaker,
  onMergeSpeakers,
  onEnrollSpeaker,
}: SpeakerManagerModalProps) {
  const { t } = useAppPreferences();
  const [names, setNames] = useState<Record<string, string>>(() =>
    Object.fromEntries(speakers.map((s) => [s.id, s.display_name])),
  );
  const [roles, setRoles] = useState<Record<string, string>>({});
  const [mergeSource, setMergeSource] = useState(speakers[1]?.id || '');
  const [mergeTarget, setMergeTarget] = useState(speakers[0]?.id || '');
  const [busy, setBusy] = useState(false);

  const handleSave = async (spk: Speaker) => {
    const nextName = (names[spk.id] || '').trim();
    if (!nextName) return;
    setBusy(true);
    try {
      await onUpdateSpeaker(spk.id, { display_name: nextName });
    } finally {
      setBusy(false);
    }
  };

  const handleMerge = async () => {
    if (!mergeSource || !mergeTarget || mergeSource === mergeTarget) return;
    setBusy(true);
    try {
      await onMergeSpeakers(mergeSource, mergeTarget);
      onClose();
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/65 backdrop-blur-sm"
      role="dialog"
      aria-modal="true"
      aria-label={t('speakerManagerTitle')}
    >
      <motion.div
        initial={{ opacity: 0, scale: 0.95, y: 12 }}
        animate={{ opacity: 1, scale: 1, y: 0 }}
        className="studio-card rounded-3xl w-full max-w-2xl max-h-[88vh] overflow-y-auto p-6 space-y-6"
      >
        <div className="flex items-center justify-between gap-4">
          <h3 className="text-lg font-extrabold text-[var(--text-primary)]">
            {t('speakerManagerTitle')}
          </h3>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close modal"
            className="p-2 rounded-xl bg-[var(--bg-elevated)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer"
          >
            <X size={18} aria-hidden="true" />
          </button>
        </div>

        {/* Individual Speaker Rows */}
        <div className="space-y-4">
          {speakers.map((spk) => (
            <div
              key={spk.id}
              className="p-4 rounded-2xl bg-[var(--bg-elevated)]/70 border border-[var(--border-subtle)] space-y-3"
            >
              <div className="flex flex-col sm:flex-row sm:items-center gap-2.5">
                <span
                  className="w-4 h-4 rounded-full shrink-0"
                  style={{ backgroundColor: spk.color }}
                  aria-hidden="true"
                />
                <input
                  type="text"
                  value={names[spk.id] ?? spk.display_name}
                  onChange={(e) => setNames((p) => ({ ...p, [spk.id]: e.target.value }))}
                  aria-label={t('renameLabel')}
                  className="flex-1 px-3 py-2 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] text-sm font-semibold text-[var(--text-primary)] outline-none focus:border-indigo-500"
                />
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => void handleSave(spk)}
                  className="px-4 py-2 rounded-xl bg-indigo-500 hover:bg-indigo-600 text-white text-xs font-bold cursor-pointer disabled:opacity-50"
                >
                  {t('save')}
                </button>
              </div>

              {/* Color Picker */}
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="flex items-center gap-1.5">
                  {SPEAKER_COLORS.map((color) => (
                    <button
                      key={color}
                      type="button"
                      aria-label={`Set color ${color}`}
                      onClick={() => void onUpdateSpeaker(spk.id, { color })}
                      className={`w-6 h-6 rounded-full cursor-pointer transition-transform ${
                        spk.color === color ? 'ring-2 ring-white scale-110' : 'opacity-70 hover:opacity-100'
                      }`}
                      style={{ backgroundColor: color }}
                    />
                  ))}
                </div>

                {/* Enroll Voiceprint */}
                <div className="flex items-center gap-2">
                  <input
                    type="text"
                    value={roles[spk.id] || ''}
                    onChange={(e) => setRoles((p) => ({ ...p, [spk.id]: e.target.value }))}
                    placeholder={t('speakerRolePlaceholder')}
                    className="w-36 px-2.5 py-1.5 rounded-lg bg-[var(--bg-card)] border border-[var(--border-subtle)] text-xs text-[var(--text-primary)] outline-none"
                  />
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() =>
                      void onEnrollSpeaker(
                        spk.id,
                        (names[spk.id] || spk.display_name).trim(),
                        (roles[spk.id] || '').trim(),
                        spk.color,
                      )
                    }
                    className="flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-cyan-500/15 hover:bg-cyan-500/25 text-cyan-400 border border-cyan-500/30 text-xs font-semibold cursor-pointer disabled:opacity-50"
                  >
                    <Fingerprint size={15} aria-hidden="true" />
                    <span>{t('enrollAsVoiceprint')}</span>
                  </button>
                </div>
              </div>
            </div>
          ))}
        </div>

        {/* Merge Speakers */}
        {speakers.length >= 2 && (
          <div className="p-4 rounded-2xl bg-violet-500/8 border border-violet-500/25 space-y-3">
            <div className="flex items-center gap-2 text-violet-300 font-bold text-sm">
              <GitMerge size={18} aria-hidden="true" />
              <span>{t('mergeSectionTitle')}</span>
            </div>
            <p className="text-xs text-[var(--text-muted)]">{t('mergeDesc')}</p>
            <div className="grid grid-cols-1 sm:grid-cols-3 gap-2.5 items-center">
              <select
                aria-label={t('mergeFrom')}
                value={mergeSource}
                onChange={(e) => setMergeSource(e.target.value)}
                className="px-3 py-2 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] text-xs font-semibold text-[var(--text-primary)]"
              >
                {speakers.map((s) => (
                  <option key={s.id} value={s.id}>
                    {t('mergeFrom')}: {s.display_name}
                  </option>
                ))}
              </select>
              <select
                aria-label={t('mergeInto')}
                value={mergeTarget}
                onChange={(e) => setMergeTarget(e.target.value)}
                className="px-3 py-2 rounded-xl bg-[var(--bg-card)] border border-[var(--border-subtle)] text-xs font-semibold text-[var(--text-primary)]"
              >
                {speakers.map((s) => (
                  <option key={s.id} value={s.id}>
                    {t('mergeInto')}: {s.display_name}
                  </option>
                ))}
              </select>
              <button
                type="button"
                disabled={busy || !mergeSource || !mergeTarget || mergeSource === mergeTarget}
                onClick={() => void handleMerge()}
                className="py-2 px-4 rounded-xl bg-violet-600 hover:bg-violet-700 text-white text-xs font-bold cursor-pointer disabled:opacity-40"
              >
                {t('mergeButton')}
              </button>
            </div>
          </div>
        )}
      </motion.div>
    </div>
  );
}
