import { useEffect, useState } from 'react';
import { motion } from 'framer-motion';
import { Check, Copy, DownloadSimple, X } from '@phosphor-icons/react';
import { useAppPreferences } from '../i18n/I18nContext';
import { api } from '../lib/api';

interface ExportModalProps {
  sessionId: string;
  sessionTitle: string;
  onClose: () => void;
}

const FORMATS: Array<{ id: 'md' | 'txt' | 'srt' | 'json'; label: string }> = [
  { id: 'md', label: 'Markdown (.md)' },
  { id: 'txt', label: 'Plain Text (.txt)' },
  { id: 'srt', label: 'Subtitles (.srt)' },
  { id: 'json', label: 'JSON (.json)' },
];

export function ExportModal({ sessionId, sessionTitle, onClose }: ExportModalProps) {
  const { t } = useAppPreferences();
  const [fmt, setFmt] = useState<'md' | 'txt' | 'srt' | 'json'>('md');
  const [preview, setPreview] = useState('');
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    let active = true;
    api
      .exportSessionText(sessionId, fmt)
      .then((text) => {
        if (active) setPreview(text);
      })
      .catch(() => {
        if (active) setPreview('Failed to generate preview.');
      });
    return () => {
      active = false;
    };
  }, [sessionId, fmt]);

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(preview);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1800);
    } catch {
      // ignore
    }
  };

  const handleDownload = () => {
    const blob = new Blob([preview], { type: 'text/plain;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    const safeName = sessionTitle.trim().replace(/[^\w\u0600-\u06FF-]+/g, '_') || 'seda-session';
    a.download = `${safeName}.${fmt}`;
    a.click();
    URL.revokeObjectURL(url);
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/65 backdrop-blur-sm"
      role="dialog"
      aria-modal="true"
      aria-label={t('exportTitle')}
    >
      <motion.div
        initial={{ opacity: 0, scale: 0.95, y: 12 }}
        animate={{ opacity: 1, scale: 1, y: 0 }}
        className="studio-card rounded-3xl w-full max-w-2xl p-6 space-y-5"
      >
        <div className="flex items-center justify-between gap-4">
          <h3 className="text-lg font-extrabold text-[var(--text-primary)]">{t('exportTitle')}</h3>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close modal"
            className="p-2 rounded-xl bg-[var(--bg-elevated)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] cursor-pointer"
          >
            <X size={18} aria-hidden="true" />
          </button>
        </div>

        <div className="flex flex-wrap gap-2">
          {FORMATS.map((f) => (
            <button
              key={f.id}
              type="button"
              onClick={() => setFmt(f.id)}
              className={`px-3.5 py-2 rounded-xl text-xs font-bold font-mono-tabular cursor-pointer transition-colors ${
                fmt === f.id
                  ? 'bg-indigo-500 text-white'
                  : 'bg-[var(--bg-elevated)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
              }`}
            >
              {f.label}
            </button>
          ))}
        </div>

        <pre
          dir="auto"
          className="w-full h-72 overflow-auto p-4 rounded-2xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] text-xs text-[var(--text-secondary)] leading-relaxed whitespace-pre-wrap"
        >
          {preview}
        </pre>

        <div className="flex flex-wrap items-center justify-end gap-2.5">
          <button
            type="button"
            onClick={() => void handleCopy()}
            className="flex items-center gap-2 px-4 py-2.5 rounded-xl bg-[var(--bg-elevated)] hover:bg-[var(--bg-card-hover)] text-[var(--text-primary)] text-sm font-semibold cursor-pointer"
          >
            {copied ? <Check size={16} className="text-emerald-400" aria-hidden="true" /> : <Copy size={16} aria-hidden="true" />}
            <span>{copied ? t('copied') : t('copyText')}</span>
          </button>
          <button
            type="button"
            onClick={handleDownload}
            className="flex items-center gap-2 px-5 py-2.5 rounded-xl bg-gradient-to-r from-indigo-500 to-cyan-500 text-white text-sm font-bold shadow-lg cursor-pointer"
          >
            <DownloadSimple size={18} aria-hidden="true" />
            <span>{t('downloadFile')}</span>
          </button>
        </div>
      </motion.div>
    </div>
  );
}
