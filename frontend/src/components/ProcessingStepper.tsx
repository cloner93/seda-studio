import { motion } from 'framer-motion';
import {
  CheckCircle,
  CircleNotch,
  ChartBar,
  TextAa,
  UsersThree,
  Waveform,
  WarningCircle,
} from '@phosphor-icons/react';
import { useAppPreferences } from '../i18n/I18nContext';
import type { SessionStatus } from '../types';

interface ProcessingStepperProps {
  title: string;
  progress: number;
  status: SessionStatus;
  statusMessage: string;
  onBack: () => void;
}

export function ProcessingStepper({
  title,
  progress,
  status,
  statusMessage,
  onBack,
}: ProcessingStepperProps) {
  const { t } = useAppPreferences();
  const isFailed = status === 'failed';

  const steps = [
    { key: 's1', label: t('step1'), minProgress: 10, icon: Waveform },
    { key: 's2', label: t('step2'), minProgress: 35, icon: UsersThree },
    { key: 's3', label: t('step3'), minProgress: 68, icon: TextAa },
    { key: 's4', label: t('step4'), minProgress: 90, icon: ChartBar },
  ];

  return (
    <motion.div
      initial={{ opacity: 0, y: 18, scale: 0.98 }}
      animate={{ opacity: 1, y: 0, scale: 1 }}
      className="studio-card rounded-3xl p-6 sm:p-8 max-w-2xl mx-auto"
    >
      <div className="flex items-start justify-between gap-4 mb-6">
        <div>
          <h2 className="text-xl sm:text-2xl font-bold text-[var(--text-primary)]">
            {isFailed ? t('processingFailed') : t('processingTitle')}
          </h2>
          <p className="text-sm text-[var(--text-muted)] mt-1">{title}</p>
        </div>
        <span className="font-mono-tabular text-lg font-semibold text-[var(--accent-cyan)] bg-[var(--bg-elevated)] px-3 py-1 rounded-xl">
          {progress}%
        </span>
      </div>

      {/* Progress Track */}
      <div className="w-full h-2.5 bg-[var(--bg-elevated)] rounded-full overflow-hidden mb-6">
        <motion.div
          className={`h-full rounded-full ${
            isFailed
              ? 'bg-rose-500'
              : 'bg-gradient-to-r from-indigo-500 via-violet-500 to-cyan-400'
          }`}
          initial={{ width: 0 }}
          animate={{ width: `${Math.max(4, progress)}%` }}
          transition={{ duration: 0.5, ease: 'easeOut' }}
        />
      </div>

      {/* Stages */}
      <div className="space-y-3">
        {steps.map((step, idx) => {
          const nextThreshold = steps[idx + 1]?.minProgress ?? 101;
          const done = !isFailed && progress >= nextThreshold;
          const active = !isFailed && !done && progress >= step.minProgress;
          const Icon = step.icon;

          return (
            <motion.div
              key={step.key}
              initial={{ opacity: 0, x: -8 }}
              animate={{ opacity: 1, x: 0 }}
              transition={{ delay: idx * 0.06 }}
              className={`flex items-center gap-3.5 p-3.5 rounded-2xl border transition-colors ${
                active
                  ? 'bg-indigo-500/10 border-indigo-500/40'
                  : done
                    ? 'bg-emerald-500/8 border-emerald-500/25'
                    : 'bg-[var(--bg-elevated)]/50 border-transparent'
              }`}
            >
              <div
                className={`w-10 h-10 rounded-xl flex items-center justify-center shrink-0 ${
                  done
                    ? 'bg-emerald-500/20 text-emerald-400'
                    : active
                      ? 'bg-indigo-500/20 text-indigo-400'
                      : 'bg-[var(--bg-elevated)] text-[var(--text-muted)]'
                }`}
              >
                {done ? (
                  <CheckCircle size={22} weight="fill" aria-hidden="true" />
                ) : active ? (
                  <CircleNotch size={22} className="animate-spin" aria-hidden="true" />
                ) : (
                  <Icon size={20} aria-hidden="true" />
                )}
              </div>
              <span
                className={`text-sm font-medium flex-1 ${
                  done || active ? 'text-[var(--text-primary)]' : 'text-[var(--text-muted)]'
                }`}
              >
                {step.label}
              </span>
            </motion.div>
          );
        })}
      </div>

      {/* Live status detail */}
      <div className="mt-6 flex items-center justify-between gap-4 pt-4 border-t border-[var(--border-subtle)]">
        <div className="flex items-center gap-2 text-xs text-[var(--text-secondary)]">
          {isFailed && <WarningCircle size={18} className="text-rose-400 shrink-0" aria-hidden="true" />}
          <span>{statusMessage}</span>
        </div>
        <button
          type="button"
          onClick={onBack}
          className="px-4 py-2 rounded-xl text-sm font-medium bg-[var(--bg-elevated)] hover:bg-[var(--bg-card-hover)] text-[var(--text-primary)] transition-colors cursor-pointer shrink-0"
        >
          {t('backToStudio')}
        </button>
      </div>
    </motion.div>
  );
}
