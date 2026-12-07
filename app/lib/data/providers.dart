import 'package:flutter/foundation.dart';
import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'fakes.dart';
import 'ffi/generated/api/setup.dart' as native;
import 'ffi_agent.dart';
import 'ffi_config.dart';
import 'ffi_history.dart';
import 'ffi_models.dart';
import 'ffi_system.dart';
import 'languages.dart';
import 'model_picker.dart';
import 'models.dart';
import 'platform.dart';
import 'service/fake_hark_service.dart';
import 'service/hark_service.dart';
import 'service/method_channel_hark_service.dart';
import 'android_agent.dart';
import 'repositories.dart';

/// True once the native library has loaded; main overrides it. Tests and Widgetbook keep the
/// fakes.
final nativeReadyProvider = Provider<bool>((_) => false);

final configRepositoryProvider = Provider<ConfigRepository>(
  (ref) => ref.watch(nativeReadyProvider)
      ? FfiConfigRepository()
      : FakeConfigRepository(),
);
final historyRepositoryProvider = Provider<HistoryRepository>(
  (ref) => ref.watch(nativeReadyProvider)
      ? FfiHistoryRepository()
      : FakeHistoryRepository(),
);
final modelsRepositoryProvider = Provider<ModelsRepository>(
  (ref) => ref.watch(nativeReadyProvider)
      ? FfiModelsRepository()
      : FakeModelsRepository(),
);
final harkServiceProvider = Provider<HarkService>((ref) {
  final caps = ref.watch(platformCapabilitiesProvider);
  if (!caps.android) return const NoopHarkService();
  return ref.watch(nativeReadyProvider)
      ? MethodChannelHarkService()
      : FakeHarkService();
});

final androidUpdaterProvider = Provider<AndroidUpdater>(
  (ref) => ref.watch(nativeReadyProvider)
      ? FfiAndroidUpdater()
      : FakeAndroidUpdater(),
);

final agentRepositoryProvider = Provider<AgentRepository>((ref) {
  if (ref.watch(platformCapabilitiesProvider).android) {
    final native = ref.watch(nativeReadyProvider);
    final config = ref.watch(configRepositoryProvider);
    final repo = AndroidAgentRepository(
      service: ref.watch(harkServiceProvider),
      updater: ref.watch(androidUpdaterProvider),
      storage: native
          ? null
          : () async => const StorageFigures(
              modelsMb: 0,
              modelCount: 0,
              recordingsMb: 0,
              recordingCount: 0,
            ),
      autoCheck: native
          ? () async => (await config.get()).autoCheckUpdates
          : null,
    );
    ref.onDispose(repo.dispose);
    return repo;
  }
  if (!ref.watch(nativeReadyProvider)) return FakeAgentRepository();
  final repo = FfiAgentRepository();
  ref.onDispose(repo.dispose);
  return repo;
});

final systemRepositoryProvider = Provider<SystemRepository>((ref) {
  if (ref.watch(platformCapabilitiesProvider).android) {
    return AndroidSystemRepository(ref.watch(androidUpdaterProvider));
  }
  return ref.watch(nativeReadyProvider)
      ? const FfiSystemRepository()
      : FakeSystemRepository();
});

/// Whether macOS leaves fn alone; [FnKeyController.free] changes it.
class FnKeyController extends AsyncNotifier<FnKeyState> {
  @override
  Future<FnKeyState> build() =>
      ref.watch(systemRepositoryProvider).fnKeyState();

  Future<void> free() async {
    state = await AsyncValue.guard(
      () => ref.read(systemRepositoryProvider).freeFnKey(),
    );
  }
}

final fnKeyProvider = AsyncNotifierProvider<FnKeyController, FnKeyState>(
  FnKeyController.new,
);

final aboutPathsProvider = FutureProvider<AboutPaths>(
  (ref) => ref.watch(systemRepositoryProvider).aboutPaths(),
);

/// The agent's update status; idle until the agent says otherwise.
final updateStatusProvider = StreamProvider<UpdateStatus>(
  (ref) => ref.watch(agentRepositoryProvider).watchUpdate(),
);

