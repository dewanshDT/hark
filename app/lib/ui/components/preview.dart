import 'package:flutter/material.dart';

import '../icons.dart';
import '../tokens.dart';

enum CaptionAnchor { bottom, top, corner, compact }

TextStyle captionTextStyle(double size) => TextStyle(
  fontFamily: HarkType.family,
  fontSize: size,
  fontWeight: FontWeight.w500,
  height: 1.5,
  color: HarkColors.captionText,
);

/// Greedy word wrap that measures with the caption font, so the band hugs
/// each line the way the overlay does.
List<List<String>> wrapCaptionWords(
  List<String> words,
  TextStyle style,
  double maxWidth,
) {
  final lines = <List<String>>[];
  var current = <String>[];
  double measure(String s) {
    final p = TextPainter(
      text: TextSpan(text: s, style: style),
      textDirection: TextDirection.ltr,
    )..layout();
    final w = p.width;
    p.dispose();
    return w;
  }

  for (final word in words) {
    final tentative = [...current, word];
    if (current.isNotEmpty && measure(tentative.join(' ')) > maxWidth) {
      lines.add(current);
      current = [word];
    } else {
      current = tentative;
    }
  }
  if (current.isNotEmpty) lines.add(current);
  return lines;
}

/// The caption band from the spec: white Inter 500 on a band cloned per line,
/// the newest words dim until settled, older lines rolled away.
class CaptionBand extends StatelessWidget {
  const CaptionBand({
    super.key,
    required this.text,
    this.size = 20,
    this.lines = 2,
    this.background = 0.8,
    this.lineGap = 0,
    this.textColor,
    this.bandColor,
    this.textAlign = TextAlign.center,
    this.settling = 2,
  });

  final String text;
  final int size;
  final int lines;

  /// Band opacity, 0.4 to 1.
  final double background;

  /// Points between lines.
  final int lineGap;

  /// Caption text colour; the design-system white when null.
  final Color? textColor;

  /// Band colour before opacity; the design-system ink when null.
  final Color? bandColor;
  final TextAlign textAlign;

  /// How many of the newest words show dim.
  final int settling;

  static const padH = 12.0;
  static const padV = 3.0;

  @override
  Widget build(BuildContext context) {
    final style = captionTextStyle(
      size.toDouble(),
    ).copyWith(color: textColor ?? HarkColors.captionText);
    final words = text
        .split(RegExp(r'\s+'))
        .where((w) => w.isNotEmpty)
        .toList();
    return LayoutBuilder(
      builder: (context, box) {
        final wrapped = wrapCaptionWords(words, style, box.maxWidth - 2 * padH);
        final first = (wrapped.length - lines).clamp(0, wrapped.length);
        var offset = wrapped.take(first).fold<int>(0, (a, l) => a + l.length);
        final bands = <Widget>[];
        for (final line in wrapped.skip(first)) {
          final start = offset;
          offset += line.length;
          bands.add(_band(line, start, words.length, style));
        }
        final cross = switch (textAlign) {
          TextAlign.left || TextAlign.start => CrossAxisAlignment.start,
          TextAlign.right || TextAlign.end => CrossAxisAlignment.end,
          _ => CrossAxisAlignment.center,
        };
        return Semantics(
          label: 'Caption: $text',
          excludeSemantics: true,
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: cross,
            spacing: lineGap.toDouble(),
            children: bands,
          ),
        );
      },
    );
  }

  Widget _band(List<String> line, int start, int total, TextStyle style) {
    final dim = style.copyWith(
      color: (textColor ?? HarkColors.captionText).withValues(alpha: 0.55),
    );
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: padH, vertical: padV),
      decoration: BoxDecoration(
        color: (bandColor ?? HarkColors.captionBandSolid).withValues(
          alpha: background,
        ),
        borderRadius: BorderRadius.circular(HarkRadius.caption),
      ),
      child: Text.rich(
        TextSpan(
          style: style,
          children: [
            for (var i = 0; i < line.length; i++)
              TextSpan(
                text: i == 0 ? line[i] : ' ${line[i]}',
                style: start + i >= total - settling ? dim : null,
              ),
          ],
        ),
        maxLines: 1,
        softWrap: false,
        textScaler: TextScaler.noScaling,
      ),
    );
  }
}

/// The compact caption: one pill line, newest words at the right, older words fading out on
/// the left.
class CaptionTicker extends StatelessWidget {
  const CaptionTicker({
    super.key,
    required this.text,
    this.size = 20,
    this.background = 0.8,
    this.textColor,
    this.bandColor,
  });

  final String text;
  final int size;
  final double background;
  final Color? textColor;
  final Color? bandColor;

  static const fade = 40.0;

  @override
  Widget build(BuildContext context) {
    final style = captionTextStyle(
      size.toDouble(),
    ).copyWith(color: textColor ?? HarkColors.captionText);
    return Semantics(
      label: 'Caption: $text',
      excludeSemantics: true,
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 6),
        decoration: BoxDecoration(
          color: (bandColor ?? HarkColors.captionBandSolid).withValues(
            alpha: background,
          ),
          borderRadius: BorderRadius.circular(999),
        ),
        child: LayoutBuilder(
          builder: (context, box) {
            final stop = (fade / box.maxWidth).clamp(0.0, 1.0);
            return ShaderMask(
              blendMode: BlendMode.dstIn,
              shaderCallback: (r) => LinearGradient(
                colors: const [Color(0x00000000), Color(0xFF000000)],
                stops: [0, stop],
              ).createShader(r),
              child: ClipRect(
                child: Align(
                  alignment: Alignment.centerRight,
                  child: Text(
                    text,
                    style: style,
                    maxLines: 1,
                    softWrap: false,
                    overflow: TextOverflow.visible,
                    textScaler: TextScaler.noScaling,
                  ),
                ),
              ),
            );
          },
        ),
      ),
    );
  }
}

