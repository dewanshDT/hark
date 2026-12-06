import 'package:flutter/material.dart';

import '../tokens.dart';
import 'buttons.dart';
import 'caption.dart';

/// A short confirmation at the bottom of the window, with an optional action such as Undo.
/// Announced to screen readers when it appears.
class HarkToast extends StatelessWidget {
  const HarkToast({
    super.key,
    required this.message,
    this.actionLabel,
    this.onAction,
  });

  final String message;
  final String? actionLabel;
  final VoidCallback? onAction;

  @override
  Widget build(BuildContext context) => Semantics(
    liveRegion: true,
    container: true,
    child: CaptionToast(
      message: message,
      actionLabel: actionLabel,
      onAction: onAction,
    ),
  );
}

/// One line saying what failed, with the retry beside it.
class InlineError extends StatelessWidget {
  const InlineError({
    super.key,
    required this.message,
    this.retryLabel = 'Retry',
    this.onRetry,
  });

  final String message;
  final String retryLabel;
  final VoidCallback? onRetry;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return Semantics(
      liveRegion: true,
      container: true,
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Container(
            width: 8,
            height: 8,
            decoration: BoxDecoration(
              color: c.attention,
              shape: BoxShape.circle,
            ),
          ),
          const SizedBox(width: 8),
          Flexible(
            child: Tooltip(
              message: message,
              child: Text(
                message,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: HarkType.small.copyWith(color: c.text),
              ),
            ),
          ),
          if (onRetry != null)
            HarkButton(
              label: retryLabel,
              variant: HarkButtonVariant.ghost,
              onPressed: onRetry,
            ),
        ],
      ),
    );
  }
}

/// Hark's mark: a caption band outline holding two lines of text.
class HarkMark extends StatelessWidget {
  const HarkMark({super.key, this.size = 44, this.color});

  final double size;
  final Color? color;

  @override
  Widget build(BuildContext context) => Semantics(
    label: 'Hark',
    image: true,
    child: ExcludeSemantics(
      child: CustomPaint(
        size: Size(size, size),
        painter: _MarkPainter(color ?? HarkColors.of(context).text),
      ),
    ),
  );
}

/// A small indeterminate spinner for work with no progress to show.
class HarkSpinner extends StatelessWidget {
  const HarkSpinner({super.key, this.size = 16});

  final double size;

  @override
  Widget build(BuildContext context) => SizedBox(
    width: size,
    height: size,
    child: CircularProgressIndicator(
      strokeWidth: 2,
      color: HarkColors.of(context).muted,
    ),
  );
}

/// A strip of menu bar (or Windows system tray) with Hark's caption-band mark in it, to show where Hark lives.
class MenuBarHint extends StatelessWidget {
  const MenuBarHint({super.key, this.taskbar = false});

  /// The Windows wording: the strip is the taskbar with its system tray.
  final bool taskbar;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return Semantics(
      label: taskbar
          ? 'The Hark icon in the system tray, near the clock'
          : 'The Hark icon in the menu bar, near the clock',
      child: ExcludeSemantics(
        child: Container(
          height: 28,
          width: 168,
          padding: const EdgeInsets.symmetric(horizontal: 10),
          decoration: BoxDecoration(
            color: c.stage,
            borderRadius: BorderRadius.circular(6),
            border: Border.all(color: c.line),
          ),
          child: Row(
            mainAxisAlignment: MainAxisAlignment.end,
            children: [
              Container(
                width: 14,
                height: 4,
                decoration: BoxDecoration(
                  color: c.muted,
                  borderRadius: BorderRadius.circular(2),
                ),
              ),
              const SizedBox(width: 10),
              CustomPaint(
                size: const Size(22, 22),
                painter: _MarkPainter(c.text),
              ),
              const SizedBox(width: 10),
              Container(
                width: 14,
                height: 4,
                decoration: BoxDecoration(
                  color: c.muted,
                  borderRadius: BorderRadius.circular(2),
                ),
              ),
              const SizedBox(width: 10),
              Text('9:41', style: HarkType.small.copyWith(color: c.muted)),
            ],
          ),
        ),
      ),
    );
  }
}

/// The menu bar icon: a caption band outline holding two lines of text.
class _MarkPainter extends CustomPainter {
  const _MarkPainter(this.color);

  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final k = size.width / 44;
    final p = Paint()
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = 3.2 * k
      ..strokeCap = StrokeCap.round;
    canvas.drawRRect(
      RRect.fromRectAndRadius(
        Rect.fromLTWH(4 * k, 11 * k, 36 * k, 22 * k),
        Radius.circular(4 * k),
      ),
      p,
    );
    canvas.drawLine(Offset(11 * k, 18.8 * k), Offset(33 * k, 18.8 * k), p);
    canvas.drawLine(Offset(11 * k, 25.2 * k), Offset(22 * k, 25.2 * k), p);
  }

  @override
  bool shouldRepaint(_MarkPainter old) => old.color != color;
}
