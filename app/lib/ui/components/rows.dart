import 'package:flutter/material.dart';

import '../tokens.dart';
import 'inputs.dart';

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
    return Container(
      constraints: const BoxConstraints(minHeight: 44),
      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
      child: Row(
        children: [
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(title, style: HarkType.label.copyWith(color: c.text)),
                if (description != null) ...[
                  const SizedBox(height: 3),
                  Text(
                    description!,
                    style: HarkType.small.copyWith(color: c.muted),
                  ),
                ],
              ],
            ),
          ),
          if (trailing != null) ...[const SizedBox(width: 20), trailing!],
        ],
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
      height: 28,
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
