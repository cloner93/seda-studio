import type {
  AppSettings,
  BookmarkItem,
  HealthInfo,
  SessionCategory,
  SessionDetail,
  SessionSummary,
  Voiceprint,
  WhisperModelInfo,
} from '../types';

const API_BASE = '/api';

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(`${API_BASE}${path}`, init);
  if (!res.ok) {
    let detail = `HTTP ${res.status}`;
    try {
      const data = await res.json();
      detail = data.detail || detail;
    } catch {
      // ignore json parse failure
    }
    throw new Error(detail);
  }
  return res.json() as Promise<T>;
}

export const api = {
  health: () => request<HealthInfo>('/health'),

  listSessions: (q = '', category = 'all') => {
    const params = new URLSearchParams();
    if (q.trim()) params.set('q', q.trim());
    if (category && category !== 'all') params.set('category', category);
    const qs = params.toString();
    return request<SessionSummary[]>(`/sessions${qs ? `?${qs}` : ''}`);
  },

  getSession: (id: string) => request<SessionDetail>(`/sessions/${id}`),

  uploadSession: async (params: {
    file: Blob | File;
    filename: string;
    title: string;
    category: SessionCategory;
    language: string;
    numSpeakers?: number | null;
    bookmarks?: BookmarkItem[];
  }): Promise<SessionSummary> => {
    const fd = new FormData();
    fd.append('file', params.file, params.filename);
    fd.append('title', params.title);
    fd.append('category', params.category);
    fd.append('language', params.language);
    if (params.numSpeakers) {
      fd.append('num_speakers', String(params.numSpeakers));
    }
    if (params.bookmarks && params.bookmarks.length > 0) {
      fd.append('bookmarks_json', JSON.stringify(params.bookmarks));
    }
    return request<SessionSummary>('/sessions/upload', {
      method: 'POST',
      body: fd,
    });
  },

  createDemoSession: (title?: string, category: SessionCategory = 'meeting') =>
    request<SessionSummary>('/sessions/demo', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ title, category, language: 'en' }),
    }),

  updateSession: (id: string, body: { title?: string; category?: SessionCategory }) =>
    request<SessionDetail>(`/sessions/${id}`, {
      method: 'PATCH',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    }),

  deleteSession: (id: string) =>
    request<{ deleted: boolean; id: string }>(`/sessions/${id}`, {
      method: 'DELETE',
    }),

  rediarizeSession: (id: string, body: { num_speakers: number | null; sensitivity: number }) =>
    request<SessionDetail>(`/sessions/${id}/rediarize`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    }),

  updateSegment: (
    sessionId: string,
    segmentId: string,
    body: { text?: string; speaker_id?: string; is_bookmarked?: boolean; note?: string },
  ) =>
    request<SessionDetail>(`/sessions/${sessionId}/segments/${segmentId}`, {
      method: 'PATCH',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    }),

  updateSpeaker: (
    sessionId: string,
    speakerId: string,
    body: { display_name?: string; color?: string },
  ) =>
    request<SessionDetail>(`/sessions/${sessionId}/speakers/${speakerId}`, {
      method: 'PATCH',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    }),

  mergeSpeakers: (sessionId: string, sourceSpeakerId: string, targetSpeakerId: string) =>
    request<SessionDetail>(`/sessions/${sessionId}/speakers/merge`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        source_speaker_id: sourceSpeakerId,
        target_speaker_id: targetSpeakerId,
      }),
    }),

  enrollSpeakerFromSession: (
    sessionId: string,
    speakerId: string,
    body: { name: string; role: string; color?: string },
  ) =>
    request<Voiceprint>(`/sessions/${sessionId}/speakers/${speakerId}/enroll`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    }),

  exportSessionText: async (sessionId: string, format: 'md' | 'txt' | 'srt' | 'json'): Promise<string> => {
    const res = await fetch(`${API_BASE}/sessions/${sessionId}/export?format=${format}`);
    if (!res.ok) throw new Error(`Export failed (${res.status})`);
    return res.text();
  },

  listVoiceprints: () => request<Voiceprint[]>('/voiceprints'),

  enrollVoiceprintAudio: async (params: {
    file: Blob | File;
    filename: string;
    name: string;
    role: string;
    color?: string;
  }): Promise<Voiceprint> => {
    const fd = new FormData();
    fd.append('file', params.file, params.filename);
    fd.append('name', params.name);
    fd.append('role', params.role);
    if (params.color) fd.append('color', params.color);
    return request<Voiceprint>('/voiceprints/enroll-audio', {
      method: 'POST',
      body: fd,
    });
  },

  updateVoiceprint: (id: string, body: { name?: string; role?: string; color?: string }) =>
    request<Voiceprint>(`/voiceprints/${id}`, {
      method: 'PATCH',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    }),

  deleteVoiceprint: (id: string) =>
    request<{ deleted: boolean; id: string }>(`/voiceprints/${id}`, {
      method: 'DELETE',
    }),

  getSettings: () => request<AppSettings>('/settings'),

  updateSettings: (body: Partial<AppSettings> & { external_api_key?: string }) =>
    request<AppSettings>('/settings', {
      method: 'PATCH',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    }),

  listModels: () => request<WhisperModelInfo[]>('/models'),

  downloadModel: (modelId: string) =>
    request<{ model_id: string; status: string }>('/models/download', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ model_id: modelId }),
    }),
};

export function formatTime(seconds: number): string {
  const safe = Math.max(0, Math.floor(seconds || 0));
  const hrs = Math.floor(safe / 3600);
  const mins = Math.floor((safe % 3600) / 60);
  const secs = safe % 60;
  const pad = (n: number) => String(n).padStart(2, '0');
  if (hrs > 0) return `${pad(hrs)}:${pad(mins)}:${pad(secs)}`;
  return `${pad(mins)}:${pad(secs)}`;
}
