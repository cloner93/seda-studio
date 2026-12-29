export type SessionCategory = 'class' | 'meeting' | 'interview' | 'note';
export type SessionStatus = 'queued' | 'processing' | 'completed' | 'failed';
export type UILanguage = 'fa' | 'en';
export type AppTheme = 'dark' | 'light';
export type NavTab = 'studio' | 'library' | 'voiceprints' | 'settings';

export interface WordTimestamp {
  word: string;
  start: number;
  end: number;
  probability: number;
}

export interface Speaker {
  id: string;
  session_id: string;
  label: string;
  display_name: string;
  color: string;
  voiceprint_id: string | null;
  talk_time_sec: number;
  talk_ratio: number;
  word_count: number;
  wpm: number;
  segment_count: number;
}

export interface TranscriptSegment {
  id: string;
  session_id: string;
  speaker_id: string;
  speaker_name: string;
  speaker_color: string;
  start_sec: number;
  end_sec: number;
  text: string;
  confidence: number;
  is_bookmarked: boolean;
  note: string;
  words: WordTimestamp[];
}

export interface ActionOrQuestionItem {
  type: 'question' | 'action' | 'highlight';
  text: string;
  speaker_name: string;
  start_sec: number;
  segment_id?: string | null;
}

export interface SessionInsights {
  summary_bullets: string[];
  questions: ActionOrQuestionItem[];
  action_items: ActionOrQuestionItem[];
  keywords: string[];
  total_words: number;
  speaker_stats: Array<{
    id: string;
    display_name: string;
    color: string;
    talk_time_sec: number;
    talk_ratio: number;
    word_count: number;
    wpm: number;
    segment_count: number;
  }>;
  engine?: string;
  model_id?: string | null;
  timing_ms?: {
    audio_ms?: number;
    vad_diarization_ms?: number;
    asr_ms?: number;
    align_ms?: number;
    total_ms?: number;
  };
}

export interface BookmarkItem {
  time_sec: number;
  label: string;
}

export interface SessionSummary {
  id: string;
  title: string;
  category: SessionCategory;
  language: string;
  detected_language: string | null;
  status: SessionStatus;
  progress: number;
  status_message: string;
  duration_sec: number;
  speaker_count: number;
  speaker_colors: string[];
  segment_count: number;
  snippet: string;
  created_at: string;
  updated_at: string;
}

export interface SessionDetail {
  id: string;
  title: string;
  category: SessionCategory;
  language: string;
  detected_language: string | null;
  status: SessionStatus;
  progress: number;
  status_message: string;
  duration_sec: number;
  audio_url: string | null;
  waveform: number[];
  bookmarks: BookmarkItem[];
  speakers: Speaker[];
  segments: TranscriptSegment[];
  insights: SessionInsights;
  created_at: string;
  updated_at: string;
}

export interface Voiceprint {
  id: string;
  name: string;
  role: string;
  color: string;
  sample_count: number;
  created_at: string;
}

export interface AppSettings {
  ui_language: UILanguage;
  theme: AppTheme;
  whisper_model: string;
  default_language: string;
  diarization_sensitivity: number;
  max_speakers: number;
  transcription_provider: 'local' | 'openai_compatible';
  external_api_url: string;
  external_api_key_set: boolean;
  external_api_model: string;
}

export interface WhisperModelInfo {
  id: string;
  name: string;
  languages?: string[];
  size_mb: number;
  speed: string;
  accuracy: string;
  description_fa: string;
  description_en: string;
  cached: boolean;
  active: boolean;
  download_status: string;
}

export interface HealthInfo {
  status: string;
  app: string;
  engine?: string;
  rust_binary?: boolean;
  ffmpeg: boolean;
  active_model: string;
  active_model_cached: boolean;
  silero_vad_cached?: boolean;
  tinylid_cached?: boolean;
  provider: string;
}

export const SPEAKER_COLORS = [
  '#06B6D4',
  '#8B5CF6',
  '#F59E0B',
  '#10B981',
  '#F43F5E',
  '#3B82F6',
  '#F97316',
  '#14B8A6',
];
