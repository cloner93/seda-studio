import { useRef, useState, type DragEvent } from 'react';
import { motion } from 'framer-motion';
import {
  BookmarkSimple,
  Briefcase,
  GraduationCap,
  Microphone,
  NotePencil,
  Pause,
  Play,
  Sparkle,
  Stop,
  UploadSimple,
  Users,
  WarningCircle,
} from '@phosphor-icons/react';
import { useAppPreferences } from '../i18n/I18nContext';
import { useAudioRecorder } from '../hooks/useAudioRecorder';
import { api, formatTime } from '../lib/api';
import type { SessionCategory, SessionSummary } from '../types';
import { VoiceOrbCanvas } from './VoiceOrbCanvas';

interface LiveStudioViewProps {
  onSessionStarted: (session: SessionSummary) => void;
  onNotify: (msg: string, tone?: 'success' | 'error' | 'info') => void;
}

export function LiveStudioView({ onSessionStarted, onNotify }: LiveStudioViewProps) {
  const { t, theme } = useAppPreferences();
  const [title, setTitle] = useState('');
  const [category, setCategory] = useState<SessionCategory>('meeting');
  const [language, setLanguage] = useState('auto');
  const [numSpeakers, setNumSpeakers] = useState<string>('');
  const [isDragging, setIsDragging] = useState(false);
  const [isSubmitting, setIsSubmitting] = useState(false);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  const recorder = useAudioRecorder(language === 'en' ? 'en' : 'fa');

  const categories: Array<{ id: SessionCategory; label: string; icon: typeof Briefcase }> = [
    { id: 'meeting', label: t('catMeeting'), icon: Briefcase },
    { id: 'class', label: t('catClass'), icon: GraduationCap },
    { id: 'interview', label: t('catInterview'), icon: Users },
    { id: 'note', label: t('catNote'), icon: NotePencil },
  ];

  const handleStopAndAnalyze = async () => {
    setIsSubmitting(true);
    try {
      const result = await recorder.stop();
      if (!result || result.blob.size < 200) {
        onNotify(t('processingFailed'), 'error');
        return;
      }
      const session = await api.uploadSession({
        file: result.blob,
        filename: result.filename,
        title: title.trim() || `${t('catMeeting')} ${new Date().toLocaleDateString()}`,
        category,
        language,
        numSpeakers: numSpeakers ? Number(numSpeakers) : null,
        bookmarks: result.bookmarks,
      });
      setTitle('');
      onSessionStarted(session);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : t('processingFailed'), 'error');
    } finally {
      setIsSubmitting(false);
    }
  };

  const handleUploadFile = async (file: File) => {
    setIsSubmitting(true);
    try {
      const session = await api.uploadSession({
        file,
        filename: file.name,
        title: title.trim() || file.name.replace(/\.[^.]+$/, ''),
        category,
        language,
        numSpeakers: numSpeakers ? Number(numSpeakers) : null,
      });
      setTitle('');
      onSessionStarted(session);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : t('processingFailed'), 'error');
    } finally {
      setIsSubmitting(false);
    }
  };

  const handleDrop = (e: DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    setIsDragging(false);
    const file = e.dataTransfer.files?.[0];
    if (file) {
      void handleUploadFile(file);
    }
  };

  const handleRunDemo = async () => {
    setIsSubmitting(true);
    try {
      const session = await api.createDemoSession(
        title.trim() || undefined,
        category,
      );
      onSessionStarted(session);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : t('processingFailed'), 'error');
    } finally {
      setIsSubmitting(false);
    }
  };

  return (
    <div className="space-y-6">
      {/* Hero Header */}
      <motion.div
        initial={{ opacity: 0, y: 12 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ duration: 0.4 }}
        className="flex flex-col gap-2"
      >
        <h2 className="text-2xl sm:text-3xl lg:text-4xl font-extrabold tracking-tight text-[var(--text-primary)] leading-tight">
          {t('studioHeroTitle')}
        </h2>
        <p className="text-sm sm:text-base text-[var(--text-muted)] max-w-2xl leading-relaxed">
          {t('studioHeroSubtitle')}
        </p>
      </motion.div>

      {/* Main Studio Grid */}
      <div className="grid grid-cols-1 xl:grid-cols-12 gap-5 items-start">
        {/* Recorder Stage */}
        <motion.section
          initial={{ opacity: 0, y: 16 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ duration: 0.45, delay: 0.05 }}
          className="xl:col-span-8 studio-card rounded-3xl p-5 sm:p-7 space-y-6"
        >
          {/* Title & Category Setup */}
          <div className="space-y-4">
            <input
              type="text"
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder={t('sessionTitlePlaceholder')}
              className="w-full px-4 py-3.5 rounded-2xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] text-sm sm:text-base font-medium focus:border-indigo-500 transition-colors outline-none"
            />

            <div className="flex flex-wrap items-center justify-between gap-3">
              {/* Categories */}
              <div className="flex flex-wrap gap-2" role="group" aria-label={t('categoryLabel')}>
                {categories.map((cat) => {
                  const Icon = cat.icon;
                  const active = category === cat.id;
                  return (
                    <button
                      key={cat.id}
                      type="button"
                      aria-pressed={active}
                      onClick={() => setCategory(cat.id)}
                      className={`flex items-center gap-1.5 px-3.5 py-2 rounded-xl text-xs sm:text-sm font-semibold transition-all cursor-pointer border ${
                        active
                          ? 'bg-indigo-500/15 border-indigo-500/50 text-indigo-400'
                          : 'bg-[var(--bg-elevated)] border-transparent text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                      }`}
                    >
                      <Icon size={16} weight={active ? 'fill' : 'regular'} aria-hidden="true" />
                      <span>{cat.label}</span>
                    </button>
                  );
                })}
              </div>

              {/* Language & Speaker Count */}
              <div className="flex flex-wrap items-center gap-2">
                <select
                  aria-label={t('languageLabel')}
                  value={language}
                  onChange={(e) => setLanguage(e.target.value)}
                  className="px-3 py-2 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs sm:text-sm font-medium text-[var(--text-primary)] cursor-pointer outline-none"
                >
                  <option value="auto">{t('langAuto')}</option>
                  <option value="fa">{t('langFa')}</option>
                  <option value="en">{t('langEn')}</option>
                </select>

                <select
                  aria-label={t('speakersCountLabel')}
                  value={numSpeakers}
                  onChange={(e) => setNumSpeakers(e.target.value)}
                  className="px-3 py-2 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-xs sm:text-sm font-medium text-[var(--text-primary)] cursor-pointer outline-none"
                >
                  <option value="">{t('speakersCountLabel')}: {t('speakersAuto')}</option>
                  <option value="1">1</option>
                  <option value="2">2</option>
                  <option value="3">3</option>
                  <option value="4">4</option>
                  <option value="5">5</option>
                  <option value="6">6</option>
                </select>
              </div>
            </div>
          </div>

          {/* Animated Acoustic Orb */}
          <div className="relative rounded-3xl bg-[var(--bg-surface)] border border-[var(--border-subtle)] overflow-hidden py-4 px-3 flex flex-col items-center">
            <div className="w-full flex items-center justify-between px-3 mb-1">
              <div className="flex items-center gap-2">
                <span
                  className={`w-2.5 h-2.5 rounded-full ${
                    recorder.isRecording && !recorder.isPaused
                      ? 'bg-rose-500 animate-pulse shadow-[0_0_12px_rgba(244,63,94,0.85)]'
                      : recorder.isPaused
                        ? 'bg-amber-400'
                        : 'bg-indigo-400'
                  }`}
                  aria-hidden="true"
                />
                <span className="text-xs font-semibold text-[var(--text-secondary)]">
                  {recorder.isRecording
                    ? recorder.isPaused
                      ? t('recordingStatePaused')
                      : t('recordingStateActive')
                    : t('recordingStateIdle')}
                </span>
              </div>
              <span className="font-mono-tabular text-xl sm:text-2xl font-bold text-[var(--text-primary)]">
                {formatTime(recorder.durationSec)}
              </span>
            </div>

            <VoiceOrbCanvas
              isRecording={recorder.isRecording}
              isPaused={recorder.isPaused}
              level={recorder.level}
              spectrum={recorder.spectrum}
              theme={theme}
            />

            {/* Error Notice */}
            {recorder.error && (
              <div className="mt-2 flex items-center gap-2 px-3.5 py-2 rounded-xl bg-rose-500/12 border border-rose-500/30 text-rose-400 text-xs font-medium">
                <WarningCircle size={16} aria-hidden="true" />
                <span>{t('micPermissionError')}</span>
              </div>
            )}

            {/* Live Caption Ticker */}
            {recorder.isRecording && recorder.liveCaption && (
              <div className="mt-2 w-full max-w-xl px-4 py-2 rounded-xl bg-[var(--bg-elevated)]/80 text-center text-xs sm:text-sm text-[var(--text-secondary)] truncate">
                <span className="text-[var(--accent-cyan)] font-semibold me-2">
                  {t('liveCaptionLabel')}:
                </span>
                {recorder.liveCaption}
              </div>
            )}

            {/* Primary Recorder Controls */}
            <div className="mt-4 flex flex-wrap items-center justify-center gap-3">
              {!recorder.isRecording ? (
                <motion.button
                  whileTap={{ scale: 0.96 }}
                  type="button"
                  disabled={isSubmitting}
                  onClick={() => void recorder.start()}
                  className="flex items-center gap-2.5 px-7 py-3.5 rounded-2xl bg-gradient-to-r from-rose-500 to-pink-600 hover:from-rose-600 hover:to-pink-700 text-white font-bold text-sm sm:text-base shadow-[0_10px_28px_-8px_rgba(239,68,68,0.6)] transition-all cursor-pointer disabled:opacity-50 min-h-[48px]"
                >
                  <Microphone size={20} weight="fill" aria-hidden="true" />
                  <span>{t('startRecording')}</span>
                </motion.button>
              ) : (
                <>
                  <motion.button
                    whileTap={{ scale: 0.96 }}
                    type="button"
                    onClick={recorder.togglePause}
                    className="flex items-center gap-2 px-5 py-3 rounded-2xl bg-[var(--bg-elevated)] hover:bg-[var(--bg-card-hover)] text-[var(--text-primary)] font-semibold text-sm border border-[var(--border-strong)] cursor-pointer min-h-[48px]"
                  >
                    {recorder.isPaused ? (
                      <>
                        <Play size={18} weight="fill" aria-hidden="true" />
                        <span>{t('resumeRecording')}</span>
                      </>
                    ) : (
                      <>
                        <Pause size={18} weight="fill" aria-hidden="true" />
                        <span>{t('pauseRecording')}</span>
                      </>
                    )}
                  </motion.button>

                  <motion.button
                    whileTap={{ scale: 0.96 }}
                    type="button"
                    onClick={() => {
                      recorder.addBookmark();
                      onNotify(`${recorder.bookmarks.length + 1} ${t('bookmarksAdded')}`, 'info');
                    }}
                    className="flex items-center gap-2 px-5 py-3 rounded-2xl bg-amber-500/15 hover:bg-amber-500/25 text-amber-400 border border-amber-500/35 font-semibold text-sm cursor-pointer min-h-[48px]"
                  >
                    <BookmarkSimple size={18} weight="fill" aria-hidden="true" />
                    <span>{t('addBookmark')}</span>
                    {recorder.bookmarks.length > 0 && (
                      <span className="font-mono-tabular text-xs bg-amber-500/25 px-1.5 py-0.5 rounded-md">
                        {recorder.bookmarks.length}
                      </span>
                    )}
                  </motion.button>

                  <motion.button
                    whileTap={{ scale: 0.96 }}
                    type="button"
                    disabled={isSubmitting}
                    onClick={() => void handleStopAndAnalyze()}
                    className="flex items-center gap-2 px-6 py-3 rounded-2xl bg-gradient-to-r from-indigo-500 to-cyan-500 hover:from-indigo-600 hover:to-cyan-600 text-white font-bold text-sm shadow-lg shadow-indigo-500/30 cursor-pointer disabled:opacity-50 min-h-[48px]"
                  >
                    <Stop size={18} weight="fill" aria-hidden="true" />
                    <span>{t('stopAndProcess')}</span>
                  </motion.button>
                </>
              )}
            </div>
          </div>
        </motion.section>

        {/* Right Side Action Cards */}
        <div className="xl:col-span-4 space-y-5">
          {/* Quick Multi-Speaker Demo Card */}
          <motion.div
            initial={{ opacity: 0, y: 16 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.45, delay: 0.1 }}
            className="rounded-3xl p-6 bg-gradient-to-br from-indigo-600/20 via-violet-600/15 to-cyan-500/15 border border-indigo-500/35 shadow-xl space-y-4"
          >
            <div className="w-11 h-11 rounded-2xl bg-indigo-500/25 text-indigo-300 flex items-center justify-center">
              <Sparkle size={22} weight="fill" aria-hidden="true" />
            </div>
            <div>
              <h3 className="text-base sm:text-lg font-bold text-[var(--text-primary)]">
                {t('demoTitle')}
              </h3>
              <p className="text-xs sm:text-sm text-[var(--text-secondary)] mt-1.5 leading-relaxed">
                {t('demoSubtitle')}
              </p>
            </div>
            <button
              type="button"
              disabled={isSubmitting || recorder.isRecording}
              onClick={() => void handleRunDemo()}
              className="w-full py-3 px-4 rounded-2xl bg-gradient-to-r from-indigo-500 to-cyan-500 hover:from-indigo-600 hover:to-cyan-600 text-white font-bold text-sm shadow-lg shadow-indigo-500/30 transition-all cursor-pointer disabled:opacity-50 min-h-[46px]"
            >
              {t('demoButton')}
            </button>
          </motion.div>

          {/* Upload Audio Dropzone */}
          <motion.div
            initial={{ opacity: 0, y: 16 }}
            animate={{ opacity: 1, y: 0 }}
            transition={{ duration: 0.45, delay: 0.16 }}
            onDragOver={(e) => {
              e.preventDefault();
              setIsDragging(true);
            }}
            onDragLeave={() => setIsDragging(false)}
            onDrop={handleDrop}
            className={`studio-card rounded-3xl p-6 border-2 border-dashed transition-all text-center space-y-3 ${
              isDragging
                ? 'border-cyan-400 bg-cyan-500/10 scale-[1.01]'
                : 'border-[var(--border-strong)]'
            }`}
          >
            <div className="w-12 h-12 rounded-2xl bg-[var(--bg-elevated)] text-[var(--accent-cyan)] flex items-center justify-center mx-auto">
              <UploadSimple size={24} aria-hidden="true" />
            </div>
            <div>
              <h3 className="text-sm sm:text-base font-bold text-[var(--text-primary)]">
                {t('uploadTitle')}
              </h3>
              <p className="text-xs text-[var(--text-muted)] mt-1.5 leading-relaxed">
                {t('uploadSubtitle')}
              </p>
              <div
                dir="ltr"
                className="mt-2 flex flex-wrap items-center justify-center gap-1.5 font-mono-tabular text-[10px] font-semibold text-[var(--text-secondary)]"
              >
                {['MP3', 'WAV', 'M4A', 'WebM', 'OGG', 'MP4'].map((fmt) => (
                  <span
                    key={fmt}
                    className="px-2 py-0.5 rounded-md bg-[var(--bg-elevated)] border border-[var(--border-subtle)]"
                  >
                    {fmt}
                  </span>
                ))}
              </div>
            </div>
            <input
              ref={fileInputRef}
              type="file"
              accept="audio/*,video/*"
              className="hidden"
              onChange={(e) => {
                const f = e.target.files?.[0];
                if (f) void handleUploadFile(f);
                e.target.value = '';
              }}
            />
            <button
              type="button"
              disabled={isSubmitting || recorder.isRecording}
              onClick={() => fileInputRef.current?.click()}
              className="w-full py-2.5 px-4 rounded-xl bg-[var(--bg-elevated)] hover:bg-[var(--bg-card-hover)] text-[var(--text-primary)] font-semibold text-sm border border-[var(--border-subtle)] transition-colors cursor-pointer disabled:opacity-50 min-h-[44px]"
            >
              {t('uploadAction')}
            </button>
          </motion.div>
        </div>
      </div>
    </div>
  );
}
