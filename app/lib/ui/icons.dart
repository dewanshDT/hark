import 'package:flutter/material.dart';
import 'package:flutter_svg/flutter_svg.dart';

/// Icons on a 20 px grid, 1.6 px round strokes. Paths only; colour comes from
/// the call site so the same glyph works in every state and theme.
enum HarkIcons {
  waveform('M3 8v4M7 5v10M11 3v14M15 6v8'),
  mic(
    'M10 3a2.5 2.5 0 0 1 2.5 2.5v4a2.5 2.5 0 0 1-5 0v-4A2.5 2.5 0 0 1 10 3zM5 9.5a5 5 0 0 0 10 0M10 14.5V17',
  ),
  keyboard('M3 6h14v9H3zM6 9h1M9 9h1M12 9h1M6 12h8'),
  captions('M3 5h14v10H3zM6 8.6h8M6 11.4h5'),
  model('M6 6h8v8H6zM8 3v3M12 3v3M8 14v3M12 14v3M3 8h3M3 12h3M14 8h3M14 12h3'),
  cleanup('M4 6h8M4 10h12M4 14h6M14 13l2 2 2-3'),
  vocabulary('M5 4h9a1 1 0 0 1 1 1v11H6a1 1 0 0 1-1-1zM5 13h10'),
  history('M10 6v4l3 2M3.5 10a6.5 6.5 0 1 0 2-4.7M3 3v3h3'),
  memory('M3 7h14v6H3zM6 7v6M10 7v6M14 7v6M5 15v2M15 15v2'),
  check('M4 10.5l4 4L16 6'),
  close('M5 5l10 10M15 5L5 15'),
  search('M9 15a6 6 0 1 0 0-12 6 6 0 0 0 0 12zM17 17l-3.5-3.5'),
  chevronDown('M5 8l5 5 5-5'),
  chevronRight('M8 5l5 5-5 5'),
  arrowRight('M4 10h12M11 5l5 5-5 5'),
  info('M10 17a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM10 9v4M10 6.5v.01');

  const HarkIcons(this.path);
  final String path;

  String svg(Color color, double strokeWidth) {
    final hex = (color.toARGB32() & 0xFFFFFF).toRadixString(16).padLeft(6, '0');
    final opacity = color.a;
    return '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" '
        'stroke="#$hex" stroke-opacity="$opacity" stroke-width="$strokeWidth" '
        'stroke-linecap="round" stroke-linejoin="round"><path d="$path"/></svg>';
  }
}

class HarkIcon extends StatelessWidget {
  const HarkIcon(
    this.icon, {
    super.key,
    this.size = 16,
    this.color,
    this.strokeWidth = 1.6,
  });

  final HarkIcons icon;
  final double size;
  final Color? color;
  final double strokeWidth;

  @override
  Widget build(BuildContext context) {
    final c = color ?? DefaultTextStyle.of(context).style.color ?? Colors.white;
    return SvgPicture.string(
      icon.svg(c, strokeWidth),
      width: size,
      height: size,
      excludeFromSemantics: true,
    );
  }
}
