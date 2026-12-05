import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../data/models.dart';
import '../../data/platform.dart';
import '../../data/providers.dart';
import '../../ui/ui.dart';
import '../section_page.dart';

/// Retention, recordings and Clear all. The History screen embeds this below
/// its list, so the settings stay in the History section.
class HistorySettingsPanel extends ConsumerWidget {
  const HistorySettingsPanel({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final caps = ref.watch(platformCapabilitiesProvider);
    final s = ref.watch(settingsProvider).value;
    if (s == null) return const SizedBox.shrink();
    final ctl = ref.read(settingsProvider.notifier);
    final count = ref.watch(historyCountProvider).value;
    final c = HarkColors.of(context);
    final keeping = s.retentionDays != Retention.none;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 14,
      children: [
        SettingGroup(
          children: [
            SettingRow(
              title: 'Keep history',
              description: switch (s.retentionDays) {
                Retention.forever => 'Dictations stay until you delete them.',
                Retention.none => 'Nothing is saved after it is inserted.',
                final d => 'Older than $d days is deleted for you.',
              },
              trailing: Segmented<int>(
                semanticLabel: 'Keep history',
                value: s.retentionDays,
                options: const [
                  SegmentOption(Retention.days7, '7 days'),
                  SegmentOption(Retention.days30, '30 days'),
                  SegmentOption(Retention.forever, 'Forever'),
                  SegmentOption(Retention.none, "Don't keep"),
                ],
                onChanged: (v) =>
                    ctl.change((s) => s.copyWith(retentionDays: v)),
              ),
            ),
            if (keeping)
              SettingRow(
                title: 'Keep recordings',
                description:
                    'Saves the audio with each dictation so a better model can redo it later.',
                trailing: HarkSwitch(
                  semanticLabel: 'Keep recordings',
                  value: s.keepRecordings,
                  onChanged: (v) =>
                      ctl.change((s) => s.copyWith(keepRecordings: v)),
                ),
              ),
          ],
        ),
        Row(
          children: [
            Expanded(
              child: InlineConfirm(
                label: 'Clear all history…',
                question: count == null
                    ? 'Delete everything in History? This cannot be undone.'
                    : 'Delete all $count dictations? This cannot be undone.',
                confirmLabel: 'Delete everything',
                onConfirm: () async {
                  await ref.read(historyRepositoryProvider).clearAll();
                  ref.invalidate(storageProvider);
                  ref.invalidate(historyCountProvider);
                },
              ),
            ),
          ],
        ),
        Text(
          caps.say('Raw text and recordings are only on this Mac.'),
          style: HarkType.small.copyWith(color: c.muted),
        ),
      ],
    );
  }
}

/// Stand-in body for the History route until the list screen embeds
/// [HistorySettingsPanel].
class HistorySettingsSection extends ConsumerWidget {
  const HistorySettingsSection({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) => SectionPage(
    title: 'History',
    subtitle: ref
        .watch(platformCapabilitiesProvider)
        .say('How long dictations are kept on this Mac.'),
    children: const [HistorySettingsPanel()],
  );
}
