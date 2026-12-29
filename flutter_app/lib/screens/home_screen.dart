import 'dart:async';
import 'package:file_picker/file_picker.dart';
import 'package:flutter/material.dart';
import 'package:phosphoricons_flutter/phosphoricons_flutter.dart';
import '../core/bidi_utils.dart';
import '../core/theme.dart';
import '../models/models.dart';
import '../services/app_state.dart';
import 'recording_screen.dart';
import 'session_detail_screen.dart';
import 'settings_screen.dart';
import 'voiceprints_screen.dart';

class HomeScreen extends StatefulWidget {
  final AppState appState;

  const HomeScreen({super.key, required this.appState});

  @override
  State<HomeScreen> createState() => _HomeScreenState();
}

class _HomeScreenState extends State<HomeScreen> {
  final _searchCtrl = TextEditingController();
  String _category = 'all';
  bool _busyDemo = false;
  Timer? _processingPoll;

  @override
  void initState() {
    super.initState();
    widget.appState.addListener(_syncProcessingPoll);
    _syncProcessingPoll();
  }

  void _syncProcessingPoll() {
    final hasProcessing = widget.appState.sessions.any((s) => s.status == 'processing' || s.status == 'queued');
    if (hasProcessing && _processingPoll == null) {
      _processingPoll = Timer.periodic(const Duration(milliseconds: 2500), (_) {
        widget.appState.loadSessions(q: _searchCtrl.text, category: _category);
      });
    } else if (!hasProcessing && _processingPoll != null) {
      _processingPoll?.cancel();
      _processingPoll = null;
    }
  }

  @override
  void dispose() {
    _processingPoll?.cancel();
    widget.appState.removeListener(_syncProcessingPoll);
    _searchCtrl.dispose();
    super.dispose();
  }

  String _catLabel(dynamic s, String cat) {
    switch (cat) {
      case 'meeting':
        return s.catMeeting;
      case 'class':
        return s.catClass;
      case 'interview':
        return s.catInterview;
      case 'note':
        return s.catNote;
      default:
        return s.catAll;
    }
  }

