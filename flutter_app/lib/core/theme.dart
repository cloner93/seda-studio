import 'package:flutter/material.dart';
import 'package:google_fonts/google_fonts.dart';

/// Soft pastel highlighter palettes inspired by modern editorial voice notes
/// (Dribbble 25051073 & 25640472 — clean contemporary aesthetic, NO retro theme).
class SpeakerPaletteEntry {
  final Color pastelBg;
  final Color pastelBgDark;
  final Color accent;
  final String hex;

  const SpeakerPaletteEntry({
    required this.pastelBg,
    required this.pastelBgDark,
    required this.accent,
    required this.hex,
  });
}

const List<SpeakerPaletteEntry> kSpeakerPalettes = [
  SpeakerPaletteEntry(
    pastelBg: Color(0xFFDFF3EA), // Soft Mint
    pastelBgDark: Color(0xFF1A332A),
    accent: Color(0xFF1D7A58),
    hex: '#1D7A58',
  ),
  SpeakerPaletteEntry(
    pastelBg: Color(0xFFEBE4FA), // Soft Lavender
    pastelBgDark: Color(0xFF282038),
    accent: Color(0xFF6B46C1),
    hex: '#6B46C1',
  ),
  SpeakerPaletteEntry(
    pastelBg: Color(0xFFFFF3C4), // Butter Highlight
    pastelBgDark: Color(0xFF383014),
    accent: Color(0xFFB7791F),
    hex: '#B7791F',
  ),
  SpeakerPaletteEntry(
    pastelBg: Color(0xFFDCEEFB), // Sky Pastel
    pastelBgDark: Color(0xFF182A38),
    accent: Color(0xFF1E6FA8),
    hex: '#1E6FA8',
  ),
  SpeakerPaletteEntry(
    pastelBg: Color(0xFFFCE2E8), // Blush Rose
    pastelBgDark: Color(0xFF381E26),
    accent: Color(0xFFC53055),
    hex: '#C53055',
  ),
  SpeakerPaletteEntry(
    pastelBg: Color(0xFFE4EFE2), // Sage
    pastelBgDark: Color(0xFF1F2D1D),
    accent: Color(0xFF3D7A36),
    hex: '#3D7A36',
  ),
  SpeakerPaletteEntry(
    pastelBg: Color(0xFFFFE6D5), // Apricot
    pastelBgDark: Color(0xFF382417),
    accent: Color(0xFFC05621),
    hex: '#C05621',
  ),
  SpeakerPaletteEntry(
    pastelBg: Color(0xFFD8F1F4), // Aqua
    pastelBgDark: Color(0xFF153033),
    accent: Color(0xFF0E7490),
    hex: '#0E7490',
  ),
];

Color parseSpeakerAccent(String? hex, int fallbackIndex) {
  if (hex != null && hex.startsWith('#') && hex.length == 7) {
    final val = int.tryParse(hex.substring(1), radix: 16);
    if (val != null) return Color(0xFF000000 | val);
  }
  return kSpeakerPalettes[fallbackIndex % kSpeakerPalettes.length].accent;
}

Color speakerPastelForIndex(int index, bool isDark) {
  final p = kSpeakerPalettes[index % kSpeakerPalettes.length];
  return isDark ? p.pastelBgDark : p.pastelBg;
}

class SedaColors {
  // Warm Editorial Paper (Default Light Mode)
  static const paperCanvas = Color(0xFFF6F4EE);
  static const paperCard = Color(0xFFFFFFFF);
  static const paperLinen = Color(0xFFECE9DF);
  static const paperBorder = Color(0xFFE5E1D6);
  static const inkPrimary = Color(0xFF141413);
  static const inkSecondary = Color(0xFF4A4842);
  static const inkMuted = Color(0xFF7A766D);

  // Modern Clean Dark Mode (no retro tint)
  static const darkCanvas = Color(0xFF121211);
  static const darkCard = Color(0xFF1C1C1A);
  static const darkElevated = Color(0xFF252421);
  static const darkBorder = Color(0xFF2E2D29);
  static const darkInk = Color(0xFFF5F3EC);
  static const darkInkSecondary = Color(0xFFCAC6BC);
  static const darkInkMuted = Color(0xFF8C887F);

