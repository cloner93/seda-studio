import 'dart:math' as math;
import 'package:flutter/material.dart';
import 'package:phosphoricons_flutter/phosphoricons_flutter.dart';
import '../core/bidi_utils.dart';
import '../core/theme.dart';
import '../models/models.dart';

class SpeakerWaveformScrubber extends StatelessWidget {
  final List<double> waveform;
  final List<TranscriptSegment> segments;
  final double currentTime;
  final double duration;
  final bool isPlaying;
  final double playbackRate;
  final VoidCallback onTogglePlay;
  final ValueChanged<double> onSeek;
  final ValueChanged<double> onSkip;
  final ValueChanged<double> onRateChange;

  const SpeakerWaveformScrubber({
    super.key,
    required this.waveform,
    required this.segments,
    required this.currentTime,
    required this.duration,
    required this.isPlaying,
    required this.playbackRate,
    required this.onTogglePlay,
    required this.onSeek,
    required this.onSkip,
    required this.onRateChange,
  });

  @override
  Widget build(BuildContext context) {
    final isDark = Theme.of(context).brightness == Brightness.dark;
    final cardColor = isDark ? SedaColors.darkCard : SedaColors.paperCard;
    final borderColor = isDark ? SedaColors.darkBorder : SedaColors.paperBorder;
    final inkColor = isDark ? SedaColors.darkInk : SedaColors.inkPrimary;
    final mutedColor = isDark ? SedaColors.darkInkMuted : SedaColors.inkMuted;

    return Directionality(
      textDirection: TextDirection.ltr,
      child: Container(
        padding: const EdgeInsets.fromLTRB(14, 14, 14, 10),
        decoration: BoxDecoration(
          color: cardColor,
          borderRadius: BorderRadius.circular(24),
          border: Border.all(color: borderColor),
        ),
        child: Column(
          children: [
            Row(
              children: [
                Material(
                  color: inkColor,
                  shape: const CircleBorder(),
                  child: InkWell(
                    customBorder: const CircleBorder(),
                    onTap: onTogglePlay,
                    child: SizedBox(
                      width: 46,
                      height: 46,
                      child: Icon(
                        isPlaying ? PhosphorIconsFill.pause : PhosphorIconsFill.play,
                        color: cardColor,
                        size: 20,
                      ),
                    ),
                  ),
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: LayoutBuilder(
                    builder: (context, constraints) {
                      return GestureDetector(
                        behavior: HitTestBehavior.opaque,
                        onTapDown: (d) {
                          final ratio = (d.localPosition.dx / constraints.maxWidth).clamp(0.0, 1.0);
                          onSeek(ratio * duration);
                        },
                        onHorizontalDragUpdate: (d) {
                          final ratio = (d.localPosition.dx / constraints.maxWidth).clamp(0.0, 1.0);
                          onSeek(ratio * duration);
                        },
                        child: CustomPaint(
                          size: Size(constraints.maxWidth, 56),
                          painter: _ScrubberPainter(
                            waveform: waveform,
                            segments: segments,
                            progress: duration > 0 ? (currentTime / duration).clamp(0.0, 1.0) : 0.0,
                            duration: duration,
                            playheadColor: inkColor,
                            fallbackColor: mutedColor,
                          ),
                        ),
                      );
                    },
                  ),
                ),
              ],
            ),
            const SizedBox(height: 8),
            Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                Text(
                  '${formatTime(currentTime)}  /  ${formatTime(duration)}',
                  style: TextStyle(
                    fontSize: 12,
                    fontWeight: FontWeight.w600,
                    color: mutedColor,
                    fontFeatures: const [FontFeature.tabularFigures()],
                  ),
                ),
                Row(
                  children: [
                    IconButton(
                      visualDensity: VisualDensity.compact,
                      icon: Icon(PhosphorIconsRegular.rewind, size: 18, color: inkColor),
                      onPressed: () => onSkip(-5),
                    ),
                    IconButton(
                      visualDensity: VisualDensity.compact,
                      icon: Icon(PhosphorIconsRegular.fastForward, size: 18, color: inkColor),
                      onPressed: () => onSkip(5),
                    ),
                    const SizedBox(width: 4),
                    InkWell(
                      borderRadius: BorderRadius.circular(10),
                      onTap: () {
                        const rates = [1.0, 1.25, 1.5, 2.0];
                        final idx = rates.indexOf(playbackRate);
                        onRateChange(rates[(idx + 1) % rates.length]);
                      },
                      child: Container(
                        padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 5),
                        decoration: BoxDecoration(
                          color: isDark ? SedaColors.darkElevated : SedaColors.paperLinen,
                          borderRadius: BorderRadius.circular(10),
                        ),
                        child: Text(
                          '${playbackRate == playbackRate.roundToDouble() ? playbackRate.toInt() : playbackRate}x',
                          style: TextStyle(
                            fontSize: 12,
                            fontWeight: FontWeight.w700,
                            color: inkColor,
                          ),
                        ),
                      ),
                    ),
                  ],
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

class _ScrubberPainter extends CustomPainter {
  final List<double> waveform;
  final List<TranscriptSegment> segments;
  final double progress;
  final double duration;
  final Color playheadColor;
  final Color fallbackColor;

  _ScrubberPainter({
    required this.waveform,
    required this.segments,
    required this.progress,
    required this.duration,
    required this.playheadColor,
    required this.fallbackColor,
  });

  Color _colorAt(double sec) {
    for (final s in segments) {
      if (sec >= s.startSec && sec <= s.endSec) {
        return parseSpeakerAccent(s.speakerColor, 0);
      }
    }
    return fallbackColor;
  }

  @override
  void paint(Canvas canvas, Size size) {
    final bins = waveform.isNotEmpty ? waveform : List<double>.filled(90, 0.16);
    final step = size.width / bins.length;
    final barW = math.max(1.8, step * 0.62);
    final midY = size.height / 2;
    final safeDur = math.max(duration, 0.01);
    final paint = Paint()..style = PaintingStyle.fill;

    for (var i = 0; i < bins.length; i++) {
      final ratio = i / bins.length;
      final amp = bins[i].clamp(0.08, 1.0);
      final h = amp * (size.height - 10);
      final color = _colorAt(ratio * safeDur);
      paint.color = ratio <= progress ? color : color.withValues(alpha: 0.28);
      canvas.drawRRect(
        RRect.fromRectAndRadius(
          Rect.fromCenter(center: Offset(i * step + step / 2, midY), width: barW, height: h),
          const Radius.circular(999),
        ),
        paint,
      );
    }

    final headX = (progress * size.width).clamp(1.0, size.width - 1.0);
    canvas.drawLine(
      Offset(headX, 2),
      Offset(headX, size.height - 2),
      Paint()
        ..color = playheadColor
        ..strokeWidth = 2.2
        ..strokeCap = StrokeCap.round,
    );
  }

  @override
  bool shouldRepaint(covariant _ScrubberPainter oldDelegate) {
    return oldDelegate.progress != progress ||
        oldDelegate.waveform != waveform ||
        oldDelegate.segments != segments;
  }
}
