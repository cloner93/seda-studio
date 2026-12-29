import { useEffect, useState } from 'react';
import { motion } from 'framer-motion';
import {
  Clock,
  MagnifyingGlass,
  Trash,
  UsersThree,
  Waveform,
  ChatText,
} from '@phosphor-icons/react';
import { useAppPreferences } from '../i18n/I18nContext';
import { api, formatTime } from '../lib/api';
import type { SessionSummary } from '../types';

interface SessionsLibraryViewProps {
  onOpenSession: (id: string) => void;
  onNotify: (msg: string, tone?: 'success' | 'error' | 'info') => void;
}

export function SessionsLibraryView({ onOpenSession, onNotify }: SessionsLibraryViewProps) {
  const { t, lang } = useAppPreferences();
  const [sessions, setSessions] = useState<SessionSummary[]>([]);
  const [query, setQuery] = useState('');
  const [category, setCategory] = useState('all');
  const [loading, setLoading] = useState(true);

  const load = async (q = query, cat = category) => {
    setLoading(true);
    try {
      const data = await api.listSessions(q, cat);
      setSessions(data);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : 'Error', 'error');
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    const timer = window.setTimeout(() => {
      void load(query, category);
    }, 180);
    return () => window.clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [query, category]);

  const handleDelete = async (id: string) => {
    if (!window.confirm(t('deleteConfirm'))) return;
    try {
      await api.deleteSession(id);
      setSessions((prev) => prev.filter((s) => s.id !== id));
    } catch (err) {
      onNotify(err instanceof Error ? err.message : 'Error', 'error');
    }
  };

  const categoryLabels: Record<string, string> = {
    all: t('catAll'),
    meeting: t('catMeeting'),
    class: t('catClass'),
    interview: t('catInterview'),
    note: t('catNote'),
  };

  const statusMeta = (status: string) => {
    if (status === 'completed') return { label: t('statusCompleted'), cls: 'bg-emerald-500/15 text-emerald-400' };
    if (status === 'processing') return { label: t('statusProcessing'), cls: 'bg-indigo-500/15 text-indigo-400' };
    if (status === 'failed') return { label: t('statusFailed'), cls: 'bg-rose-500/15 text-rose-400' };
    return { label: t('statusQueued'), cls: 'bg-amber-500/15 text-amber-400' };
  };

  return (
    <div className="space-y-6">
      <div>
        <h2 className="text-2xl sm:text-3xl font-extrabold text-[var(--text-primary)]">
          {t('libraryTitle')}
        </h2>
        <p className="text-sm text-[var(--text-muted)] mt-1">{t('librarySubtitle')}</p>
      </div>

      {/* Search & Filters */}
      <div className="studio-card rounded-3xl p-4 flex flex-col md:flex-row gap-3 md:items-center">
        <div className="relative flex-1">
          <MagnifyingGlass
            size={18}
            className="absolute top-1/2 -translate-y-1/2 start-3.5 text-[var(--text-muted)]"
            aria-hidden="true"
          />
          <input
            type="search"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={t('searchPlaceholder')}
            className="w-full ps-10 pe-4 py-2.5 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-sm text-[var(--text-primary)] placeholder:text-[var(--text-muted)] outline-none focus:border-indigo-500"
          />
        </div>

        <div className="flex flex-wrap gap-1.5" role="group" aria-label="Category filter">
          {Object.entries(categoryLabels).map(([key, label]) => {
            const active = category === key;
            return (
              <button
                key={key}
                type="button"
                aria-pressed={active}
                onClick={() => setCategory(key)}
                className={`px-3.5 py-2 rounded-xl text-xs font-semibold transition-colors cursor-pointer ${
                  active
                    ? 'bg-indigo-500 text-white'
                    : 'bg-[var(--bg-elevated)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                }`}
              >
                {label}
              </button>
            );
          })}
        </div>
      </div>

      {/* List */}
      {loading ? (
        <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-4">
          {[1, 2, 3].map((i) => (
            <div key={i} className="studio-card rounded-3xl p-5 h-44 animate-pulse" />
          ))}
        </div>
      ) : sessions.length === 0 ? (
        <div className="studio-card rounded-3xl p-12 text-center space-y-3">
          <div className="w-14 h-14 rounded-2xl bg-[var(--bg-elevated)] text-[var(--text-muted)] flex items-center justify-center mx-auto">
            <Waveform size={28} aria-hidden="true" />
          </div>
          <h3 className="text-lg font-bold text-[var(--text-primary)]">{t('emptyLibraryTitle')}</h3>
          <p className="text-sm text-[var(--text-muted)] max-w-md mx-auto">{t('emptyLibraryDesc')}</p>
        </div>
      ) : (
        <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-4">
          {sessions.map((s, idx) => {
            const st = statusMeta(s.status);
            const dateLabel = new Date(s.created_at).toLocaleDateString(
              lang === 'fa' ? 'fa-IR' : 'en-US',
              { month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit' },
            );

            return (
              <motion.article
                key={s.id}
                initial={{ opacity: 0, y: 14 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ delay: idx * 0.04, duration: 0.3 }}
                className="studio-card rounded-3xl p-5 flex flex-col justify-between gap-4 hover:border-indigo-500/40 transition-all group"
              >
                <div className="space-y-3">
                  <div className="flex items-start justify-between gap-2">
                    <div className="flex items-center gap-2 flex-wrap">
                      <span className={`px-2.5 py-1 rounded-lg text-[11px] font-bold ${st.cls}`}>
                        {st.label}
                      </span>
                      <span className="px-2.5 py-1 rounded-lg text-[11px] font-semibold bg-[var(--bg-elevated)] text-[var(--text-secondary)]">
                        {categoryLabels[s.category] || s.category}
                      </span>
                    </div>
                    <button
                      type="button"
                      onClick={() => void handleDelete(s.id)}
                      aria-label="Delete session"
                      className="p-2 rounded-xl text-[var(--text-muted)] hover:text-rose-400 hover:bg-rose-500/10 transition-colors cursor-pointer"
                    >
                      <Trash size={16} aria-hidden="true" />
                    </button>
                  </div>

                  <button
                    type="button"
                    onClick={() => onOpenSession(s.id)}
                    className="text-start w-full cursor-pointer"
                  >
                    <h3 className="text-base font-bold text-[var(--text-primary)] group-hover:text-indigo-400 transition-colors line-clamp-1">
                      {s.title}
                    </h3>
                    {s.snippet && (
                      <p dir="auto" className="text-xs text-[var(--text-muted)] mt-1.5 line-clamp-2 leading-relaxed">
                        {s.snippet}
                      </p>
                    )}
                  </button>
                </div>

                <div className="pt-3 border-t border-[var(--border-subtle)] flex items-center justify-between gap-2 text-xs text-[var(--text-secondary)]">
                  <div className="flex items-center gap-3">
                    <span className="flex items-center gap-1">
                      <Clock size={14} aria-hidden="true" />
                      <span className="font-mono-tabular">{formatTime(s.duration_sec)}</span>
                    </span>
                    <span className="flex items-center gap-1">
                      <UsersThree size={14} aria-hidden="true" />
                      <span>{s.speaker_count}</span>
                    </span>
                    <span className="flex items-center gap-1">
                      <ChatText size={14} aria-hidden="true" />
                      <span>{s.segment_count}</span>
                    </span>
                  </div>

                  <div className="flex items-center gap-2">
                    <div className="flex -space-x-1.5">
                      {s.speaker_colors.slice(0, 4).map((color, i) => (
                        <span
                          key={`${s.id}-c-${i}`}
                          className="w-3 h-3 rounded-full ring-2 ring-[var(--bg-card)]"
                          style={{ backgroundColor: color }}
                          aria-hidden="true"
                        />
                      ))}
                    </div>
                    <span className="text-[11px] text-[var(--text-muted)]">{dateLabel}</span>
                  </div>
                </div>
              </motion.article>
            );
          })}
        </div>
      )}
    </div>
  );
}
