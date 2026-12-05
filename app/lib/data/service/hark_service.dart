import 'package:flutter/foundation.dart';

/// What the Android dictation service reports; every field is false on other platforms.
@immutable
class ServiceStatus {
  const ServiceStatus({
    this.running = false,
    this.dictating = false,
    this.accessibility = false,
    this.overlay = false,
    this.microphone = false,
    this.notifications = false,
    this.batteryUnrestricted = false,
  });

  factory ServiceStatus.fromMap(Map<Object?, Object?> m) {
    bool b(String k) => m[k] == true;
    return ServiceStatus(
      running: b('running'),
      dictating: b('dictating'),
      accessibility: b('accessibility'),
      overlay: b('overlay'),
      microphone: b('microphone'),
      notifications: b('notifications'),
      batteryUnrestricted: b('batteryUnrestricted'),
    );
  }

  final bool running;
  final bool dictating;
  final bool accessibility;
  final bool overlay;
  final bool microphone;
  final bool notifications;
  final bool batteryUnrestricted;

  /// Microphone, overlay and Accessibility: what the bubble needs to work.
  bool get ready => microphone && overlay && accessibility;

  ServiceStatus copyWith({
    bool? running,
    bool? dictating,
    bool? accessibility,
    bool? overlay,
    bool? microphone,
    bool? notifications,
    bool? batteryUnrestricted,
  }) => ServiceStatus(
    running: running ?? this.running,
    dictating: dictating ?? this.dictating,
    accessibility: accessibility ?? this.accessibility,
    overlay: overlay ?? this.overlay,
    microphone: microphone ?? this.microphone,
    notifications: notifications ?? this.notifications,
    batteryUnrestricted: batteryUnrestricted ?? this.batteryUnrestricted,
  );

  @override
  bool operator ==(Object other) =>
      other is ServiceStatus &&
      other.running == running &&
      other.dictating == dictating &&
      other.accessibility == accessibility &&
      other.overlay == overlay &&
      other.microphone == microphone &&
      other.notifications == notifications &&
      other.batteryUnrestricted == batteryUnrestricted;

  @override
  int get hashCode => Object.hash(
    running,
    dictating,
    accessibility,
    overlay,
    microphone,
    notifications,
    batteryUnrestricted,
  );
}

/// The Android foreground service and its permissions, seen from the app.
abstract interface class HarkService {
  Future<ServiceStatus> status();

  /// The current status first, then every change.
  Stream<ServiceStatus> watch();

  Future<void> openAccessibilitySettings();
  Future<void> requestOverlayPermission();
  Future<void> requestMicrophone();
  Future<void> requestNotifications();
  Future<void> requestIgnoreBatteryOptimizations();

  /// Starts or stops the foreground service; the choice is kept.
  Future<void> setServiceEnabled(bool enabled);

  /// Starts a dictation into the app's own test field (first run's "Try it").
  Future<void> testDictation();
}

/// Desktop builds: there is no service.
class NoopHarkService implements HarkService {
  const NoopHarkService();

  @override
  Future<ServiceStatus> status() async => const ServiceStatus();

  @override
  Stream<ServiceStatus> watch() => Stream.value(const ServiceStatus());

  @override
  Future<void> openAccessibilitySettings() async {}

  @override
  Future<void> requestIgnoreBatteryOptimizations() async {}

  @override
  Future<void> requestMicrophone() async {}

  @override
  Future<void> requestNotifications() async {}

  @override
  Future<void> requestOverlayPermission() async {}

  @override
  Future<void> setServiceEnabled(bool enabled) async {}

  @override
  Future<void> testDictation() async {}
}
