class HealthInfo {
  final String status;
  final String engine;
  final String activeModel;
  final bool activeModelCached;
  final bool sileroVadCached;
  final bool tinylidCached;
  final bool neuralDiarization;

  const HealthInfo({
    required this.status,
    required this.engine,
    required this.activeModel,
    required this.activeModelCached,
    required this.sileroVadCached,
    required this.tinylidCached,
    required this.neuralDiarization,
  });

  factory HealthInfo.fromJson(Map<String, dynamic> j) => HealthInfo(
        status: j['status']?.toString() ?? 'ok',
        engine: j['engine']?.toString() ?? 'rust-tinyasr',
        activeModel: j['active_model']?.toString() ?? 'en-fa',
        activeModelCached: j['active_model_cached'] == true,
        sileroVadCached: j['silero_vad_cached'] == true,
        tinylidCached: j['tinylid_cached'] == true,
        neuralDiarization: j['neural_diarization'] == true,
      );
}

class SessionSummary {
  final String id;
  final String title;
  final String category;
  final String language;
  final String? detectedLanguage;
  final String status;
  final int progress;
  final String statusMessage;
  final double durationSec;
  final int speakerCount;
  final List<String> speakerColors;
  final int segmentCount;
  final String snippet;
  final String createdAt;

  const SessionSummary({
    required this.id,
    required this.title,
    required this.category,
    required this.language,
    this.detectedLanguage,
    required this.status,
    required this.progress,
    required this.statusMessage,
    required this.durationSec,
    required this.speakerCount,
    required this.speakerColors,
    required this.segmentCount,
    required this.snippet,
    required this.createdAt,
  });

  factory SessionSummary.fromJson(Map<String, dynamic> j) => SessionSummary(
        id: j['id']?.toString() ?? '',
        title: j['title']?.toString() ?? '',
        category: j['category']?.toString() ?? 'meeting',
        language: j['language']?.toString() ?? 'auto',
        detectedLanguage: j['detected_language']?.toString(),
        status: j['status']?.toString() ?? 'queued',
        progress: (j['progress'] as num?)?.toInt() ?? 0,
        statusMessage: j['status_message']?.toString() ?? '',
        durationSec: (j['duration_sec'] as num?)?.toDouble() ?? 0.0,
        speakerCount: (j['speaker_count'] as num?)?.toInt() ?? 0,
        speakerColors: (j['speaker_colors'] as List<dynamic>? ?? [])
            .map((e) => e.toString())
            .toList(),
        segmentCount: (j['segment_count'] as num?)?.toInt() ?? 0,
        snippet: j['snippet']?.toString() ?? '',
        createdAt: j['created_at']?.toString() ?? '',
      );
}

class Speaker {
  final String id;
  final String sessionId;
  final String label;
  final String displayName;
  final String color;
  final String? voiceprintId;
  final double talkTimeSec;
  final double talkRatio;
  final int wordCount;
  final double wpm;
  final int segmentCount;

  const Speaker({
    required this.id,
    required this.sessionId,
    required this.label,
    required this.displayName,
    required this.color,
    this.voiceprintId,
    required this.talkTimeSec,
    required this.talkRatio,
    required this.wordCount,
    required this.wpm,
    required this.segmentCount,
  });

  factory Speaker.fromJson(Map<String, dynamic> j) => Speaker(
        id: j['id']?.toString() ?? '',
        sessionId: j['session_id']?.toString() ?? '',
        label: j['label']?.toString() ?? '',
        displayName: j['display_name']?.toString() ?? '',
        color: j['color']?.toString() ?? '#1D7A58',
        voiceprintId: j['voiceprint_id']?.toString(),
        talkTimeSec: (j['talk_time_sec'] as num?)?.toDouble() ?? 0.0,
        talkRatio: (j['talk_ratio'] as num?)?.toDouble() ?? 0.0,
        wordCount: (j['word_count'] as num?)?.toInt() ?? 0,
        wpm: (j['wpm'] as num?)?.toDouble() ?? 0.0,
        segmentCount: (j['segment_count'] as num?)?.toInt() ?? 0,
      );
}

