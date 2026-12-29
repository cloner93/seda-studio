import 'dart:async';
import 'package:flutter/material.dart';
import 'core/theme.dart';
import 'screens/home_screen.dart';
import 'services/app_state.dart';

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  runApp(SedaStudioApp(appState: AppState()));
}

class SedaStudioApp extends StatefulWidget {
  final AppState appState;

  const SedaStudioApp({super.key, required this.appState});

  @override
  State<SedaStudioApp> createState() => _SedaStudioAppState();
}

class _SedaStudioAppState extends State<SedaStudioApp> {
  Timer? _retryTimer;

  @override
  void initState() {
    super.initState();
    widget.appState.init().then((_) {
      if (!widget.appState.engineReady && mounted) {
        _retryTimer = Timer.periodic(const Duration(seconds: 2), (_) async {
          final ok = await widget.appState.checkHealth();
          if (ok) {
            await widget.appState.loadSessions();
            _retryTimer?.cancel();
          }
        });
      }
    });
  }

  @override
  void dispose() {
    _retryTimer?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: widget.appState,
      builder: (context, _) {
        final isPersian = widget.appState.isFa;
        return MaterialApp(
          title: 'صدا استودیو | Seda Studio',
          debugShowCheckedModeBanner: false,
          theme: SedaTheme.light(isPersian: isPersian),
          darkTheme: SedaTheme.dark(isPersian: isPersian),
          themeMode: widget.appState.themeMode,
          home: HomeScreen(appState: widget.appState),
        );
      },
    );
  }
}
