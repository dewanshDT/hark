import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../data/models.dart';
import '../../data/platform.dart';
import '../../data/providers.dart';
import '../../ui/ui.dart';
import '../cleanup_check.dart';
import '../section_page.dart';

const cleanupFixes = [
  'Punctuation and capitals',
  'Filler words like "um"',
  'Spoken corrections',
  'Repeated words',
  'Your vocabulary',
];

String cleanupTiming(double? seconds) => seconds == null
    ? 'Not measured'
    : 'About ${_secondsLabel(seconds)} per sentence here';

String _secondsLabel(double s) {
  final text = s < 10 ? s.toStringAsFixed(1) : s.round().toString();
  return '${text.endsWith('.0') ? text.substring(0, text.length - 2) : text} s';
}

const cleanupExample = (
  said: "um so let's meet on tuesday no wait wednesday at three",
  wrote: "Let's meet on Wednesday at three.",
);

/// The Speech model and Clean-up sections: one list of [ModelTile]s each.
class ModelSection extends ConsumerStatefulWidget {
  const ModelSection({super.key, required this.kind});

  final ModelKind kind;

  @override
  ConsumerState<ModelSection> createState() => _ModelSectionState();
}

class _ModelSectionState extends ConsumerState<ModelSection> {
  final Map<String, double> _progress = {};
  bool _measuring = false;
  final Set<String> _switchWhenReady = {};
  final Map<String, String> _errors = {};

  ModelKind get kind => widget.kind;

  Future<void> _measureAll(List<ModelInfo> models) async {
    setState(() => _measuring = true);
    for (final m in models.where((m) => m.status == ModelStatus.ready)) {
      await _measure(m.id);
      if (!mounted) return;
    }
    setState(() => _measuring = false);
  }

  Future<void> _measure(String id) async {
    setState(() => _errors.remove(id));
    try {
      await ref.read(modelsRepositoryProvider).measure(id);
    } catch (e) {
      if (mounted) setState(() => _errors[id] = "Speed test failed: $e");
    }
    ref.invalidate(modelsProvider(kind));
  }

  Future<void> _download(String id) async {
    setState(() => _errors.remove(id));
    try {
      await ref.read(modelsRepositoryProvider).download(id);
    } catch (e) {
      if (mounted) setState(() => _errors[id] = "Download failed: $e");
    }
    ref.invalidate(modelsProvider(kind));
  }

  Future<void> _delete(String id) async {
    try {
      await ref.read(modelsRepositoryProvider).delete(id);
    } catch (e) {
      if (mounted) setState(() => _errors[id] = "Couldn't delete it: $e");
    }
    ref.invalidate(modelsProvider(kind));
    ref.invalidate(storageProvider);
  }

  Future<void> _select(String id) => ref
      .read(settingsProvider.notifier)
      .change(
        (s) => kind == ModelKind.speech
            ? s.copyWith(speechModelId: id)
            : s.copyWith(cleanupModelId: id),
      );

  Future<void> _choose(ModelInfo m) async {
    switch (m.status) {
      case ModelStatus.ready:
        await _select(m.id);
      case ModelStatus.notDownloaded:
        _switchWhenReady.add(m.id);
        await _download(m.id);
      case ModelStatus.downloading:
        _switchWhenReady.add(m.id);
    }
  }

