import 'package:flutter/material.dart';

import '../tokens.dart';
import 'buttons.dart';
import 'model.dart';
import 'pressable.dart';

/// A radio card: one of a few mutually exclusive choices with an explanation.
class ChoiceCard extends StatelessWidget {
  const ChoiceCard({
    super.key,
    required this.title,
    required this.description,
    required this.selected,
    required this.onSelect,
    this.badge,
  });

  final String title;
  final String description;
  final bool selected;
  final VoidCallback? onSelect;
  final String? badge;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return HarkPressable(
      onTap: onSelect,
      semanticLabel: title,
      selected: selected,
      radius: 12,
      builder: (context, hovered, _) => Container(
        padding: const EdgeInsets.all(14),
        decoration: BoxDecoration(
          color: hovered ? c.hover : c.raised,
          borderRadius: BorderRadius.circular(12),
          border: Border.all(
            color: selected ? c.focus : c.line,
            width: selected ? 1.5 : 1,
          ),
        ),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            HarkRadio(on: selected, enabled: true),
            const SizedBox(width: 14),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Wrap(
                    crossAxisAlignment: WrapCrossAlignment.center,
                    spacing: 8,
                    children: [
                      Text(
                        title,
                        style: HarkType.body.copyWith(
                          color: c.text,
                          fontWeight: FontWeight.w500,
                        ),
                      ),
                      if (badge != null)
                        Container(
                          padding: const EdgeInsets.symmetric(
                            horizontal: 6,
                            vertical: 1,
                          ),
                          decoration: BoxDecoration(
                            color: c.focus.withValues(alpha: 0.16),
                            borderRadius: BorderRadius.circular(4),
                          ),
                          child: Text(
                            badge!,
                            style: HarkType.small.copyWith(
                              fontSize: 11,
                              fontWeight: FontWeight.w600,
                              color: c.focus,
                            ),
                          ),
                        ),
                    ],
                  ),
                  const SizedBox(height: 3),
                  Text(
                    description,
                    style: HarkType.small.copyWith(color: c.muted),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// A destructive action that asks for confirmation in place. Never red: the
/// colour is kept for the live mic.
class InlineConfirm extends StatefulWidget {
  const InlineConfirm({
    super.key,
    required this.label,
    required this.question,
    required this.confirmLabel,
    required this.onConfirm,
  });

  final String label;
  final String question;
  final String confirmLabel;
  final VoidCallback onConfirm;

  @override
  State<InlineConfirm> createState() => _InlineConfirmState();
}

class _InlineConfirmState extends State<InlineConfirm> {
  bool _asking = false;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    if (!_asking) {
      return HarkButton(
        label: widget.label,
        onPressed: () => setState(() => _asking = true),
      );
    }
    return Wrap(
      spacing: 10,
      runSpacing: 8,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        Text(widget.question, style: HarkType.label.copyWith(color: c.text)),
        HarkButton(
          label: widget.confirmLabel,
          onPressed: () {
            setState(() => _asking = false);
            widget.onConfirm();
          },
        ),
        HarkButton(
          label: 'Keep it',
          variant: HarkButtonVariant.ghost,
          onPressed: () => setState(() => _asking = false),
        ),
      ],
    );
  }
}
