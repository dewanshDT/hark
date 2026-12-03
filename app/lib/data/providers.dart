import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'fakes.dart';
import 'models.dart';
import 'repositories.dart';

final configRepositoryProvider = Provider<ConfigRepository>(
  (ref) => FakeConfigRepository(),
);
final historyRepositoryProvider = Provider<HistoryRepository>(
  (ref) => FakeHistoryRepository(),
);
final modelsRepositoryProvider = Provider<ModelsRepository>(
  (ref) => FakeModelsRepository(),
);
final agentRepositoryProvider = Provider<AgentRepository>(
  (ref) => FakeAgentRepository(),
);

class SettingsController extends AsyncNotifier<HarkSettings> {
  @override
  Future<HarkSettings> build() async {
    final repo = ref.watch(configRepositoryProvider);
    final sub = repo.watch().listen((s) => state = AsyncData(s));
    ref.onDispose(sub.cancel);
    return repo.get();
  }

  Future<void> change(HarkSettings Function(HarkSettings) change) async {
    final next = change(state.requireValue);
    state = AsyncData(next);
    await ref.read(configRepositoryProvider).set(next);
  }
}

final settingsProvider =
    AsyncNotifierProvider<SettingsController, HarkSettings>(
      SettingsController.new,
    );

final agentStateProvider = StreamProvider<AgentState>(
  (ref) => ref.watch(agentRepositoryProvider).watchState(),
);

final memoryProvider = FutureProvider<MemoryFigures>(
  (ref) => ref.watch(agentRepositoryProvider).memory(),
);

class PermissionsController
    extends AsyncNotifier<Map<HarkPermission, PermissionStatus>> {
  @override
  Future<Map<HarkPermission, PermissionStatus>> build() async {
    final repo = ref.watch(agentRepositoryProvider);
    final sub = repo.watchPermissions().listen((p) => state = AsyncData(p));
    ref.onDispose(sub.cancel);
    return repo.permissions();
  }

  Future<void> request(HarkPermission p) =>
      ref.read(agentRepositoryProvider).requestPermission(p);

  Future<void> openPane(HarkPermission p) =>
      ref.read(agentRepositoryProvider).openSettingsPane(p);
}

final permissionsProvider =
    AsyncNotifierProvider<
      PermissionsController,
      Map<HarkPermission, PermissionStatus>
    >(PermissionsController.new);

final modelsProvider = FutureProvider.family<List<ModelInfo>, ModelKind>(
  (ref, kind) => ref.watch(modelsRepositoryProvider).list(kind),
);

final downloadProgressProvider = StreamProvider<DownloadProgress>(
  (ref) => ref.watch(modelsRepositoryProvider).downloads(),
);

final historyQueryProvider =
    NotifierProvider<HistoryQueryNotifier, HistoryQuery>(
      HistoryQueryNotifier.new,
    );

class HistoryQueryNotifier extends Notifier<HistoryQuery> {
  @override
  HistoryQuery build() => const HistoryQuery();

  void set(HistoryQuery q) => state = q;
}

final historyCountProvider = FutureProvider<int>((ref) {
  return ref
      .watch(historyRepositoryProvider)
      .count(ref.watch(historyQueryProvider));
});
