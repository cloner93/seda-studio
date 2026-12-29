import 'dart:async';
import 'package:audioplayers/audioplayers.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:phosphoricons_flutter/phosphoricons_flutter.dart';
import 'package:share_plus/share_plus.dart';
import '../core/bidi_utils.dart';
import '../core/theme.dart';
import '../models/models.dart';
import '../services/app_state.dart';
import '../widgets/speaker_waveform_scrubber.dart';

class SessionDetailScreen extends StatefulWidget {
  final AppState appState;
  final String sessionId;

  const SessionDetailScreen({
    super.key,
    required this.appState,
    required this.sessionId,
  });

  @override
  State<SessionDetailScreen> createState() => _SessionDetailScreenState();
}

class _SessionDetailScreenState extends State<SessionDetailScreen> {
  final AudioPlayer _player = AudioPlayer();
  final TextEditingController _searchCtrl = TextEditingController();
  SessionDetail? _session;
  bool _loading = true;
  String? _speakerFilter; // null = all
  bool _highlightsOnly = false;
  bool _showSearch = false;
  String _searchQuery = '';
  Timer? _pollTimer;

  bool _isPlaying = false;
  double _currentTime = 0;
  double _duration = 0;
  double _playbackRate = 1.0;

  @override
  void initState() {
    super.initState();
    _player.onPlayerStateChanged.listen((st) {
      if (mounted) setState(() => _isPlaying = st == PlayerState.playing);
    });
    _player.onPositionChanged.listen((pos) {
      if (mounted) setState(() => _currentTime = pos.inMilliseconds / 1000.0);
    });
    _player.onDurationChanged.listen((dur) {
      if (mounted) setState(() => _duration = dur.inMilliseconds / 1000.0);
    });
    _player.onPlayerComplete.listen((_) {
      if (mounted) {
        setState(() {
          _isPlaying = false;
          _currentTime = 0;
        });
      }
    });
    _load();
  }

  @override
  void dispose() {
    _pollTimer?.cancel();
    _searchCtrl.dispose();
    _player.dispose();
    super.dispose();
  }

