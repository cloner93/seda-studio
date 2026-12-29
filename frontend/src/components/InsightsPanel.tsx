import { motion } from 'framer-motion';
import {
  CheckSquare,
  Lightbulb,
  Question,
  Tag,
  UsersThree,
} from '@phosphor-icons/react';
import { useAppPreferences } from '../i18n/I18nContext';
import { formatTime } from '../lib/api';
import type { SessionInsights, Speaker } from '../types';

interface InsightsPanelProps {
  speakers: Speaker[];
  insights: SessionInsights;
  onSeek: (sec: number) => void;
}

export function InsightsPanel({ speakers, insights, onSeek }: InsightsPanelProps) {
  const { t } = useAppPreferences();

  return (
    <div className="space-y-4">
      {/* Speaker Talk Time Bars */}
      <section className="studio-card rounded-3xl p-5 space-y-4">
        <div className="flex items-center justify-between gap-2 text-[var(--text-primary)]">
          <div className="flex items-center gap-2">
            <UsersThree size={18} weight="fill" className="text-indigo-400" aria-hidden="true" />
            <h3 className="text-sm font-bold">{t('insightsTalkTime')}</h3>
          </div>
          {insights.timing_ms?.total_ms ? (
            <span
              dir="ltr"
              className="px-2 py-0.5 rounded-lg bg-emerald-500/12 text-emerald-400 font-mono-tabular text-[10px] font-bold shrink-0"
              title="Native Rust + TinyASR processing time"
            >
              Rust · {(insights.timing_ms.total_ms / 1000).toFixed(2)}s
            </span>
          ) : null}
        </div>

        <div className="space-y-3.5">
          {speakers.map((spk) => {
            const pct = Math.round((spk.talk_ratio || 0) * 100);
            return (
              <div key={spk.id} className="space-y-1.5">
                <div className="flex items-center justify-between text-xs gap-2">
                  <div className="flex items-center gap-2 min-w-0">
                    <span
                      className="w-2.5 h-2.5 rounded-full shrink-0"
                      style={{ backgroundColor: spk.color }}
                      aria-hidden="true"
                    />
                    <span className="font-semibold text-[var(--text-primary)] truncate">
                      {spk.display_name}
                    </span>
                  </div>
                  <div className="flex items-center gap-2 shrink-0 text-[var(--text-muted)]">
                    <span>{spk.word_count} {t('wordsLabel')}</span>
                    <span className="font-mono-tabular text-[var(--text-primary)] font-bold">
                      {pct}%
                    </span>
                  </div>
                </div>
                <div className="h-2 rounded-full bg-[var(--bg-elevated)] overflow-hidden">
                  <motion.div
                    initial={{ width: 0 }}
                    animate={{ width: `${Math.max(4, pct)}%` }}
                    transition={{ duration: 0.6, ease: 'easeOut' }}
                    className="h-full rounded-full"
                    style={{ backgroundColor: spk.color }}
                  />
                </div>
                <div className="flex items-center justify-between text-[11px] text-[var(--text-muted)]">
                  <span className="font-mono-tabular">{formatTime(spk.talk_time_sec)}</span>
                  <span>{Math.round(spk.wpm)} {t('wpmLabel')}</span>
                </div>
              </div>
            );
          })}
        </div>
      </section>

      {/* Summary Bullets */}
      <section className="studio-card rounded-3xl p-5 space-y-3">
        <div className="flex items-center gap-2 text-[var(--text-primary)]">
          <Lightbulb size={18} weight="fill" className="text-amber-400" aria-hidden="true" />
          <h3 className="text-sm font-bold">{t('insightsSummary')}</h3>
        </div>
        {insights.summary_bullets.length === 0 ? (
          <p className="text-xs text-[var(--text-muted)]">{t('insightsEmpty')}</p>
        ) : (
          <ul className="space-y-2.5 text-xs sm:text-sm text-[var(--text-secondary)] leading-relaxed">
            {insights.summary_bullets.map((b, i) => {
              const sepIdx = b.indexOf(': ');
              const hasSpeaker = sepIdx > 0 && sepIdx < 36;
              const speakerPrefix = hasSpeaker ? b.slice(0, sepIdx) : '';
              const bodyText = hasSpeaker ? b.slice(sepIdx + 2) : b;
              return (
                <li key={i} className="flex flex-col gap-0.5 p-2.5 rounded-xl bg-[var(--bg-elevated)]/60">
                  {hasSpeaker && (
                    <span className="text-[11px] font-bold text-indigo-400">{speakerPrefix}</span>
                  )}
                  <span dir="auto" className="leading-relaxed">
                    {bodyText}
                  </span>
                </li>
              );
            })}
          </ul>
        )}
      </section>

      {/* Action Items */}
      <section className="studio-card rounded-3xl p-5 space-y-3">
        <div className="flex items-center gap-2 text-[var(--text-primary)]">
          <CheckSquare size={18} weight="fill" className="text-emerald-400" aria-hidden="true" />
          <h3 className="text-sm font-bold">{t('insightsActions')}</h3>
        </div>
        {insights.action_items.length === 0 ? (
          <p className="text-xs text-[var(--text-muted)]">{t('insightsEmpty')}</p>
        ) : (
          <div className="space-y-2">
            {insights.action_items.map((item, i) => (
              <button
                key={i}
                type="button"
                onClick={() => onSeek(item.start_sec)}
                className="w-full text-start p-3 rounded-xl bg-emerald-500/8 hover:bg-emerald-500/14 border border-emerald-500/20 transition-colors cursor-pointer"
              >
                <div className="flex items-center justify-between text-[11px] mb-1">
                  <span className="font-semibold text-emerald-400">{item.speaker_name}</span>
                  <span className="font-mono-tabular text-[var(--text-muted)]">{formatTime(item.start_sec)}</span>
                </div>
                <p dir="auto" className="text-xs text-[var(--text-secondary)] leading-relaxed">{item.text}</p>
              </button>
            ))}
          </div>
        )}
      </section>

      {/* Questions */}
      {insights.questions.length > 0 && (
        <section className="studio-card rounded-3xl p-5 space-y-3">
          <div className="flex items-center gap-2 text-[var(--text-primary)]">
            <Question size={18} weight="fill" className="text-cyan-400" aria-hidden="true" />
            <h3 className="text-sm font-bold">{t('insightsQuestions')}</h3>
          </div>
          <div className="space-y-2">
            {insights.questions.map((item, i) => (
              <button
                key={i}
                type="button"
                onClick={() => onSeek(item.start_sec)}
                className="w-full text-start p-3 rounded-xl bg-cyan-500/8 hover:bg-cyan-500/14 border border-cyan-500/20 transition-colors cursor-pointer"
              >
                <div className="flex items-center justify-between text-[11px] mb-1">
                  <span className="font-semibold text-cyan-400">{item.speaker_name}</span>
                  <span className="font-mono-tabular text-[var(--text-muted)]">{formatTime(item.start_sec)}</span>
                </div>
                <p dir="auto" className="text-xs text-[var(--text-secondary)] leading-relaxed">{item.text}</p>
              </button>
            ))}
          </div>
        </section>
      )}

      {/* Keywords */}
      {insights.keywords.length > 0 && (
        <section className="studio-card rounded-3xl p-5 space-y-3">
          <div className="flex items-center gap-2 text-[var(--text-primary)]">
            <Tag size={18} weight="fill" className="text-violet-400" aria-hidden="true" />
            <h3 className="text-sm font-bold">{t('insightsKeywords')}</h3>
          </div>
          <div className="flex flex-wrap gap-1.5">
            {insights.keywords.map((kw) => (
              <span
                key={kw}
                className="px-2.5 py-1 rounded-lg bg-[var(--bg-elevated)] text-xs font-medium text-[var(--text-secondary)]"
              >
                #{kw}
              </span>
            ))}
          </div>
        </section>
      )}
    </div>
  );
}
