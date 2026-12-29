from __future__ import annotations

from typing import Any, Literal

from pydantic import BaseModel, Field

SessionCategory = Literal["class", "meeting", "interview", "note"]
SessionStatus = Literal["queued", "processing", "completed", "failed"]


class WordTimestamp(BaseModel):
    word: str
    start: float
    end: float
    probability: float = 1.0


class SpeakerOut(BaseModel):
    id: str
    session_id: str
    label: str
    display_name: str
    color: str
    voiceprint_id: str | None = None
    talk_time_sec: float = 0.0
    talk_ratio: float = 0.0
    word_count: int = 0
    wpm: float = 0.0
    segment_count: int = 0


class SegmentOut(BaseModel):
    id: str
    session_id: str
    speaker_id: str
    speaker_name: str = ""
    speaker_color: str = "#06B6D4"
    start_sec: float
    end_sec: float
    text: str
    confidence: float = 1.0
    is_bookmarked: bool = False
    note: str = ""
    words: list[WordTimestamp] = Field(default_factory=list)


class ActionOrQuestionItem(BaseModel):
    type: Literal["question", "action", "highlight"]
    text: str
    speaker_name: str
    start_sec: float
    segment_id: str | None = None


class SessionInsights(BaseModel):
    summary_bullets: list[str] = Field(default_factory=list)
    questions: list[ActionOrQuestionItem] = Field(default_factory=list)
    action_items: list[ActionOrQuestionItem] = Field(default_factory=list)
    keywords: list[str] = Field(default_factory=list)
    total_words: int = 0
    speaker_stats: list[dict[str, Any]] = Field(default_factory=list)
    engine: str = "rust-tinyasr"
    model_id: str | None = None
    timing_ms: dict[str, float] = Field(default_factory=dict)


class BookmarkItem(BaseModel):
    time_sec: float
    label: str = ""


class SessionSummaryOut(BaseModel):
    id: str
    title: str
    category: str
    language: str
    detected_language: str | None = None
    status: str
    progress: int
    status_message: str
    duration_sec: float
    speaker_count: int = 0
    speaker_colors: list[str] = Field(default_factory=list)
    segment_count: int = 0
    snippet: str = ""
    created_at: str
    updated_at: str


class SessionDetailOut(BaseModel):
    id: str
    title: str
    category: str
    language: str
    detected_language: str | None = None
    status: str
    progress: int
    status_message: str
    duration_sec: float
    audio_url: str | None = None
    waveform: list[float] = Field(default_factory=list)
    bookmarks: list[BookmarkItem] = Field(default_factory=list)
    speakers: list[SpeakerOut] = Field(default_factory=list)
    segments: list[SegmentOut] = Field(default_factory=list)
    insights: SessionInsights = Field(default_factory=SessionInsights)
    created_at: str
    updated_at: str


class SessionCreateRequest(BaseModel):
    title: str = "جلسه جدید"
    category: SessionCategory = "meeting"
    language: str = "auto"
    num_speakers: int | None = Field(default=None, ge=1, le=12)


class SessionUpdateRequest(BaseModel):
    title: str | None = None
    category: SessionCategory | None = None


class DemoSessionRequest(BaseModel):
    language: Literal["fa", "en"] = "en"
    title: str | None = None
    category: SessionCategory = "meeting"


class SegmentUpdateRequest(BaseModel):
    text: str | None = None
    speaker_id: str | None = None
    is_bookmarked: bool | None = None
    note: str | None = None


class RediarizeRequest(BaseModel):
    num_speakers: int | None = Field(default=None, ge=1, le=12)
    sensitivity: float = Field(default=0.5, ge=0.1, le=0.9)


class SpeakerUpdateRequest(BaseModel):
    display_name: str | None = None
    color: str | None = None


class SpeakerMergeRequest(BaseModel):
    source_speaker_id: str
    target_speaker_id: str


class SpeakerEnrollRequest(BaseModel):
    name: str = Field(min_length=1, max_length=80)
    role: str = Field(default="", max_length=80)
    color: str | None = None


class VoiceprintOut(BaseModel):
    id: str
    name: str
    role: str
    color: str
    sample_count: int
    created_at: str


class VoiceprintUpdateRequest(BaseModel):
    name: str | None = None
    role: str | None = None
    color: str | None = None


class SettingsUpdateRequest(BaseModel):
    ui_language: Literal["fa", "en"] | None = None
    theme: Literal["dark", "light"] | None = None
    whisper_model: str | None = None
    default_language: str | None = None
    diarization_sensitivity: float | None = Field(default=None, ge=0.1, le=0.9)
    max_speakers: int | None = Field(default=None, ge=2, le=12)
    transcription_provider: Literal["local", "openai_compatible"] | None = None
    external_api_url: str | None = None
    external_api_key: str | None = None
    external_api_model: str | None = None


class ModelDownloadRequest(BaseModel):
    model_id: str