  Future<void> _openReassignSpeakerSheet(SessionDetail detail, TranscriptSegment seg) async {
    final s = widget.appState.strings;
    final isDark = Theme.of(context).brightness == Brightness.dark;
    await showModalBottomSheet<void>(
      context: context,
      showDragHandle: true,
      builder: (ctx) => Directionality(
        textDirection: widget.appState.uiDirection,
        child: SafeArea(
          child: Padding(
            padding: const EdgeInsets.fromLTRB(20, 4, 20, 20),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Text(s.reassignSpeaker, style: const TextStyle(fontSize: 17, fontWeight: FontWeight.w800)),
                const SizedBox(height: 12),
                for (var i = 0; i < detail.speakers.length; i++)
                  Builder(builder: (_) {
                    final sp = detail.speakers[i];
                    final accent = parseSpeakerAccent(sp.color, i);
                    final isCurrent = sp.id == seg.speakerId;
                    return ListTile(
                      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(14)),
                      tileColor: isCurrent ? speakerPastelForIndex(i, isDark) : null,
                      leading: CircleAvatar(backgroundColor: accent, radius: 10),
                      title: Text(sp.displayName, style: const TextStyle(fontWeight: FontWeight.w700)),
                      trailing: isCurrent
                          ? Icon(PhosphorIconsFill.checkCircle, color: accent, size: 20)
                          : null,
                      onTap: () async {
                        Navigator.of(ctx).pop();
                        if (isCurrent) return;
                        final next = await widget.appState.api.updateSegment(
                          detail.id,
                          seg.id,
                          speakerId: sp.id,
                        );
                        if (mounted) setState(() => _session = next);
                      },
                    );
                  }),
              ],
            ),
          ),
        ),
      ),
    );
  }

  Future<void> _load() async {
    try {
      final d = await widget.appState.api.getSession(widget.sessionId);
      if (!mounted) return;
      final wasReady = _session?.status == 'completed';
      setState(() {
        _session = d;
        _loading = false;
        if (_duration == 0) _duration = d.durationSec;
      });
      if (d.status == 'completed' && !wasReady && d.audioUrl != null) {
        try {
          await _player.setSourceUrl(widget.appState.api.absoluteAudioUrl(d.audioUrl));
        } catch (_) {}
      }
      if (d.status == 'queued' || d.status == 'processing') {
        _pollTimer?.cancel();
        _pollTimer = Timer(const Duration(milliseconds: 900), _load);
      }
    } catch (_) {
      if (mounted) setState(() => _loading = false);
    }
  }

  Future<void> _togglePlay() async {
    if (_isPlaying) {
      await _player.pause();
    } else {
      await _player.resume();
    }
  }

  Future<void> _seek(double sec, {bool autoPlay = false}) async {
    final safe = sec.clamp(0.0, _duration > 0 ? _duration : sec);
    await _player.seek(Duration(milliseconds: (safe * 1000).round()));
    if (mounted) setState(() => _currentTime = safe);
    if (autoPlay && !_isPlaying) {
      await _player.resume();
    }
  }

  Future<void> _setRate(double rate) async {
    setState(() => _playbackRate = rate);
    await _player.setPlaybackRate(rate);
  }

  void _showToast(String msg) {
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(content: Text(msg), behavior: SnackBarBehavior.floating),
    );
  }

  Future<void> _editSegmentSheet(TranscriptSegment seg) async {
    final s = widget.appState.strings;
    final ctrl = TextEditingController(text: seg.text);
    final noteCtrl = TextEditingController(text: seg.note);
    String selectedSpk = seg.speakerId;

    await showModalBottomSheet(
      context: context,
      isScrollControlled: true,
      backgroundColor: Theme.of(context).cardTheme.color,
      shape: const RoundedRectangleBorder(
        borderRadius: BorderRadius.vertical(top: Radius.circular(28)),
      ),
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, setModal) => Padding(
          padding: EdgeInsets.fromLTRB(20, 20, 20, MediaQuery.of(ctx).viewInsets.bottom + 24),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(s.editSegment, style: const TextStyle(fontSize: 17, fontWeight: FontWeight.w800)),
              const SizedBox(height: 12),
              DropdownButtonFormField<String>(
                initialValue: selectedSpk,
                decoration: InputDecoration(labelText: s.manageSpeakers),
                items: _session!.speakers
                    .map((sp) => DropdownMenuItem(value: sp.id, child: Text(sp.displayName)))
                    .toList(),
                onChanged: (v) => setModal(() => selectedSpk = v ?? selectedSpk),
              ),
              const SizedBox(height: 12),
              TextField(
                controller: ctrl,
                maxLines: 4,
                textDirection: detectScriptDirection(ctrl.text),
                textAlign: detectScriptAlign(ctrl.text),
                style: const TextStyle(fontSize: 15, height: 1.6),
              ),
              const SizedBox(height: 10),
              TextField(
                controller: noteCtrl,
                textDirection: detectScriptDirection(noteCtrl.text),
                decoration: InputDecoration(hintText: s.noteHint),
              ),
              const SizedBox(height: 14),
              FilledButton(
                style: FilledButton.styleFrom(
                  padding: const EdgeInsets.symmetric(vertical: 14),
                  shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
                ),
                onPressed: () async {
                  final updated = await widget.appState.api.updateSegment(
                    _session!.id,
                    seg.id,
                    text: ctrl.text.trim(),
                    speakerId: selectedSpk,
                    note: noteCtrl.text.trim(),
                  );
                  if (mounted) setState(() => _session = updated);
                  if (ctx.mounted) Navigator.of(ctx).pop();
                },
                child: Text(s.save, style: const TextStyle(fontWeight: FontWeight.w700)),
              ),
            ],
          ),
        ),
      ),
    );
  }

  void _openSpeakerManager() {
    final s = widget.appState.strings;
    final detail = _session!;
    final ctrls = {for (final sp in detail.speakers) sp.id: TextEditingController(text: sp.displayName)};
    String mergeSrc = detail.speakers.length > 1 ? detail.speakers[1].id : '';
    String mergeTgt = detail.speakers.isNotEmpty ? detail.speakers[0].id : '';

    showModalBottomSheet(
      context: context,
      isScrollControlled: true,
      backgroundColor: Theme.of(context).cardTheme.color,
      shape: const RoundedRectangleBorder(
        borderRadius: BorderRadius.vertical(top: Radius.circular(28)),
      ),
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, setModal) => DraggableScrollableSheet(
          expand: false,
          initialChildSize: 0.72,
          maxChildSize: 0.92,
          builder: (_, scrollCtrl) => ListView(
            controller: scrollCtrl,
            padding: const EdgeInsets.all(20),
            children: [
              Text(s.manageSpeakers, style: const TextStyle(fontSize: 18, fontWeight: FontWeight.w800)),
              const SizedBox(height: 14),
              for (var i = 0; i < detail.speakers.length; i++) ...[
                Builder(builder: (_) {
                  final sp = detail.speakers[i];
                  final accent = parseSpeakerAccent(sp.color, i);
                  return Container(
                    margin: const EdgeInsets.only(bottom: 12),
                    padding: const EdgeInsets.all(14),
                    decoration: BoxDecoration(
                      color: speakerPastelForIndex(i, Theme.of(context).brightness == Brightness.dark),
                      borderRadius: BorderRadius.circular(20),
                    ),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Row(
                          children: [
                            Container(
                              width: 12,
                              height: 12,
                              decoration: BoxDecoration(color: accent, shape: BoxShape.circle),
                            ),
                            const SizedBox(width: 8),
                            Expanded(
                              child: TextField(
                                controller: ctrls[sp.id],
                                decoration: InputDecoration(
                                  fillColor: Theme.of(context).cardTheme.color,
                                  contentPadding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
                                ),
                              ),
                            ),
                            const SizedBox(width: 8),
                            FilledButton(
                              onPressed: () async {
                                final next = await widget.appState.api.updateSpeaker(
                                  detail.id,
                                  sp.id,
                                  displayName: ctrls[sp.id]!.text.trim(),
                                );
                                if (mounted) setState(() => _session = next);
                                _showToast(s.savedToast);
                              },
                              child: Text(s.save),
                            ),
                          ],
                        ),
                        const SizedBox(height: 8),
                        Align(
                          alignment: AlignmentDirectional.centerEnd,
                          child: TextButton.icon(
                            onPressed: () async {
                              await widget.appState.api.enrollSpeaker(
                                detail.id,
                                sp.id,
                                ctrls[sp.id]!.text.trim(),
                                '',
                                sp.color,
                              );
                              _showToast(s.voiceprintSaved);
                            },
                            icon: Icon(PhosphorIconsRegular.fingerprint, size: 16, color: accent),
                            label: Text(s.saveVoiceprint, style: TextStyle(color: accent, fontWeight: FontWeight.w700)),
                          ),
                        ),
                      ],
                    ),
                  );
                }),
              ],
              if (detail.speakers.length >= 2) ...[
                const SizedBox(height: 8),
                const Divider(),
                const SizedBox(height: 8),
                Text(s.mergeSpeakers, style: const TextStyle(fontSize: 15, fontWeight: FontWeight.w800)),
                const SizedBox(height: 10),
                Row(
                  children: [
                    Expanded(
                      child: DropdownButtonFormField<String>(
                        initialValue: mergeSrc,
                        decoration: InputDecoration(labelText: s.mergeFrom),
                        items: detail.speakers
                            .map((sp) => DropdownMenuItem(value: sp.id, child: Text(sp.displayName)))
                            .toList(),
                        onChanged: (v) => setModal(() => mergeSrc = v ?? mergeSrc),
                      ),
                    ),
                    const SizedBox(width: 8),
                    Expanded(
                      child: DropdownButtonFormField<String>(
                        initialValue: mergeTgt,
                        decoration: InputDecoration(labelText: s.mergeInto),
                        items: detail.speakers
                            .map((sp) => DropdownMenuItem(value: sp.id, child: Text(sp.displayName)))
                            .toList(),
                        onChanged: (v) => setModal(() => mergeTgt = v ?? mergeTgt),
                      ),
                    ),
                  ],
                ),
                const SizedBox(height: 10),
                FilledButton(
                  onPressed: mergeSrc == mergeTgt
                      ? null
                      : () async {
                          final next = await widget.appState.api.mergeSpeakers(detail.id, mergeSrc, mergeTgt);
                          if (mounted) {
                            setState(() {
                              _session = next;
                              _speakerFilter = null;
                            });
                          }
                          if (ctx.mounted) Navigator.of(ctx).pop();
                        },
                  child: Text(s.mergeBtn),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }

  void _openRediarizeSheet() {
    final s = widget.appState.strings;
    int? count;
    double sens = 0.5;
    showModalBottomSheet(
      context: context,
      backgroundColor: Theme.of(context).cardTheme.color,
      shape: const RoundedRectangleBorder(
        borderRadius: BorderRadius.vertical(top: Radius.circular(28)),
      ),
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, setModal) => Padding(
          padding: const EdgeInsets.all(22),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(s.rediarize, style: const TextStyle(fontSize: 18, fontWeight: FontWeight.w800)),
              const SizedBox(height: 14),
              DropdownButtonFormField<int?>(
                initialValue: count,
                decoration: InputDecoration(labelText: s.speakerCount),
                items: [
                  DropdownMenuItem<int?>(value: null, child: Text(s.autoDetect)),
                  for (final n in [1, 2, 3, 4, 5, 6, 8])
                    DropdownMenuItem<int?>(value: n, child: Text('$n')),
                ],
                onChanged: (v) => setModal(() => count = v),
              ),
              const SizedBox(height: 14),
              Text('${s.sensitivity}: ${(sens * 100).round()}%', style: const TextStyle(fontWeight: FontWeight.w700)),
              Slider(
                value: sens,
                min: 0.15,
                max: 0.85,
                divisions: 14,
                onChanged: (v) => setModal(() => sens = v),
              ),
              const SizedBox(height: 10),
              FilledButton(
                style: FilledButton.styleFrom(padding: const EdgeInsets.symmetric(vertical: 14)),
                onPressed: () async {
                  Navigator.of(ctx).pop();
                  final next = await widget.appState.api.rediarize(
                    _session!.id,
                    numSpeakers: count,
                    sensitivity: sens,
                  );
                  if (mounted) {
                    setState(() {
                      _session = next;
                      _speakerFilter = null;
                    });
                    _pollTimer?.cancel();
                    _pollTimer = Timer(const Duration(milliseconds: 700), _load);
                  }
                },
                child: Text(s.runRediarize, style: const TextStyle(fontWeight: FontWeight.w700)),
              ),
            ],
          ),
        ),
      ),
    );
  }

  void _openInsightsSheet() {
    final s = widget.appState.strings;
    final detail = _session!;
    final ins = detail.insights;
    final isDark = Theme.of(context).brightness == Brightness.dark;

    showModalBottomSheet(
      context: context,
      isScrollControlled: true,
      backgroundColor: Theme.of(context).cardTheme.color,
      shape: const RoundedRectangleBorder(
        borderRadius: BorderRadius.vertical(top: Radius.circular(28)),
      ),
      builder: (ctx) => DraggableScrollableSheet(
        expand: false,
        initialChildSize: 0.72,
        maxChildSize: 0.92,
        builder: (_, scrollCtrl) => ListView(
          controller: scrollCtrl,
          padding: const EdgeInsets.all(20),
          children: [
            Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                Text(s.talkShare, style: const TextStyle(fontSize: 18, fontWeight: FontWeight.w800)),
                if (ins.totalMs != null)
                  Container(
                    padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
                    decoration: BoxDecoration(
                      color: SedaColors.successSage.withValues(alpha: 0.14),
                      borderRadius: BorderRadius.circular(10),
                    ),
                    child: Directionality(
                      textDirection: TextDirection.ltr,
                      child: Text(
                        'Rust · ${(ins.totalMs! / 1000).toStringAsFixed(2)}s',
                        style: const TextStyle(
                          fontSize: 11,
                          fontWeight: FontWeight.w700,
                          color: SedaColors.successSage,
                        ),
                      ),
                    ),
                  ),
              ],
            ),
            const SizedBox(height: 14),
            for (var i = 0; i < detail.speakers.length; i++) ...[
              Builder(builder: (_) {
                final sp = detail.speakers[i];
                final pct = (sp.talkRatio * 100).round();
                final accent = parseSpeakerAccent(sp.color, i);
                return Padding(
                  padding: const EdgeInsets.only(bottom: 12),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Row(
                        mainAxisAlignment: MainAxisAlignment.spaceBetween,
                        children: [
                          Text(sp.displayName, style: TextStyle(fontWeight: FontWeight.w700, color: accent)),
                          Text('${sp.wordCount} ${s.words}  ·  $pct%', style: const TextStyle(fontSize: 12)),
                        ],
                      ),
                      const SizedBox(height: 6),
                      ClipRRect(
                        borderRadius: BorderRadius.circular(999),
                        child: LinearProgressIndicator(
                          value: sp.talkRatio.clamp(0.04, 1.0),
                          minHeight: 8,
                          color: accent,
                          backgroundColor: isDark ? SedaColors.darkElevated : SedaColors.paperLinen,
                        ),
                      ),
                    ],
                  ),
                );
              }),
            ],
            if (ins.summaryBullets.isNotEmpty) ...[
              const SizedBox(height: 12),
              Text(s.summary, style: const TextStyle(fontSize: 16, fontWeight: FontWeight.w800)),
              const SizedBox(height: 8),
              for (final b in ins.summaryBullets)
                Container(
                  margin: const EdgeInsets.only(bottom: 8),
                  padding: const EdgeInsets.all(12),
                  decoration: BoxDecoration(
                    color: isDark ? SedaColors.darkElevated : SedaColors.paperLinen,
                    borderRadius: BorderRadius.circular(14),
                  ),
                  child: Text(
                    b,
                    textDirection: detectScriptDirection(b),
                    textAlign: detectScriptAlign(b),
                    style: const TextStyle(height: 1.6),
                  ),
                ),
            ],
            if (ins.actionItems.isNotEmpty) ...[
              const SizedBox(height: 12),
              Text(s.actions, style: const TextStyle(fontSize: 16, fontWeight: FontWeight.w800)),
              const SizedBox(height: 8),
              for (final item in ins.actionItems)
                Container(
                  margin: const EdgeInsets.only(bottom: 8),
                  padding: const EdgeInsets.all(12),
                  decoration: BoxDecoration(
                    color: isDark ? const Color(0xFF1A332A) : const Color(0xFFDFF3EA),
                    borderRadius: BorderRadius.circular(14),
                  ),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Text(
                        '${item.speakerName} · ${formatTime(item.startSec)}',
                        style: const TextStyle(fontSize: 11, fontWeight: FontWeight.w700),
                      ),
                      const SizedBox(height: 4),
                      Text(
                        item.text,
                        textDirection: detectScriptDirection(item.text),
                        textAlign: detectScriptAlign(item.text),
                        style: const TextStyle(height: 1.55),
                      ),
                    ],
                  ),
                ),
            ],
            if (ins.keywords.isNotEmpty) ...[
              const SizedBox(height: 12),
              Text(s.keywords, style: const TextStyle(fontSize: 16, fontWeight: FontWeight.w800)),
              const SizedBox(height: 8),
              Wrap(
                spacing: 6,
                runSpacing: 6,
                children: ins.keywords
                    .map((k) => Chip(
                          label: Text('#$k'),
                          visualDensity: VisualDensity.compact,
                        ))
                    .toList(),
              ),
            ],
          ],
        ),
      ),
    );
  }

  Future<void> _openExportSheet() async {
    final s = widget.appState.strings;
    String fmt = 'md';
    String preview = await widget.appState.api.exportSession(_session!.id, fmt);
    if (!mounted) return;

    await showModalBottomSheet(
      context: context,
      isScrollControlled: true,
      backgroundColor: Theme.of(context).cardTheme.color,
      shape: const RoundedRectangleBorder(
        borderRadius: BorderRadius.vertical(top: Radius.circular(28)),
      ),
      builder: (ctx) => StatefulBuilder(
        builder: (ctx, setModal) => Padding(
          padding: const EdgeInsets.all(20),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(s.exportTitle, style: const TextStyle(fontSize: 18, fontWeight: FontWeight.w800)),
              const SizedBox(height: 12),
              SingleChildScrollView(
                scrollDirection: Axis.horizontal,
                child: Row(
                  children: ['md', 'txt', 'srt', 'json'].map((f) {
                    return Padding(
                      padding: const EdgeInsetsDirectional.only(end: 8),
                      child: ChoiceChip(
                        label: Text(f.toUpperCase()),
                        selected: fmt == f,
                        onSelected: (_) async {
                          final text = await widget.appState.api.exportSession(_session!.id, f);
                          setModal(() {
                            fmt = f;
                            preview = text;
                          });
                        },
                      ),
                    );
                  }).toList(),
                ),
              ),
              const SizedBox(height: 12),
              Container(
                height: 220,
                padding: const EdgeInsets.all(14),
                decoration: BoxDecoration(
                  color: Theme.of(context).scaffoldBackgroundColor,
                  borderRadius: BorderRadius.circular(18),
                ),
                child: SingleChildScrollView(
                  child: SelectableText(
                    preview,
                    textDirection: detectScriptDirection(preview),
                    style: const TextStyle(fontSize: 12.5, height: 1.55),
                  ),
                ),
              ),
              const SizedBox(height: 14),
              Row(
                children: [
                  Expanded(
                    child: OutlinedButton.icon(
                      onPressed: () async {
                        await Clipboard.setData(ClipboardData(text: preview));
                        _showToast(s.copied);
                      },
                      icon: const Icon(PhosphorIconsRegular.copy, size: 18),
                      label: Text(s.copy),
                    ),
                  ),
                  const SizedBox(width: 10),
                  Expanded(
                    child: FilledButton.icon(
                      onPressed: () async {
                        await SharePlus.instance.share(
                          ShareParams(text: preview, subject: _session!.title),
                        );
                      },
                      icon: const Icon(PhosphorIconsRegular.shareNetwork, size: 18),
                      label: Text(s.share),
                    ),
                  ),
                ],
              ),
            ],
          ),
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
    final mutedColor = isDark ? SedaColors.darkInkMuted : SedaColors.inkMuted;

    if (_loading) {
      return const Scaffold(body: Center(child: CircularProgressIndicator()));
    }
    final detail = _session;
    if (detail == null) {
      return Scaffold(appBar: AppBar(), body: Center(child: Text(s.noMatches)));
    }

    if (detail.status != 'completed') {
      final isFailed = detail.status == 'failed';
      return Directionality(
        textDirection: widget.appState.uiDirection,
        child: Scaffold(
          appBar: AppBar(title: Text(detail.title)),
          body: Center(
            child: Padding(
              padding: const EdgeInsets.all(28),
              child: Container(
                padding: const EdgeInsets.all(28),
                decoration: BoxDecoration(
                  color: cardColor,
                  borderRadius: BorderRadius.circular(28),
                  border: Border.all(color: borderColor),
                ),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    if (isFailed)
                      const Icon(PhosphorIconsFill.warningCircle, size: 48, color: SedaColors.recordRed)
                    else
                      const SizedBox(width: 44, height: 44, child: CircularProgressIndicator(strokeWidth: 3.5)),
                    const SizedBox(height: 18),
                    Text(
                      isFailed ? s.statusLabel('failed') : s.processingTitle,
                      textAlign: TextAlign.center,
                      style: const TextStyle(fontSize: 18, fontWeight: FontWeight.w800),
                    ),
                    const SizedBox(height: 12),
                    ClipRRect(
                      borderRadius: BorderRadius.circular(999),
                      child: LinearProgressIndicator(
                        value: (detail.progress / 100).clamp(0.05, 1.0),
                        minHeight: 8,
                        color: isFailed ? SedaColors.recordRed : null,
                      ),
                    ),
                    const SizedBox(height: 10),
                    Text(
                      detail.statusMessage,
                      textAlign: TextAlign.center,
                      style: TextStyle(fontSize: 13, color: mutedColor),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      );
    }

    final speakerIndexMap = <String, int>{
      for (var i = 0; i < detail.speakers.length; i++) detail.speakers[i].id: i,
    };

    final q = _searchQuery.trim().toLowerCase();
    final filtered = detail.segments.where((seg) {
      if (_speakerFilter != null && seg.speakerId != _speakerFilter) return false;
      if (_highlightsOnly && !seg.isBookmarked) return false;
      if (q.isNotEmpty) {
        final inText = seg.text.toLowerCase().contains(q);
        final inNote = seg.note.toLowerCase().contains(q);
        if (!inText && !inNote) return false;
      }
      return true;
    }).toList();

    return Directionality(
      textDirection: widget.appState.uiDirection,
      child: Scaffold(
        appBar: AppBar(
          title: Text(
            detail.title,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: const TextStyle(fontWeight: FontWeight.w800, fontSize: 18),
          ),
          actions: [
            IconButton(
              tooltip: s.searchInTranscript,
              icon: Icon(_showSearch ? Icons.close_rounded : PhosphorIconsRegular.magnifyingGlass),
              onPressed: () {
                setState(() {
                  _showSearch = !_showSearch;
                  if (!_showSearch) {
                    _searchCtrl.clear();
                    _searchQuery = '';
                  }
                });
              },
            ),
            IconButton(
              tooltip: s.insights,
              icon: const Icon(PhosphorIconsRegular.chartBar),
              onPressed: _openInsightsSheet,
            ),
            IconButton(
              tooltip: s.exportTitle,
              icon: const Icon(PhosphorIconsRegular.export),
              onPressed: _openExportSheet,
            ),
          ],
        ),
        body: SafeArea(
          child: ListView(
            padding: const EdgeInsets.fromLTRB(16, 6, 16, 96),
            children: [
              // Synchronized speaker-colored waveform scrubber
              SpeakerWaveformScrubber(
                waveform: detail.waveform,
                segments: detail.segments,
                currentTime: _currentTime,
                duration: _duration > 0 ? _duration : detail.durationSec,
                isPlaying: _isPlaying,
                playbackRate: _playbackRate,
                onTogglePlay: _togglePlay,
                onSeek: (sec) => _seek(sec),
                onSkip: (delta) => _seek(_currentTime + delta),
                onRateChange: _setRate,
              ),
              const SizedBox(height: 14),

              // Quick Tool Actions (Manage Speakers + Re-diarize + Highlights filter)
              SingleChildScrollView(
                scrollDirection: Axis.horizontal,
                child: Row(
                  children: [
                    FilterChip(
                      label: Text('${s.allSpeakers} (${detail.speakers.length})'),
                      selected: _speakerFilter == null && !_highlightsOnly,
                      onSelected: (_) => setState(() {
                        _speakerFilter = null;
                        _highlightsOnly = false;
                      }),
                    ),
                    const SizedBox(width: 8),
                    for (var i = 0; i < detail.speakers.length; i++) ...[
                      Builder(builder: (_) {
                        final sp = detail.speakers[i];
                        final accent = parseSpeakerAccent(sp.color, i);
                        final selected = _speakerFilter == sp.id;
                        return Padding(
                          padding: const EdgeInsetsDirectional.only(end: 8),
                          child: FilterChip(
                            avatar: CircleAvatar(backgroundColor: accent, radius: 5),
                            label: Row(
                              mainAxisSize: MainAxisSize.min,
                              children: [
                                Text(sp.displayName),
                                const SizedBox(width: 6),
                                Directionality(
                                  textDirection: TextDirection.ltr,
                                  child: Text(
                                    '${(sp.talkRatio * 100).round()}%',
                                    style: const TextStyle(
                                      fontFeatures: [FontFeature.tabularFigures()],
                                    ),
                                  ),
                                ),
                              ],
                            ),
                            selected: selected,
                            selectedColor: speakerPastelForIndex(i, isDark),
                            onSelected: (_) => setState(() {
                              _speakerFilter = selected ? null : sp.id;
                            }),
                          ),
                        );
                      }),
                    ],
                    FilterChip(
                      avatar: Icon(
                        _highlightsOnly ? PhosphorIconsFill.highlighter : PhosphorIconsRegular.highlighter,
                        size: 15,
                      ),
                      label: Text(s.highlightedOnly),
                      selected: _highlightsOnly,
                      selectedColor: isDark ? SedaColors.highlightButterDark : SedaColors.highlightButter,
                      onSelected: (v) => setState(() => _highlightsOnly = v),
                    ),
                  ],
                ),
              ),
              const SizedBox(height: 10),

              Row(
                children: [
                  Expanded(
                    child: OutlinedButton.icon(
                      style: OutlinedButton.styleFrom(
                        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(14)),
                      ),
                      onPressed: _openSpeakerManager,
                      icon: const Icon(PhosphorIconsRegular.usersThree, size: 17),
                      label: Text(s.manageSpeakers),
                    ),
                  ),
                  const SizedBox(width: 10),
                  Expanded(
                    child: OutlinedButton.icon(
                      style: OutlinedButton.styleFrom(
                        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(14)),
                      ),
                      onPressed: _openRediarizeSheet,
                      icon: const Icon(PhosphorIconsRegular.slidersHorizontal, size: 17),
                      label: Text(s.rediarize),
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 16),

              if (_showSearch) ...[
                TextField(
                  controller: _searchCtrl,
                  autofocus: true,
                  textDirection: detectScriptDirection(_searchQuery),
                  onChanged: (v) => setState(() => _searchQuery = v),
                  decoration: InputDecoration(
                    hintText: s.searchInTranscript,
                    prefixIcon: Icon(PhosphorIconsRegular.magnifyingGlass, color: mutedColor, size: 19),
                    suffixIcon: _searchQuery.isNotEmpty
                        ? IconButton(
                            icon: const Icon(Icons.close_rounded, size: 18),
                            onPressed: () {
                              _searchCtrl.clear();
                              setState(() => _searchQuery = '');
                            },
                          )
                        : null,
                  ),
                ),
                const SizedBox(height: 14),
              ],

              // Editorial Paper Transcript Cards with Pastel Highlighter & True BiDi Fix!
              if (filtered.isEmpty)
                Padding(
                  padding: const EdgeInsets.all(32),
                  child: Center(child: Text(s.noMatches, style: TextStyle(color: mutedColor))),
                )
              else
                for (final seg in filtered) ...[
                  Builder(builder: (_) {
                    final spIdx = speakerIndexMap[seg.speakerId] ?? 0;
                    final accent = parseSpeakerAccent(seg.speakerColor, spIdx);
                    final isActive = _currentTime >= seg.startSec - 0.15 && _currentTime <= seg.endSec + 0.15;
                    final textDir = detectScriptDirection(seg.text);
                    final textAlign = detectScriptAlign(seg.text);
                    final bg = seg.isBookmarked
                        ? (isDark ? SedaColors.highlightButterDark : SedaColors.highlightButter)
                        : cardColor;

                    return Container(
                      margin: const EdgeInsets.only(bottom: 12),
                      padding: const EdgeInsets.fromLTRB(16, 14, 16, 14),
                      decoration: BoxDecoration(
                        color: bg,
                        borderRadius: BorderRadius.circular(22),
                        border: Border.all(
                          color: isActive ? accent : borderColor,
                          width: isActive ? 1.8 : 1,
                        ),
                      ),
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: [
                          Row(
                            children: [
                              InkWell(
                                borderRadius: BorderRadius.circular(10),
                                onTap: () => _openReassignSpeakerSheet(detail, seg),
                                child: Container(
                                  padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
                                  decoration: BoxDecoration(
                                    color: speakerPastelForIndex(spIdx, isDark),
                                    borderRadius: BorderRadius.circular(10),
                                  ),
                                  child: Text(
                                    seg.speakerName,
                                    style: TextStyle(
                                      fontSize: 12,
                                      fontWeight: FontWeight.w800,
                                      color: accent,
                                    ),
                                  ),
                                ),
                              ),
                              const SizedBox(width: 8),
                              InkWell(
                                borderRadius: BorderRadius.circular(8),
                                onTap: () => _seek(seg.startSec, autoPlay: true),
                                child: Directionality(
                                  textDirection: TextDirection.ltr,
                                  child: Text(
                                    formatTime(seg.startSec),
                                    style: TextStyle(
                                      fontSize: 12,
                                      fontWeight: FontWeight.w600,
                                      color: mutedColor,
                                      fontFeatures: const [FontFeature.tabularFigures()],
                                    ),
                                  ),
                                ),
                              ),
                              const Spacer(),
                              IconButton(
                                visualDensity: VisualDensity.compact,
                                tooltip: s.copy,
                                icon: Icon(PhosphorIconsRegular.copy, size: 17, color: mutedColor),
                                onPressed: () {
                                  Clipboard.setData(
                                    ClipboardData(text: '${seg.speakerName}: ${seg.text}'),
                                  );
                                  ScaffoldMessenger.of(context).showSnackBar(
                                    SnackBar(
                                      content: Text(s.copiedSegment),
                                      duration: const Duration(milliseconds: 1200),
                                    ),
                                  );
                                },
                              ),
                              IconButton(
                                visualDensity: VisualDensity.compact,
                                icon: Icon(
                                  seg.isBookmarked
                                      ? PhosphorIconsFill.highlighter
                                      : PhosphorIconsRegular.highlighter,
                                  size: 18,
                                  color: seg.isBookmarked ? const Color(0xFFB7791F) : mutedColor,
                                ),
                                onPressed: () async {
                                  final next = await widget.appState.api.updateSegment(
                                    detail.id,
                                    seg.id,
                                    isBookmarked: !seg.isBookmarked,
                                  );
                                  if (mounted) setState(() => _session = next);
                                },
                              ),
                              IconButton(
                                visualDensity: VisualDensity.compact,
                                icon: Icon(PhosphorIconsRegular.pencilSimple, size: 18, color: mutedColor),
                                onPressed: () => _editSegmentSheet(seg),
                              ),
                            ],
                          ),
                          const SizedBox(height: 10),
                          InkWell(
                            onTap: () => _seek(seg.startSec, autoPlay: true),
                            child: Text(
                              seg.text,
                              textDirection: textDir,
                              textAlign: textAlign,
                              style: const TextStyle(
                                fontSize: 15.5,
                                height: 1.75,
                                fontWeight: FontWeight.w400,
                              ),
                            ),
                          ),
                          if (seg.note.isNotEmpty) ...[
                            const SizedBox(height: 10),
                            Container(
                              padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
                              decoration: BoxDecoration(
                                color: isDark ? SedaColors.darkElevated : SedaColors.paperLinen,
                                borderRadius: BorderRadius.circular(12),
                              ),
                              child: Text(
                                seg.note,
                                textDirection: detectScriptDirection(seg.note),
                                textAlign: detectScriptAlign(seg.note),
                                style: const TextStyle(fontSize: 12.5),
                              ),
                            ),
                          ],
                        ],
                      ),
                    );
                  }),
                ],
            ],
          ),
        ),
      ),
    );
  }
}
