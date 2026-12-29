import 'dart:io';
import 'package:file_picker/file_picker.dart';
import 'package:flutter/material.dart';
import 'package:path_provider/path_provider.dart';
import 'package:phosphoricons_flutter/phosphoricons_flutter.dart';
import 'package:record/record.dart';
import '../core/theme.dart';
import '../models/models.dart';
import '../services/app_state.dart';

class VoiceprintsScreen extends StatefulWidget {
  final AppState appState;

  const VoiceprintsScreen({super.key, required this.appState});

  @override
  State<VoiceprintsScreen> createState() => _VoiceprintsScreenState();
}

class _VoiceprintsScreenState extends State<VoiceprintsScreen> {
  final _nameCtrl = TextEditingController();
  final _roleCtrl = TextEditingController();
  final AudioRecorder _recorder = AudioRecorder();
  List<Voiceprint> _items = [];
  bool _recording = false;
  bool _busy = false;
  int _colorIdx = 0;

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void dispose() {
    _nameCtrl.dispose();
    _roleCtrl.dispose();
    _recorder.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    try {
      final list = await widget.appState.api.listVoiceprints();
      if (mounted) setState(() => _items = list);
    } catch (_) {}
  }

  Future<void> _toggleRecordEnroll() async {
    final s = widget.appState.strings;
    if (!_recording) {
      if (_nameCtrl.text.trim().isEmpty) {
        ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(s.enrollName)));
        return;
      }
      if (!await _recorder.hasPermission()) return;
      final dir = await getTemporaryDirectory();
      final p = '${dir.path}/vp_${DateTime.now().millisecondsSinceEpoch}.wav';
      await _recorder.start(
        const RecordConfig(encoder: AudioEncoder.wav, sampleRate: 16000, numChannels: 1),
        path: p,
      );
      setState(() => _recording = true);
    } else {
      setState(() => _busy = true);
      final path = await _recorder.stop();
      setState(() => _recording = false);
      if (path != null) {
        final f = File(path);
        final bytes = await f.readAsBytes();
        final vp = await widget.appState.api.enrollVoiceprintAudio(
          bytes: bytes,
          filename: 'sample.wav',
          name: _nameCtrl.text.trim(),
          role: _roleCtrl.text.trim(),
          color: kSpeakerPalettes[_colorIdx].hex,
        );
        try {
          await f.delete();
        } catch (_) {}
        _nameCtrl.clear();
        _roleCtrl.clear();
        setState(() {
          _items.insert(0, vp);
          _busy = false;
        });
        if (mounted) {
          ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(s.voiceprintSaved)));
        }
      } else {
        setState(() => _busy = false);
      }
    }
  }

  Future<void> _uploadSample() async {
    final s = widget.appState.strings;
    if (_nameCtrl.text.trim().isEmpty) {
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(s.enrollName)));
      return;
    }
    final files = await FilePicker.pickFiles(type: FileType.audio);
    if (files.isEmpty) return;
    final pf = files.first;
    final bytes = await pf.readAsBytes();
    if (bytes.isEmpty) return;
    setState(() => _busy = true);
    try {
      final vp = await widget.appState.api.enrollVoiceprintAudio(
        bytes: bytes,
        filename: pf.name,
        name: _nameCtrl.text.trim(),
        role: _roleCtrl.text.trim(),
        color: kSpeakerPalettes[_colorIdx].hex,
      );
      _nameCtrl.clear();
      _roleCtrl.clear();
      setState(() => _items.insert(0, vp));
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(s.voiceprintSaved)));
      }
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final s = widget.appState.strings;
    final isDark = Theme.of(context).brightness == Brightness.dark;
    final cardColor = isDark ? SedaColors.darkCard : SedaColors.paperCard;
    final borderColor = isDark ? SedaColors.darkBorder : SedaColors.paperBorder;
    final mutedColor = isDark ? SedaColors.darkInkMuted : SedaColors.inkMuted;

    return Directionality(
      textDirection: widget.appState.uiDirection,
      child: Scaffold(
        appBar: AppBar(title: Text(s.voiceprintsTitle, style: const TextStyle(fontWeight: FontWeight.w800))),
        body: ListView(
          padding: const EdgeInsets.all(20),
          children: [
            Text(s.voiceprintsDesc, style: TextStyle(color: mutedColor, height: 1.5)),
            const SizedBox(height: 16),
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
                  TextField(controller: _nameCtrl, decoration: InputDecoration(hintText: s.enrollName)),
                  const SizedBox(height: 10),
                  TextField(controller: _roleCtrl, decoration: InputDecoration(hintText: s.roleHint)),
                  const SizedBox(height: 12),
                  Wrap(
                    spacing: 8,
                    children: [
                      for (var i = 0; i < kSpeakerPalettes.length; i++)
                        GestureDetector(
                          onTap: () => setState(() => _colorIdx = i),
                          child: Container(
                            width: 28,
                            height: 28,
                            decoration: BoxDecoration(
                              color: kSpeakerPalettes[i].accent,
                              shape: BoxShape.circle,
                              border: _colorIdx == i ? Border.all(color: Colors.white, width: 3) : null,
                            ),
                          ),
                        ),
                    ],
                  ),
                  const SizedBox(height: 14),
                  Row(
                    children: [
                      Expanded(
                        child: FilledButton.icon(
                          style: FilledButton.styleFrom(
                            backgroundColor: _recording ? SedaColors.recordRed : null,
                            padding: const EdgeInsets.symmetric(vertical: 13),
                          ),
                          onPressed: _busy ? null : _toggleRecordEnroll,
                          icon: Icon(_recording ? PhosphorIconsFill.stop : PhosphorIconsFill.microphone, size: 18),
                          label: Text(_recording ? s.stopEnroll : s.recordSample),
                        ),
                      ),
                      const SizedBox(width: 8),
                      OutlinedButton.icon(
                        style: OutlinedButton.styleFrom(padding: const EdgeInsets.symmetric(vertical: 13, horizontal: 12)),
                        onPressed: _busy || _recording ? null : _uploadSample,
                        icon: const Icon(PhosphorIconsRegular.uploadSimple, size: 18),
                        label: Text(s.uploadSample),
                      ),
                    ],
                  ),
                ],
              ),
            ),
            const SizedBox(height: 20),
            if (_items.isEmpty)
              Center(
                child: Padding(
                  padding: const EdgeInsets.all(24),
                  child: Text(s.emptyVoiceprints, style: TextStyle(color: mutedColor)),
                ),
              )
            else
              for (var i = 0; i < _items.length; i++)
                Container(
                  margin: const EdgeInsets.only(bottom: 10),
                  padding: const EdgeInsets.all(14),
                  decoration: BoxDecoration(
                    color: cardColor,
                    borderRadius: BorderRadius.circular(20),
                    border: Border.all(color: borderColor),
                  ),
                  child: Row(
                    children: [
                      CircleAvatar(
                        backgroundColor: parseSpeakerAccent(_items[i].color, i),
                        foregroundColor: Colors.white,
                        child: Text(_items[i].name.characters.first),
                      ),
                      const SizedBox(width: 12),
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text(_items[i].name, style: const TextStyle(fontWeight: FontWeight.w800)),
                            if (_items[i].role.isNotEmpty)
                              Text(_items[i].role, style: TextStyle(fontSize: 12, color: mutedColor)),
                          ],
                        ),
                      ),
                      IconButton(
                        icon: Icon(PhosphorIconsRegular.trash, color: mutedColor, size: 19),
                        onPressed: () async {
                          await widget.appState.api.deleteVoiceprint(_items[i].id);
                          setState(() => _items.removeAt(i));
                        },
                      ),
                    ],
                  ),
                ),
          ],
        ),
      ),
    );
  }
}
