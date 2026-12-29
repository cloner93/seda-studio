import 'dart:async';
import 'package:flutter/material.dart';
import 'package:phosphoricons_flutter/phosphoricons_flutter.dart';
import '../core/theme.dart';
import '../models/models.dart';
import '../services/app_state.dart';

class SettingsScreen extends StatefulWidget {
  final AppState appState;

  const SettingsScreen({super.key, required this.appState});

  @override
  State<SettingsScreen> createState() => _SettingsScreenState();
}

class _SettingsScreenState extends State<SettingsScreen> {
  List<AsrModelInfo> _models = [];
  AppSettings? _settings;
  Timer? _poll;

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void dispose() {
    _poll?.cancel();
    super.dispose();
  }

  Future<void> _load() async {
    try {
      final results = await Future.wait([
        widget.appState.api.getSettings(),
        widget.appState.api.listModels(),
      ]);
      if (!mounted) return;
      final models = results[1] as List<AsrModelInfo>;
      setState(() {
        _settings = results[0] as AppSettings;
        _models = models;
      });
      if (models.any((m) => m.downloadStatus == 'downloading')) {
        _poll?.cancel();
        _poll = Timer(const Duration(seconds: 2), _load);
      }
    } catch (_) {}
  }

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: widget.appState,
      builder: (context, _) {
        final s = widget.appState.strings;
        final isDark = Theme.of(context).brightness == Brightness.dark;
        final cardColor = isDark ? SedaColors.darkCard : SedaColors.paperCard;
        final borderColor = isDark ? SedaColors.darkBorder : SedaColors.paperBorder;
        final mutedColor = isDark ? SedaColors.darkInkMuted : SedaColors.inkMuted;

        return Directionality(
          textDirection: widget.appState.uiDirection,
          child: Scaffold(
            appBar: AppBar(title: Text(s.settingsTitle, style: const TextStyle(fontWeight: FontWeight.w800))),
            body: ListView(
              padding: const EdgeInsets.all(20),
              children: [
                // Appearance & Language
                Container(
                  padding: const EdgeInsets.all(18),
                  decoration: BoxDecoration(
                    color: cardColor,
                    borderRadius: BorderRadius.circular(24),
                    border: Border.all(color: borderColor),
                  ),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Row(
                        children: [
                          const Icon(PhosphorIconsRegular.palette, size: 20),
                          const SizedBox(width: 8),
                          Text(s.appearance, style: const TextStyle(fontSize: 16, fontWeight: FontWeight.w800)),
                        ],
                      ),
                      const SizedBox(height: 14),
                      SegmentedButton<ThemeMode>(
                        segments: [
                          ButtonSegment(value: ThemeMode.light, label: Text(s.paperLight)),
                          ButtonSegment(value: ThemeMode.dark, label: Text(s.modernDark)),
                        ],
                        selected: {widget.appState.themeMode},
                        onSelectionChanged: (set) => widget.appState.setThemeMode(set.first),
                      ),
                      const SizedBox(height: 12),
                      SegmentedButton<String>(
                        segments: const [
                          ButtonSegment(value: 'fa', label: Text('فارسی (RTL)')),
                          ButtonSegment(value: 'en', label: Text('English (LTR)')),
                        ],
                        selected: {widget.appState.lang},
                        onSelectionChanged: (set) => widget.appState.setLang(set.first),
                      ),
                    ],
                  ),
                ),
                const SizedBox(height: 16),

                // Neural Diarization Sensitivity
                if (_settings != null)
                  Container(
                    padding: const EdgeInsets.all(18),
                    decoration: BoxDecoration(
                      color: cardColor,
                      borderRadius: BorderRadius.circular(24),
                      border: Border.all(color: borderColor),
                    ),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Row(
                          children: [
                            const Icon(PhosphorIconsRegular.usersThree, size: 20),
                            const SizedBox(width: 8),
                            Text(
                              s.diarizationSettings,
                              style: const TextStyle(fontSize: 16, fontWeight: FontWeight.w800),
                            ),
                          ],
                        ),
                        const SizedBox(height: 12),
                        Row(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            Text(
                              '${s.sensitivity}: ',
                              style: const TextStyle(fontWeight: FontWeight.w700),
                            ),
                            Directionality(
                              textDirection: TextDirection.ltr,
                              child: Text(
                                '${(_settings!.diarizationSensitivity * 100).round()}%',
                                style: const TextStyle(fontWeight: FontWeight.w700),
                              ),
                            ),
                          ],
                        ),
                        Slider(
                          value: _settings!.diarizationSensitivity.clamp(0.15, 0.85),
                          min: 0.15,
                          max: 0.85,
                          divisions: 14,
                          onChanged: (v) {
                            setState(() {
                              _settings = AppSettings(
                                whisperModel: _settings!.whisperModel,
                                diarizationSensitivity: v,
                                maxSpeakers: _settings!.maxSpeakers,
                              );
                            });
                          },
                          onChangeEnd: (v) async {
                            await widget.appState.api.patchSettings({'diarization_sensitivity': v});
                            if (context.mounted) {
                              ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(s.savedToast)));
                            }
                          },
                        ),
                      ],
                    ),
                  ),
                const SizedBox(height: 16),

                // TinyASR Offline Packs
                Text(s.modelsTitle, style: const TextStyle(fontSize: 16, fontWeight: FontWeight.w800)),
                const SizedBox(height: 10),
                for (final m in _models)
                  Container(
                    margin: const EdgeInsets.only(bottom: 10),
                    padding: const EdgeInsets.all(16),
                    decoration: BoxDecoration(
                      color: m.active
                          ? (isDark ? const Color(0xFF1A332A) : const Color(0xFFDFF3EA))
                          : cardColor,
                      borderRadius: BorderRadius.circular(20),
                      border: Border.all(
                        color: m.active ? SedaColors.successSage : borderColor,
                      ),
                    ),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Row(
                          mainAxisAlignment: MainAxisAlignment.spaceBetween,
                          children: [
                            Expanded(
                              child: Text(m.name, style: const TextStyle(fontWeight: FontWeight.w800)),
                            ),
                            Text('${m.sizeMb} MB', style: TextStyle(fontSize: 12, color: mutedColor)),
                          ],
                        ),
                        const SizedBox(height: 4),
                        Text(
                          s.isFa ? m.descriptionFa : m.descriptionEn,
                          style: TextStyle(fontSize: 12.5, color: mutedColor, height: 1.5),
                        ),
                        const SizedBox(height: 10),
                        Row(
                          mainAxisAlignment: MainAxisAlignment.spaceBetween,
                          children: [
                            Text(
                              m.cached ? s.installed : m.languages.join(', ').toUpperCase(),
                              style: TextStyle(
                                fontSize: 11.5,
                                fontWeight: FontWeight.w700,
                                color: m.cached ? SedaColors.successSage : mutedColor,
                              ),
                            ),
                            Row(
                              children: [
                                if (!m.cached)
                                  OutlinedButton(
                                    onPressed: m.downloadStatus == 'downloading'
                                        ? null
                                        : () async {
                                            await widget.appState.api.downloadModel(m.id);
                                            await _load();
                                          },
                                    child: Text(
                                      m.downloadStatus == 'downloading' ? s.downloading : s.download,
                                    ),
                                  ),
                                const SizedBox(width: 8),
                                FilledButton(
                                  onPressed: m.active
                                      ? null
                                      : () async {
                                          await widget.appState.api.patchSettings({'whisper_model': m.id});
                                          await _load();
                                        },
                                  child: Text(m.active ? s.active : s.activate),
                                ),
                              ],
                            ),
                          ],
                        ),
                      ],
                    ),
                  ),
              ],
            ),
          ),
        );
      },
    );
  }
}
