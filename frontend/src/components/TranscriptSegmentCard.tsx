import { useState } from 'react';
import { motion } from 'framer-motion';
import {
  BookmarkSimple,
  Check,
  NotePencil,
  PencilSimple,
  Play,
  X,
} from '@phosphor-icons/react';
import { useAppPreferences } from '../i18n/I18nContext';
import { formatTime } from '../lib/api';
import type { Speaker, TranscriptSegment } from '../types';

interface TranscriptSegmentCardProps {
  segment: TranscriptSegment;
  speakers: Speaker[];
  isActive: boolean;
  onSeek: (sec: number) => void;
  onUpdate: (patch: { text?: string; speaker_id?: string; is_bookmarked?: boolean; note?: string }) => Promise<void>;
}

export function TranscriptSegmentCard({
  segment,
  speakers,
  isActive,
  onSeek,
  onUpdate,
}: TranscriptSegmentCardProps) {
  const { t } = useAppPreferences();
  const [editing, setEditing] = useState(false);
  const [draftText, setDraftText] = useState(segment.text);
  const [showNote, setShowNote] = useState(false);
  const [draftNote, setDraftNote] = useState(segment.note);

  const saveText = async () => {
    if (draftText.trim() && draftText.trim() !== segment.text) {
      await onUpdate({ text: draftText.trim() });
    }
    setEditing(false);
  };

  const saveNote = async () => {
    await onUpdate({ note: draftNote.trim() });
    setShowNote(false);
  };

  return (
    <motion.article
      layout
      initial={{ opacity: 0, y: 10 }}
      animate={{ opacity: 1, y: 0 }}
      className={`rounded-2xl p-4 sm:p-5 border transition-all ${
        isActive
          ? 'bg-indigo-500/10 border-indigo-500/50 shadow-[0_0_24px_-12px_rgba(99,102,241,0.55)]'
          : 'bg-[var(--bg-card)] border-[var(--border-subtle)] hover:border-[var(--border-strong)]'
      }`}
      style={{
        borderInlineStartWidth: '4px',
        borderInlineStartColor: segment.speaker_color,
      }}
    >
      {/* Header Row */}
      <div className="flex flex-wrap items-center justify-between gap-2 mb-2.5">
        <div className="flex items-center gap-2.5 min-w-0">
          <span
            className="w-2.5 h-2.5 rounded-full shrink-0"
            style={{ backgroundColor: segment.speaker_color }}
            aria-hidden="true"
          />
          <select
            aria-label={t('changeSpeaker')}
            value={segment.speaker_id}
            onChange={(e) => void onUpdate({ speaker_id: e.target.value })}
            className="bg-transparent text-sm font-bold cursor-pointer outline-none"
            style={{ color: segment.speaker_color }}
          >
            {speakers.map((spk) => (
              <option key={spk.id} value={spk.id} className="bg-[var(--bg-card)] text-[var(--text-primary)]">
                {spk.display_name}
              </option>
            ))}
          </select>

          <button
            type="button"
            onClick={() => onSeek(segment.start_sec)}
            className="flex items-center gap-1 px-2 py-0.5 rounded-lg bg-[var(--bg-elevated)] hover:bg-indigo-500/20 text-[var(--text-secondary)] hover:text-indigo-400 font-mono-tabular text-[11px] font-semibold transition-colors cursor-pointer"
          >
            <Play size={10} weight="fill" aria-hidden="true" />
            {formatTime(segment.start_sec)}
          </button>
        </div>

        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={() => void onUpdate({ is_bookmarked: !segment.is_bookmarked })}
            aria-label="Bookmark segment"
            aria-pressed={segment.is_bookmarked}
            className={`p-1.5 rounded-lg transition-colors cursor-pointer ${
              segment.is_bookmarked
                ? 'text-amber-400 bg-amber-500/15'
                : 'text-[var(--text-muted)] hover:text-amber-400 hover:bg-[var(--bg-elevated)]'
            }`}
          >
            <BookmarkSimple size={16} weight={segment.is_bookmarked ? 'fill' : 'regular'} aria-hidden="true" />
          </button>

          <button
            type="button"
            onClick={() => {
              setDraftNote(segment.note);
              setShowNote((v) => !v);
            }}
            aria-label={t('addNote')}
            className="p-1.5 rounded-lg text-[var(--text-muted)] hover:text-cyan-400 hover:bg-[var(--bg-elevated)] transition-colors cursor-pointer"
          >
            <NotePencil size={16} aria-hidden="true" />
          </button>

          <button
            type="button"
            onClick={() => {
              setDraftText(segment.text);
              setEditing((v) => !v);
            }}
            aria-label={t('editSegment')}
            className="p-1.5 rounded-lg text-[var(--text-muted)] hover:text-indigo-400 hover:bg-[var(--bg-elevated)] transition-colors cursor-pointer"
          >
            <PencilSimple size={16} aria-hidden="true" />
          </button>
        </div>
      </div>

      {/* Text Body */}
      {editing ? (
        <div className="space-y-2">
          <textarea
            dir="auto"
            value={draftText}
            onChange={(e) => setDraftText(e.target.value)}
            rows={3}
            className="w-full p-3 rounded-xl bg-[var(--bg-elevated)] border border-indigo-500/50 text-sm text-[var(--text-primary)] leading-relaxed outline-none resize-y"
          />
          <div className="flex items-center gap-2 justify-end">
            <button
              type="button"
              onClick={() => setEditing(false)}
              className="flex items-center gap-1 px-3 py-1.5 rounded-lg bg-[var(--bg-elevated)] text-xs font-semibold text-[var(--text-secondary)] cursor-pointer"
            >
              <X size={14} aria-hidden="true" />
              {t('cancel')}
            </button>
            <button
              type="button"
              onClick={() => void saveText()}
              className="flex items-center gap-1 px-3 py-1.5 rounded-lg bg-indigo-500 text-xs font-semibold text-white cursor-pointer"
            >
              <Check size={14} aria-hidden="true" />
              {t('save')}
            </button>
          </div>
        </div>
      ) : (
        <p
          dir="auto"
          onClick={() => onSeek(segment.start_sec)}
          className="text-sm sm:text-[15px] text-[var(--text-primary)] leading-7 cursor-pointer"
        >
          {segment.text}
        </p>
      )}

      {/* Note Display / Editor */}
      {showNote ? (
        <div className="mt-3 flex items-center gap-2">
          <input
            type="text"
            value={draftNote}
            onChange={(e) => setDraftNote(e.target.value)}
            placeholder={t('notePlaceholder')}
            className="flex-1 px-3 py-1.5 rounded-lg bg-[var(--bg-elevated)] border border-[var(--border-strong)] text-xs text-[var(--text-primary)] outline-none"
          />
          <button
            type="button"
            onClick={() => void saveNote()}
            className="px-3 py-1.5 rounded-lg bg-cyan-500/20 text-cyan-400 text-xs font-semibold cursor-pointer"
          >
            {t('save')}
          </button>
        </div>
      ) : (
        segment.note && (
          <div className="mt-2.5 px-3 py-1.5 rounded-xl bg-amber-500/10 border border-amber-500/20 text-xs text-amber-300">
            {segment.note}
          </div>
        )
      )}
    </motion.article>
  );
}
