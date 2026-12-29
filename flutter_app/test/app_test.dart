import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:google_fonts/google_fonts.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:seda_studio/core/bidi_utils.dart';
import 'package:seda_studio/main.dart';
import 'package:seda_studio/services/api_client.dart';
import 'package:seda_studio/services/app_state.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'dart:convert';

void main() {
  setUpAll(() {
    GoogleFonts.config.allowRuntimeFetching = false;
  });

  setUp(() {
    SharedPreferences.setMockInitialValues({});
  });

  test('detectScriptDirection keeps Persian RTL even with leading digits or punctuation', () {
    expect(detectScriptDirection('سلام به همه دوستان عزیز.'), TextDirection.rtl);
    expect(detectScriptDirection('1. جلسه امروز ساعت ۱۰ برگزار می‌شود'), TextDirection.rtl);
    expect(detectScriptDirection('«گزارش پروژه» آماده است؟'), TextDirection.rtl);
    expect(detectScriptDirection('12:30 - جلسه پروژه Seda شروع شد'), TextDirection.rtl);
    expect(detectScriptDirection('Welcome everyone to today\'s meeting.'), TextDirection.ltr);
    expect(detectScriptDirection('2026 Product Sprint Review'), TextDirection.ltr);
  });

  testWidgets('Seda Studio renders warm paper Persian RTL home screen by default', (tester) async {
    final mockClient = MockClient((req) async {
      if (req.url.path == '/api/health') {
        return http.Response(
          jsonEncode({
            'status': 'ok',
            'engine': 'rust-tinyasr',
            'active_model': 'en-fa',
            'active_model_cached': true,
            'silero_vad_cached': true,
            'tinylid_cached': true,
            'neural_diarization': true,
          }),
          200,
        );
      }
      if (req.url.path == '/api/sessions') {
        return http.Response('[]', 200);
      }
      return http.Response('{}', 200);
    });

    final state = AppState(api: SedaApiClient(client: mockClient));
    await tester.pumpWidget(SedaStudioApp(appState: state));
    await tester.pumpAndSettle();

    expect(find.text('صدا استودیو'), findsOneWidget);
    expect(find.text('شروع ضبط'), findsOneWidget);
    expect(find.text('جلسه نمونه چندنفره'), findsOneWidget);
  });
}
