import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../data/languages.dart';
import '../../data/model_picker.dart';
import '../../data/models.dart';
import '../../data/platform.dart';
import '../../data/providers.dart';
import '../../data/repositories.dart';
import '../../ui/ui.dart';
import '../cleanup_check.dart';
import '../language_select.dart';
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
  ModelInfo? _offer;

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

  Future<void> _changeLanguage(String code) async {
    final plan = await ref.read(languageActionsProvider).choose(code);
    if (!mounted) return;
    final models = await ref.read(modelsProvider(kind).future);
    setState(
      () => _offer = plan.outcome == LanguageOutcome.needsDownload
          ? models.where((m) => m.id == plan.modelId).firstOrNull
          : null,
    );
  }

  Future<void> _choose(ModelInfo m) async {
    if (_offer?.id == m.id) setState(() => _offer = null);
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

  Widget _tile(
    ModelInfo m,
    String? selected,
    bool speech,
    ModelsRepository repo, {
    bool experimental = false,
  }) {
    return Padding(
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
        details: speech ? modelDetails(m) : null,
        vocabulary: speech && m.vocabulary,
        experimental: experimental || m.tier == ModelTier.experimental,
        unavailable: m.unavailable,
        state: switch (m.status) {
          ModelStatus.ready => ModelTileState.ready,
          ModelStatus.downloading => ModelTileState.downloading,
          ModelStatus.notDownloaded => ModelTileState.notDownloaded,
        },
        onSelect: () => _choose(m),
        onDownload: () => _download(m.id),
        error: _errors[m.id],
        onRetry: () =>
            m.status == ModelStatus.ready ? _measure(m.id) : _download(m.id),
        onDelete: () => _delete(m.id),
        onCancel: () async {
          await repo.cancelDownload(m.id);
          ref.invalidate(modelsProvider(kind));
        },
        onMeasure: speech ? () => _measure(m.id) : null,
      ),
    );
  }

  List<Widget> _speechPicker(
    HarkSettings s,
    List<ModelInfo> models,
    String? selected,
    ModelsRepository repo,
  ) {
    final rec = ref.watch(recommendationProvider(s.language)).value;
    final groups = groupModels(
      models,
      s.language,
      rec?.ids ?? const [],
      experimental: rec?.experimental ?? false,
    );
    Widget section(
      String title,
      List<ModelInfo> list, {
      String? note,
      bool flagged = false,
    }) => list.isEmpty
        ? const SizedBox.shrink()
        : Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              ModelGroupHeader(title: title, note: note),
              for (final m in list)
                _tile(m, selected, true, repo, experimental: flagged),
            ],
          );
    return [
      SettingGroup(
        children: [
          SettingRow(
            title: 'Language',
            description:
                'What you speak. Models that cannot handle it are hidden.',
            trailing: LanguageSelect(
              value: s.language,
              onChanged: _changeLanguage,
            ),
          ),
        ],
      ),
      if (_offer case final offer?)
        HarkBanner(
          message:
              '${offer.name} is the best model for ${Language.of(s.language).english}, and it is not on this computer yet (${modelDetails(offer).split(' · ').first}).',
          actions: [
            HarkButton(
              label: 'Download and use it',
              variant: HarkButtonVariant.primary,
              onPressed: () => _choose(offer),
            ),
          ],
        ),
      section(recommendedHeading(s.language), groups.recommended),
      section('Other models', groups.other),
      section(
        'Experimental',
        groups.experimental,
        flagged: true,
        note: (rec?.experimental ?? false)
            ? 'Accuracy is poor in ${Language.of(s.language).english} on every model.'
            : 'These can be less reliable than the models above.',
      ),
      if (groups.isEmpty && models.isNotEmpty)
        EmptyState(
          title: 'No model for this language here',
          body: const Text('Pick another language.'),
        ),
    ];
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
        if (showTiles && !speech)
          Column(
            children: [
              for (final m in models) _tile(m, selected, speech, repo),
            ],
          ),
        if (speech && s != null) ..._speechPicker(s, models, selected, repo),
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
