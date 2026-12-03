import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../app/sections.dart';
import '../data/models.dart';
import '../data/providers.dart';
import '../ui/ui.dart';
import 'section_page.dart';

Widget settingsBody(SettingsSection section) => switch (section) {
  SettingsSection.general => const GeneralSection(),
  SettingsSection.captions => const CaptionsSection(),
  SettingsSection.speechModel => const ModelSection(kind: ModelKind.speech),
  SettingsSection.cleanup => const ModelSection(kind: ModelKind.cleanup),
  SettingsSection.vocabulary => const VocabularySection(),
  SettingsSection.memory => const MemorySection(),
  SettingsSection.history => const SizedBox.shrink(),
};

class GeneralSection extends ConsumerWidget {
  const GeneralSection({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final s = ref.watch(settingsProvider).value;
    if (s == null) return const SizedBox.shrink();
    final ctl = ref.read(settingsProvider.notifier);
    return SectionPage(
      title: 'General',
      subtitle: 'How you start and finish dictating.',
      children: [
        SettingGroup(
          children: [
            SettingRow(
              title: 'Shortcut',
              description: 'Works in every app.',
              trailing: ShortcutField(
                keys: s.shortcut,
                prefix: s.startMode == StartMode.hold ? 'Hold' : 'Tap',
                onChange: () {},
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
            SettingRow(
              title: 'Open at login',
              description:
                  'Hark waits in the menu bar and uses a few MB until you talk.',
              trailing: HarkSwitch(
                semanticLabel: 'Open at login',
                value: s.openAtLogin,
                onChanged: (v) => ctl.change((s) => s.copyWith(openAtLogin: v)),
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
      ],
    );
  }
}

class CaptionsSection extends ConsumerWidget {
  const CaptionsSection({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final s = ref.watch(settingsProvider).value;
    if (s == null) return const SizedBox.shrink();
    final ctl = ref.read(settingsProvider.notifier);
    return SectionPage(
      title: 'Captions',
      subtitle:
          'How your words look while you talk. The preview updates as you change things.',
      children: [
        SettingGroup(
          children: [
            SettingRow(
              title: 'Position',
              trailing: Segmented<CaptionPlacement>(
                semanticLabel: 'Position',
                value: s.placement,
                options: const [
                  SegmentOption(CaptionPlacement.bottom, 'Bottom'),
                  SegmentOption(CaptionPlacement.top, 'Top'),
                  SegmentOption(CaptionPlacement.corner, 'Corner'),
                ],
                onChanged: (v) => ctl.change((s) => s.copyWith(placement: v)),
              ),
            ),
            if (s.placement == CaptionPlacement.corner)
              SettingRow(
                title: 'Corner',
                trailing: Segmented<Side>(
                  semanticLabel: 'Corner',
                  value: s.cornerSide,
                  options: const [
                    SegmentOption(Side.left, 'Left'),
                    SegmentOption(Side.right, 'Right'),
                  ],
                  onChanged: (v) =>
                      ctl.change((s) => s.copyWith(cornerSide: v)),
                ),
              ),
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
              child: HarkSlider(
                label: 'Text size',
                value: s.captionSize.toDouble(),
                min: 14,
                max: 40,
                divisions: 26,
                valueText: '${s.captionSize} px',
                onChanged: (v) =>
                    ctl.change((s) => s.copyWith(captionSize: v.round())),
              ),
            ),
          ],
        ),
      ],
    );
  }
}

class ModelSection extends ConsumerWidget {
  const ModelSection({super.key, required this.kind});

  final ModelKind kind;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final models = ref.watch(modelsProvider(kind)).value ?? const [];
    final s = ref.watch(settingsProvider).value;
    final repo = ref.read(modelsRepositoryProvider);
    final speech = kind == ModelKind.speech;
    final selected = speech ? s?.speechModelId : s?.cleanupModelId;
    return SectionPage(
      title: speech ? 'Speech model' : 'Clean-up',
      subtitle: speech
          ? 'Accuracy is words right on LibriSpeech. Speed is measured on this Mac.'
          : 'Tidies punctuation and filler words after you speak.',
      children: [
        if (!speech && s != null)
          SettingGroup(
            children: [
              SettingRow(
                title: 'Clean up text',
                trailing: HarkSwitch(
                  semanticLabel: 'Clean up text',
                  value: s.cleanupEnabled,
                  onChanged: (v) => ref
                      .read(settingsProvider.notifier)
                      .change((s) => s.copyWith(cleanupEnabled: v)),
                ),
              ),
            ],
          ),
        Column(
          children: [
            for (final m in models)
              Padding(
                padding: const EdgeInsets.only(bottom: 8),
                child: ModelTile(
                  name: m.name,
                  description: m.description,
                  accuracy: m.accuracy,
                  speed: m.speed,
                  recommended: m.recommended,
                  selected: m.id == selected,
                  state: switch (m.status) {
                    ModelStatus.ready => ModelTileState.ready,
                    ModelStatus.downloading => ModelTileState.downloading,
                    ModelStatus.notDownloaded => ModelTileState.notDownloaded,
                  },
                  onSelect: () => ref
                      .read(settingsProvider.notifier)
                      .change(
                        (s) => speech
                            ? s.copyWith(speechModelId: m.id)
                            : s.copyWith(cleanupModelId: m.id),
                      ),
                  onDownload: () => repo.download(m.id),
                  onCancel: () => repo.cancelDownload(m.id),
                  onMeasure: () => repo.measure(m.id),
                ),
              ),
          ],
        ),
      ],
    );
  }
}

class VocabularySection extends ConsumerWidget {
  const VocabularySection({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final s = ref.watch(settingsProvider).value;
    if (s == null) return const SizedBox.shrink();
    final ctl = ref.read(settingsProvider.notifier);
    return SectionPage(
      title: 'Vocabulary',
      subtitle: 'Names and terms Hark should get right.',
      children: [
        HarkTextField(
          hint: 'Add a word, e.g. Kubernetes',
          onSubmitted: (w) {
            if (w.trim().isEmpty) return;
            ctl.change(
              (s) => s.copyWith(vocabulary: [...s.vocabulary, w.trim()]),
            );
          },
        ),
        Wrap(
          spacing: 10,
          runSpacing: 10,
          children: [
            for (final w in s.vocabulary)
              WordChip(
                label: w,
                onRemove: () => ctl.change(
                  (s) => s.copyWith(
                    vocabulary: s.vocabulary.where((x) => x != w).toList(),
                  ),
                ),
              ),
          ],
        ),
        Column(
          children: [
            for (final e in s.replacements.entries)
              Padding(
                padding: const EdgeInsets.only(bottom: 8),
                child: ReplaceRow(
                  key: ValueKey(e.key),
                  heard: e.key,
                  meant: e.value,
                  onRemove: () => ctl.change(
                    (s) => s.copyWith(
                      replacements: Map.of(s.replacements)..remove(e.key),
                    ),
                  ),
                ),
              ),
          ],
        ),
      ],
    );
  }
}

class MemorySection extends ConsumerWidget {
  const MemorySection({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final m = ref.watch(memoryProvider).value;
    final s = ref.watch(settingsProvider).value;
    final ctl = ref.read(settingsProvider.notifier);
    return SectionPage(
      title: 'Memory and storage',
      subtitle: 'Models load when you talk and unload when you stop.',
      children: [
        if (m != null)
          MemoryMeter(
            totalMb: m.rightNowMb,
            caption: 'right now · idle',
            segments: [
              MemorySegment('Hark', m.agentMb),
              MemorySegment('Speech model', m.speechMb, loaded: m.speechLoaded),
              MemorySegment(
                'Clean-up model',
                m.cleanupMb,
                loaded: m.cleanupLoaded,
              ),
            ],
          ),
        if (s != null)
          SettingGroup(
            children: [
              SettingRow(
                title: 'Keep recordings',
                description:
                    'Audio stays on this Mac so you can re-run it later.',
                trailing: HarkSwitch(
                  semanticLabel: 'Keep recordings',
                  value: s.keepRecordings,
                  onChanged: (v) =>
                      ctl.change((s) => s.copyWith(keepRecordings: v)),
                ),
              ),
            ],
          ),
      ],
    );
  }
}
