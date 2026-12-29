import 'dart:convert';
import 'dart:typed_data';
import 'package:http/http.dart' as http;
import '../models/models.dart';

class SedaApiClient {
  final String baseUrl;
  final http.Client _client;

  SedaApiClient({this.baseUrl = 'http://127.0.0.1:8765', http.Client? client})
      : _client = client ?? http.Client();

  String get _api => '$baseUrl/api';

  String absoluteAudioUrl(String? path) {
    if (path == null || path.isEmpty) return '';
    if (path.startsWith('http')) return path;
    return '$baseUrl$path';
  }

  Future<HealthInfo> health() async {
    final res = await _client.get(Uri.parse('$_api/health')).timeout(const Duration(seconds: 3));
    if (res.statusCode != 200) throw Exception('HTTP ${res.statusCode}');
    return HealthInfo.fromJson(jsonDecode(utf8.decode(res.bodyBytes)) as Map<String, dynamic>);
  }

  Future<List<SessionSummary>> listSessions({String q = '', String category = 'all'}) async {
    final uri = Uri.parse('$_api/sessions').replace(queryParameters: {
      if (q.trim().isNotEmpty) 'q': q.trim(),
      if (category != 'all') 'category': category,
    });
    final res = await _client.get(uri);
    if (res.statusCode != 200) throw Exception('HTTP ${res.statusCode}');
    final list = jsonDecode(utf8.decode(res.bodyBytes)) as List<dynamic>;
    return list.map((e) => SessionSummary.fromJson(e as Map<String, dynamic>)).toList();
  }

  Future<SessionDetail> getSession(String id) async {
    final res = await _client.get(Uri.parse('$_api/sessions/$id'));
    if (res.statusCode != 200) throw Exception('HTTP ${res.statusCode}');
    return SessionDetail.fromJson(jsonDecode(utf8.decode(res.bodyBytes)) as Map<String, dynamic>);
  }

  Future<SessionSummary> createDemoSession({String? title, String category = 'meeting'}) async {
    final res = await _client.post(
      Uri.parse('$_api/sessions/demo'),
      headers: {'Content-Type': 'application/json'},
      body: jsonEncode({
        if (title != null && title.trim().isNotEmpty) 'title': title.trim(),
        'category': category,
      }),
    );
    if (res.statusCode != 200) throw Exception('HTTP ${res.statusCode}');
    return SessionSummary.fromJson(jsonDecode(utf8.decode(res.bodyBytes)) as Map<String, dynamic>);
  }

  Future<SessionSummary> uploadAudio({
    required Uint8List bytes,
    required String filename,
    required String title,
    required String category,
    required String language,
    int? numSpeakers,
    List<Map<String, dynamic>> bookmarks = const [],
  }) async {
    final req = http.MultipartRequest('POST', Uri.parse('$_api/sessions/upload'));
    req.files.add(http.MultipartFile.fromBytes('file', bytes, filename: filename));
    req.fields['title'] = title;
    req.fields['category'] = category;
    req.fields['language'] = language;
    if (numSpeakers != null && numSpeakers > 0) {
      req.fields['num_speakers'] = numSpeakers.toString();
    }
    if (bookmarks.isNotEmpty) {
      req.fields['bookmarks_json'] = jsonEncode(bookmarks);
    }
    final streamed = await req.send();
    final body = await streamed.stream.bytesToString();
    if (streamed.statusCode != 200) throw Exception('Upload failed: $body');
    return SessionSummary.fromJson(jsonDecode(body) as Map<String, dynamic>);
  }

  Future<SessionDetail> updateSession(String id, {String? title, String? category}) async {
    final res = await _client.patch(
      Uri.parse('$_api/sessions/$id'),
      headers: {'Content-Type': 'application/json'},
      body: jsonEncode({
        'title': ?title,
        'category': ?category,
      }),
    );
    if (res.statusCode != 200) throw Exception('HTTP ${res.statusCode}');
    return SessionDetail.fromJson(jsonDecode(utf8.decode(res.bodyBytes)) as Map<String, dynamic>);
  }

  Future<void> deleteSession(String id) async {
    final res = await _client.delete(Uri.parse('$_api/sessions/$id'));
    if (res.statusCode != 200) throw Exception('HTTP ${res.statusCode}');
  }

  Future<SessionDetail> updateSegment(
    String sessionId,
    String segmentId, {
    String? text,
    String? speakerId,
    bool? isBookmarked,
    String? note,
  }) async {
    final res = await _client.patch(
      Uri.parse('$_api/sessions/$sessionId/segments/$segmentId'),
      headers: {'Content-Type': 'application/json'},
      body: jsonEncode({
        'text': ?text,
        'speaker_id': ?speakerId,
        'is_bookmarked': ?isBookmarked,
        'note': ?note,
      }),
    );
    if (res.statusCode != 200) throw Exception('HTTP ${res.statusCode}');
    return SessionDetail.fromJson(jsonDecode(utf8.decode(res.bodyBytes)) as Map<String, dynamic>);
  }