class TranscriptSegment {
  final String id;
  final String sessionId;
  final String speakerId;
  final String speakerName;
  final String speakerColor;
  final double startSec;
  final double endSec;
  final String text;
  final double confidence;
  final bool isBookmarked;
  final String note;

  const TranscriptSegment({
    required this.id,
    required this.sessionId,
    required this.speakerId,
    required this.speakerName,
    required this.speakerColor,
    required this.startSec,
    required this.endSec,
    required this.text,
    required this.confidence,
    required this.isBookmarked,
    required this.note,
  });

  factory TranscriptSegment.fromJson(Map<String, dynamic> j) => TranscriptSegment(
        id: j['id']?.toString() ?? '',
        sessionId: j['session_id']?.toString() ?? '',
        speakerId: j['speaker_id']?.toString() ?? '',
        speakerName: j['speaker_name']?.toString() ?? '',
        speakerColor: j['speaker_color']?.toString() ?? '#1D7A58',
        startSec: (j['start_sec'] as num?)?.toDouble() ?? 0.0,
        endSec: (j['end_sec'] as num?)?.toDouble() ?? 0.0,
        text: j['text']?.toString() ?? '',
        confidence: (j['confidence'] as num?)?.toDouble() ?? 1.0,
        isBookmarked: j['is_bookmarked'] == true,
        note: j['note']?.toString() ?? '',
      );
}

class InsightItem {
  final String type;
  final String text;
  final String speakerName;
  final double startSec;

  const InsightItem({
    required this.type,
    required this.text,
    required this.speakerName,
    required this.startSec,
  });

  factory InsightItem.fromJson(Map<String, dynamic> j) => InsightItem(
        type: j['type']?.toString() ?? 'action',
        text: j['text']?.toString() ?? '',
        speakerName: j['speaker_name']?.toString() ?? '',
        startSec: (j['start_sec'] as num?)?.toDouble() ?? 0.0,
      );
}

class SessionInsights {
  final List<String> summaryBullets;
  final List<InsightItem> questions;
  final List<InsightItem> actionItems;
  final List<String> keywords;
  final int totalWords;
  final String engine;
  final double? totalMs;
  final bool? neuralDiarization;

  const SessionInsights({
    this.summaryBullets = const [],
    this.questions = const [],
    this.actionItems = const [],
    this.keywords = const [],
    this.totalWords = 0,
    this.engine = 'rust-tinyasr',
    this.totalMs,
    this.neuralDiarization,
  });

  factory SessionInsights.fromJson(Map<String, dynamic> j) {
    final timing = j['timing_ms'] as Map<String, dynamic>?;
    return SessionInsights(
      summaryBullets: (j['summary_bullets'] as List<dynamic>? ?? [])
          .map((e) => e.toString())
          .toList(),
      questions: (j['questions'] as List<dynamic>? ?? [])
          .map((e) => InsightItem.fromJson(e as Map<String, dynamic>))
          .toList(),
      actionItems: (j['action_items'] as List<dynamic>? ?? [])
          .map((e) => InsightItem.fromJson(e as Map<String, dynamic>))
          .toList(),
      keywords: (j['keywords'] as List<dynamic>? ?? []).map((e) => e.toString()).toList(),
      totalWords: (j['total_words'] as num?)?.toInt() ?? 0,
      engine: j['engine']?.toString() ?? 'rust-tinyasr',
      totalMs: (timing?['total_ms'] as num?)?.toDouble(),
      neuralDiarization: j['neural_diarization'] as bool?,
    );
  }
}

class SessionDetail {
  final String id;
  final String title;
  final String category;
  final String language;
  final String? detectedLanguage;
  final String status;
  final int progress;
  final String statusMessage;
  final double durationSec;
  final String? audioUrl;
  final List<double> waveform;
  final List<Speaker> speakers;
  final List<TranscriptSegment> segments;
  final SessionInsights insights;

