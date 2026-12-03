import 'package:flutter/material.dart';

@immutable
class HarkColors extends ThemeExtension<HarkColors> {
  const HarkColors({
    required this.ground,
    required this.sidebar,
    required this.surface,
    required this.raised,
    required this.hover,
    required this.line,
    required this.lineStrong,
    required this.text,
    required this.muted,
    required this.focus,
    required this.live,
    required this.done,
    required this.attention,
    required this.stage,
  });

  final Color ground;
  final Color sidebar;
  final Color surface;
  final Color raised;
  final Color hover;
  final Color line;
  final Color lineStrong;
  final Color text;
  final Color muted;
  final Color focus;
  final Color live;
  final Color done;
  final Color attention;

  /// Neutral backdrop behind caption previews, so the black band reads on it.
  final Color stage;

  static const captionBand = Color(0xCC080808);
  static const captionBandSolid = Color(0xFF080808);
  static const captionText = Color(0xFFFFFFFF);

  static const dark = HarkColors(
    ground: Color(0xFF0F1114),
    sidebar: Color(0xFF13161A),
    surface: Color(0xFF171A1F),
    raised: Color(0xFF1F232A),
    hover: Color(0xFF272C34),
    line: Color(0xFF2C313A),
    lineStrong: Color(0xFF3A404B),
    text: Color(0xFFF3F4F6),
    muted: Color(0xFFA7AFBD),
    focus: Color(0xFF8AB4FF),
    live: Color(0xFFFF5A5F),
    done: Color(0xFF6FDC9A),
    attention: Color(0xFFF5C46B),
    stage: Color(0xFF2A2F37),
  );

  static const light = HarkColors(
    ground: Color(0xFFF4F5F7),
    sidebar: Color(0xFFEBEDF1),
    surface: Color(0xFFFFFFFF),
    raised: Color(0xFFF1F3F6),
    hover: Color(0xFFE3E6EC),
    line: Color(0xFFD3D8E0),
    lineStrong: Color(0xFFB4BBC7),
    text: Color(0xFF14171C),
    muted: Color(0xFF4B5362),
    focus: Color(0xFF1D5BCB),
    live: Color(0xFFBF2330),
    done: Color(0xFF0E6B3E),
    attention: Color(0xFF8A5600),
    stage: Color(0xFFC9CED8),
  );

  /// Fill of the single primary button: the text colour, inverted.
  Color get primaryFill => text;
  Color get primaryInk => ground;

  Color get attentionTint => attention.withValues(alpha: 0.10);
  Color get attentionEdge => attention.withValues(alpha: 0.45);

  static HarkColors of(BuildContext context) =>
      Theme.of(context).extension<HarkColors>() ?? dark;

  @override
  HarkColors copyWith() => this;

  @override
  HarkColors lerp(HarkColors? other, double t) {
    if (other == null) return this;
    Color l(Color a, Color b) => Color.lerp(a, b, t)!;
    return HarkColors(
      ground: l(ground, other.ground),
      sidebar: l(sidebar, other.sidebar),
      surface: l(surface, other.surface),
      raised: l(raised, other.raised),
      hover: l(hover, other.hover),
      line: l(line, other.line),
      lineStrong: l(lineStrong, other.lineStrong),
      text: l(text, other.text),
      muted: l(muted, other.muted),
      focus: l(focus, other.focus),
      live: l(live, other.live),
      done: l(done, other.done),
      attention: l(attention, other.attention),
      stage: l(stage, other.stage),
    );
  }
}

abstract final class HarkRadius {
  static const caption = 4.0;
  static const chip = 6.0;
  static const control = 10.0;
  static const card = 14.0;
  static const full = 999.0;
}

abstract final class HarkSpace {
  static const s1 = 4.0;
  static const s2 = 8.0;
  static const s3 = 12.0;
  static const s4 = 16.0;
  static const s5 = 20.0;
  static const s6 = 24.0;
  static const s8 = 32.0;
  static const s10 = 40.0;

  static const controlHeight = 32.0;
  static const phoneControlHeight = 44.0;
  static const overlayActionHeight = 40.0;
}

abstract final class HarkType {
  static const family = 'Inter';
  static const tabular = [FontFeature.tabularFigures()];

  static TextStyle _s(double size, FontWeight w, {double? height}) => TextStyle(
    fontFamily: family,
    fontSize: size,
    fontWeight: w,
    height: height,
  );

  static final title = _s(28, FontWeight.w600, height: 1.2);
  static final heading = _s(20, FontWeight.w600, height: 1.3);
  static final large = _s(16, FontWeight.w500, height: 1.4);
  static final body = _s(14, FontWeight.w400, height: 1.5);
  static final label = _s(13, FontWeight.w500, height: 1.4);
  static final small = _s(12, FontWeight.w400, height: 1.45);
  static final caption = _s(20, FontWeight.w500, height: 1.5);

  static TextStyle tabularOf(TextStyle s) => s.copyWith(fontFeatures: tabular);
}

ThemeData buildHarkTheme(Brightness brightness) {
  final c = brightness == Brightness.dark ? HarkColors.dark : HarkColors.light;
  final base = ThemeData(
    brightness: brightness,
    fontFamily: HarkType.family,
    useMaterial3: true,
  );
  return base.copyWith(
    scaffoldBackgroundColor: c.ground,
    canvasColor: c.ground,
    colorScheme: ColorScheme(
      brightness: brightness,
      primary: c.primaryFill,
      onPrimary: c.primaryInk,
      secondary: c.focus,
      onSecondary: c.ground,
      error: c.live,
      onError: c.ground,
      surface: c.surface,
      onSurface: c.text,
    ),
    textTheme: base.textTheme.apply(
      fontFamily: HarkType.family,
      bodyColor: c.text,
      displayColor: c.text,
    ),
    dividerColor: c.line,
    splashFactory: NoSplash.splashFactory,
    highlightColor: Colors.transparent,
    extensions: [c],
  );
}
