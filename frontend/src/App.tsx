import { useCallback, useEffect, useState } from 'react';
import { AnimatePresence, motion, MotionConfig } from 'framer-motion';
import { AppShell } from './components/AppShell';
import { LiveStudioView } from './components/LiveStudioView';
import { SessionDetailView } from './components/SessionDetailView';
import { SessionsLibraryView } from './components/SessionsLibraryView';
import { SettingsView } from './components/SettingsView';
import { ToastContainer, type ToastItem } from './components/ToastContainer';
import { VoiceprintsView } from './components/VoiceprintsView';
import { AppPreferencesProvider } from './i18n/I18nContext';
import { api } from './lib/api';
import type { NavTab } from './types';

function StudioApp() {
  const [activeTab, setActiveTab] = useState<NavTab>('studio');
  const [activeSessionId, setActiveSessionId] = useState<string | null>(null);
  const [engineOnline, setEngineOnline] = useState(false);
  const [toasts, setToasts] = useState<ToastItem[]>([]);

  const notify = useCallback((message: string, tone: 'success' | 'error' | 'info' = 'info') => {
    const id = `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
    setToasts((prev) => [...prev, { id, message, tone }]);
    window.setTimeout(() => {
      setToasts((prev) => prev.filter((item) => item.id !== id));
    }, 3600);
  }, []);

  const dismissToast = useCallback((id: string) => {
    setToasts((prev) => prev.filter((item) => item.id !== id));
  }, []);

  useEffect(() => {
    let mounted = true;
    const check = () => {
      api
        .health()
        .then(() => {
          if (mounted) setEngineOnline(true);
        })
        .catch(() => {
          if (mounted) setEngineOnline(false);
        });
    };
    check();
    const timer = window.setInterval(check, 15000);
    return () => {
      mounted = false;
      window.clearInterval(timer);
    };
  }, []);

  const handleSelectTab = (tab: NavTab) => {
    setActiveSessionId(null);
    setActiveTab(tab);
  };

  return (
    <AppShell activeTab={activeTab} onSelectTab={handleSelectTab} engineOnline={engineOnline}>
      <AnimatePresence mode="wait">
        {activeSessionId ? (
          <motion.div
            key={`detail-${activeSessionId}`}
            initial={{ opacity: 0, y: 10 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -8 }}
            transition={{ duration: 0.2 }}
          >
            <SessionDetailView
              sessionId={activeSessionId}
              onBack={() => {
                setActiveSessionId(null);
                setActiveTab('library');
              }}
              onNotify={notify}
            />
          </motion.div>
        ) : (
          <motion.div
            key={activeTab}
            initial={{ opacity: 0, y: 10 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -8 }}
            transition={{ duration: 0.2 }}
          >
            {activeTab === 'studio' && (
              <LiveStudioView
                onSessionStarted={(session) => {
                  setActiveSessionId(session.id);
                }}
                onNotify={notify}
              />
            )}
            {activeTab === 'library' && (
              <SessionsLibraryView
                onOpenSession={(id) => setActiveSessionId(id)}
                onNotify={notify}
              />
            )}
            {activeTab === 'voiceprints' && <VoiceprintsView onNotify={notify} />}
            {activeTab === 'settings' && <SettingsView onNotify={notify} />}
          </motion.div>
        )}
      </AnimatePresence>

      <ToastContainer toasts={toasts} onDismiss={dismissToast} />
    </AppShell>
  );
}

export default function App() {
  return (
    <MotionConfig reducedMotion="user">
      <AppPreferencesProvider>
        <StudioApp />
      </AppPreferencesProvider>
    </MotionConfig>
  );
}