/// The current time; tests replace it.
/// False when updates would make macOS ask for permissions again.
final updateSigningReadyProvider = FutureProvider<bool>(
  (ref) => ref.watch(systemRepositoryProvider).updateSigningReady(),
);

final nowProvider = Provider<DateTime Function()>((_) => DateTime.now);

/// The version of Hark Settings, from the native library.
final appVersionProvider = Provider<String?>(
  (ref) => ref.watch(nativeReadyProvider) ? native.harkVersion() : null,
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

final agentLinkProvider = StreamProvider<AgentLink>(
  (ref) => ref.watch(agentRepositoryProvider).watchLink(),
);

/// False when the agent is known to be gone or out of date, so actions that need it are off.
final agentReachableProvider = Provider<bool>((ref) {
  final link = ref.watch(agentLinkProvider).value;
  return link == null ||
      link == AgentLink.connecting ||
      link == AgentLink.running;
});

final agentNavigationProvider = StreamProvider<AppPage>(
  (ref) => ref.watch(agentRepositoryProvider).navigation(),
);

/// How often the app asks the agent for fresh figures while it is open; null stops it.
final memoryRefreshProvider = Provider<Duration?>(
  (_) => const Duration(seconds: 5),
);

/// Polls the agent's status so memory and the sidebar stay current.
final statusPollProvider = Provider<void>((ref) {
  final every = ref.watch(memoryRefreshProvider);
  if (every == null) return;
  final repo = ref.watch(agentRepositoryProvider);
  final timer = Timer.periodic(every, (_) => repo.refresh());
  ref.onDispose(timer.cancel);
});

/// The agent's own figures, with the selected models' catalogue sizes.
final memoryProvider = FutureProvider<MemoryFigures>((ref) async {
  ref.watch(statusPollProvider);
  ref.watch(agentStateProvider);
  final repo = ref.watch(agentRepositoryProvider);
  final figures = await repo.memory();
  final s = ref.watch(settingsProvider).value;
  if (s == null) return figures;
  Future<double> sizeOf(ModelKind kind, String id) async {
    final models = await ref.watch(modelsProvider(kind).future);
    return models.where((m) => m.id == id).firstOrNull?.memoryMb.toDouble() ??
        0;
  }

  return figures.copyWith(
    speechMb: await sizeOf(ModelKind.speech, s.speechModelId),
    cleanupMb: await sizeOf(ModelKind.cleanup, s.cleanupModelId),
    cleanupLoaded: figures.speechLoaded && s.cleanupEnabled,
  );
});

final historyChangedProvider = StreamProvider<void>(
  (ref) => ref.watch(agentRepositoryProvider).historyChanged(),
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
      _unlessGone(() => ref.read(agentRepositoryProvider).requestPermission(p));

  Future<void> openPane(HarkPermission p) =>
      _unlessGone(() => ref.read(agentRepositoryProvider).openSettingsPane(p));

  Future<void> _unlessGone(Future<void> Function() call) async {
    try {
      await call();
    } on AgentUnavailable {
      ref.invalidate(agentLinkProvider);
    }
  }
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

/// Where the language step sits in the first-run list; the model download waits until it is passed.
const languageStepIndex = 1;

enum SpeechModelPhase { waiting, preparing, downloading, ready, failed }

@immutable
class SpeechModelStatus {
  const SpeechModelStatus(this.phase, {this.fraction = 0, this.error});

  final SpeechModelPhase phase;
  final double fraction;
  final String? error;

  bool get ready => phase == SpeechModelPhase.ready;
}

/// Gets the selected speech model onto the disk on first run. Reading it is what starts the
/// download, so it begins on whichever step the app opens at.
class SpeechModelController extends Notifier<SpeechModelStatus> {
  String? _id;

  @override
  SpeechModelStatus build() {
    ref.listen(downloadProgressProvider, (_, next) {
      final p = next.value;
      if (p == null || p.modelId != _id) return;
      if (!p.done) {
        state = SpeechModelStatus(
          SpeechModelPhase.downloading,
          fraction: p.fraction,
        );
      } else if (p.finished) {
        state = const SpeechModelStatus(SpeechModelPhase.ready);
      } else {
        state = SpeechModelStatus(
          SpeechModelPhase.failed,
          error: p.error ?? 'The download was stopped',
        );
      }
    });
    Future.microtask(_bootstrap);
    return const SpeechModelStatus(SpeechModelPhase.preparing);
  }

  /// Called once the language is chosen; the download starts then.
  Future<void> begin() => _bootstrap(force: true);

  Future<void> _bootstrap({bool force = false}) async {
    try {
      final settings = await ref.read(settingsProvider.future);
      if (!force &&
          !settings.firstRunDone &&
          settings.firstRunStep <= languageStepIndex) {
        if (ref.mounted) {
          state = const SpeechModelStatus(SpeechModelPhase.waiting);
        }
        return;
      }
      final id = settings.speechModelId;
      _id = id;
      final repo = ref.read(modelsRepositoryProvider);
      final models = await repo.list(ModelKind.speech);
      if (!ref.mounted) return;
      final model = models.where((m) => m.id == id).firstOrNull;
      if (model == null || model.status == ModelStatus.ready) {
        state = const SpeechModelStatus(SpeechModelPhase.ready);
      } else if (model.status == ModelStatus.notDownloaded) {
        await repo.download(id);
      } else {
        state = const SpeechModelStatus(SpeechModelPhase.downloading);
      }
    } catch (e) {
      if (ref.mounted) {
        state = SpeechModelStatus(SpeechModelPhase.failed, error: '$e');
      }
    }
  }

  Future<void> retry() async {
    state = const SpeechModelStatus(SpeechModelPhase.preparing);
    final id = _id;
    if (id == null) return _bootstrap();
    try {
      await ref.read(modelsRepositoryProvider).download(id);
    } catch (e) {
      if (ref.mounted) {
        state = SpeechModelStatus(SpeechModelPhase.failed, error: '$e');
      }
    }
  }
}

final speechModelProvider =
    NotifierProvider<SpeechModelController, SpeechModelStatus>(
      SpeechModelController.new,
    );

final languagesProvider = FutureProvider<List<Language>>((ref) async {
  final codes = await ref.watch(modelsRepositoryProvider).languages();
  return Language.sorted([
    for (final c in codes)
      if (c == '*') ...Language.whisperCodes else c,
  ]);
});

final recommendationProvider = FutureProvider.family<Recommendation, String>(
  (ref, language) => ref.watch(modelsRepositoryProvider).recommend(language),
);

/// Changing the language, and what that means for the speech model in use.
class LanguageActions {
  LanguageActions(this._ref);
  final Ref _ref;

  /// Saves [code] and moves to a model that handles it: an installed one when there is one.
  /// With [pick] set, the recommended model is selected whether or not it is installed (first
  /// run, where nothing is in use yet).
  Future<LanguageChange> choose(String code, {bool pick = false}) async {
    final settings = _ref.read(settingsProvider.notifier);
    final repo = _ref.read(modelsRepositoryProvider);
    final current = (await _ref.read(settingsProvider.future)).speechModelId;
    final ranking = (await repo.recommend(code)).ids;
    final models = await repo.list(ModelKind.speech);
    final plan = pick && ranking.isNotEmpty
        ? LanguageChange(LanguageOutcome.switched, ranking.first)
        : planLanguageChange(
            models: models,
            ranking: ranking,
            currentId: current,
            language: code,
          );
    await settings.change(
      (s) => s.copyWith(
        language: code,
        speechModelId: plan.outcome == LanguageOutcome.switched
            ? plan.modelId
            : null,
      ),
    );
    _ref.invalidate(modelsProvider(ModelKind.speech));
    return plan;
  }
}

final languageActionsProvider = Provider(LanguageActions.new);

final storageProvider = FutureProvider<StorageFigures>((ref) {
  ref.listen(downloadProgressProvider, (_, next) {
    if (next.value?.done ?? false) ref.invalidateSelf();
  });
  ref.listen(historyChangedProvider, (_, _) => ref.invalidateSelf());
  return ref.watch(agentRepositoryProvider).storage();
});

enum CleanupStage {
  loading,
  needsDownload,
  downloading,
  checking,
  checked,
  failed,
}

@immutable
class CleanupSetupState {
  const CleanupSetupState(
    this.stage, {
    this.progress = 0,
    this.check,
    this.error,
  });

  final CleanupStage stage;
  final double progress;
  final CleanupCheck? check;
  final String? error;
}

/// Gets a clean-up model ready: download if missing, then time it (D24).
class CleanupSetup extends Notifier<CleanupSetupState> {
  CleanupSetup(this.id);

  final String id;
  bool _decide = false;
  bool _installed = false;
  bool _startAfterLoad = false;

  @override
  CleanupSetupState build() {
    ref.listen(downloadProgressProvider, (_, next) {
      final p = next.value;
      if (p == null || p.modelId != id) return;
      if (!p.done) {
        state = CleanupSetupState(
          CleanupStage.downloading,
          progress: p.fraction,
        );
      } else if (p.fraction >= 1) {
        _installed = true;
        ref.invalidate(modelsProvider(ModelKind.cleanup));
        _check();
      } else {
        _decide = false;
        final error = ref.read(modelsRepositoryProvider).downloadError(id);
        state = error == null
            ? const CleanupSetupState(CleanupStage.needsDownload)
            : CleanupSetupState(CleanupStage.failed, error: error);
      }
    });
    Future.microtask(_init);
    return const CleanupSetupState(CleanupStage.loading);
  }

  Future<void> _init() async {
    final models = await ref
        .read(modelsRepositoryProvider)
        .list(ModelKind.cleanup);
    if (!ref.mounted) return;
    final model = models.where((m) => m.id == id).firstOrNull;
    switch (model?.status) {
      case ModelStatus.ready:
        _installed = true;
        await _check();
      case ModelStatus.downloading:
        state = const CleanupSetupState(CleanupStage.downloading);
      default:
        state = const CleanupSetupState(CleanupStage.needsDownload);
        if (_startAfterLoad) await _download();
    }
  }

  Future<void> _check() async {
    state = const CleanupSetupState(CleanupStage.checking);
    try {
      final check = await ref.read(modelsRepositoryProvider).checkCleanup(id);
      if (!ref.mounted) return;
      ref.invalidate(modelsProvider(ModelKind.cleanup));
      state = CleanupSetupState(CleanupStage.checked, check: check);
      if (_decide) {
        _decide = false;
        await ref
            .read(settingsProvider.notifier)
            .change((s) => s.copyWith(cleanupEnabled: check.passed));
      }
    } catch (e) {
      if (!ref.mounted) return;
      state = CleanupSetupState(CleanupStage.failed, error: '$e');
    }
  }

  /// Downloads the model if needed, then times it. With [decide], the result
  /// switches clean-up on or off by the D24 budget.
  Future<void> start({bool decide = true}) async {
    _decide = decide;
    switch (state.stage) {
      case CleanupStage.loading:
        _startAfterLoad = true;
      case CleanupStage.needsDownload:
        await _download();
      case CleanupStage.failed:
        await (_installed ? _check() : _download());
      default:
        break;
    }
  }

  Future<void> _download() async {
    state = const CleanupSetupState(CleanupStage.downloading);
    await ref.read(modelsRepositoryProvider).download(id);
  }
}

final cleanupSetupProvider =
    NotifierProvider.family<CleanupSetup, CleanupSetupState, String>(
      CleanupSetup.new,
    );

/// Clean-up models whose first-run check already decided the on/off default.
final cleanupAutoAppliedProvider =
    NotifierProvider<CleanupAutoApplied, Set<String>>(CleanupAutoApplied.new);

class CleanupAutoApplied extends Notifier<Set<String>> {
  @override
  Set<String> build() => const {};

  void mark(String id) => state = {...state, id};
}

/// The Android service's status; always stopped on desktop.
final serviceStatusProvider = StreamProvider<ServiceStatus>(
  (ref) => ref.watch(harkServiceProvider).watch(),
);
