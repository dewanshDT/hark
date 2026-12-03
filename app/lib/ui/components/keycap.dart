import 'package:flutter/material.dart';

import '../tokens.dart';

class Keycap extends StatelessWidget {
  const Keycap(this.label, {super.key, this.onBand = false});

  final String label;

  /// Light keycap for use on the dark caption band.
  final bool onBand;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    final bg = onBand ? const Color(0xFFE9EAEE) : c.hover;
    final border = onBand ? const Color(0xFFC9CCD3) : c.lineStrong;
    final fg = onBand
        ? const Color(0xFF30343B)
        : (Theme.of(context).brightness == Brightness.dark
              ? const Color(0xFFD9DDE4)
              : c.text);
    return Semantics(
      label: label,
      excludeSemantics: true,
      child: Container(
        constraints: const BoxConstraints(minWidth: 20, minHeight: 20),
        height: 20,
        padding: const EdgeInsets.symmetric(horizontal: 5),
        decoration: BoxDecoration(
          color: bg,
          borderRadius: BorderRadius.circular(5),
          border: Border.all(color: border),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          mainAxisAlignment: MainAxisAlignment.center,
          children: [
            Text(
              label,
              style: TextStyle(
                fontFamily: HarkType.family,
                fontSize: 11,
                fontWeight: FontWeight.w600,
                height: 1.2,
                color: fg,
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Combination shown as separate caps, never "⌘+C" text.
class Keycaps extends StatelessWidget {
  const Keycaps(this.keys, {super.key, this.onBand = false});

  final List<String> keys;
  final bool onBand;

  @override
  Widget build(BuildContext context) {
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        for (var i = 0; i < keys.length; i++) ...[
          if (i > 0) const SizedBox(width: 4),
          Keycap(keys[i], onBand: onBand),
        ],
      ],
    );
  }
}