  Future<void> _runDemo() async {
    setState(() => _busyDemo = true);
    try {
      final created = await widget.appState.api.createDemoSession();
      if (!mounted) return;
      await Navigator.of(context).push(
        MaterialPageRoute(
          builder: (_) => SessionDetailScreen(
            appState: widget.appState,
            sessionId: created.id,
          ),
        ),
      );
      await widget.appState.loadSessions(q: _searchCtrl.text, category: _category);
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(e.toString())));
      }
    } finally {
      if (mounted) setState(() => _busyDemo = false);
    }
  }

  Future<void> _importAudioFile() async {
    final files = await FilePicker.pickFiles(type: FileType.audio);
    if (files.isEmpty) return;
    final pf = files.first;
    final bytes = await pf.readAsBytes();
    if (bytes.isEmpty) return;

    try {
      final created = await widget.appState.api.uploadAudio(
        bytes: bytes,
        filename: pf.name,
        title: pf.name.replaceAll(RegExp(r'\.[^.]+$'), ''),
        category: _category == 'all' ? 'meeting' : _category,
        language: 'auto',
      );
      if (!mounted) return;
      await Navigator.of(context).push(
        MaterialPageRoute(
          builder: (_) => SessionDetailScreen(
            appState: widget.appState,
            sessionId: created.id,
          ),
        ),
      );
      await widget.appState.loadSessions(q: _searchCtrl.text, category: _category);
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(e.toString())));
      }
    }
  }

  Future<void> _confirmDelete(SessionSummary item) async {
    final s = widget.appState.strings;
    final ok = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: Text(s.deleteConfirmTitle),
        content: Text(s.deleteConfirmBody),
        actions: [
          TextButton(onPressed: () => Navigator.of(ctx).pop(false), child: Text(s.cancel)),
          FilledButton(
            style: FilledButton.styleFrom(backgroundColor: SedaColors.recordRed),
            onPressed: () => Navigator.of(ctx).pop(true),
            child: Text(s.delete),
          ),
        ],
      ),
    );
    if (ok == true) {
      await widget.appState.deleteSession(item.id);
    }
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
        final inkColor = isDark ? SedaColors.darkInk : SedaColors.inkPrimary;
        final mutedColor = isDark ? SedaColors.darkInkMuted : SedaColors.inkMuted;
        final sessions = widget.appState.sessions;

        return Directionality(
          textDirection: widget.appState.uiDirection,
          child: Scaffold(
            body: SafeArea(
              child: Stack(
                children: [
                  RefreshIndicator(
                    onRefresh: () => widget.appState.loadSessions(q: _searchCtrl.text, category: _category),
                    child: ListView(
                      padding: const EdgeInsets.fromLTRB(20, 18, 20, 124),
                      children: [
                        // Editorial Header (inspired by Dribbble 25051073 & 25640472, NO retro)
                        Row(
                          crossAxisAlignment: CrossAxisAlignment.center,
                          children: [
                            Expanded(
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  Text(
                                    s.appName,
                                    style: TextStyle(
                                      fontSize: 30,
                                      fontWeight: FontWeight.w800,
                                      color: inkColor,
                                      letterSpacing: -0.4,
                                    ),
                                  ),
                                  const SizedBox(height: 2),
                                  Row(
                                    children: [
                                      Container(
                                        width: 8,
                                        height: 8,
                                        decoration: BoxDecoration(
                                          shape: BoxShape.circle,
                                          color: widget.appState.engineReady
                                              ? SedaColors.successSage
                                              : const Color(0xFFB7791F),
                                        ),
                                      ),
                                      const SizedBox(width: 6),
                                      Flexible(
                                        child: Text(
                                          widget.appState.engineReady
                                              ? (widget.appState.health?.neuralDiarization == true
                                                  ? s.neuralBadge
                                                  : s.engineReady)
                                              : s.engineConnecting,
                                          style: TextStyle(
                                            fontSize: 12,
                                            fontWeight: FontWeight.w600,
                                            color: mutedColor,
                                          ),
                                          overflow: TextOverflow.ellipsis,
                                        ),
                                      ),
                                    ],
                                  ),
                                ],
                              ),
                            ),
                            IconButton.filledTonal(
                              style: IconButton.styleFrom(
                                backgroundColor: cardColor,
                                side: BorderSide(color: borderColor),
                              ),
                              tooltip: s.switchTheme,
                              onPressed: () {
                                widget.appState.setThemeMode(isDark ? ThemeMode.light : ThemeMode.dark);
                              },
                              icon: Icon(
                                isDark ? PhosphorIconsRegular.sun : PhosphorIconsRegular.moon,
                                color: inkColor,
                                size: 21,
                              ),
                            ),
                            const SizedBox(width: 6),
                            IconButton.filledTonal(
                              style: IconButton.styleFrom(
                                backgroundColor: cardColor,
                                side: BorderSide(color: borderColor),
                              ),
                              tooltip: s.voiceprintsTitle,
                              onPressed: () {
                                Navigator.of(context).push(
                                  MaterialPageRoute(
                                    builder: (_) => VoiceprintsScreen(appState: widget.appState),
                                  ),
                                );
                              },
                              icon: Icon(PhosphorIconsRegular.fingerprint, color: inkColor, size: 21),
                            ),
                            const SizedBox(width: 6),
                            IconButton.filledTonal(
                              style: IconButton.styleFrom(
                                backgroundColor: cardColor,
                                side: BorderSide(color: borderColor),
                              ),
                              tooltip: s.settingsTitle,
                              onPressed: () {
                                Navigator.of(context).push(
                                  MaterialPageRoute(
                                    builder: (_) => SettingsScreen(appState: widget.appState),
                                  ),
                                );
                              },
                              icon: Icon(PhosphorIconsRegular.gearSix, color: inkColor, size: 21),
                            ),
                          ],
                        ),
                        const SizedBox(height: 18),

                        // Search bar
                        TextField(
                          controller: _searchCtrl,
                          textDirection: detectScriptDirection(_searchCtrl.text),
                          onChanged: (v) => widget.appState.loadSessions(q: v, category: _category),
                          decoration: InputDecoration(
                            hintText: s.searchHint,
                            prefixIcon: Icon(PhosphorIconsRegular.magnifyingGlass, color: mutedColor, size: 20),
                            fillColor: cardColor,
                          ),
                        ),
                        const SizedBox(height: 12),

                        // Category Filter Chips
                        SingleChildScrollView(
                          scrollDirection: Axis.horizontal,
                          child: Row(
                            children: [
                              for (final cat in ['all', 'meeting', 'class', 'interview', 'note'])
                                Padding(
                                  padding: const EdgeInsetsDirectional.only(end: 8),
                                  child: ChoiceChip(
                                    label: Text(_catLabel(s, cat)),
                                    selected: _category == cat,
                                    onSelected: (_) {
                                      setState(() => _category = cat);
                                      widget.appState.loadSessions(q: _searchCtrl.text, category: cat);
                                    },
                                    shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(14)),
                                  ),
                                ),
                            ],
                          ),
                        ),
                        const SizedBox(height: 16),

                        // Quick Multi-Speaker Demo Banner (subtle pastel highlight card)
                        InkWell(
                          borderRadius: BorderRadius.circular(22),
                          onTap: _busyDemo ? null : _runDemo,
                          child: Container(
                            padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 14),
                            decoration: BoxDecoration(
                              color: isDark ? SedaColors.highlightButterDark : SedaColors.highlightButter,
                              borderRadius: BorderRadius.circular(22),
                            ),
                            child: Row(
                              children: [
                                Icon(
                                  PhosphorIconsFill.sparkle,
                                  size: 22,
                                  color: isDark ? SedaColors.darkInk : SedaColors.inkPrimary,
                                ),
                                const SizedBox(width: 12),
                                Expanded(
                                  child: Text(
                                    s.tryDemo,
                                    style: TextStyle(
                                      fontSize: 14.5,
                                      fontWeight: FontWeight.w800,
                                      color: isDark ? SedaColors.darkInk : SedaColors.inkPrimary,
                                    ),
                                  ),
                                ),
                                if (_busyDemo)
                                  const SizedBox(width: 18, height: 18, child: CircularProgressIndicator(strokeWidth: 2))
                                else
                                  Icon(
                                    widget.appState.isFa
                                        ? PhosphorIconsBold.arrowLeft
                                        : PhosphorIconsBold.arrowRight,
                                    size: 18,
                                    color: isDark ? SedaColors.darkInk : SedaColors.inkPrimary,
                                  ),
                              ],
                            ),
                          ),
                        ),
                        const SizedBox(height: 16),

                        // Sessions Feed
                        if (sessions.isEmpty)
                          Container(
                            padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 44),
                            decoration: BoxDecoration(
                              color: cardColor,
                              borderRadius: BorderRadius.circular(28),
                              border: Border.all(color: borderColor),
                            ),
                            child: Column(
                              children: [
                                Container(
                                  width: 60,
                                  height: 60,
                                  decoration: BoxDecoration(
                                    color: isDark ? SedaColors.darkElevated : SedaColors.paperLinen,
                                    shape: BoxShape.circle,
                                  ),
                                  child: Icon(PhosphorIconsRegular.waveform, size: 28, color: mutedColor),
                                ),
                                const SizedBox(height: 16),
                                Text(
                                  s.emptyTitle,
                                  style: const TextStyle(fontSize: 17, fontWeight: FontWeight.w800),
                                ),
                                const SizedBox(height: 6),
                                Text(
                                  s.emptyDesc,
                                  textAlign: TextAlign.center,
                                  style: TextStyle(fontSize: 13.5, color: mutedColor, height: 1.6),
                                ),
                              ],
                            ),
                          )
                        else
                          for (final item in sessions)
                            Container(
                              margin: const EdgeInsets.only(bottom: 12),
                              decoration: BoxDecoration(
                                color: cardColor,
                                borderRadius: BorderRadius.circular(24),
                                border: Border.all(color: borderColor),
                              ),
                              child: InkWell(
                                borderRadius: BorderRadius.circular(24),
                                onTap: () async {
                                  await Navigator.of(context).push(
                                    MaterialPageRoute(
                                      builder: (_) => SessionDetailScreen(
                                        appState: widget.appState,
                                        sessionId: item.id,
                                      ),
                                    ),
                                  );
                                  await widget.appState.loadSessions(
                                    q: _searchCtrl.text,
                                    category: _category,
                                  );
                                },
                                child: Padding(
                                  padding: const EdgeInsets.all(18),
                                  child: Column(
                                    crossAxisAlignment: CrossAxisAlignment.stretch,
                                    children: [
                                      Row(
                                        children: [
                                          Container(
                                            padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
                                            decoration: BoxDecoration(
                                              color: isDark ? SedaColors.darkElevated : SedaColors.paperLinen,
                                              borderRadius: BorderRadius.circular(10),
                                            ),
                                            child: Text(
                                              _catLabel(s, item.category),
                                              style: TextStyle(
                                                fontSize: 11.5,
                                                fontWeight: FontWeight.w700,
                                                color: inkColor,
                                              ),
                                            ),
                                          ),
                                          const SizedBox(width: 8),
                                          Directionality(
                                            textDirection: TextDirection.ltr,
                                            child: Text(
                                              formatTime(item.durationSec),
                                              style: TextStyle(
                                                fontSize: 12,
                                                fontWeight: FontWeight.w600,
                                                color: mutedColor,
                                                fontFeatures: const [FontFeature.tabularFigures()],
                                              ),
                                            ),
                                          ),
                                          const Spacer(),
                                          IconButton(
                                            visualDensity: VisualDensity.compact,
                                            icon: Icon(PhosphorIconsRegular.trash, size: 17, color: mutedColor),
                                            onPressed: () => _confirmDelete(item),
                                          ),
                                        ],
                                      ),
                                      const SizedBox(height: 6),
                                      Text(
                                        item.title,
                                        textDirection: detectScriptDirection(item.title),
                                        textAlign: detectScriptAlign(item.title),
                                        style: const TextStyle(fontSize: 17, fontWeight: FontWeight.w800),
                                      ),
                                      if (item.snippet.isNotEmpty) ...[
                                        const SizedBox(height: 6),
                                        Text(
                                          item.snippet,
                                          maxLines: 2,
                                          overflow: TextOverflow.ellipsis,
                                          textDirection: detectScriptDirection(item.snippet),
                                          textAlign: detectScriptAlign(item.snippet),
                                          style: TextStyle(fontSize: 13.5, color: mutedColor, height: 1.55),
                                        ),
                                      ],
                                      const SizedBox(height: 12),
                                      Row(
                                        children: [
                                          for (var i = 0; i < item.speakerColors.length && i < 4; i++)
                                            Container(
                                              width: 11,
                                              height: 11,
                                              margin: const EdgeInsetsDirectional.only(end: 4),
                                              decoration: BoxDecoration(
                                                color: parseSpeakerAccent(item.speakerColors[i], i),
                                                shape: BoxShape.circle,
                                              ),
                                            ),
                                            const SizedBox(width: 6),
                                            if (item.status == 'processing' || item.status == 'queued')
                                              Row(
                                                mainAxisSize: MainAxisSize.min,
                                                children: [
                                                  const SizedBox(
                                                    width: 12,
                                                    height: 12,
                                                    child: CircularProgressIndicator(strokeWidth: 2),
                                                  ),
                                                  const SizedBox(width: 6),
                                                  Text(
                                                    s.processingBadge,
                                                    style: const TextStyle(
                                                      fontSize: 12,
                                                      fontWeight: FontWeight.w700,
                                                      color: Color(0xFFB7791F),
                                                    ),
                                                  ),
                                                ],
                                              )
                                            else
                                              Text(
                                                '${item.speakerCount} ${s.speakersLabel} · ${item.segmentCount} ${s.turnsLabel}',
                                                style: TextStyle(
                                                  fontSize: 12,
                                                  fontWeight: FontWeight.w600,
                                                  color: mutedColor,
                                                ),
                                              ),
                                        ],
                                      ),
                                    ],
                                  ),
                                ),
                              ),
                            ),
                      ],
                    ),
                  ),

                  // Prominent Floating Editorial Bottom Record + Import Dock
                  PositionedDirectional(
                    start: 20,
                    end: 20,
                    bottom: 20,
                    child: Container(
                      padding: const EdgeInsets.all(8),
                      decoration: BoxDecoration(
                        color: cardColor,
                        borderRadius: BorderRadius.circular(28),
                        border: Border.all(color: borderColor),
                        boxShadow: [
                          BoxShadow(
                            color: Colors.black.withValues(alpha: isDark ? 0.35 : 0.08),
                            blurRadius: 24,
                            offset: const Offset(0, 10),
                          ),
                        ],
                      ),
                      child: Row(
                        children: [
                          Expanded(
                            child: SizedBox(
                              height: 54,
                              child: FilledButton.icon(
                                style: FilledButton.styleFrom(
                                  backgroundColor: SedaColors.recordRed,
                                  foregroundColor: Colors.white,
                                  shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(22)),
                                ),
                                onPressed: () async {
                                  await Navigator.of(context).push(
                                    MaterialPageRoute(
                                      builder: (_) => RecordingScreen(appState: widget.appState),
                                    ),
                                  );
                                  await widget.appState.loadSessions(
                                    q: _searchCtrl.text,
                                    category: _category,
                                  );
                                },
                                icon: const Icon(PhosphorIconsFill.microphone, size: 22),
                                label: Text(
                                  s.startRecord,
                                  style: const TextStyle(fontSize: 16, fontWeight: FontWeight.w800),
                                ),
                              ),
                            ),
                          ),
                          const SizedBox(width: 8),
                          SizedBox(
                            height: 54,
                            child: FilledButton.tonalIcon(
                              style: FilledButton.styleFrom(
                                backgroundColor: isDark ? SedaColors.darkElevated : SedaColors.paperLinen,
                                foregroundColor: inkColor,
                                shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(22)),
                              ),
                              onPressed: _importAudioFile,
                              icon: const Icon(PhosphorIconsRegular.uploadSimple, size: 20),
                              label: Text(
                                s.importFile,
                                style: const TextStyle(fontSize: 14, fontWeight: FontWeight.w700),
                              ),
                            ),
                          ),
                        ],
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
        );
      },
    );
  }
}
