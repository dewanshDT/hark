import 'dart:async';

import 'ffi/generated/api/models.dart';
import 'models.dart';
import 'repositories.dart';

/// [ModelsRepository] over the model cache through the native library.
class FfiModelsRepository implements ModelsRepository {
  final _progress = StreamController<DownloadProgress>.broadcast();
  final _active = <String>{};
  final _errors = <String, String>{};

  @override
  Future<List<ModelInfo>> list(ModelKind kind) async {
    final models = await modelsList(
      kind: kind == ModelKind.speech ? 'speech' : 'cleanup',
    );
    return models.map(_fromFfi).toList();
  }

  @override
  Future<List<String>> languages() => modelsLanguages();

  @override
  Future<Recommendation> recommend(String language) async {
    final r = await modelsRecommend(language: language);
    return Recommendation(r.ids, experimental: r.experimental);
  }

  @override
  Future<void> download(String id) async {
    if (!_active.add(id)) return;
    _errors.remove(id);
    modelsDownload(id: id).listen(
      (e) {
        if (e.error != null) _errors[id] = e.error!;
        _progress.add(
          DownloadProgress(id, e.fraction, done: e.done, error: e.error),
        );
      },
      onError: (Object e) {
        _errors[id] = '$e';
        _progress.add(DownloadProgress(id, 0, done: true, error: '$e'));
      },
      onDone: () => _active.remove(id),
    );
  }

  @override
  Future<void> cancelDownload(String id) => modelsCancel(id: id);

  @override
  Stream<DownloadProgress> downloads() => _progress.stream;

  @override
  Future<ModelInfo> measure(String id) async =>
      _fromFfi(await modelsMeasure(id: id));

  @override
  Future<CleanupCheck> checkCleanup(String id) async {
    final c = await modelsCheckCleanup(id: id);
    return CleanupCheck(
      modelId: c.modelId,
      secondsPerSegment: c.secondsPerSegment,
      keepChangedPct: c.keepChangedPct,
    );
  }

  @override
  Future<void> delete(String id) => modelsDelete(id: id);

  @override
  String? downloadError(String id) => _errors[id];
}

ModelInfo _fromFfi(FfiModel m) => ModelInfo(
  id: m.id,
  kind: m.kind == 'speech' ? ModelKind.speech : ModelKind.cleanup,
  name: m.name,
  description: m.description,
  status: switch (m.status) {
    'ready' => ModelStatus.ready,
    'downloading' => ModelStatus.downloading,
    _ => ModelStatus.notDownloaded,
  },
  accuracy: m.accuracy,
  speed: m.speed,
  secondsPerSegment: m.secondsPerSegment,
  memoryMb: m.memoryMb,
  diskMb: m.diskMb,
  recommended: m.recommended,
  languages: m.languages,
  autoLanguage: m.autoLanguage,
  vocabulary: m.vocabulary,
  license: m.license.isEmpty ? null : m.license,
  tier: switch (m.tier) {
    'recommended' => ModelTier.recommended,
    'experimental' => ModelTier.experimental,
    _ => ModelTier.option,
  },
  unavailable: m.unavailable,
);
