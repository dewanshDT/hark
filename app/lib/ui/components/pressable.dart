import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../tokens.dart';

typedef PressableBuilder =
    Widget Function(BuildContext context, bool hovered, bool focused);

/// Hover, keyboard focus and activation in one place, so every control behaves
/// the same and exposes real button semantics.
class HarkPressable extends StatefulWidget {
  const HarkPressable({
    super.key,
    required this.onTap,
    required this.builder,
    this.semanticLabel,
    this.selected,
    this.toggled,
    this.radius = HarkRadius.control,
    this.focusRing = true,
  });

  final VoidCallback? onTap;
  final PressableBuilder builder;
  final String? semanticLabel;
  final bool? selected;
  final bool? toggled;
  final double radius;
  final bool focusRing;

  @override
  State<HarkPressable> createState() => _HarkPressableState();
}

class _HarkPressableState extends State<HarkPressable> {
  bool _hovered = false;
  bool _focused = false;

  @override
  Widget build(BuildContext context) {
    final enabled = widget.onTap != null;
    final c = HarkColors.of(context);
    Widget child = widget.builder(context, _hovered && enabled, _focused);
    if (widget.focusRing && _focused && enabled) {
      child = DecoratedBox(
        position: DecorationPosition.foreground,
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(widget.radius),
          border: Border.all(color: c.focus, width: 2),
        ),
        child: child,
      );
    }
    return Semantics(
      button: true,
      enabled: enabled,
      selected: widget.selected,
      toggled: widget.toggled,
      label: widget.semanticLabel,
      container: true,
      child: ExcludeSemantics(
        excluding: widget.semanticLabel != null,
        child: FocusableActionDetector(
          enabled: enabled,
          mouseCursor: enabled
              ? SystemMouseCursors.click
              : SystemMouseCursors.basic,
          onShowHoverHighlight: (v) => setState(() => _hovered = v),
          onShowFocusHighlight: (v) => setState(() => _focused = v),
          actions: {
            ActivateIntent: CallbackAction<ActivateIntent>(
              onInvoke: (_) {
                widget.onTap?.call();
                return null;
              },
            ),
          },
          shortcuts: const {
            SingleActivator(LogicalKeyboardKey.space): ActivateIntent(),
          },
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: widget.onTap,
            child: child,
          ),
        ),
      ),
    );
  }
}
