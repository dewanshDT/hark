import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../data/providers.dart';
import '../../ui/ui.dart';

class AutoStopRow extends ConsumerWidget {
  const AutoStopRow({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final s = ref.watch(settingsProvider).value;
    if (s == null) return const SizedBox.shrink();
    return SettingRow(
      title: 'Stop after silence',
      description: 'Finishes by itself once you have spoken and then paused.',
      trailing: Segmented<int>(
        semanticLabel: 'Stop after silence',
        value: s.autoStopSeconds,
        options: const [
          SegmentOption(0, 'Off'),
          SegmentOption(2, '2 s'),
          SegmentOption(4, '4 s'),
          SegmentOption(8, '8 s'),
        ],
        onChanged: (v) => ref
            .read(settingsProvider.notifier)
            .change((s) => s.copyWith(autoStopSeconds: v)),
      ),
    );
  }
}
