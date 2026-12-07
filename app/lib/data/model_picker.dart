import 'package:flutter/foundation.dart';

import 'languages.dart';
import 'models.dart';

/// The speech models for one language, split the way the picker shows them.
@immutable
class ModelGroups {
  const ModelGroups({
    required this.recommended,
    required this.other,
    required this.experimental,
  });

  final List<ModelInfo> recommended;
  final List<ModelInfo> other;
  final List<ModelInfo> experimental;

  bool get isEmpty =>
      recommended.isEmpty && other.isEmpty && experimental.isEmpty;
}

/// Keeps the models that handle [language], best first by [ranking] (ids from the manifest's
/// recommendation), and splits them by tier. The top-ranked model is flagged as the pick.
ModelGroups groupModels(
  List<ModelInfo> all,
  String language,
  List<String> ranking, {
  bool experimental = false,
}) {
  int rank(ModelInfo m) {
    final i = ranking.indexOf(m.id);
    return i < 0 ? ranking.length : i;
  }

  final fits = all.where((m) => m.supportsLanguage(language)).toList()
    ..sort((a, b) => rank(a).compareTo(rank(b)));
  final top = ranking.isEmpty ? null : ranking.first;
  final marked = [for (final m in fits) m.copyWith(recommended: m.id == top)];
  if (experimental) {
    return ModelGroups(
      recommended: const [],
      other: const [],
      experimental: marked,
    );
  }
  return ModelGroups(
    recommended: marked.where((m) => m.tier == ModelTier.recommended).toList(),
    other: marked.where((m) => m.tier == ModelTier.option).toList(),
    experimental: marked
        .where((m) => m.tier == ModelTier.experimental)
        .toList(),
  );
}

String recommendedHeading(String language) => language == autoLanguageCode
    ? 'Recommended for automatic detection'
    : 'Recommended for ${Language.of(language).english}';

/// "1.6 GB download · about 3.5 GB of memory · CC-BY-4.0 · hotwords"
String modelDetails(ModelInfo m) {
  String size(int mb) =>
      mb >= 1000 ? '${(mb / 1000).toStringAsFixed(1)} GB' : '$mb MB';
  return [
    if (m.diskMb > 0) '${size(m.diskMb)} download',
    if (m.memoryMb > 0) '${size(m.memoryMb)} of memory',
    if (m.license != null && m.license!.isNotEmpty) m.license!,
  ].join(' · ');
}

enum LanguageOutcome {
  /// The current model handles the new language.
  kept,

  /// Switched to an installed model that does.
  switched,

  /// Nothing installed handles it; [LanguageChange.download] should be fetched.
  needsDownload,
}

@immutable
class LanguageChange {
  const LanguageChange(this.outcome, [this.modelId]);
  final LanguageOutcome outcome;

  /// The model now in use ([switched]) or the one to download ([needsDownload]).
  final String? modelId;
}

/// What to do about the speech model when the language becomes [language].
LanguageChange planLanguageChange({
  required List<ModelInfo> models,
  required List<String> ranking,
  required String currentId,
  required String language,
}) {
  final usable = models.where((m) => m.unavailable == null).toList();
  final current = usable.where((m) => m.id == currentId).firstOrNull;
  if (current != null && current.supportsLanguage(language)) {
    return const LanguageChange(LanguageOutcome.kept);
  }
  final ranked = [
    for (final id in ranking)
      ...usable.where((m) => m.id == id && m.supportsLanguage(language)),
  ];
  final ready = ranked.where((m) => m.status == ModelStatus.ready).firstOrNull;
  if (ready != null) return LanguageChange(LanguageOutcome.switched, ready.id);
  final pick = ranked.firstOrNull;
  return pick == null
      ? const LanguageChange(LanguageOutcome.kept)
      : LanguageChange(LanguageOutcome.needsDownload, pick.id);
}
