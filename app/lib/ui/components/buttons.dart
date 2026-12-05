import 'package:flutter/material.dart';

import '../icons.dart';
import '../tokens.dart';
import 'keycap.dart';
import 'pressable.dart';

enum HarkButtonVariant { primary, secondary, ghost }

class HarkButton extends StatelessWidget {
  const HarkButton({
    super.key,
    required this.label,
    required this.onPressed,
    this.variant = HarkButtonVariant.secondary,
    this.keys = const [],
    this.icon,
  });

  final String label;
  final VoidCallback? onPressed;
  final HarkButtonVariant variant;
  final List<String> keys;
  final HarkIcons? icon;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    final enabled = onPressed != null;
    return HarkPressable(
      onTap: onPressed,
      semanticLabel: label,
      builder: (context, hovered, focused) {
        final (bg, fg, border) = switch (variant) {
          HarkButtonVariant.primary => (
            hovered ? c.primaryFill.withValues(alpha: 0.88) : c.primaryFill,
            c.primaryInk,
            Colors.transparent,
          ),
          HarkButtonVariant.secondary => (
            hovered ? c.hover : c.raised,
            c.text,
            c.line,
          ),
          HarkButtonVariant.ghost => (
            hovered ? c.hover : Colors.transparent,
            c.focus,
            Colors.transparent,
          ),
        };
        return Opacity(
          opacity: enabled ? 1 : 0.45,
          child: Container(
            height: HarkSpace.controlHeightOf(context),
            padding: EdgeInsets.symmetric(
              horizontal: variant == HarkButtonVariant.ghost ? 8 : 14,
            ),
            decoration: BoxDecoration(
              color: bg,
              borderRadius: BorderRadius.circular(HarkRadius.control),
              border: Border.all(color: border),
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (icon != null) ...[
                  HarkIcon(icon!, color: fg),
                  const SizedBox(width: 8),
                ],
                Text(label, style: HarkType.label.copyWith(color: fg)),
                for (final k in keys) ...[const SizedBox(width: 4), Keycap(k)],
              ],
            ),
          ),
        );
      },
    );
  }
}
