import 'dart:math' as math;
import 'package:flutter/material.dart';

class LiveWaveformBar extends StatelessWidget {
  final List<double> levels;
  final bool isRecording;
  final bool isPaused;
  final Color activeColor;
  final Color idleColor;

  const LiveWaveformBar({
    super.key,
    required this.levels,
    required this.isRecording,
    required this.isPaused,
    required this.activeColor,
    required this.idleColor,
  });

  @override
  Widget build(BuildContext context) {
    return CustomPaint(
      size: const Size(double.infinity, 132),
      painter: _LiveWaveformPainter(
        levels: levels,
        isRecording: isRecording,
        isPaused: isPaused,
        activeColor: activeColor,
        idleColor: idleColor,
      ),
    );
  }
}

class _LiveWaveformPainter extends CustomPainter {
  final List<double> levels;
  final bool isRecording;
  final bool isPaused;
  final Color activeColor;
  final Color idleColor;

  _LiveWaveformPainter({
    required this.levels,
    required this.isRecording,
    required this.isPaused,
    required this.activeColor,
    required this.idleColor,
  });

  @override
  void paint(Canvas canvas, Size size) {
    const barCount = 44;
    final barSpacing = size.width / barCount;
    final barWidth = math.max(3.0, barSpacing * 0.56);
    final midY = size.height / 2;
    final maxH = size.height - 16;

    final paint = Paint()..style = PaintingStyle.fill;

    for (var i = 0; i < barCount; i++) {
      double amp = 0.08;
      if (levels.isNotEmpty) {
        final idx = levels.length - barCount + i;
        if (idx >= 0 && idx < levels.length) {
          amp = levels[idx].clamp(0.06, 1.0);
        }
      }
      final h = math.max(6.0, amp * maxH);
      final x = i * barSpacing + (barSpacing - barWidth) / 2;
      final rect = RRect.fromRectAndRadius(
        Rect.fromCenter(center: Offset(x + barWidth / 2, midY), width: barWidth, height: h),
        const Radius.circular(999),
      );
      if (isRecording && !isPaused) {
        paint.color = i > barCount - 8 ? activeColor : activeColor.withValues(alpha: 0.55 + (i / barCount) * 0.45);
      } else {
        paint.color = idleColor.withValues(alpha: isPaused ? 0.55 : 0.35);
      }
      canvas.drawRRect(rect, paint);
    }
  }

  @override
  bool shouldRepaint(covariant _LiveWaveformPainter oldDelegate) {
    return oldDelegate.levels != levels ||
        oldDelegate.isRecording != isRecording ||
        oldDelegate.isPaused != isPaused;
  }
}
