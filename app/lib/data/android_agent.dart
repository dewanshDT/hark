import 'dart:async';
import 'dart:io';

import 'package:flutter/services.dart';

import 'ffi/generated/api/models.dart' as native;
import 'ffi/generated/api/setup.dart' as setup;
import 'ffi/generated/api/update.dart' as update;
import 'models.dart';
import 'repositories.dart';
import 'service/hark_service.dart';

/// A newer APK on GitHub Releases.
class AndroidRelease {
  const AndroidRelease({
    required this.version,
    required this.notes,
    required this.url,
  });

  final String version;
  final String notes;
  final String url;
}

/// One step of an APK download: progress, then either [path] or [error].
class AndroidDownload {
  const AndroidDownload({this.fraction = 0, this.path, this.error});

  final double fraction;
  final String? path;
  final String? error;
}

/// Finding, downloading and installing Hark's own APK.
abstract interface class AndroidUpdater {
  String get current;

  /// The newest release when it is newer than this build, else null.
  Future<AndroidRelease?> check();
  Stream<AndroidDownload> download();
  Future<void> cancel();

  /// Whether Android lets Hark install packages (the "install unknown apps" switch).
  Future<bool> canInstall();
  Future<void> openInstallSettings();

  /// Hands a verified APK to PackageInstaller.
  Future<void> install(String path);
  Future<void> openUrl(String url);
}

/// [AndroidUpdater] over hark-update and the `dev.dewansh.hark/update` channel.
class FfiAndroidUpdater implements AndroidUpdater {
  FfiAndroidUpdater({MethodChannel? channel})
    : _channel = channel ?? const MethodChannel('dev.dewansh.hark/update');

  final MethodChannel _channel;

  @override
  String get current => setup.harkVersion();

  @override
  Future<AndroidRelease?> check() async {
    final r = await update.androidUpdateCheck();
    return r == null
        ? null
        : AndroidRelease(version: r.version, notes: r.notes, url: r.url);
  }

  @override
  Stream<AndroidDownload> download() => update.androidUpdateDownload().map((e) {
    final total = e.totalBytes.toInt();
    return AndroidDownload(
      fraction: total == 0 ? 0 : e.doneBytes.toInt() / total,
      path: e.path,
      error: e.error,
    );
  });

  @override
  Future<void> cancel() => update.androidUpdateCancel();

  @override
  Future<bool> canInstall() async =>
      await _channel.invokeMethod<bool>('canInstall') ?? false;

  @override
  Future<void> openInstallSettings() =>
      _channel.invokeMethod<void>('openInstallSettings');

  @override
  Future<void> install(String path) =>
      _channel.invokeMethod<void>('install', path);

  @override
  Future<void> openUrl(String url) =>
      _channel.invokeMethod<void>('openUrl', url);
}

/// This process' resident memory in MB; the dictation service shares the process.
double processMemoryMb() {
  try {
    for (final line in File('/proc/self/status').readAsLinesSync()) {
      if (line.startsWith('VmRSS:')) {
        final kb = int.parse(line.replaceAll(RegExp(r'[^0-9]'), ''));
        return kb / 1024;
      }
    }
  } catch (_) {}
  return 0;
}

/// [AgentRepository] without an agent process: permissions and state come from the Kotlin
/// service, memory from this process, and updates from the APK on GitHub Releases.
class AndroidAgentRepository implements AgentRepository {
  AndroidAgentRepository({
    required this.service,
    required this.updater,
    Future<StorageFigures> Function()? storage,
    double Function()? memoryMb,
    Future<bool> Function()? autoCheck,
  }) : _storage = storage ?? _ffiStorage,
       _memoryMb = memoryMb ?? processMemoryMb {
    _sub = service.watch().listen(_onStatus);
    if (autoCheck != null) {
      Timer(const Duration(seconds: 3), () async {
        if (!_disposed && await autoCheck()) await checkForUpdates();
      });
    }
  }

  final HarkService service;
  final AndroidUpdater updater;
  final Future<StorageFigures> Function() _storage;
  final double Function() _memoryMb;