  // Editorial Accents
  static const recordRed = Color(0xFFE53935);
  static const highlightButter = Color(0xFFFFF0A6);
  static const highlightButterDark = Color(0xFF4A3E12);
  static const successSage = Color(0xFF1D7A58);
}

class SedaTheme {
  static ThemeData light({required bool isPersian}) {
    final baseText = isPersian
        ? GoogleFonts.vazirmatnTextTheme(ThemeData.light().textTheme)
        : GoogleFonts.plusJakartaSansTextTheme(ThemeData.light().textTheme);

    return ThemeData(
      useMaterial3: true,
      brightness: Brightness.light,
      scaffoldBackgroundColor: SedaColors.paperCanvas,
      colorScheme: const ColorScheme.light(
        primary: SedaColors.inkPrimary,
        onPrimary: SedaColors.paperCard,
        secondary: SedaColors.recordRed,
        surface: SedaColors.paperCard,
        onSurface: SedaColors.inkPrimary,
        outline: SedaColors.paperBorder,
      ),
      textTheme: baseText.apply(
        bodyColor: SedaColors.inkPrimary,
        displayColor: SedaColors.inkPrimary,
      ),
      cardTheme: CardThemeData(
        color: SedaColors.paperCard,
        elevation: 0,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(24),
          side: const BorderSide(color: SedaColors.paperBorder),
        ),
      ),
      dividerTheme: const DividerThemeData(color: SedaColors.paperBorder, thickness: 1),
      appBarTheme: const AppBarTheme(
        backgroundColor: SedaColors.paperCanvas,
        foregroundColor: SedaColors.inkPrimary,
        elevation: 0,
        scrolledUnderElevation: 0,
      ),
      inputDecorationTheme: InputDecorationTheme(
        filled: true,
        fillColor: SedaColors.paperLinen,
        border: OutlineInputBorder(
          borderRadius: BorderRadius.circular(18),
          borderSide: BorderSide.none,
        ),
        enabledBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(18),
          borderSide: const BorderSide(color: SedaColors.paperBorder),
        ),
        focusedBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(18),
          borderSide: const BorderSide(color: SedaColors.inkPrimary, width: 1.5),
        ),
        contentPadding: const EdgeInsets.symmetric(horizontal: 16, vertical: 14),
      ),
    );
  }

  static ThemeData dark({required bool isPersian}) {
    final baseText = isPersian
        ? GoogleFonts.vazirmatnTextTheme(ThemeData.dark().textTheme)
        : GoogleFonts.plusJakartaSansTextTheme(ThemeData.dark().textTheme);

    return ThemeData(
      useMaterial3: true,
      brightness: Brightness.dark,
      scaffoldBackgroundColor: SedaColors.darkCanvas,
      colorScheme: const ColorScheme.dark(
        primary: SedaColors.darkInk,
        onPrimary: SedaColors.darkCanvas,
        secondary: SedaColors.recordRed,
        surface: SedaColors.darkCard,
        onSurface: SedaColors.darkInk,
        outline: SedaColors.darkBorder,
      ),
      textTheme: baseText.apply(
        bodyColor: SedaColors.darkInk,
        displayColor: SedaColors.darkInk,
      ),
      cardTheme: CardThemeData(
        color: SedaColors.darkCard,
        elevation: 0,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(24),
          side: const BorderSide(color: SedaColors.darkBorder),
        ),
      ),
      dividerTheme: const DividerThemeData(color: SedaColors.darkBorder, thickness: 1),
      appBarTheme: const AppBarTheme(
        backgroundColor: SedaColors.darkCanvas,
        foregroundColor: SedaColors.darkInk,
        elevation: 0,
        scrolledUnderElevation: 0,
      ),
      inputDecorationTheme: InputDecorationTheme(
        filled: true,
        fillColor: SedaColors.darkElevated,
        border: OutlineInputBorder(
          borderRadius: BorderRadius.circular(18),
          borderSide: BorderSide.none,
        ),
        enabledBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(18),
          borderSide: const BorderSide(color: SedaColors.darkBorder),
        ),
        focusedBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(18),
          borderSide: const BorderSide(color: SedaColors.darkInk, width: 1.5),
        ),
        contentPadding: const EdgeInsets.symmetric(horizontal: 16, vertical: 14),
      ),
    );
  }
}
