import { createContext, useContext, useEffect, useState, type ReactNode } from 'react';
import type { AppTheme, UILanguage } from '../types';
import { getTranslation, type TranslationKey } from './translations';

interface AppPreferencesContextValue {
  lang: UILanguage;
  dir: 'rtl' | 'ltr';
  theme: AppTheme;
  setLang: (lang: UILanguage) => void;
  setTheme: (theme: AppTheme) => void;
  toggleLang: () => void;
  toggleTheme: () => void;
  t: (key: TranslationKey) => string;
}

const AppPreferencesContext = createContext<AppPreferencesContextValue | null>(null);

export function AppPreferencesProvider({ children }: { children: ReactNode }) {
  const [lang, setLangState] = useState<UILanguage>(() => {
    const saved = localStorage.getItem('seda_lang');
    return saved === 'en' ? 'en' : 'fa';
  });

  const [theme, setThemeState] = useState<AppTheme>(() => {
    const saved = localStorage.getItem('seda_theme');
    return saved === 'light' ? 'light' : 'dark';
  });

  const dir = lang === 'fa' ? 'rtl' : 'ltr';

  useEffect(() => {
    document.documentElement.lang = lang;
    document.documentElement.dir = dir;
    localStorage.setItem('seda_lang', lang);
  }, [lang, dir]);

  useEffect(() => {
    document.documentElement.setAttribute('data-theme', theme);
    localStorage.setItem('seda_theme', theme);
    const metaTheme = document.querySelector('meta[name="theme-color"]');
    if (metaTheme) {
      metaTheme.setAttribute('content', theme === 'dark' ? '#090B11' : '#F3F6FB');
    }
  }, [theme]);

  const setLang = (next: UILanguage) => setLangState(next);
  const setTheme = (next: AppTheme) => setThemeState(next);
  const toggleLang = () => setLangState((prev) => (prev === 'fa' ? 'en' : 'fa'));
  const toggleTheme = () => setThemeState((prev) => (prev === 'dark' ? 'light' : 'dark'));
  const t = (key: TranslationKey) => getTranslation(lang, key);

  return (
    <AppPreferencesContext.Provider
      value={{ lang, dir, theme, setLang, setTheme, toggleLang, toggleTheme, t }}
    >
      {children}
    </AppPreferencesContext.Provider>
  );
}

export function useAppPreferences() {
  const ctx = useContext(AppPreferencesContext);
  if (!ctx) throw new Error('useAppPreferences must be used within AppPreferencesProvider');
  return ctx;
}