  const SessionDetail({
    required this.id,
    required this.title,
    required this.category,
    required this.language,
    this.detectedLanguage,
    required this.status,
    required this.progress,
    required this.statusMessage,
    required this.durationSec,
    this.audioUrl,
    required this.waveform,
    required this.speakers,
    required this.segments,
    required this.insights,
  });

  factory SessionDetail.fromJson(Map<String, dynamic> j) => SessionDetail(
        id: j['id']?.toString() ?? '',
        title: j['title']?.toString() ?? '',
        category: j['category']?.toString() ?? 'meeting',
        language: j['language']?.toString() ?? 'auto',
        detectedLanguage: j['detected_language']?.toString(),
        status: j['status']?.toString() ?? 'queued',
        progress: (j['progress'] as num?)?.toInt() ?? 0,
        statusMessage: j['status_message']?.toString() ?? '',
        durationSec: (j['duration_sec'] as num?)?.toDouble() ?? 0.0,
        audioUrl: j['audio_url']?.toString(),
        waveform: (j['waveform'] as List<dynamic>? ?? [])
            .map((e) => (e as num).toDouble())
            .toList(),
        speakers: (j['speakers'] as List<dynamic>? ?? [])
            .map((e) => Speaker.fromJson(e as Map<String, dynamic>))
            .toList(),
        segments: (j['segments'] as List<dynamic>? ?? [])
            .map((e) => TranscriptSegment.fromJson(e as Map<String, dynamic>))
            .toList(),
        insights: j['insights'] is Map<String, dynamic>
            ? SessionInsights.fromJson(j['insights'] as Map<String, dynamic>)
            : const SessionInsights(),
      );
}

class Voiceprint {
  final String id;
  final String name;
  final String role;
  final String color;
  final int sampleCount;

  const Voiceprint({
    required this.id,
    required this.name,
    required this.role,
    required this.color,
    required this.sampleCount,
  });

  factory Voiceprint.fromJson(Map<String, dynamic> j) => Voiceprint(
        id: j['id']?.toString() ?? '',
        name: j['name']?.toString() ?? '',
        role: j['role']?.toString() ?? '',
        color: j['color']?.toString() ?? '#1D7A58',
        sampleCount: (j['sample_count'] as num?)?.toInt() ?? 1,
      );
}

class AsrModelInfo {
  final String id;
  final String name;
  final List<String> languages;
  final int sizeMb;
  final String descriptionFa;
  final String descriptionEn;
  final bool cached;
  final bool active;
  final String downloadStatus;

  const AsrModelInfo({
    required this.id,
    required this.name,
    required this.languages,
    required this.sizeMb,
    required this.descriptionFa,
    required this.descriptionEn,
    required this.cached,
    required this.active,
    required this.downloadStatus,
  });

  factory AsrModelInfo.fromJson(Map<String, dynamic> j) => AsrModelInfo(
        id: j['id']?.toString() ?? '',
        name: j['name']?.toString() ?? '',
        languages: (j['languages'] as List<dynamic>? ?? []).map((e) => e.toString()).toList(),
        sizeMb: (j['size_mb'] as num?)?.toInt() ?? 30,
        descriptionFa: j['description_fa']?.toString() ?? '',
        descriptionEn: j['description_en']?.toString() ?? '',
        cached: j['cached'] == true,
        active: j['active'] == true,
        downloadStatus: j['download_status']?.toString() ?? 'idle',
      );
}

class AppSettings {
  final String whisperModel;
  final double diarizationSensitivity;
  final int maxSpeakers;

  const AppSettings({
    required this.whisperModel,
    required this.diarizationSensitivity,
    required this.maxSpeakers,
  });

  factory AppSettings.fromJson(Map<String, dynamic> j) => AppSettings(
        whisperModel: j['whisper_model']?.toString() ?? 'en-fa',
        diarizationSensitivity: (j['diarization_sensitivity'] as num?)?.toDouble() ?? 0.5,
        maxSpeakers: (j['max_speakers'] as num?)?.toInt() ?? 8,
      );
}
