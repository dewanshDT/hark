import 'package:flutter/material.dart';

import '../icons.dart';
import '../tokens.dart';
import 'buttons.dart';
import 'pressable.dart';

class NavItem extends StatelessWidget {
  const NavItem({
    super.key,
    required this.icon,
    required this.label,
    required this.selected,
    required this.onTap,
    this.attention = false,
  });

  final HarkIcons icon;
  final String label;
  final bool selected;
  final bool attention;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return HarkPressable(
      onTap: onTap,
      semanticLabel: attention ? '$label, needs attention' : label,
      selected: selected,
      radius: 8,
      builder: (context, hovered, _) {
        final fg = selected ? c.text : c.text.withValues(alpha: 0.85);
        return Container(
          height: 32,
          padding: const EdgeInsets.symmetric(horizontal: 10),
          decoration: BoxDecoration(
            color: selected
                ? c.hover
                : (hovered ? c.raised : Colors.transparent),
            borderRadius: BorderRadius.circular(8),
          ),
          child: Row(
            children: [
              HarkIcon(icon, color: fg),
              const SizedBox(width: 10),
              Expanded(
                child: Text(
                  label,
                  overflow: TextOverflow.ellipsis,
                  style: HarkType.label.copyWith(
                    color: fg,
                    fontWeight: selected ? FontWeight.w500 : FontWeight.w400,
                  ),
                ),
              ),
              if (attention)
                Container(
                  width: 8,
                  height: 8,
                  decoration: BoxDecoration(
                    color: c.attention,
                    shape: BoxShape.circle,
                  ),
                ),
            ],
          ),
        );
      },
    );
  }
}

enum PermissionState { granted, needed, denied }

class PermissionRow extends StatelessWidget {
  const PermissionRow({
    super.key,
    required this.icon,
    required this.title,
    required this.description,
    required this.state,
    this.actionLabel,
    this.onAction,
    this.disabled = false,
  });

  final HarkIcons icon;
  final String title;
  final String description;
  final PermissionState state;
  final String? actionLabel;
  final VoidCallback? onAction;

  /// The action is off, for example because Hark isn't running; [description] says why.
  final bool disabled;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    final granted = state == PermissionState.granted;
    return Semantics(
      container: true,
      label: '$title, ${granted ? 'allowed' : 'needs permission'}',
      child: Container(
        padding: const EdgeInsets.all(12),
        decoration: BoxDecoration(
          color: c.raised,
          borderRadius: BorderRadius.circular(12),
          border: Border.all(color: granted ? c.line : c.attention),
        ),
        child: Row(
          children: [
            granted
                ? HarkIcon(
                    HarkIcons.check,
                    size: 20,
                    color: c.done,
                    strokeWidth: 1.8,
                  )
                : Container(
                    width: 20,
                    height: 20,
                    decoration: BoxDecoration(
                      shape: BoxShape.circle,
                      border: Border.all(color: c.attention, width: 1.8),
                    ),
                  ),
            const SizedBox(width: 12),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(title, style: HarkType.label.copyWith(color: c.text)),
                  const SizedBox(height: 2),
                  Text(
                    description,
                    style: HarkType.small.copyWith(color: c.muted),
                  ),
                ],
              ),
            ),
            if (!granted && actionLabel != null) ...[
              const SizedBox(width: 12),
              HarkButton(
                label: actionLabel!,
                variant: HarkButtonVariant.primary,
                onPressed: disabled ? null : onAction,
              ),
            ],
          ],
        ),
      ),
    );
  }
}

class HarkBanner extends StatelessWidget {
  const HarkBanner({super.key, required this.message, this.actions = const []});

  final String message;
  final List<Widget> actions;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
      decoration: BoxDecoration(
        color: c.attentionTint,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: c.attentionEdge),
      ),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Container(
            width: 8,
            height: 8,
            margin: const EdgeInsets.only(top: 6),
            decoration: BoxDecoration(
              color: c.attention,
              shape: BoxShape.circle,
            ),
          ),
          const SizedBox(width: 12),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  message,
                  style: HarkType.label.copyWith(
                    color: c.text,
                    fontWeight: FontWeight.w400,
                    height: 1.45,
                  ),
                ),
                if (actions.isNotEmpty) ...[
                  const SizedBox(height: 8),
                  Wrap(spacing: 10, runSpacing: 8, children: actions),
                ],
              ],
            ),
          ),
        ],
      ),
    );
  }
}

class EmptyState extends StatelessWidget {
  const EmptyState({
    super.key,
    required this.title,
    required this.body,
    this.icon = HarkIcons.captions,
  });

  final String title;
  final Widget body;
  final HarkIcons icon;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 24),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          HarkIcon(icon, size: 28, color: c.muted, strokeWidth: 1.4),
          const SizedBox(height: 10),
          Text(title, style: HarkType.label.copyWith(color: c.text)),
          const SizedBox(height: 10),
          ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 280),
            child: DefaultTextStyle(
              style: HarkType.small.copyWith(color: c.muted),
              textAlign: TextAlign.center,
              child: body,
            ),
          ),
        ],
      ),
    );
  }
}

class StepDots extends StatelessWidget {
  const StepDots({super.key, required this.count, required this.current});

  final int count;

  /// Zero-based index of the current step.
  final int current;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return Semantics(
      container: true,
      label: 'Step ${current + 1} of $count',
      child: ExcludeSemantics(
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            for (var i = 0; i < count; i++) ...[
              if (i > 0) const SizedBox(width: 10),
              Container(
                width: 24,
                height: 6,
                decoration: BoxDecoration(
                  color: i < current
                      ? c.done
                      : (i == current ? c.text : c.line),
                  borderRadius: BorderRadius.circular(3),
                ),
              ),
            ],
            const SizedBox(width: 16),
            Text(
              '${current + 1} of $count',
              style: HarkType.tabularOf(
                HarkType.small,
              ).copyWith(color: c.muted),
            ),
          ],
        ),
      ),
    );
  }
}

/// Full-width step progress for the phone: done steps green, the current one bright.
class StepBars extends StatelessWidget {
  const StepBars({super.key, required this.count, required this.current});

  final int count;

  /// Zero-based index of the current step.
  final int current;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return Semantics(
      container: true,
      label: 'Step ${current + 1} of $count',
      child: ExcludeSemantics(
        child: Row(
          children: [
            for (var i = 0; i < count; i++) ...[
              if (i > 0) const SizedBox(width: 6),
              Expanded(
                child: Container(
                  height: 6,
                  decoration: BoxDecoration(
                    color: i < current
                        ? c.done
                        : (i == current ? c.text : c.line),
                    borderRadius: BorderRadius.circular(3),
                  ),
                ),
              ),
            ],
          ],
        ),
      ),
    );
  }
}
