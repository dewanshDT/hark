import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../data/languages.dart';
import '../data/models.dart';
import '../data/providers.dart';
import '../ui/ui.dart';

/// The languages this machine has a model for, as a dropdown. English and "Detect
/// automatically" lead and trail the list.
class LanguageSelect extends ConsumerWidget {
  const LanguageSelect({
    super.key,
    required this.value,
    required this.onChanged,
    this.width = 260,
  });

  final String value;
  final ValueChanged<String>? onChanged;
  final double width;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final languages = ref.watch(languagesProvider).value ?? const [];
    final options = [
      for (final l in languages) SelectOption(l.code, l.label),
      if (!languages.any((l) => l.code == value))
        SelectOption(value, Language.of(value).label),
    ];
    return HarkSelect<String>(
      semanticLabel: 'Language',
      options: options,
      value: value,
      onChanged: onChanged,
      width: width,
    );
  }
}

/// Which model Hark will use for [language], and what getting it costs.
class LanguageModelNote extends ConsumerWidget {
  const LanguageModelNote({super.key, required this.language});

  final String language;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = HarkColors.of(context);
    final rec = ref.watch(recommendationProvider(language)).value;
    final models =
        ref.watch(modelsProvider(ModelKind.speech)).value ?? const [];
    final pick = rec == null || rec.ids.isEmpty
        ? null
        : models.where((m) => m.id == rec.ids.first).firstOrNull;
    final note = pick == null
        ? null
        : pick.status == ModelStatus.ready
        ? 'Hark will use ${pick.name}, already on this computer.'
        : 'Hark will download ${pick.name} (${_size(pick.diskMb)}) for this.';
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 6,
      children: [
        if (note != null)
          Text(note, style: HarkType.body.copyWith(color: c.muted)),
        if (rec?.experimental ?? false)
          Text(
            'Every model struggles with ${Language.of(language).english}. Expect more mistakes than in other languages.',
            style: HarkType.small.copyWith(color: c.muted),
          ),
      ],
    );
  }
}

String _size(int mb) =>
    mb >= 1000 ? '${(mb / 1000).toStringAsFixed(1)} GB' : '$mb MB';
