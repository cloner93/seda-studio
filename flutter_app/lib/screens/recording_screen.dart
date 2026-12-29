import 'dart:async';
import 'dart:io';
import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:path_provider/path_provider.dart';
import 'package:phosphoricons_flutter/phosphoricons_flutter.dart';
import 'package:record/record.dart';
import '../core/bidi_utils.dart';
import '../core/theme.dart';
import '../services/app_state.dart';
import '../widgets/live_waveform_painter.dart';
import 'session_detail_screen.dart';

class RecordingScreen extends StatefulWidget {
  final AppState appState;

  const RecordingScreen({super.key, required this.appState});

  @override
  State<RecordingScreen> createState() => _RecordingScreenState();
}

class _RecordingScreenState extends State<RecordingScreen> {
  final _titleController = TextEditingController();
  final _noteController = TextEditingController();
  final AudioRecorder _recorder = AudioRecorder();

  String _category = 'meeting';
  String _language = 'auto';
  int? _numSpeakers; // null => neural auto-detect

  bool _isRecording = false;
  bool _isPaused = false;
  bool _isSubmitting = false;
  double _elapsedSec = 0;
  String? _errorText;
  String? _recordPath;
  final List<double> _levels = List<double>.filled(48, 0.08, growable: true);
  final List<Map<String, dynamic>> _bookmarks = [];

  Timer? _timer;
  StreamSubscription<Amplitude>? _ampSub;

  @override
  void dispose() {
    _timer?.cancel();
    _ampSub?.cancel();
    _recorder.dispose();
    _titleController.dispose();
    _noteController.dispose();
    super.dispose();
  }

  Future<void> _startRecording() async {
    setState(() {
      _errorText = null;
      _elapsedSec = 0;
      _bookmarks.clear();
      _levels
        ..clear()
        ..addAll(List<double>.filled(48, 0.08));
    });

    final ok = await _recorder.hasPermission();
    if (!ok) {
      setState(() => _errorText = widget.appState.strings.micDenied);
      return;
    }

    String targetPath = 'recording.wav';
    if (!kIsWeb) {
      final dir = await getTemporaryDirectory();
      targetPath = '${dir.path}/seda_${DateTime.now().millisecondsSinceEpoch}.wav';
    }
    _recordPath = targetPath;

    await _recorder.start(
      const RecordConfig(
        encoder: AudioEncoder.wav,
        sampleRate: 16000,
        numChannels: 1,
      ),
      path: targetPath,
    );

    _ampSub?.cancel();
    _ampSub = _recorder.onAmplitudeChanged(const Duration(milliseconds: 90)).listen((amp) {
      if (!mounted || _isPaused) return;
      // amp.current is in dBFS (-160 .. 0)
      final norm = ((amp.current + 52) / 52).clamp(0.08, 1.0);
      setState(() {
        _levels.add(norm);
        if (_levels.length > 52) _levels.removeAt(0);
      });
    });

    _timer?.cancel();
    _timer = Timer.periodic(const Duration(milliseconds: 200), (_) {
      if (!mounted || _isPaused) return;
      setState(() => _elapsedSec += 0.2);
    });

    setState(() {
      _isRecording = true;
      _isPaused = false;
    });
  }

  Future<void> _togglePause() async {
    if (_isPaused) {
      await _recorder.resume();
    } else {
      await _recorder.pause();
    }
    setState(() => _isPaused = !_isPaused);
  }

  void _addBookmark({String? customLabel}) {
    final label = (customLabel ?? '').trim().isNotEmpty
        ? customLabel!.trim()
        : '${widget.appState.strings.highlightMark} #${_bookmarks.length + 1}';
    setState(() {
      _bookmarks.add({
        'time_sec': double.parse(_elapsedSec.toStringAsFixed(2)),
        'label': label,
      });
    });
  }

