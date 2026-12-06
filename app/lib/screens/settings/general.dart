import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../data/models.dart';
import '../../data/platform.dart';
import '../../data/providers.dart';
import '../../ui/ui.dart';
import '../permission_rows.dart';
import '../section_page.dart';
import 'auto_stop_row.dart';
import 'shortcut_setting.dart';

class GeneralSection extends ConsumerWidget {
  const GeneralSection({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final s = ref.watch(settingsProvider).value;
    final caps = ref.watch(platformCapabilitiesProvider);
    if (s == null) return const SizedBox.shrink();
    final ctl = ref.read(settingsProvider.notifier);
    return SectionPage(
      title: 'General',
      subtitle: caps.android
          ? 'How the bubble starts and finishes dictating.'
          : 'How you start and finish dictating.',
      children: [
        SettingGroup(
          children: [
            if (caps.hasShortcut)
              SettingRow(
                title: 'Shortcut',
                description: 'Works in every app.',
                trailing: const ShortcutSetting(),
              ),
            SettingRow(
              title: 'Language',
              description: 'What you speak. More languages later.',
              trailing: Segmented<String>(
                semanticLabel: 'Language',
                value: 'en',
                options: const [SegmentOption('en', 'English')],
                onChanged: null,
              ),
            ),
            SettingRow(
              title: 'Start and stop',
              trailing: Segmented<StartMode>(
                semanticLabel: 'Start and stop',
                value: s.startMode,
                options: const [
                  SegmentOption(StartMode.hold, 'Hold to talk'),
                  SegmentOption(StartMode.toggle, 'Press to toggle'),
                ],
                onChanged: (v) => ctl.change((s) => s.copyWith(startMode: v)),
              ),
            ),
            if (s.startMode == StartMode.toggle) const AutoStopRow(),
            SettingRow(
              title: 'When you finish',
              trailing: Segmented<InsertMode>(
                semanticLabel: 'When you finish',
                value: s.insertMode,
                options: const [
                  SegmentOption(InsertMode.auto, 'Insert right away'),
                  SegmentOption(InsertMode.review, 'Let me review'),
                ],
                onChanged: (v) => ctl.change((s) => s.copyWith(insertMode: v)),
              ),
            ),
          ],
        ),
        SettingGroup(
          children: [
            if (!caps.android)
              SettingRow(
                title: caps.loginLabel,
                description:
                    'Hark waits in the ${caps.trayName} and uses a few MB until you talk.',
                trailing: HarkSwitch(
                  semanticLabel: caps.loginLabel,
                  value: s.openAtLogin,
                  onChanged: (v) =>
                      ctl.change((s) => s.copyWith(openAtLogin: v)),
                ),
              ),
            SettingRow(
              title: 'Sound when listening starts',
              description: 'A soft tick, for when your eyes are elsewhere.',
              trailing: HarkSwitch(
                semanticLabel: 'Sound when listening starts',
                value: s.startSound,
                onChanged: (v) => ctl.change((s) => s.copyWith(startSound: v)),
              ),
            ),
          ],
        ),
        Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: 8,
          children: [
            Text(
              'Permissions',
              style: HarkType.label.copyWith(
                color: HarkColors.of(context).text,
              ),
            ),
            const HarkPermissionRow(HarkPermission.microphone),
            if (caps.android) const HarkPermissionRow(HarkPermission.overlay),
            if (!caps.windows)
              const HarkPermissionRow(HarkPermission.accessibility),
            if (caps.android) ...const [
              HarkPermissionRow(HarkPermission.notifications),
              HarkPermissionRow(HarkPermission.battery),
            ],
          ],
        ),
      ],
    );
  }
}