  late final StreamSubscription<ServiceStatus> _sub;
  bool _disposed = false;
  ServiceStatus _status = const ServiceStatus();
  final _states = StreamController<AgentState>.broadcast();
  final _permissions =
      StreamController<Map<HarkPermission, PermissionStatus>>.broadcast();
  final _historyChanged = StreamController<void>.broadcast();
  final _updates = StreamController<UpdateStatus>.broadcast();
  UpdateStatus _update = const UpdateStatus();
  String? _apk;
  StreamSubscription<AndroidDownload>? _download;

  static Future<StorageFigures> _ffiStorage() async {
    final s = await native.storageFigures();
    return StorageFigures(
      modelsMb: s.modelsMb,
      modelCount: s.modelCount,
      recordingsMb: s.recordingsMb,
      recordingCount: s.recordingCount,
    );
  }

  void dispose() {
    _disposed = true;
    _sub.cancel();
    _download?.cancel();
  }

  void _onStatus(ServiceStatus s) {
    final wasDictating = _status.dictating;
    _status = s;
    _permissions.add(_permissionsOf(s));
    _states.add(_stateOf(s));
    if (wasDictating && !s.dictating) _historyChanged.add(null);
  }

  static PermissionStatus _p(bool granted) =>
      granted ? PermissionStatus.granted : PermissionStatus.notDetermined;

  static Map<HarkPermission, PermissionStatus> _permissionsOf(
    ServiceStatus s,
  ) => {
    HarkPermission.microphone: _p(s.microphone),
    HarkPermission.overlay: _p(s.overlay),
    HarkPermission.accessibility: _p(s.accessibility),
    HarkPermission.notifications: _p(s.notifications),
    HarkPermission.battery: _p(s.batteryUnrestricted),
  };

  AgentState _stateOf(ServiceStatus s) {
    if (s.dictating) return const AgentState(AgentPhase.listening, 'Listening');
    if (!s.running) {
      return const AgentState(AgentPhase.needsYou, 'Bubble is off');
    }
    if (!s.ready) {
      return const AgentState(AgentPhase.needsYou, 'Needs a permission');
    }
    final mb = _memoryMb().round();
    return AgentState(
      AgentPhase.ready,
      mb == 0 ? 'Ready' : 'Ready · using $mb MB',
    );
  }

  @override
  Stream<AgentState> watchState() async* {
    yield _stateOf(_status = await service.status());
    yield* _states.stream;
  }

  @override
  Future<Map<HarkPermission, PermissionStatus>> permissions() async =>
      _permissionsOf(_status = await service.status());

  @override
  Stream<Map<HarkPermission, PermissionStatus>> watchPermissions() =>
      _permissions.stream;

  @override
  Future<void> requestPermission(HarkPermission permission) =>
      switch (permission) {
        HarkPermission.microphone => service.requestMicrophone(),
        HarkPermission.overlay => service.requestOverlayPermission(),
        HarkPermission.notifications => service.requestNotifications(),
        HarkPermission.battery => service.requestIgnoreBatteryOptimizations(),
        HarkPermission.accessibility => service.openAccessibilitySettings(),
      };

  @override
  Future<void> openSettingsPane(HarkPermission permission) =>
      requestPermission(permission);

  @override
  Future<void> refresh() async {
    _onStatus(_status = await service.status());
  }

  @override
  Future<ShortcutRecording> recordShortcut() async => const ShortcutRecording(
    ShortcutRecordingKind.unavailable,
    'Android has no shortcut.',
  );

  @override
  Future<void> cancelRecordShortcut() async {}

  @override
  Future<MemoryFigures> memory() async {
    final mb = _memoryMb();
    return MemoryFigures(
      rightNowMb: mb,
      whileTalkingMb: mb,
      speechLoaded: mb > 0,
      agentMb: mb,
    );
  }

  @override
  Future<StorageFigures> storage() => _storage();

  @override
  Future<void> openKeyboardSettings() async {}

  @override
  Stream<AppPage> navigation() => const Stream.empty();

