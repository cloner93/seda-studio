import { motion } from 'framer-motion';
import {
  Books,
  Fingerprint,
  GearSix,
  Microphone,
  Moon,
  Sun,
  Translate,
  Waveform,
} from '@phosphor-icons/react';
import { useAppPreferences } from '../i18n/I18nContext';
import type { NavTab } from '../types';
import type { ReactNode } from 'react';

interface AppShellProps {
  activeTab: NavTab;
  onSelectTab: (tab: NavTab) => void;
  engineOnline: boolean;
  children: ReactNode;
}

export function AppShell({ activeTab, onSelectTab, engineOnline, children }: AppShellProps) {
  const { t, theme, toggleTheme, toggleLang } = useAppPreferences();

  const navItems: Array<{ id: NavTab; label: string; icon: typeof Microphone }> = [
    { id: 'studio', label: t('navStudio'), icon: Microphone },
    { id: 'library', label: t('navLibrary'), icon: Books },
    { id: 'voiceprints', label: t('navVoiceprints'), icon: Fingerprint },
    { id: 'settings', label: t('navSettings'), icon: GearSix },
  ];

  return (
    <div className="min-h-screen studio-backdrop flex flex-col lg:flex-row">
      {/* Desktop Sidebar */}
      <aside className="hidden lg:flex flex-col w-68 shrink-0 glass-panel border-y-0 border-s-0 sticky top-0 h-screen p-5 justify-between z-20">
        <div>
          {/* Brand */}
          <div className="flex items-center gap-3 px-2 mb-8">
            <div className="w-11 h-11 rounded-2xl bg-gradient-to-br from-indigo-500 via-violet-500 to-cyan-400 flex items-center justify-center shadow-lg">
              <Waveform size={24} weight="bold" className="text-white" aria-hidden="true" />
            </div>
            <div>
              <h1 className="text-base font-extrabold text-[var(--text-primary)] leading-tight">
                {t('appName')}
              </h1>
              <p className="text-[11px] text-[var(--text-muted)] mt-0.5">{t('appTagline')}</p>
            </div>
          </div>

          {/* Nav items */}
          <nav className="space-y-1.5" aria-label="Main navigation">
            {navItems.map((item) => {
              const Icon = item.icon;
              const active = activeTab === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => onSelectTab(item.id)}
                  aria-current={active ? 'page' : undefined}
                  className={`relative w-full flex items-center gap-3 px-3.5 py-3 rounded-2xl text-sm font-semibold transition-colors cursor-pointer ${
                    active
                      ? 'text-white'
                      : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[var(--bg-elevated)]/60'
                  }`}
                >
                  {active && (
                    <motion.div
                      layoutId="sidebarActivePill"
                      transition={{ type: 'spring', stiffness: 420, damping: 32 }}
                      className="absolute inset-0 rounded-2xl bg-gradient-to-r from-indigo-600 to-indigo-500 shadow-lg shadow-indigo-500/25"
                    />
                  )}
                  <Icon
                    size={20}
                    weight={active ? 'fill' : 'regular'}
                    className="relative z-10 shrink-0"
                    aria-hidden="true"
                  />
                  <span className="relative z-10">{item.label}</span>
                </button>
              );
            })}
          </nav>
        </div>

        {/* Bottom Controls */}
        <div className="space-y-3">
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={toggleTheme}
              className="flex-1 flex items-center justify-center gap-2 py-2.5 px-3 rounded-xl bg-[var(--bg-elevated)] hover:bg-[var(--bg-card-hover)] text-xs font-semibold text-[var(--text-primary)] transition-colors cursor-pointer"
              aria-label={theme === 'dark' ? t('lightMode') : t('darkMode')}
            >
              {theme === 'dark' ? (
                <Sun size={16} aria-hidden="true" />
              ) : (
                <Moon size={16} aria-hidden="true" />
              )}
              <span>{theme === 'dark' ? t('lightMode') : t('darkMode')}</span>
            </button>
            <button
              type="button"
              onClick={toggleLang}
              className="flex items-center justify-center gap-1.5 py-2.5 px-3 rounded-xl bg-[var(--bg-elevated)] hover:bg-[var(--bg-card-hover)] text-xs font-semibold text-[var(--text-primary)] transition-colors cursor-pointer"
              aria-label="Toggle language"
            >
              <Translate size={16} aria-hidden="true" />
              <span>{t('switchLanguage')}</span>
            </button>
          </div>

          <div
            className="flex items-center gap-2.5 px-3.5 py-2.5 rounded-2xl bg-[var(--bg-elevated)]/70 border border-[var(--border-subtle)]"
            role="status"
          >
            <span
              className={`w-2.5 h-2.5 rounded-full shrink-0 ${
                engineOnline ? 'bg-emerald-400 shadow-[0_0_8px_rgba(52,211,153,0.7)]' : 'bg-amber-400 animate-pulse'
              }`}
              aria-hidden="true"
            />
            <span className="text-xs font-medium text-[var(--text-secondary)] truncate">
              {engineOnline ? t('engineReady') : t('engineOffline')}
            </span>
          </div>
        </div>
      </aside>

      {/* Mobile Header */}
      <header className="lg:hidden sticky top-0 z-20 glass-panel border-x-0 border-t-0 px-4 py-3 flex items-center justify-between">
        <div className="flex items-center gap-2.5">
          <div className="w-9 h-9 rounded-xl bg-gradient-to-br from-indigo-500 to-cyan-400 flex items-center justify-center">
            <Waveform size={18} weight="bold" className="text-white" aria-hidden="true" />
          </div>
          <span className="text-sm font-extrabold text-[var(--text-primary)]">{t('appName')}</span>
        </div>
        <div className="flex items-center gap-1.5">
          <button
            type="button"
            onClick={toggleTheme}
            aria-label={theme === 'dark' ? t('lightMode') : t('darkMode')}
            className="w-10 h-10 rounded-xl bg-[var(--bg-elevated)] flex items-center justify-center text-[var(--text-primary)] cursor-pointer"
          >
            {theme === 'dark' ? <Sun size={18} aria-hidden="true" /> : <Moon size={18} aria-hidden="true" />}
          </button>
          <button
            type="button"
            onClick={toggleLang}
            aria-label="Toggle language"
            className="h-10 px-3 rounded-xl bg-[var(--bg-elevated)] flex items-center gap-1 text-xs font-bold text-[var(--text-primary)] cursor-pointer"
          >
            <Translate size={16} aria-hidden="true" />
            <span>{t('switchLanguage')}</span>
          </button>
        </div>
      </header>

      {/* Main Content */}
      <main className="flex-1 min-w-0 px-4 sm:px-6 lg:px-10 py-6 pb-28 lg:pb-10 max-w-[1440px] w-full mx-auto">
        {children}
      </main>

      {/* Mobile Bottom Navigation */}
      <nav
        className="lg:hidden fixed bottom-0 inset-x-0 z-30 bg-[var(--bg-surface)]/95 backdrop-blur-xl border-t border-[var(--border-subtle)] px-2 pt-2 safe-bottom flex items-center justify-around shadow-[0_-8px_24px_-12px_rgba(2,6,23,0.45)]"
        aria-label="Mobile navigation"
      >
        {navItems.map((item) => {
          const Icon = item.icon;
          const active = activeTab === item.id;
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => onSelectTab(item.id)}
              aria-current={active ? 'page' : undefined}
              className={`relative flex flex-col items-center justify-center gap-1 min-w-[68px] min-h-[48px] px-2 py-1.5 rounded-2xl transition-colors cursor-pointer ${
                active ? 'text-[var(--accent-primary)]' : 'text-[var(--text-muted)]'
              }`}
            >
              {active && (
                <motion.div
                  layoutId="mobileNavIndicator"
                  transition={{ type: 'spring', stiffness: 450, damping: 32 }}
                  className="absolute inset-0 bg-indigo-500/12 rounded-2xl"
                />
              )}
              <Icon
                size={21}
                weight={active ? 'fill' : 'regular'}
                className="relative z-10"
                aria-hidden="true"
              />
              <span className="relative z-10 text-[11px] font-semibold leading-none truncate">
                {item.label}
              </span>
            </button>
          );
        })}
      </nav>
    </div>
  );
}