  Future<SessionDetail> updateSpeaker(
    String sessionId,
    String speakerId, {
    String? displayName,
    String? color,
  }) async {
    final res = await _client.patch(
      Uri.parse('$_api/sessions/$sessionId/speakers/$speakerId'),
      headers: {'Content-Type': 'application/json'},
      body: jsonEncode({
        'display_name': ?displayName,
        'color': ?color,
      }),
    );
    if (res.statusCode != 200) throw Exception('HTTP ${res.statusCode}');
    return SessionDetail.fromJson(jsonDecode(utf8.decode(res.bodyBytes)) as Map<String, dynamic>);
  }

  Future<SessionDetail> mergeSpeakers(String sessionId, String sourceId, String targetId) async {
    final res = await _client.post(
      Uri.parse('$_api/sessions/$sessionId/speakers/merge'),
      headers: {'Content-Type': 'application/json'},
      body: jsonEncode({'source_speaker_id': sourceId, 'target_speaker_id': targetId}),
    );
    if (res.statusCode != 200) throw Exception('HTTP ${res.statusCode}');
    return SessionDetail.fromJson(jsonDecode(utf8.decode(res.bodyBytes)) as Map<String, dynamic>);
  }

  Future<void> enrollSpeaker(String sessionId, String speakerId, String name, String role, String color) async {
    final res = await _client.post(
      Uri.parse('$_api/sessions/$sessionId/speakers/$speakerId/enroll'),
      headers: {'Content-Type': 'application/json'},
      body: jsonEncode({'name': name, 'role': role, 'color': color}),
    );
    if (res.statusCode != 200) throw Exception('HTTP ${res.statusCode}');
  }

  Future<SessionDetail> rediarize(String sessionId, {int? numSpeakers, double sensitivity = 0.5}) async {
    final res = await _client.post(
      Uri.parse('$_api/sessions/$sessionId/rediarize'),
      headers: {'Content-Type': 'application/json'},
      body: jsonEncode({
        'num_speakers': numSpeakers,
        'sensitivity': sensitivity,
      }),
    );
    if (res.statusCode != 200) throw Exception('HTTP ${res.statusCode}');
    return SessionDetail.fromJson(jsonDecode(utf8.decode(res.bodyBytes)) as Map<String, dynamic>);
  }

  Future<String> exportSession(String sessionId, String format) async {
    final res = await _client.get(Uri.parse('$_api/sessions/$sessionId/export?format=$format'));
    if (res.statusCode != 200) throw Exception('HTTP ${res.statusCode}');
    return utf8.decode(res.bodyBytes);
  }

  Future<List<Voiceprint>> listVoiceprints() async {
    final res = await _client.get(Uri.parse('$_api/voiceprints'));
    if (res.statusCode != 200) throw Exception('HTTP ${res.statusCode}');
    final list = jsonDecode(utf8.decode(res.bodyBytes)) as List<dynamic>;
    return list.map((e) => Voiceprint.fromJson(e as Map<String, dynamic>)).toList();
  }

  Future<Voiceprint> enrollVoiceprintAudio({
    required Uint8List bytes,
    required String filename,
    required String name,
    required String role,
    required String color,
  }) async {
    final req = http.MultipartRequest('POST', Uri.parse('$_api/voiceprints/enroll-audio'));
    req.files.add(http.MultipartFile.fromBytes('file', bytes, filename: filename));
    req.fields['name'] = name;
    req.fields['role'] = role;
    req.fields['color'] = color;
    final streamed = await req.send();
    final body = await streamed.stream.bytesToString();
    if (streamed.statusCode != 200) throw Exception('Enroll failed: $body');
    return Voiceprint.fromJson(jsonDecode(body) as Map<String, dynamic>);
  }

  Future<void> deleteVoiceprint(String id) async {
    final res = await _client.delete(Uri.parse('$_api/voiceprints/$id'));
    if (res.statusCode != 200) throw Exception('HTTP ${res.statusCode}');
  }

  Future<AppSettings> getSettings() async {
    final res = await _client.get(Uri.parse('$_api/settings'));
    if (res.statusCode != 200) throw Exception('HTTP ${res.statusCode}');
    return AppSettings.fromJson(jsonDecode(utf8.decode(res.bodyBytes)) as Map<String, dynamic>);
  }

  Future<AppSettings> patchSettings(Map<String, dynamic> patch) async {
    final res = await _client.patch(
      Uri.parse('$_api/settings'),
      headers: {'Content-Type': 'application/json'},
      body: jsonEncode(patch),
    );
    if (res.statusCode != 200) throw Exception('HTTP ${res.statusCode}');
    return AppSettings.fromJson(jsonDecode(utf8.decode(res.bodyBytes)) as Map<String, dynamic>);
  }

  Future<List<AsrModelInfo>> listModels() async {
    final res = await _client.get(Uri.parse('$_api/models'));
    if (res.statusCode != 200) throw Exception('HTTP ${res.statusCode}');
    final list = jsonDecode(utf8.decode(res.bodyBytes)) as List<dynamic>;
    return list.map((e) => AsrModelInfo.fromJson(e as Map<String, dynamic>)).toList();
  }

  Future<void> downloadModel(String modelId) async {
    final res = await _client.post(
      Uri.parse('$_api/models/download'),
      headers: {'Content-Type': 'application/json'},
      body: jsonEncode({'model_id': modelId}),
    );
    if (res.statusCode != 200) throw Exception('HTTP ${res.statusCode}');
  }
}
