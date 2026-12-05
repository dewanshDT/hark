import 'package:flutter/material.dart';

import 'tokens.g.dart';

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

  static const captionBand = TokenCaption.band;
  static const captionBandSolid = TokenCaption.bandSolid;
  static const captionText = TokenCaption.text;

  static const dark = HarkColors(
    ground: TokenDark.ground,
    sidebar: TokenDark.sidebar,
    surface: TokenDark.surface,
    raised: TokenDark.raised,
    hover: TokenDark.hover,
    line: TokenDark.line,
    lineStrong: TokenDark.lineStrong,
    text: TokenDark.text,
    muted: TokenDark.muted,
    focus: TokenDark.focus,
    live: TokenDark.live,
    done: TokenDark.done,
    attention: TokenDark.attention,
    stage: TokenDark.stage,
  );

  static const light = HarkColors(
    ground: TokenLight.ground,
    sidebar: TokenLight.sidebar,
    surface: TokenLight.surface,
    raised: TokenLight.raised,
    hover: TokenLight.hover,
    line: TokenLight.line,
    lineStrong: TokenLight.lineStrong,
    text: TokenLight.text,
    muted: TokenLight.muted,
    focus: TokenLight.focus,
    live: TokenLight.live,
    done: TokenLight.done,
    attention: TokenLight.attention,
    stage: TokenLight.stage,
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
  static const caption = TokenRadius.caption;
  static const chip = TokenRadius.chip;
  static const control = TokenRadius.control;
  static const card = TokenRadius.card;
  static const full = TokenRadius.full;
}

abstract final class HarkSpace {
  static const s1 = TokenSpace.s1;
  static const s2 = TokenSpace.s2;
  static const s3 = TokenSpace.s3;
  static const s4 = TokenSpace.s4;
  static const s5 = TokenSpace.s5;
  static const s6 = TokenSpace.s6;
  static const s8 = TokenSpace.s8;
  static const s10 = TokenSpace.s10;

  static const controlHeight = TokenSpace.controlHeight;
  static const phoneControlHeight = TokenSpace.phoneControlHeight;
  static const overlayActionHeight = TokenSpace.overlayActionHeight;

  /// Minimum touch target on phone widths (48 dp, D35).
  static const touch = 48.0;

  /// Phone-width screens (under 600 dp) use touch-sized controls; desktop sizes are unchanged.
  static bool phoneWidth(BuildContext context) =>
      MediaQuery.sizeOf(context).width < 600;

  static double controlHeightOf(BuildContext context) =>
      phoneWidth(context) ? touch : controlHeight;
}

abstract final class HarkType {
  static const family = TokenType.family;
  static const tabular = [FontFeature.tabularFigures()];

  static TextStyle _s(double size, FontWeight w, {double? height}) => TextStyle(
    fontFamily: family,
    fontSize: size,
    fontWeight: w,
    height: height,
  );

  static TextStyle _t(TokenStyle t) =>
      _s(t.size, FontWeight.values[t.weight ~/ 100 - 1], height: t.height);

  static final title = _t(TokenType.title);
  static final heading = _t(TokenType.heading);
  static final large = _t(TokenType.large);
  static final body = _t(TokenType.body);
  static final label = _t(TokenType.label);
  static final small = _t(TokenType.small);
  static final caption = _t(TokenType.caption);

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
