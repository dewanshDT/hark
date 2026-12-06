import 'package:flutter/material.dart';

import '../tokens.dart';
import 'inputs.dart';
import 'pressable.dart';
import '../icons.dart';

class SettingGroup extends StatelessWidget {
  const SettingGroup({super.key, required this.children});

  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return Container(
      clipBehavior: Clip.antiAlias,
      decoration: BoxDecoration(
        color: c.raised,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: c.line),
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (var i = 0; i < children.length; i++) ...[
            if (i > 0) Divider(height: 1, thickness: 1, color: c.line),
            children[i],
          ],
        ],
      ),
    );
  }
}

class SettingRow extends StatelessWidget {
  const SettingRow({
    super.key,
    required this.title,
    this.description,
    this.trailing,
  });

  final String title;
  final String? description;
  final Widget? trailing;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    final text = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(title, style: HarkType.label.copyWith(color: c.text)),
        if (description != null) ...[
          const SizedBox(height: 3),
          Text(description!, style: HarkType.small.copyWith(color: c.muted)),
        ],
      ],
    );
    return Container(
      constraints: const BoxConstraints(minHeight: 44),
      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
      child: LayoutBuilder(
        builder: (context, box) {
          final t = trailing;
          if (t != null && box.maxWidth < 480 && t is! HarkSwitch) {
            return Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 10,
              children: [text, t],
            );
          }
          return Row(
            children: [
              Expanded(child: text),
              if (t != null) ...[const SizedBox(width: 20), t],
            ],
          );
        },
      ),
    );
  }
}

class WordChip extends StatelessWidget {
  const WordChip({super.key, required this.label, required this.onRemove});

  final String label;
  final VoidCallback? onRemove;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return Container(
      height: HarkSpace.phoneWidth(context) ? HarkSpace.touch : 28,
      padding: const EdgeInsets.only(left: 10, right: 4),
      decoration: BoxDecoration(
        color: c.raised,
        borderRadius: BorderRadius.circular(HarkRadius.chip),
        border: Border.all(color: c.line),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Text(
            label,
            style: HarkType.label.copyWith(
              color: c.text,
              fontWeight: FontWeight.w400,
            ),
          ),
          const SizedBox(width: 4),
          HarkRemoveButton(semanticLabel: 'Remove $label', onPressed: onRemove),
        ],
      ),
    );
  }
}

class ReplaceRow extends StatelessWidget {
  const ReplaceRow({
    super.key,
    required this.heard,
    required this.meant,
    required this.onRemove,
    this.onHeardChanged,
    this.onMeantChanged,
  });

  final String heard;
  final String meant;
  final VoidCallback? onRemove;
  final ValueChanged<String>? onHeardChanged;
  final ValueChanged<String>? onMeantChanged;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return Row(
      children: [
        Expanded(
          child: HarkTextField(
            initialValue: heard,
            semanticLabel: 'Heard',
            onChanged: onHeardChanged,
          ),
        ),
        SizedBox(
          width: 28,
          child: Center(
            child: Text('→', style: HarkType.body.copyWith(color: c.muted)),
          ),
        ),
        Expanded(
          child: HarkTextField(
            initialValue: meant,
            semanticLabel: 'Meant',
            onChanged: onMeantChanged,
          ),
        ),
        const SizedBox(width: 8),
        HarkRemoveButton(
          semanticLabel: 'Remove replacement',
          onPressed: onRemove,
        ),
      ],
    );
  }
}

/// A tappable row that opens a page: touch-sized, with a title, one line of current state and a
/// chevron. The phone's home list is a [SettingGroup] of these.
class NavRow extends StatelessWidget {
  const NavRow({
    super.key,
    required this.title,
    this.description,
    required this.onTap,
    this.attention = false,
  });

  final String title;
  final String? description;
  final VoidCallback? onTap;

  /// Something on the page needs the user; adds an amber dot.
  final bool attention;

  @override
  Widget build(BuildContext context) {
    final c = HarkColors.of(context);
    return HarkPressable(
      onTap: onTap,
      semanticLabel: attention ? '$title, needs attention' : title,
      radius: 0,
      builder: (context, hovered, _) => Container(
        constraints: const BoxConstraints(minHeight: 56),
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
        color: hovered ? c.hover : Colors.transparent,
        child: Row(
          children: [
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(title, style: HarkType.label.copyWith(color: c.text)),
                  if (description != null && description!.isNotEmpty) ...[
                    const SizedBox(height: 3),
                    Text(
                      description!,
                      style: HarkType.small.copyWith(color: c.muted),
                    ),
                  ],
                ],
              ),
            ),
            if (attention) ...[
              Container(
                width: 8,
                height: 8,
                decoration: BoxDecoration(
                  color: c.attention,
                  shape: BoxShape.circle,
                ),
              ),
              const SizedBox(width: 10),
            ],
            HarkIcon(HarkIcons.chevronRight, size: 18, color: c.muted),
          ],
        ),
      ),
    );
  }
}