  @override
  Widget build(BuildContext context) {
    final caps = ref.watch(platformCapabilitiesProvider);
    ref.listen(downloadProgressProvider, (_, next) {
      final p = next.value;
      if (p == null) return;
      setState(() {
        if (!p.done) {
          _progress[p.modelId] = p.fraction;
          _errors.remove(p.modelId);
        } else {
          _progress.remove(p.modelId);
          if (p.failed) {
            _errors[p.modelId] = "Download failed: ${p.error}";
          }
        }
      });
      ref.invalidate(modelsProvider(kind));
      if (p.done) {
        final wanted = _switchWhenReady.remove(p.modelId);
        if (wanted && p.fraction >= 1) _select(p.modelId);
      }
    });
    final models = ref.watch(modelsProvider(kind)).value ?? const [];
    final s = ref.watch(settingsProvider).value;
    final ctl = ref.read(settingsProvider.notifier);
    final repo = ref.read(modelsRepositoryProvider);
    final speech = kind == ModelKind.speech;
    final selected = speech ? s?.speechModelId : s?.cleanupModelId;
    final showTiles = speech || (s?.cleanupEnabled ?? false);
    final measurable = models.any((m) => m.status == ModelStatus.ready);

    return SectionPage(
      title: speech ? 'Speech model' : 'Clean-up',
      subtitle: speech
          ? 'The model that turns your voice into words. It loads when you start talking and unloads after you stop.'
          : caps.say(
              'A small language model on this Mac tidies your words before they are inserted. What you actually said is always kept.',
            ),
      children: [
        if (speech && measurable)
          Align(
            alignment: Alignment.centerLeft,
            child: HarkButton(
              label: _measuring
                  ? 'Measuring…'
                  : caps.say('Measure on this Mac'),
              onPressed: _measuring ? null : () => _measureAll(models),
            ),
          ),
        if (!speech && s != null) ...[
          SettingGroup(
            children: [
              SettingRow(
                title: 'Remove filler words (um, uh)',
                description:
                    'Drops "um", "uh" and "er" before anything else. Works even with clean-up off.',
                trailing: HarkSwitch(
                  semanticLabel: 'Remove filler words',
                  value: s.removeFillers,
                  onChanged: (v) =>
                      ctl.change((s) => s.copyWith(removeFillers: v)),
                ),
              ),
              SettingRow(
                title: 'Clean up my text',
                description: s.cleanupEnabled
                    ? 'Removes "um"s, fixes punctuation and applies corrections as you go.'
                    : 'Off. Your words are inserted as the speech model heard them.',
                trailing: HarkSwitch(
                  semanticLabel: 'Clean up text',
                  value: s.cleanupEnabled,
                  onChanged: (v) async {
                    await ctl.change((s) => s.copyWith(cleanupEnabled: v));
                    if (v) {
                      ref
                          .read(cleanupSetupProvider(s.cleanupModelId).notifier)
                          .start();
                    }
                  },
                ),
              ),
            ],
          ),
          const CleanupCheckPanel(),
          Text(
            'What it fixes',
            style: HarkType.label.copyWith(color: HarkColors.of(context).text),
          ),
          const FixChips(items: cleanupFixes),
          BeforeAfter(said: cleanupExample.said, wrote: cleanupExample.wrote),
        ],
        if (showTiles)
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
                    timing: speech ? null : cleanupTiming(m.secondsPerSegment),
                    recommended: m.recommended,
                    selected: m.id == selected,
                    progress: _progress[m.id] ?? 0,
                    state: switch (m.status) {
                      ModelStatus.ready => ModelTileState.ready,
                      ModelStatus.downloading => ModelTileState.downloading,
                      ModelStatus.notDownloaded => ModelTileState.notDownloaded,
                    },
                    onSelect: () => _choose(m),
                    onDownload: () => _download(m.id),
                    error: _errors[m.id],
                    onRetry: () => m.status == ModelStatus.ready
                        ? _measure(m.id)
                        : _download(m.id),
                    onDelete: () => _delete(m.id),
                    onCancel: () async {
                      await repo.cancelDownload(m.id);
                      ref.invalidate(modelsProvider(kind));
                    },
                    onMeasure: speech ? () => _measure(m.id) : null,
                  ),
                ),
            ],
          ),
        if (speech)
          Text(
            caps.say(
              'Accuracy is the share of words right on a standard English test set (LibriSpeech), so models compare fairly. Your voice and mic will differ. Speed is how much faster than you talk, measured on this Mac.',
            ),
            style: HarkType.small.copyWith(color: HarkColors.of(context).muted),
          ),
      ],
    );
  }
}
