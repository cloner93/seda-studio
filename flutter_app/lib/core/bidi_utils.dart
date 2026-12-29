import 'package:flutter/widgets.dart';

final RegExp _rtlRegex = RegExp(
  r'[\u0590-\u05FF\u0600-\u06FF\u0750-\u077F\u08A0-\u08FF\uFB50-\uFDFF\uFE70-\uFEFF]',
);
final RegExp _latinRegex = RegExp(r'[A-Za-z]');

/// Reliable script-aware text direction detector for Persian/Arabic vs English.
/// Unlike naive first-character checks, this counts RTL vs Latin letters so
/// Persian sentences starting with digits, bullets, or English brand names
/// stay properly right-to-left (never scrambled or reversed).
TextDirection detectScriptDirection(String text, {TextDirection fallback = TextDirection.rtl}) {
  if (text.trim().isEmpty) return fallback;
  final rtlCount = _rtlRegex.allMatches(text).length;
  final latinCount = _latinRegex.allMatches(text).length;
  if (rtlCount == 0 && latinCount == 0) return fallback;
  if (rtlCount >= latinCount) return TextDirection.rtl;
  return TextDirection.ltr;
}

TextAlign detectScriptAlign(String text, {TextDirection fallback = TextDirection.rtl}) {
  return detectScriptDirection(text, fallback: fallback) == TextDirection.rtl
      ? TextAlign.right
      : TextAlign.left;
}

String formatTime(double seconds) {
  final safe = seconds.isFinite && seconds > 0 ? seconds.floor() : 0;
  final hrs = safe ~/ 3600;
  final mins = (safe % 3600) ~/ 60;
  final secs = safe % 60;
  String pad(int n) => n.toString().padLeft(2, '0');
  if (hrs > 0) return '${pad(hrs)}:${pad(mins)}:${pad(secs)}';
  return '${pad(mins)}:${pad(secs)}';
}

String toPersianDigits(Object input) {
  const en = ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9'];
  const fa = ['۰', '۱', '۲', '۳', '۴', '۵', '۶', '۷', '۸', '۹'];
  var s = input.toString();
  for (var i = 0; i < 10; i++) {
    s = s.replaceAll(en[i], fa[i]);
  }
  return s;
}