/// A miniature desktop with the caption band placed as the settings say.
class CaptionStage extends StatelessWidget {
  const CaptionStage({
    super.key,
    required this.text,
    this.placement = CaptionAnchor.bottom,
    this.cornerRight = false,
    this.textAlign = TextAlign.center,
    this.size = 20,
    this.lines = 2,
    this.background = 0.8,
    this.lineGap = 0,
    this.textColor,
    this.bandColor,
    this.height = 270,
  });

  final String text;
  final CaptionAnchor placement;
  final bool cornerRight;
  final TextAlign textAlign;
  final int size;
  final int lines;
  final double background;
  final int lineGap;
  final Color? textColor;
  final Color? bandColor;
  final double height;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return Semantics(
      label: 'Caption preview',
      child: Container(
        height: height,
        clipBehavior: Clip.antiAlias,
        decoration: BoxDecoration(
          color: c.stage,
          borderRadius: BorderRadius.circular(12),
          border: Border.all(color: c.line),
        ),
        child: LayoutBuilder(
          builder: (context, box) {
            final corner = placement == CaptionAnchor.corner;
            final compact = placement == CaptionAnchor.compact;
            final width = box.maxWidth * (corner ? 0.48 : 0.88);
            final band = compact
                ? SizedBox(
                    width: (box.maxWidth * 0.5).clamp(220.0, 380.0),
                    child: CaptionTicker(
                      text: text,
                      size: size,
                      background: background,
                      textColor: textColor,
                      bandColor: bandColor,
                    ),
                  )
                : SizedBox(
                    width: width,
                    child: CaptionBand(
                      text: text,
                      size: size,
                      lines: lines,
                      background: background,
                      lineGap: lineGap,
                      textColor: textColor,
                      bandColor: bandColor,
                      textAlign: corner
                          ? (cornerRight ? TextAlign.right : TextAlign.left)
                          : textAlign,
                    ),
                  );
            return Stack(
              children: [
                Positioned(
                  top: 0,
                  left: 0,
                  right: 0,
                  height: 12,
                  child: const ColoredBox(color: Color(0xE614161A)),
                ),
                Positioned(
                  top: 34,
                  left: box.maxWidth * 0.16,
                  right: box.maxWidth * 0.16,
                  height: 150,
                  child: DecoratedBox(
                    decoration: BoxDecoration(
                      color: const Color(0xFFF4F4F2),
                      borderRadius: BorderRadius.circular(8),
                    ),
                  ),
                ),
                Positioned(
                  bottom: 6,
                  left: box.maxWidth / 2 - 100,
                  width: 200,
                  height: 24,
                  child: DecoratedBox(
                    decoration: BoxDecoration(
                      color: const Color(0x24FFFFFF),
                      borderRadius: BorderRadius.circular(8),
                    ),
                  ),
                ),
                switch (placement) {
                  CaptionAnchor.top => Positioned(
                    top: 20,
                    left: 0,
                    right: 0,
                    child: Center(child: band),
                  ),
                  CaptionAnchor.bottom || CaptionAnchor.compact => Positioned(
                    bottom: 36,
                    left: 0,
                    right: 0,
                    child: Center(child: band),
                  ),
                  CaptionAnchor.corner => Positioned(
                    bottom: 36,
                    left: cornerRight ? null : 16,
                    right: cornerRight ? 16 : null,
                    child: band,
                  ),
                },
              ],
            );
          },
        ),
      ),
    );
  }
}

/// What you said next to what Hark writes, for the clean-up examples.
class BeforeAfter extends StatelessWidget {
  const BeforeAfter({super.key, required this.said, required this.wrote});

  final String said;
  final String wrote;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    Widget row(String label, String text, TextStyle style) => Row(
      crossAxisAlignment: CrossAxisAlignment.baseline,
      textBaseline: TextBaseline.alphabetic,
      children: [
        SizedBox(
          width: 84,
          child: Text(label, style: HarkType.small.copyWith(color: c.muted)),
        ),
        Expanded(child: Text(text, style: style)),
      ],
    );
    return Semantics(
      container: true,
      label: 'You said: $said. Hark writes: $wrote',
      excludeSemantics: true,
      child: Container(
        padding: const EdgeInsets.all(14),
        decoration: BoxDecoration(
          color: c.raised,
          borderRadius: BorderRadius.circular(12),
          border: Border.all(color: c.line),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            row('You said', said, HarkType.body.copyWith(color: c.muted)),
            const SizedBox(height: 8),
            row(
              'Hark writes',
              wrote,
              HarkType.body.copyWith(
                color: c.text,
                fontWeight: FontWeight.w500,
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// The things clean-up fixes, as checked chips.
class FixChips extends StatelessWidget {
  const FixChips({super.key, required this.items});

  final List<String> items;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return Semantics(
      container: true,
      label: 'What it fixes: ${items.join(', ')}',
      excludeSemantics: true,
      child: Wrap(
        spacing: 8,
        runSpacing: 8,
        children: [
          for (final item in items)
            Container(
              padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 5),
              decoration: BoxDecoration(
                color: c.hover,
                borderRadius: BorderRadius.circular(999),
                border: Border.all(color: c.line),
              ),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                spacing: 6,
                children: [
                  HarkIcon(HarkIcons.check, size: 12, color: c.done),
                  Text(item, style: HarkType.small.copyWith(color: c.text)),
                ],
              ),
            ),
        ],
      ),
    );
  }
}
