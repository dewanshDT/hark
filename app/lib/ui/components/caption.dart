import 'package:flutter/material.dart';

import '../icons.dart';
import '../tokens.dart';
import 'keycap.dart';
import 'pressable.dart';

const _bandWhite = HarkColors.captionText;

/// Pill action on the caption band. Primary is white (the caption's colour).
class CaptionAction extends StatelessWidget {
  const CaptionAction({
    super.key,
    required this.label,
    required this.onPressed,
    this.primary = false,
    this.keyLabel,
  });

  final String label;
  final VoidCallback? onPressed;
  final bool primary;
  final String? keyLabel;

  @override
  Widget build(BuildContext context) {
    final enabled = onPressed != null;
    return HarkPressable(
      onTap: onPressed,
      semanticLabel: label,
      radius: HarkRadius.full,
      builder: (context, hovered, focused) => Opacity(
        opacity: enabled ? 1 : 0.45,
        child: Container(
          constraints: const BoxConstraints(
            minHeight: HarkSpace.overlayActionHeight,
          ),
          padding: const EdgeInsets.symmetric(horizontal: 16),
          decoration: BoxDecoration(
            color: primary
                ? (hovered ? const Color(0xFFE8E8E8) : _bandWhite)
                : (hovered ? const Color(0xFF1C1C1C) : const Color(0xD1080808)),
            borderRadius: BorderRadius.circular(HarkRadius.full),
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Text(
                label,
                style: HarkType.body.copyWith(
                  height: 1.2,
                  color: primary ? const Color(0xFF111111) : _bandWhite,
                  fontWeight: primary ? FontWeight.w600 : FontWeight.w400,
                ),
              ),
              if (keyLabel != null) ...[
                const SizedBox(width: 8),
                Keycap(keyLabel!, onBand: primary),
              ],
            ],
          ),
        ),
      ),
    );
  }
}

enum CaptionStatusKind { listening, gettingReady, tidying, inserted, noCatch }

class CaptionStatus extends StatelessWidget {
  const CaptionStatus({
    super.key,
    required this.kind,
    this.elapsed,
    this.keyLabel = 'fn',
    this.app,
  });

  final CaptionStatusKind kind;
  final String? elapsed;
  final String keyLabel;
  final String? app;

  @override
  Widget build(BuildContext context) {
    final base = HarkType.label.copyWith(color: _bandWhite);
    final dim = base.copyWith(color: const Color(0xFFBBBBBB));
    final amber = HarkColors.dark.attention;
    final live = HarkColors.dark.live;
    final (leading, spans, color) = switch (kind) {
      CaptionStatusKind.listening => (
        _Dot(live),
        <Widget>[
          Text('Listening', style: base),
          if (elapsed != null) Text(' $elapsed', style: dim),
          Text(' · release ', style: base),
          Keycap(keyLabel, onBand: true),
          Text(' to finish', style: base),
        ],
        _bandWhite,
      ),
      CaptionStatusKind.gettingReady => (
        _Dot(amber),
        <Widget>[Text('Getting ready, still listening', style: base)],
        _bandWhite,
      ),
      CaptionStatusKind.tidying => (
        null,
        <Widget>[Text('Tidying up •••', style: base)],
        _bandWhite,
      ),
      CaptionStatusKind.inserted => (
        HarkIcon(HarkIcons.check, size: 12, color: HarkColors.dark.done),
        <Widget>[
          Text(app == null ? 'Inserted' : 'Inserted into $app', style: base),
        ],
        _bandWhite,
      ),
      CaptionStatusKind.noCatch => (
        null,
        <Widget>[Text("Didn't catch that", style: base.copyWith(color: amber))],
        amber,
      ),
    };
    return Semantics(
      container: true,
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 5),
        decoration: BoxDecoration(
          color: const Color(0xC7080808),
          borderRadius: BorderRadius.circular(HarkRadius.chip),
        ),
        child: DefaultTextStyle.merge(
          style: TextStyle(color: color),
          child: Wrap(
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              if (leading != null) ...[leading, const SizedBox(width: 8)],
              ...spans,
            ],
          ),
        ),
      ),
    );
  }
}

class _Dot extends StatelessWidget {
  const _Dot(this.color);
  final Color color;

  @override
  Widget build(BuildContext context) => Container(
    width: 8,
    height: 8,
    decoration: BoxDecoration(color: color, shape: BoxShape.circle),
  );
}

class CaptionToast extends StatelessWidget {
  const CaptionToast({
    super.key,
    required this.message,
    this.actionLabel,
    this.onAction,
  });

  final String message;
  final String? actionLabel;
  final VoidCallback? onAction;

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: EdgeInsets.fromLTRB(16, 6, actionLabel == null ? 16 : 6, 6),
      decoration: BoxDecoration(
        color: const Color(0xD9080808),
        borderRadius: BorderRadius.circular(HarkRadius.full),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Flexible(
            child: Text(
              message,
              style: HarkType.body.copyWith(color: _bandWhite),
            ),
          ),
          if (actionLabel != null)
            HarkPressable(
              onTap: onAction,
              semanticLabel: actionLabel,
              radius: HarkRadius.full,
              builder: (context, hovered, _) => Container(
                height: 32,
                padding: const EdgeInsets.symmetric(horizontal: 12),
                alignment: Alignment.center,
                child: Text(
                  actionLabel!,
                  style: HarkType.body.copyWith(
                    fontWeight: FontWeight.w600,
                    color: hovered
                        ? const Color(0xFFB6D0FF)
                        : HarkColors.dark.focus,
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}
