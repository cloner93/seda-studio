import { useEffect, useState } from 'react';
import {
  CheckCircle,
  Cloud,
  Cpu,
  DownloadSimple,
  Palette,
  Sliders,
} from '@phosphor-icons/react';
import { useAppPreferences } from '../i18n/I18nContext';
import { api } from '../lib/api';
import type { AppSettings, WhisperModelInfo } from '../types';

export function SettingsView({
  onNotify,
}: {
  onNotify: (msg: string, tone?: 'success' | 'error' | 'info') => void;
}) {
  const { t, lang, setLang, theme, setTheme } = useAppPreferences();
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [models, setModels] = useState<WhisperModelInfo[]>([]);
  const [apiKeyDraft, setApiKeyDraft] = useState('');

  const load = async () => {
    try {
      const [s, m] = await Promise.all([api.getSettings(), api.listModels()]);
      setSettings(s);
      setModels(m);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : 'Error', 'error');
    }
  };

  useEffect(() => {
    void load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Poll model download status while any model is downloading
  useEffect(() => {
    const downloading = models.some((m) => m.download_status === 'downloading');
    if (!downloading) return;
    const timer = window.setInterval(() => {
      void api.listModels().then(setModels);
    }, 2000);
    return () => window.clearInterval(timer);
  }, [models]);

  const savePatch = async (patch: Partial<AppSettings> & { external_api_key?: string }) => {
    const next = await api.updateSettings(patch);
    setSettings(next);
    if (patch.whisper_model) {
      const m = await api.listModels();
      setModels(m);
    }
    onNotify(t('settingsSaved'), 'success');
  };

  const handleDownloadModel = async (modelId: string) => {
    await api.downloadModel(modelId);
    const m = await api.listModels();
    setModels(m);
  };

  return (
    <div className="space-y-6 max-w-4xl">
      <h2 className="text-2xl sm:text-3xl font-extrabold text-[var(--text-primary)]">
        {t('settingsTitle')}
      </h2>

      {/* Appearance & Language */}
      <section className="studio-card rounded-3xl p-6 space-y-4">
        <div className="flex items-center gap-2 text-[var(--text-primary)]">
          <Palette size={20} weight="fill" className="text-indigo-400" aria-hidden="true" />
          <h3 className="text-base font-bold">{t('settingsAppearance')}</h3>
        </div>
        <div className="flex flex-wrap gap-3">
          <div className="flex rounded-xl bg-[var(--bg-elevated)] p-1">
            <button
              type="button"
              onClick={() => setTheme('dark')}
              className={`px-4 py-2 rounded-lg text-xs font-bold cursor-pointer ${
                theme === 'dark' ? 'bg-indigo-500 text-white' : 'text-[var(--text-secondary)]'
              }`}
            >
              {t('darkMode')}
            </button>
            <button
              type="button"
              onClick={() => setTheme('light')}
              className={`px-4 py-2 rounded-lg text-xs font-bold cursor-pointer ${
                theme === 'light' ? 'bg-indigo-500 text-white' : 'text-[var(--text-secondary)]'
              }`}
            >
              {t('lightMode')}
            </button>
          </div>

          <div className="flex rounded-xl bg-[var(--bg-elevated)] p-1">
            <button
              type="button"
              onClick={() => setLang('fa')}
              className={`px-4 py-2 rounded-lg text-xs font-bold cursor-pointer ${
                lang === 'fa' ? 'bg-indigo-500 text-white' : 'text-[var(--text-secondary)]'
              }`}
            >
              فارسی (RTL)
            </button>
            <button
              type="button"
              onClick={() => setLang('en')}
              className={`px-4 py-2 rounded-lg text-xs font-bold cursor-pointer ${
                lang === 'en' ? 'bg-indigo-500 text-white' : 'text-[var(--text-secondary)]'
              }`}
            >
              English (LTR)
            </button>
          </div>
        </div>
      </section>

      {/* Whisper Models */}
      <section className="studio-card rounded-3xl p-6 space-y-4">
        <div className="flex items-center gap-2 text-[var(--text-primary)]">
          <Cpu size={20} weight="fill" className="text-cyan-400" aria-hidden="true" />
          <h3 className="text-base font-bold">{t('settingsAiModels')}</h3>
        </div>
        <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
          {models.map((m) => (
            <div
              key={m.id}
              className={`p-4 rounded-2xl border transition-all flex flex-col justify-between gap-3 ${
                m.active
                  ? 'bg-indigo-500/10 border-indigo-500/50'
                  : 'bg-[var(--bg-elevated)]/60 border-[var(--border-subtle)]'
              }`}
            >
              <div className="flex items-start justify-between gap-2">
                <div>
                  <div className="flex flex-wrap items-center gap-1.5">
                    <h4 className="text-sm font-bold text-[var(--text-primary)]">{m.name}</h4>
                    {m.languages && m.languages.length > 0 && (
                      <div dir="ltr" className="flex items-center gap-1">
                        {m.languages.map((lc) => (
                          <span
                            key={`${m.id}-${lc}`}
                            className="px-1.5 py-0.5 rounded bg-indigo-500/15 text-indigo-400 font-mono-tabular text-[10px] font-bold uppercase"
                          >
                            {lc}
                          </span>
                        ))}
                      </div>
                    )}
                  </div>
                  <p className="text-xs text-[var(--text-muted)] mt-1">
                    {lang === 'fa' ? m.description_fa : m.description_en}
                  </p>
                </div>
                <span className="font-mono-tabular text-[11px] px-2 py-0.5 rounded-lg bg-[var(--bg-card)] text-[var(--text-secondary)] shrink-0">
                  {m.size_mb} MB
                </span>
              </div>

              <div className="flex items-center justify-between gap-2">
                <span
                  className={`text-[11px] font-semibold flex items-center gap-1 ${
                    m.cached ? 'text-emerald-400' : 'text-[var(--text-muted)]'
                  }`}
                >
                  {m.cached && <CheckCircle size={14} weight="fill" aria-hidden="true" />}
                  {m.cached ? t('modelCached') : t('modelNotCached')}
                </span>

                <div className="flex items-center gap-1.5">
                  {!m.cached && (
                    <button
                      type="button"
                      disabled={m.download_status === 'downloading'}
                      onClick={() => void handleDownloadModel(m.id)}
                      className="flex items-center gap-1 px-3 py-1.5 rounded-lg bg-cyan-500/15 text-cyan-400 text-xs font-bold cursor-pointer disabled:opacity-50"
                    >
                      <DownloadSimple size={14} aria-hidden="true" />
                      {m.download_status === 'downloading' ? t('modelDownloading') : t('modelDownload')}
                    </button>
                  )}
                  <button
                    type="button"
                    disabled={m.active}
                    onClick={() => void savePatch({ whisper_model: m.id })}
                    className={`px-3 py-1.5 rounded-lg text-xs font-bold cursor-pointer ${
                      m.active
                        ? 'bg-indigo-500 text-white opacity-90 cursor-default'
                        : 'bg-[var(--bg-card)] text-[var(--text-primary)] hover:bg-indigo-500 hover:text-white'
                    }`}
                  >
                    {m.active ? t('modelActive') : t('modelUse')}
                  </button>
                </div>
              </div>
            </div>
          ))}
        </div>
      </section>

      {/* Diarization Settings */}
      {settings && (
        <section className="studio-card rounded-3xl p-6 space-y-4">
          <div className="flex items-center gap-2 text-[var(--text-primary)]">
            <Sliders size={20} weight="fill" className="text-violet-400" aria-hidden="true" />
            <h3 className="text-base font-bold">{t('settingsDiarization')}</h3>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
            <label className="space-y-2 text-xs">
              <div className="flex justify-between font-semibold text-[var(--text-secondary)]">
                <span>{t('sensitivityLabel')}</span>
                <span className="font-mono-tabular">{Math.round(settings.diarization_sensitivity * 100)}%</span>
              </div>
              <input
                type="range"
                min={0.1}
                max={0.9}
                step={0.05}
                value={settings.diarization_sensitivity}
                onChange={(e) =>
                  setSettings({ ...settings, diarization_sensitivity: Number(e.target.value) })
                }
                className="w-full accent-indigo-500"
              />
              <div className="flex justify-between text-[11px] text-[var(--text-muted)]">
                <span>{t('sensitivityLow')}</span>
                <span>{t('sensitivityHigh')}</span>
              </div>
            </label>

            <label className="space-y-2 text-xs">
              <span className="block font-semibold text-[var(--text-secondary)]">
                {t('speakersCountLabel')} (Max)
              </span>
              <select
                value={settings.max_speakers}
                onChange={(e) =>
                  setSettings({ ...settings, max_speakers: Number(e.target.value) })
                }
                className="w-full px-3 py-2.5 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-sm text-[var(--text-primary)]"
              >
                {[2, 4, 6, 8, 10, 12].map((n) => (
                  <option key={n} value={n}>{n}</option>
                ))}
              </select>
            </label>
          </div>

          <button
            type="button"
            onClick={() =>
              void savePatch({
                diarization_sensitivity: settings.diarization_sensitivity,
                max_speakers: settings.max_speakers,
              })
            }
            className="px-5 py-2.5 rounded-xl bg-indigo-500 hover:bg-indigo-600 text-white text-sm font-bold cursor-pointer"
          >
            {t('save')}
          </button>
        </section>
      )}

      {/* Optional External API */}
      {settings && (
        <section className="studio-card rounded-3xl p-6 space-y-4">
          <div className="flex items-center gap-2 text-[var(--text-primary)]">
            <Cloud size={20} weight="fill" className="text-emerald-400" aria-hidden="true" />
            <h3 className="text-base font-bold">{t('settingsExternalApi')}</h3>
          </div>
          <p className="text-xs text-[var(--text-muted)]">{t('externalApiDesc')}</p>

          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              onClick={() => setSettings({ ...settings, transcription_provider: 'local' })}
              className={`px-4 py-2 rounded-xl text-xs font-bold cursor-pointer ${
                settings.transcription_provider === 'local'
                  ? 'bg-emerald-500/20 text-emerald-400 border border-emerald-500/40'
                  : 'bg-[var(--bg-elevated)] text-[var(--text-secondary)]'
              }`}
            >
              {t('providerLocal')}
            </button>
            <button
              type="button"
              onClick={() => setSettings({ ...settings, transcription_provider: 'openai_compatible' })}
              className={`px-4 py-2 rounded-xl text-xs font-bold cursor-pointer ${
                settings.transcription_provider === 'openai_compatible'
                  ? 'bg-indigo-500/20 text-indigo-400 border border-indigo-500/40'
                  : 'bg-[var(--bg-elevated)] text-[var(--text-secondary)]'
              }`}
            >
              {t('providerExternal')}
            </button>
          </div>

          {settings.transcription_provider === 'openai_compatible' && (
            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
              <input
                type="url"
                value={settings.external_api_url}
                onChange={(e) => setSettings({ ...settings, external_api_url: e.target.value })}
                placeholder="https://api.openai.com/v1"
                dir="ltr"
                className="px-3.5 py-2.5 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-sm text-[var(--text-primary)]"
              />
              <input
                type="password"
                value={apiKeyDraft}
                onChange={(e) => setApiKeyDraft(e.target.value)}
                placeholder={settings.external_api_key_set ? '•••••••• (saved)' : t('apiKeyLabel')}
                dir="ltr"
                className="px-3.5 py-2.5 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-sm text-[var(--text-primary)]"
              />
              <input
                type="text"
                value={settings.external_api_model}
                onChange={(e) => setSettings({ ...settings, external_api_model: e.target.value })}
                placeholder="whisper-1"
                dir="ltr"
                className="px-3.5 py-2.5 rounded-xl bg-[var(--bg-elevated)] border border-[var(--border-subtle)] text-sm text-[var(--text-primary)]"
              />
            </div>
          )}

          <button
            type="button"
            onClick={() =>
              void savePatch({
                transcription_provider: settings.transcription_provider,
                external_api_url: settings.external_api_url,
                external_api_model: settings.external_api_model,
                ...(apiKeyDraft.trim() ? { external_api_key: apiKeyDraft.trim() } : {}),
              })
            }
            className="px-5 py-2.5 rounded-xl bg-indigo-500 hover:bg-indigo-600 text-white text-sm font-bold cursor-pointer"
          >
            {t('save')}
          </button>
        </section>
      )}
    </div>
  );
}