  Future<void> _finishAndAnalyze() async {
    if (_isSubmitting) return;
    setState(() => _isSubmitting = true);
    _timer?.cancel();
    _ampSub?.cancel();

    try {
      final path = await _recorder.stop() ?? _recordPath;
      if (path == null || kIsWeb) {
        setState(() {
          _isSubmitting = false;
          _isRecording = false;
        });
        return;
      }
      final file = File(path);
      final bytes = await file.readAsBytes();
      if (bytes.length < 1000) {
        throw Exception('Recording is too short');
      }
      final s = widget.appState.strings;
      final title = _titleController.text.trim().isNotEmpty
          ? _titleController.text.trim()
          : '${_categoryLabel(s, _category)} ${formatTime(_elapsedSec)}';

      final created = await widget.appState.api.uploadAudio(
        bytes: bytes,
        filename: 'recording.wav',
        title: title,
        category: _category,
        language: _language,
        numSpeakers: _numSpeakers,
        bookmarks: _bookmarks,
      );
      try {
        await file.delete();
      } catch (_) {}

      if (!mounted) return;
      await widget.appState.loadSessions();
      if (!mounted) return;
      Navigator.of(context).pushReplacement(
        MaterialPageRoute(
          builder: (_) => SessionDetailScreen(
            appState: widget.appState,
            sessionId: created.id,
          ),
        ),
      );
    } catch (e) {
      if (mounted) {
        setState(() {
          _errorText = e.toString();
          _isSubmitting = false;
          _isRecording = false;
        });
      }
    }
  }

  String _categoryLabel(dynamic s, String cat) {
    switch (cat) {
      case 'class':
        return s.catClass;
      case 'interview':
        return s.catInterview;
      case 'note':
        return s.catNote;
      default:
        return s.catMeeting;
    }
  }

