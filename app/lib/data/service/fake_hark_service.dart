import 'dart:async';

import 'hark_service.dart';

/// In-memory [HarkService] for tests and Widgetbook. Requests grant the permission at once,
/// like a user tapping Allow; [calls] records what was asked.
class FakeHarkService implements HarkService {
  FakeHarkService([ServiceStatus initial = const ServiceStatus()])
    : _status = initial;

  ServiceStatus _status;
  final _changes = StreamController<ServiceStatus>.broadcast();
  final calls = <String>[];

  /// Set to false to make permission requests do nothing.
  bool grantOnRequest = true;

  void set(ServiceStatus s) {
    _status = s;
    _changes.add(s);
  }

  void _grant(String call, ServiceStatus Function(ServiceStatus) f) {
    calls.add(call);
    if (grantOnRequest) set(f(_status));
  }

  @override
  Future<ServiceStatus> status() async => _status;

  @override
  Stream<ServiceStatus> watch() async* {
    yield _status;
    yield* _changes.stream;
  }

  @override
  Future<void> openAccessibilitySettings() async => _grant(
    'openAccessibilitySettings',
    (s) => s.copyWith(accessibility: true),
  );

  @override
  Future<void> requestOverlayPermission() async =>
      _grant('requestOverlayPermission', (s) => s.copyWith(overlay: true));

  @override
  Future<void> requestMicrophone() async =>
      _grant('requestMicrophone', (s) => s.copyWith(microphone: true));

  @override
  Future<void> requestNotifications() async =>
      _grant('requestNotifications', (s) => s.copyWith(notifications: true));

  @override
  Future<void> requestIgnoreBatteryOptimizations() async => _grant(
    'requestIgnoreBatteryOptimizations',
    (s) => s.copyWith(batteryUnrestricted: true),
  );

  @override
  Future<void> setServiceEnabled(bool enabled) async {
    calls.add('setServiceEnabled($enabled)');
    set(_status.copyWith(running: enabled, dictating: false));
  }

  @override
  Future<void> testDictation() async {
    calls.add('testDictation');
  }
}
