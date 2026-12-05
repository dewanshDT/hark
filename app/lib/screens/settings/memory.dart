import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'package:go_router/go_router.dart';

import '../../app/sections.dart';
import '../../data/models.dart';
import '../../data/platform.dart';
import '../../data/providers.dart';
import '../../ui/ui.dart';
import '../section_page.dart';
import 'reveal.dart';

String formatSize(double mb) =>
    mb >= 1000 ? '${(mb / 1000).toStringAsFixed(1)} GB' : '${mb.round()} MB';

class MemorySection extends ConsumerWidget {
  const MemorySection({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final caps = ref.watch(platformCapabilitiesProvider);
    final m = ref.watch(memoryProvider).value;
    final s = ref.watch(settingsProvider).value;
    final storage = ref.watch(storageProvider).value;
    final ctl = ref.read(settingsProvider.notifier);
    final c = HarkColors.of(context);
    final scale = m == null
        ? 500.0
        : (m.whileTalkingMb > m.rightNowMb ? m.whileTalkingMb : m.rightNowMb) *
              1.15;
    return SectionPage(
      title: 'Memory and storage',
      subtitle:
          'Hark is built to be light when you are not talking. Here is exactly what it is using.',
      children: [
        if (m != null) ...[
          MemoryMeter(
            totalMb: m.rightNowMb,
            scaleMb: scale,
            caption: m.speechLoaded || m.cleanupLoaded
                ? 'right now'
                : 'right now · no models loaded',
            segments: [
              MemorySegment('Hark', m.agentMb),
              MemorySegment('Speech model', m.speechMb, loaded: m.speechLoaded),
              if (s?.cleanupEnabled ?? false)
                MemorySegment(
                  'Clean-up model',
                  m.cleanupMb,
                  loaded: m.cleanupLoaded,
                ),
            ],
          ),
          MemoryMeter(
            totalMb: m.whileTalkingMb,
            scaleMb: scale,
            caption: 'while you talk',
            segments: [
              MemorySegment('Hark', m.agentMb),
              MemorySegment('Speech model', m.speechMb),
              if (s?.cleanupEnabled ?? false)
                MemorySegment('Clean-up model', m.cleanupMb),
            ],
          ),
        ],
        if (s != null)
          SettingGroup(
            children: [
              SettingRow(
                title: 'Load the speech model',
                description: s.loadPolicy == LoadPolicy.onTalk
                    ? 'Loads when you start talking. Your first words are buffered, so none are lost.'
                    : 'Stays in memory, so dictation starts instantly. Uses more memory all day.',
                trailing: Segmented<LoadPolicy>(
                  semanticLabel: 'Load the speech model',
                  value: s.loadPolicy,
                  options: const [
                    SegmentOption(LoadPolicy.onTalk, 'When I start talking'),
                    SegmentOption(LoadPolicy.keepReady, 'Keep it ready'),
                  ],
                  onChanged: (v) =>
                      ctl.change((s) => s.copyWith(loadPolicy: v)),
                ),
              ),
              if (s.loadPolicy == LoadPolicy.onTalk)
                SettingRow(
                  title: 'Unload models after',
                  description:
                      'How long Hark keeps models ready after you stop talking.',
                  trailing: Segmented<int>(
                    semanticLabel: 'Unload models after',
                    value: s.unloadAfterSeconds,
                    options: const [
                      SegmentOption(30, '30 s'),
                      SegmentOption(120, '2 min'),
                      SegmentOption(600, '10 min'),
                    ],
                    onChanged: (v) =>
                        ctl.change((s) => s.copyWith(unloadAfterSeconds: v)),
                  ),
                ),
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
        if (storage != null)
          SettingGroup(
            children: [
              SettingRow(
                title: 'Models on disk',
                description:
                    '${storage.modelCount} models · ${formatSize(storage.modelsMb)}',
                trailing: HarkButton(
                  label: 'Manage',
                  onPressed: () => context.go(SettingsSection.speechModel.path),
                ),
              ),
              SettingRow(
                title: 'Dictations and recordings',
                description: s?.keepRecordings ?? true
                    ? '${storage.recordingCount} recordings · ${formatSize(storage.recordingsMb)}'
                    : 'Recordings are off',
                trailing: HarkButton(
                  label: 'Show in Finder',
                  onPressed: () => revealDataFolder(ref),
                ),
              ),
            ],
          ),
        Text(
          caps.say('Models and recordings stay on this Mac.'),
          style: HarkType.small.copyWith(color: c.muted),
        ),
      ],
    );
  }
}
