import 'package:flutter/material.dart';
import 'package:shared_preferences/shared_preferences.dart';
import '../core/i18n.dart';
import '../models/models.dart';
import 'api_client.dart';

class AppState extends ChangeNotifier {
  final SedaApiClient api;

  String _lang = 'fa';
  ThemeMode _themeMode = ThemeMode.light; // Warm Paper Light default (NO retro dark!)
  HealthInfo? _health;
  bool _engineReady = false;
  List<SessionSummary> _sessions = [];
  bool _loadingSessions = false;

  AppState({SedaApiClient? api}) : api = api ?? SedaApiClient();

  String get lang => _lang;
  bool get isFa => _lang == 'fa';
  TextDirection get uiDirection => isFa ? TextDirection.rtl : TextDirection.ltr;
  SedaStrings get strings => SedaStrings(_lang);
  ThemeMode get themeMode => _themeMode;
  bool get isDark => _themeMode == ThemeMode.dark;
  HealthInfo? get health => _health;
  bool get engineReady => _engineReady;
  List<SessionSummary> get sessions => _sessions;
  bool get loadingSessions => _loadingSessions;

  Future<void> init() async {
    try {
      final prefs = await SharedPreferences.getInstance();
      _lang = prefs.getString('seda_lang') == 'en' ? 'en' : 'fa';
      _themeMode = prefs.getString('seda_theme') == 'dark' ? ThemeMode.dark : ThemeMode.light;
      notifyListeners();
    } catch (_) {}
    await checkHealth();
    if (_engineReady) {
      await loadSessions();
    }
  }

  Future<void> toggleLang() async {
    _lang = _lang == 'fa' ? 'en' : 'fa';
    notifyListeners();
    try {
      final prefs = await SharedPreferences.getInstance();
      await prefs.setString('seda_lang', _lang);
    } catch (_) {}
  }

  Future<void> setLang(String next) async {
    _lang = next == 'en' ? 'en' : 'fa';
    notifyListeners();
    try {
      final prefs = await SharedPreferences.getInstance();
      await prefs.setString('seda_lang', _lang);
    } catch (_) {}
  }

  Future<void> setThemeMode(ThemeMode mode) async {
    _themeMode = mode;
    notifyListeners();
    try {
      final prefs = await SharedPreferences.getInstance();
      await prefs.setString('seda_theme', mode == ThemeMode.dark ? 'dark' : 'light');
    } catch (_) {}
  }

  Future<bool> checkHealth() async {
    try {
      _health = await api.health();
      _engineReady = true;
      notifyListeners();
      return true;
    } catch (_) {
      _engineReady = false;
      notifyListeners();
      return false;
    }
  }

  Future<void> loadSessions({String q = '', String category = 'all'}) async {
    _loadingSessions = true;
    notifyListeners();
    try {
      _sessions = await api.listSessions(q: q, category: category);
    } catch (_) {
      // keep existing list on transient error
    } finally {
      _loadingSessions = false;
      notifyListeners();
    }
  }

  Future<void> deleteSession(String id) async {
    await api.deleteSession(id);
    _sessions.removeWhere((s) => s.id == id);
    notifyListeners();
  }
}
