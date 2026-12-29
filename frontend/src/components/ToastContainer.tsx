import { AnimatePresence, motion } from 'framer-motion';
import { CheckCircle, Info, WarningCircle, X } from '@phosphor-icons/react';

export interface ToastItem {
  id: string;
  message: string;
  tone: 'success' | 'error' | 'info';
}

export function ToastContainer({
  toasts,
  onDismiss,
}: {
  toasts: ToastItem[];
  onDismiss: (id: string) => void;
}) {
  return (
    <div
      className="fixed bottom-20 lg:bottom-6 start-4 end-4 lg:start-auto lg:end-6 z-50 flex flex-col gap-2 pointer-events-none max-w-sm lg:w-full"
      aria-live="polite"
      role="status"
    >
      <AnimatePresence mode="popLayout">
        {toasts.map((toast) => {
          const Icon =
            toast.tone === 'success'
              ? CheckCircle
              : toast.tone === 'error'
                ? WarningCircle
                : Info;
          const colorClass =
            toast.tone === 'success'
              ? 'text-emerald-400'
              : toast.tone === 'error'
                ? 'text-rose-400'
                : 'text-cyan-400';

          return (
            <motion.div
              key={toast.id}
              layout
              initial={{ opacity: 0, y: 20, scale: 0.94 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={{ opacity: 0, y: 12, scale: 0.94 }}
              transition={{ type: 'spring', stiffness: 420, damping: 32 }}
              className="pointer-events-auto glass-panel rounded-2xl px-4 py-3 flex items-center gap-3 shadow-2xl border border-[var(--border-strong)]"
            >
              <Icon size={20} weight="fill" className={`shrink-0 ${colorClass}`} aria-hidden="true" />
              <span className="text-sm font-medium text-[var(--text-primary)] flex-1 leading-snug">
                {toast.message}
              </span>
              <button
                type="button"
                onClick={() => onDismiss(toast.id)}
                aria-label="Dismiss notification"
                className="p-1 rounded-lg text-[var(--text-muted)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-elevated)] transition-colors cursor-pointer"
              >
                <X size={16} aria-hidden="true" />
              </button>
            </motion.div>
          );
        })}
      </AnimatePresence>
    </div>
  );
}