  void _openQuickNoteSheet() {
    final s = widget.appState.strings;
    showModalBottomSheet(
      context: context,
      isScrollControlled: true,
      backgroundColor: Theme.of(context).cardTheme.color,
      shape: const RoundedRectangleBorder(
        borderRadius: BorderRadius.vertical(top: Radius.circular(28)),
      ),
      builder: (ctx) => Padding(
        padding: EdgeInsets.fromLTRB(20, 20, 20, MediaQuery.of(ctx).viewInsets.bottom + 24),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(
              '${s.addNote} @ ${formatTime(_elapsedSec)}',
              style: const TextStyle(fontSize: 16, fontWeight: FontWeight.w700),
            ),
            const SizedBox(height: 12),
            TextField(
              controller: _noteController,
              autofocus: true,
              textDirection: detectScriptDirection(_noteController.text),
              decoration: InputDecoration(hintText: s.quickNoteHint),
              maxLines: 3,
            ),
            const SizedBox(height: 12),
            FilledButton(
              style: FilledButton.styleFrom(
                padding: const EdgeInsets.symmetric(vertical: 14),
                shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
              ),
              onPressed: () {
                _addBookmark(customLabel: _noteController.text);
                _noteController.clear();
                Navigator.of(ctx).pop();
              },
              child: Text(s.save),
            ),
          ],
        ),
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final s = widget.appState.strings;
    final isDark = Theme.of(context).brightness == Brightness.dark;
    final cardColor = isDark ? SedaColors.darkCard : SedaColors.paperCard;
    final borderColor = isDark ? SedaColors.darkBorder : SedaColors.paperBorder;
    final inkColor = isDark ? SedaColors.darkInk : SedaColors.inkPrimary;
    final mutedColor = isDark ? SedaColors.darkInkMuted : SedaColors.inkMuted;

    return Directionality(
      textDirection: widget.appState.uiDirection,
      child: Scaffold(
        appBar: AppBar(
          title: Text(s.newRecording, style: const TextStyle(fontWeight: FontWeight.w800)),
        ),
        body: SafeArea(
          child: Column(
            children: [
              Expanded(
                child: SingleChildScrollView(
                  padding: const EdgeInsets.fromLTRB(20, 8, 20, 20),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      // Title input (paper note header)
                      TextField(
                        controller: _titleController,
                        textDirection: detectScriptDirection(_titleController.text),
                        style: const TextStyle(fontSize: 18, fontWeight: FontWeight.w700),
                        decoration: InputDecoration(
                          hintText: s.titleHint,
                          fillColor: cardColor,
                        ),
                      ),
                      const SizedBox(height: 14),

                      // Category chips
                      SingleChildScrollView(
                        scrollDirection: Axis.horizontal,
                        child: Row(
                          children: ['meeting', 'class', 'interview', 'note'].map((cat) {
                            final active = _category == cat;
                            return Padding(
                              padding: const EdgeInsetsDirectional.only(end: 8),
                              child: ChoiceChip(
                                label: Text(_categoryLabel(s, cat)),
                                selected: active,
                                onSelected: (_) => setState(() => _category = cat),
                                shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(14)),
                              ),
                            );
                          }).toList(),
                        ),
                      ),
                      const SizedBox(height: 12),

                      // Language & Neural Speaker Count row
                      Row(
                        children: [
                          Expanded(
                            child: DropdownButtonFormField<String>(
                              initialValue: _language,
                              decoration: InputDecoration(
                                labelText: s.spokenLanguage,
                                fillColor: cardColor,
                                contentPadding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
                              ),
                              items: [
                                DropdownMenuItem(value: 'auto', child: Text(s.langAuto)),
                                DropdownMenuItem(value: 'fa', child: Text(s.langFa)),
                                DropdownMenuItem(value: 'en', child: Text(s.langEn)),
                              ],
                              onChanged: _isRecording ? null : (v) => setState(() => _language = v ?? 'auto'),
                            ),
                          ),
                          const SizedBox(width: 10),
                          Expanded(
                            child: DropdownButtonFormField<int?>(
                              initialValue: _numSpeakers,
                              decoration: InputDecoration(
                                labelText: s.speakerCount,
                                fillColor: cardColor,
                                contentPadding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
                              ),
                              items: [
                                DropdownMenuItem<int?>(value: null, child: Text(s.autoDetect)),
                                for (final n in [1, 2, 3, 4, 5, 6, 8])
                                  DropdownMenuItem<int?>(value: n, child: Text('$n')),
                              ],
                              onChanged: _isRecording ? null : (v) => setState(() => _numSpeakers = v),
                            ),
                          ),
                        ],
                      ),
                      const SizedBox(height: 22),

                      // Main Paper Recording Sheet
                      Container(
                        padding: const EdgeInsets.all(24),
                        decoration: BoxDecoration(
                          color: cardColor,
                          borderRadius: BorderRadius.circular(28),
                          border: Border.all(
                            color: _isRecording && !_isPaused
                                ? SedaColors.recordRed.withValues(alpha: 0.45)
                                : borderColor,
                            width: _isRecording && !_isPaused ? 1.5 : 1,
                          ),
                        ),
                        child: Column(
                          children: [
                            Row(
                              mainAxisAlignment: MainAxisAlignment.center,
                              children: [
                                AnimatedContainer(
                                  duration: const Duration(milliseconds: 220),
                                  width: 10,
                                  height: 10,
                                  decoration: BoxDecoration(
                                    shape: BoxShape.circle,
                                    color: _isRecording && !_isPaused
                                        ? SedaColors.recordRed
                                        : _isPaused
                                            ? const Color(0xFFB7791F)
                                            : mutedColor,
                                  ),
                                ),
                                const SizedBox(width: 8),
                                Text(
                                  _isRecording
                                      ? (_isPaused ? s.statePaused : s.stateLive)
                                      : s.stateIdle,
                                  style: TextStyle(
                                    fontSize: 13,
                                    fontWeight: FontWeight.w700,
                                    color: mutedColor,
                                  ),
                                ),
                              ],
                            ),
                            const SizedBox(height: 10),
                            Directionality(
                              textDirection: TextDirection.ltr,
                              child: Text(
                                formatTime(_elapsedSec),
                                style: TextStyle(
                                  fontSize: 48,
                                  fontWeight: FontWeight.w800,
                                  color: inkColor,
                                  letterSpacing: 1.5,
                                  fontFeatures: const [FontFeature.tabularFigures()],
                                ),
                              ),
                            ),
                            const SizedBox(height: 16),
                            LiveWaveformBar(
                              levels: _levels,
                              isRecording: _isRecording,
                              isPaused: _isPaused,
                              activeColor: SedaColors.recordRed,
                              idleColor: inkColor,
                            ),
                          ],
                        ),
                      ),

                      if (_errorText != null) ...[
                        const SizedBox(height: 12),
                        Container(
                          padding: const EdgeInsets.all(14),
                          decoration: BoxDecoration(
                            color: SedaColors.recordRed.withValues(alpha: 0.1),
                            borderRadius: BorderRadius.circular(16),
                          ),
                          child: Text(
                            _errorText!,
                            style: const TextStyle(color: SedaColors.recordRed, fontSize: 13),
                          ),
                        ),
                      ],

                      // Pastel Bookmark Highlighter Chips
                      if (_bookmarks.isNotEmpty) ...[
                        const SizedBox(height: 16),
                        Wrap(
                          spacing: 8,
                          runSpacing: 8,
                          children: _bookmarks.map((bm) {
                            return Container(
                              padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 7),
                              decoration: BoxDecoration(
                                color: isDark ? SedaColors.highlightButterDark : SedaColors.highlightButter,
                                borderRadius: BorderRadius.circular(12),
                              ),
                              child: Text(
                                '${formatTime((bm['time_sec'] as num).toDouble())} · ${bm['label']}',
                                style: TextStyle(
                                  fontSize: 12,
                                  fontWeight: FontWeight.w700,
                                  color: isDark ? SedaColors.darkInk : SedaColors.inkPrimary,
                                ),
                              ),
                            );
                          }).toList(),
                        ),
                      ],
                    ],
                  ),
                ),
              ),

              // Prominent Dribbble-inspired Bottom Action Dock
              Container(
                padding: const EdgeInsets.fromLTRB(20, 14, 20, 22),
                decoration: BoxDecoration(
                  color: cardColor,
                  border: Border(top: BorderSide(color: borderColor)),
                ),
                child: _isSubmitting
                    ? const Center(
                        child: Padding(
                          padding: EdgeInsets.all(10),
                          child: CircularProgressIndicator(),
                        ),
                      )
                    : !_isRecording
                        ? SizedBox(
                            width: double.infinity,
                            height: 58,
                            child: FilledButton.icon(
                              style: FilledButton.styleFrom(
                                backgroundColor: SedaColors.recordRed,
                                foregroundColor: Colors.white,
                                shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(20)),
                              ),
                              onPressed: _startRecording,
                              icon: const Icon(PhosphorIconsFill.microphone, size: 22),
                              label: Text(
                                s.startRecord,
                                style: const TextStyle(fontSize: 16, fontWeight: FontWeight.w800),
                              ),
                            ),
                          )
                        : Row(
                            children: [
                              _DockCircleButton(
                                icon: _isPaused ? PhosphorIconsFill.play : PhosphorIconsFill.pause,
                                tooltip: _isPaused ? s.resume : s.pause,
                                bg: isDark ? SedaColors.darkElevated : SedaColors.paperLinen,
                                fg: inkColor,
                                onTap: _togglePause,
                              ),
                              const SizedBox(width: 10),
                              _DockCircleButton(
                                icon: PhosphorIconsFill.highlighter,
                                tooltip: s.highlightMark,
                                bg: isDark ? SedaColors.highlightButterDark : SedaColors.highlightButter,
                                fg: isDark ? SedaColors.darkInk : SedaColors.inkPrimary,
                                onTap: _addBookmark,
                              ),
                              const SizedBox(width: 10),
                              _DockCircleButton(
                                icon: PhosphorIconsRegular.keyboard,
                                tooltip: s.addNote,
                                bg: isDark ? SedaColors.darkElevated : SedaColors.paperLinen,
                                fg: inkColor,
                                onTap: _openQuickNoteSheet,
                              ),
                              const SizedBox(width: 12),
                              Expanded(
                                child: SizedBox(
                                  height: 56,
                                  child: FilledButton.icon(
                                    style: FilledButton.styleFrom(
                                      backgroundColor: inkColor,
                                      foregroundColor: cardColor,
                                      shape: RoundedRectangleBorder(
                                        borderRadius: BorderRadius.circular(18),
                                      ),
                                    ),
                                    onPressed: _finishAndAnalyze,
                                    icon: const Icon(PhosphorIconsFill.checkCircle, size: 20),
                                    label: Text(
                                      s.finishAnalyze,
                                      style: const TextStyle(fontSize: 15, fontWeight: FontWeight.w800),
                                    ),
                                  ),
                                ),
                              ),
                            ],
                          ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _DockCircleButton extends StatelessWidget {
  final IconData icon;
  final String tooltip;
  final Color bg;
  final Color fg;
  final VoidCallback onTap;

  const _DockCircleButton({
    required this.icon,
    required this.tooltip,
    required this.bg,
    required this.fg,
    required this.onTap,
  });

  @override
  Widget build(BuildContext context) {
    return Tooltip(
      message: tooltip,
      child: Material(
        color: bg,
        borderRadius: BorderRadius.circular(18),
        child: InkWell(
          borderRadius: BorderRadius.circular(18),
          onTap: onTap,
          child: SizedBox(
            width: 56,
            height: 56,
            child: Icon(icon, color: fg, size: 24),
          ),
        ),
      ),
    );
  }
}