  @override
  Stream<void> historyChanged() => _historyChanged.stream;

  @override
  Stream<AgentLink> watchLink() => Stream.value(AgentLink.running);

  @override
  Future<void> startHark() => service.setServiceEnabled(true);

  @override
  Future<void> restartHark() async {}

  @override
  Future<void> quitHark() => service.setServiceEnabled(false);

  @override
  Stream<UpdateStatus> watchUpdate() async* {
    yield _update;
    yield* _updates.stream;
  }

  void _setUpdate(UpdateStatus u) {
    _update = u;
    if (!_disposed) _updates.add(u);
  }

  @override
  Future<void> checkForUpdates() async {
    final current = updater.current;
    _setUpdate(UpdateStatus(phase: UpdatePhase.checking, current: current));
    try {
      final r = await updater.check();
      _apk = null;
      _setUpdate(
        r == null
            ? UpdateStatus(
                phase: UpdatePhase.upToDate,
                current: current,
                lastChecked: DateTime.now(),
              )
            : UpdateStatus(
                phase: UpdatePhase.available,
                current: current,
                version: r.version,
                notes: r.notes,
                url: r.url,
                lastChecked: DateTime.now(),
              ),
      );
    } catch (e) {
      _setUpdate(
        UpdateStatus(
          phase: UpdatePhase.failed,
          current: current,
          reason: _reason(e),
        ),
      );
    }
  }

  static String _reason(Object e) {
    final text = '$e'.replaceFirst(RegExp(r'^[A-Za-z]*Exception: '), '');
    return text.contains('assets') || text.contains('MissingAssets')
        ? 'This release has no Android build yet.'
        : text;
  }

  @override
  Future<void> downloadUpdate() async {
    final base = _update;
    _setUpdate(base.copyWith(phase: UpdatePhase.downloading, percent: 0));
    final done = Completer<void>();
    _download = updater.download().listen(
      (e) {
        if (e.error != null) {
          _setUpdate(base.copyWith(phase: UpdatePhase.failed, reason: e.error));
        } else if (e.path != null) {
          _apk = e.path;
          _setUpdate(base.copyWith(phase: UpdatePhase.ready, percent: 100));
        } else {
          _setUpdate(
            base.copyWith(
              phase: UpdatePhase.downloading,
              percent: (e.fraction * 100).round(),
            ),
          );
        }
      },
      onError: (Object e) =>
          _setUpdate(base.copyWith(phase: UpdatePhase.failed, reason: '$e')),
      onDone: done.complete,
    );
    await done.future;
  }

  @override
  Future<void> installUpdate() async {
    final path = _apk;
    if (path == null) return;
    if (!await updater.canInstall()) {
      await updater.openInstallSettings();
      _setUpdate(
        _update.copyWith(
          reason: 'Allow Hark to install updates, then tap Install again.',
        ),
      );
      return;
    }
    _setUpdate(_update.copyWith(phase: UpdatePhase.installing));
    try {
      await updater.install(path);
    } catch (e) {
      _setUpdate(_update.copyWith(phase: UpdatePhase.failed, reason: '$e'));
    }
  }

  @override
  Future<void> cancelUpdate() async {
    await updater.cancel();
    _setUpdate(_update.copyWith(phase: UpdatePhase.available, percent: 0));
  }
}

/// [SystemRepository] for Android: no Finder, no fn key, links open through the update channel.
class AndroidSystemRepository implements SystemRepository {
  const AndroidSystemRepository(this.updater);

  final AndroidUpdater updater;

  @override
  Future<AboutPaths> aboutPaths() async {
    final p = await setup.aboutPaths();
    return AboutPaths(dataDir: p.dataDir, logDir: p.logDir);
  }

  @override
  Future<FnKeyState> fnKeyState() async => FnKeyState.unsupported;

  @override
  Future<FnKeyState> freeFnKey() async => FnKeyState.unsupported;

  @override
  Future<void> reveal(String path) async {}

  @override
  Future<void> openUrl(String url) => updater.openUrl(url);

  @override
  Future<bool> updateSigningReady() async => true;
}
