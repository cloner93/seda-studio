import { useEffect, useMemo, useState } from 'react';
import { motion } from 'framer-motion';
import {
  ArrowLeft,
  ArrowRight,
  BookmarkSimple,
  Export,
  MagnifyingGlass,
  Sliders,
  UsersThree,
} from '@phosphor-icons/react';
import { useAppPreferences } from '../i18n/I18nContext';
import { useAudioPlayer } from '../hooks/useAudioPlayer';
import { api } from '../lib/api';
import type { SessionDetail } from '../types';
import { ExportModal } from './ExportModal';
import { InsightsPanel } from './InsightsPanel';
import { ProcessingStepper } from './ProcessingStepper';
import { SpeakerManagerModal } from './SpeakerManagerModal';
import { SpeakerWaveformPlayer } from './SpeakerWaveformPlayer';
import { TranscriptSegmentCard } from './TranscriptSegmentCard';

interface SessionDetailViewProps {
  sessionId: string;
  onBack: () => void;
  onNotify: (msg: string, tone?: 'success' | 'error' | 'info') => void;
}

export function SessionDetailView({ sessionId, onBack, onNotify }: SessionDetailViewProps) {
  const { t, dir } = useAppPreferences();
  const [session, setSession] = useState<SessionDetail | null>(null);
  const [loading, setLoading] = useState(true);
  const [speakerFilter, setSpeakerFilter] = useState<string>('all');
  const [bookmarkedOnly, setBookmarkedOnly] = useState(false);
  const [searchText, setSearchText] = useState('');
  const [mobilePane, setMobilePane] = useState<'transcript' | 'insights'>('transcript');
  const [showSpeakerModal, setShowSpeakerModal] = useState(false);
  const [showExportModal, setShowExportModal] = useState(false);
  const [showRediarize, setShowRediarize] = useState(false);
  const [reNumSpeakers, setReNumSpeakers] = useState('');
  const [reSensitivity, setReSensitivity] = useState(0.5);
  const [editingTitle, setEditingTitle] = useState(false);
  const [titleDraft, setTitleDraft] = useState('');

  const player = useAudioPlayer(session?.status === 'completed' ? session.audio_url : null);

  const loadSession = async () => {
    try {
      const data = await api.getSession(sessionId);
      setSession(data);
      setTitleDraft(data.title);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : 'Error', 'error');
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    setLoading(true);
    void loadSession();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [sessionId]);

  // Poll while queued or processing
  useEffect(() => {
    if (!session || (session.status !== 'queued' && session.status !== 'processing')) return;
    const id = window.setInterval(() => {
      void api.getSession(sessionId).then((next) => {
        setSession(next);
        setTitleDraft(next.title);
      });
    }, 900);
    return () => window.clearInterval(id);
  }, [session?.status, sessionId]);

  const filteredSegments = useMemo(() => {
    if (!session) return [];
    const q = searchText.trim().toLowerCase();
    return session.segments.filter((seg) => {
      if (speakerFilter !== 'all' && seg.speaker_id !== speakerFilter) return false;
      if (bookmarkedOnly && !seg.is_bookmarked) return false;
      if (q && !seg.text.toLowerCase().includes(q) && !seg.speaker_name.toLowerCase().includes(q)) {
        return false;
      }
      return true;
    });
  }, [session, speakerFilter, bookmarkedOnly, searchText]);

  const activeSegmentId = useMemo(() => {
    if (!session) return null;
    const found = session.segments.find(
      (s) => player.currentTime >= s.start_sec - 0.15 && player.currentTime <= s.end_sec + 0.15,
    );
    return found?.id || null;
  }, [session, player.currentTime]);

  if (loading) {
    return <div className="studio-card rounded-3xl h-96 animate-pulse" />;
  }

  if (!session) {
    return null;
  }

  if (session.status !== 'completed') {
    return (
      <div className="py-8">
        <ProcessingStepper
          title={session.title}
          progress={session.progress}
          status={session.status}
          statusMessage={session.status_message}
          onBack={onBack}
        />
      </div>
    );
  }

  const BackIcon = dir === 'rtl' ? ArrowRight : ArrowLeft;

  const handleSaveTitle = async () => {
    setEditingTitle(false);
    const cleaned = titleDraft.trim();
    if (!cleaned || cleaned === session.title) return;
    const next = await api.updateSession(session.id, { title: cleaned });
    setSession(next);
  };

  const handleRunRediarize = async () => {
    setShowRediarize(false);
    const next = await api.rediarizeSession(session.id, {
      num_speakers: reNumSpeakers ? Number(reNumSpeakers) : null,
      sensitivity: reSensitivity,
    });
    setSession(next);
  };

  return (
    <div className="space-y-5">
      {/* Top Action Bar */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-3 min-w-0 flex-1">
          <button
            type="button"
            onClick={onBack}
            className="flex items-center gap-1.5 px-3 py-2 rounded-xl bg-[var(--bg-elevated)] hover:bg-[var(--bg-card-hover)] text-sm font-semibold text-[var(--text-primary)] cursor-pointer shrink-0"
          >
            <BackIcon size={16} aria-hidden="true" />
            <span>{t('back')}</span>
          </button>

          {editingTitle ? (
            <input
              type="text"
              value={titleDraft}
              autoFocus
              onBlur={() => void handleSaveTitle()}
              onKeyDown={(e) => {
                if (e.key === 'Enter') void handleSaveTitle();
              }}
              onChange={(e) => setTitleDraft(e.target.value)}
              className="flex-1 min-w-[180px] px-3 py-1.5 rounded-xl bg-[var(--bg-elevated)] border border-indigo-500 text-lg font-extrabold text-[var(--text-primary)] outline-none"
            />
          ) : (
            <button
              type="button"
              onClick={() => setEditingTitle(true)}
              className="text-start truncate cursor-pointer group"
              title={t('editTitle')}
            >
              <h2 className="text-lg sm:text-2xl font-extrabold text-[var(--text-primary)] group-hover:text-indigo-400 transition-colors truncate">
                {session.title}
              </h2>
            </button>
          )}
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => setShowSpeakerModal(true)}
            className="flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-[var(--bg-elevated)] hover:bg-[var(--bg-card-hover)] text-xs sm:text-sm font-semibold text-[var(--text-primary)] cursor-pointer"
          >
            <UsersThree size={16} aria-hidden="true" />
            <span>{t('manageSpeakers')}</span>
          </button>

          <button
            type="button"
            onClick={() => setShowRediarize((v) => !v)}
            className="flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-[var(--bg-elevated)] hover:bg-[var(--bg-card-hover)] text-xs sm:text-sm font-semibold text-[var(--text-primary)] cursor-pointer"
          >
            <Sliders size={16} aria-hidden="true" />
            <span>{t('rediarize')}</span>
          </button>

          <button
            type="button"
            onClick={() => setShowExportModal(true)}
            className="flex items-center gap-1.5 px-4 py-2 rounded-xl bg-gradient-to-r from-indigo-500 to-cyan-500 text-white text-xs sm:text-sm font-bold shadow-lg cursor-pointer"
          >
            <Export size={16} aria-hidden="true" />
            <span>{t('exportBtn')}</span>
          </button>
        </div>
      </div>

      {/* Re-diarize Drawer */}
      {showRediarize && (
        <motion.div
          initial={{ opacity: 0, y: -8 }}
          animate={{ opacity: 1, y: 0 }}
          className="studio-card rounded-2xl p-4 sm:p-5 border border-indigo-500/35 flex flex-col md:flex-row md:items-end justify-between gap-4"
        >
          <div className="space-y-1 max-w-md">
            <h3 className="text-sm font-bold text-[var(--text-primary)]">{t('rediarizeTitle')}</h3>
            <p className="text-xs text-[var(--text-muted)]">{t('rediarizeDesc')}</p>
          </div>
          <div className="flex flex-wrap items-end gap-3">
            <label className="text-xs space-y-1">
              <span className="text-[var(--text-secondary)] block">{t('speakersCountLabel')}</span>
              <select
                value={reNumSpeakers}
                onChange={(e) => setReNumSpeakers(e.target.value)}
                className="px-3 py-2 rounded-xl bg-[var(--bg-elevated)] text-xs text-[var(--text-primary)] border border-[var(--border-subtle)]"
              >
                <option value="">{t('speakersAuto')}</option>
                {[1, 2, 3, 4, 5, 6, 8].map((n) => (
                  <option key={n} value={String(n)}>{n}</option>
                ))}
              </select>
            </label>
            <label className="text-xs space-y-1 w-44">
              <span className="text-[var(--text-secondary)] block">
                {t('sensitivityLabel')}: {Math.round(reSensitivity * 100)}%
              </span>
              <input
                type="range"
                min={0.1}
                max={0.9}
                step={0.05}
                value={reSensitivity}
                onChange={(e) => setReSensitivity(Number(e.target.value))}
                className="w-full accent-indigo-500"
              />
            </label>
            <button
              type="button"
              onClick={() => void handleRunRediarize()}
              className="px-4 py-2 rounded-xl bg-indigo-500 text-white text-xs font-bold cursor-pointer"
            >
              {t('runRediarize')}
            </button>
          </div>
        </motion.div>
      )}

      {/* Interactive Speaker-Colored Waveform Player */}
      <SpeakerWaveformPlayer
        waveform={session.waveform}
        segments={session.segments}
        currentTime={player.currentTime}
        duration={player.duration || session.duration_sec}
        isPlaying={player.isPlaying}
        playbackRate={player.playbackRate}
        onTogglePlay={player.togglePlay}
        onSeek={(sec) => player.seek(sec)}
        onSkip={player.skip}
        onRateChange={player.setPlaybackRate}
      />

      {/* Speaker Filter Roster */}
      <div className="flex flex-wrap items-center gap-2">
        <button
          type="button"
          aria-pressed={speakerFilter === 'all' && !bookmarkedOnly}
          onClick={() => {
            setSpeakerFilter('all');
            setBookmarkedOnly(false);
          }}
          className={`px-3.5 py-2 rounded-xl text-xs font-bold cursor-pointer transition-colors ${
            speakerFilter === 'all' && !bookmarkedOnly
              ? 'bg-indigo-500 text-white'
              : 'bg-[var(--bg-elevated)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
          }`}
        >
          {t('allSpeakers')} ({session.speakers.length})
        </button>

        {session.speakers.map((spk) => {
          const active = speakerFilter === spk.id;
          return (
            <button
              key={spk.id}
              type="button"
              aria-pressed={active}
              onClick={() => setSpeakerFilter(active ? 'all' : spk.id)}
              className={`flex items-center gap-2 px-3.5 py-2 rounded-xl text-xs font-semibold cursor-pointer border transition-all ${
                active
                  ? 'border-white/40 text-[var(--text-primary)] bg-[var(--bg-card-hover)]'
                  : 'border-transparent bg-[var(--bg-elevated)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
              }`}
            >
              <span
                className="w-2.5 h-2.5 rounded-full shrink-0"
                style={{ backgroundColor: spk.color }}
                aria-hidden="true"
              />
              <span>{spk.display_name}</span>
              <span className="font-mono-tabular text-[11px] opacity-75">
                {Math.round(spk.talk_ratio * 100)}%
              </span>
            </button>
          );
        })}

        <button
          type="button"
          aria-pressed={bookmarkedOnly}
          onClick={() => setBookmarkedOnly((v) => !v)}
          className={`flex items-center gap-1.5 px-3 py-2 rounded-xl text-xs font-semibold cursor-pointer ms-auto ${
            bookmarkedOnly
              ? 'bg-amber-500/20 text-amber-400 border border-amber-500/40'
              : 'bg-[var(--bg-elevated)] text-[var(--text-secondary)]'
          }`}
        >
          <BookmarkSimple size={14} weight={bookmarkedOnly ? 'fill' : 'regular'} aria-hidden="true" />
          <span>{t('bookmarkedOnly')}</span>
        </button>
      </div>

      {/* Mobile Transcript / Insights Switch */}
      <div className="lg:hidden flex gap-2">
        <button
          type="button"
          onClick={() => setMobilePane('transcript')}
          className={`flex-1 py-2.5 rounded-xl text-xs font-bold cursor-pointer ${
            mobilePane === 'transcript'
              ? 'bg-indigo-500 text-white'
              : 'bg-[var(--bg-elevated)] text-[var(--text-secondary)]'
          }`}
        >
          {t('tabTranscript')}
        </button>
        <button
          type="button"
          onClick={() => setMobilePane('insights')}
          className={`flex-1 py-2.5 rounded-xl text-xs font-bold cursor-pointer ${
            mobilePane === 'insights'
              ? 'bg-indigo-500 text-white'
              : 'bg-[var(--bg-elevated)] text-[var(--text-secondary)]'
          }`}
        >
          {t('tabInsights')}
        </button>
      </div>

      {/* Main Split Workspace */}
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-5 items-start">
        <div
          className={`lg:col-span-8 space-y-3 ${
            mobilePane === 'insights' ? 'hidden lg:block' : 'block'
          }`}
        >
          <div className="relative">
            <MagnifyingGlass
              size={17}
              className="absolute top-1/2 -translate-y-1/2 start-3.5 text-[var(--text-muted)]"
              aria-hidden="true"
            />
            <input
              type="search"
              value={searchText}
              onChange={(e) => setSearchText(e.target.value)}
              placeholder={t('searchInTranscript')}
              className="w-full ps-10 pe-4 py-2.5 rounded-2xl bg-[var(--bg-card)] border border-[var(--border-subtle)] text-sm text-[var(--text-primary)] placeholder:text-[var(--text-muted)] outline-none focus:border-indigo-500"
            />
          </div>

          {filteredSegments.length === 0 ? (
            <div className="studio-card rounded-2xl p-8 text-center text-sm text-[var(--text-muted)]">
              {t('noSegmentsMatch')}
            </div>
          ) : (
            <div className="space-y-3">
              {filteredSegments.map((seg) => (
                <TranscriptSegmentCard
                  key={seg.id}
                  segment={seg}
                  speakers={session.speakers}
                  isActive={activeSegmentId === seg.id}
                  onSeek={(sec) => player.seek(sec, true)}
                  onUpdate={async (patch) => {
                    const updated = await api.updateSegment(session.id, seg.id, patch);
                    setSession(updated);
                  }}
                />
              ))}
            </div>
          )}
        </div>

        <div
          className={`lg:col-span-4 ${
            mobilePane === 'transcript' ? 'hidden lg:block' : 'block'
          }`}
        >
          <InsightsPanel
            speakers={session.speakers}
            insights={session.insights}
            onSeek={(sec) => player.seek(sec, true)}
          />
        </div>
      </div>

      {/* Modals */}
      {showSpeakerModal && (
        <SpeakerManagerModal
          speakers={session.speakers}
          onClose={() => setShowSpeakerModal(false)}
          onUpdateSpeaker={async (spkId, body) => {
            const next = await api.updateSpeaker(session.id, spkId, body);
            setSession(next);
          }}
          onMergeSpeakers={async (srcId, tgtId) => {
            const next = await api.mergeSpeakers(session.id, srcId, tgtId);
            setSession(next);
            setSpeakerFilter('all');
          }}
          onEnrollSpeaker={async (spkId, name, role, color) => {
            await api.enrollSpeakerFromSession(session.id, spkId, { name, role, color });
            onNotify(t('enrollSuccess'), 'success');
            await loadSession();
          }}
        />
      )}

      {showExportModal && (
        <ExportModal
          sessionId={session.id}
          sessionTitle={session.title}
          onClose={() => setShowExportModal(false)}
        />
      )}
    </div>
  );
}
