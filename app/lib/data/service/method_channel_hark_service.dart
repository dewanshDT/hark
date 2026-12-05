import 'dart:async';

import 'package:flutter/services.dart';

import 'hark_service.dart';

/// [HarkService] over the Kotlin service's channels.
class MethodChannelHarkService implements HarkService {
  MethodChannelHarkService({
    MethodChannel? methods,
    EventChannel? events,
  }) : _methods = methods ?? const MethodChannel('dev.dewansh.hark/service'),
       _events =
           events ?? const EventChannel('dev.dewansh.hark/service/events');

  final MethodChannel _methods;
  final EventChannel _events;

  @override
  Future<ServiceStatus> status() async {
    try {
      final m = await _methods.invokeMapMethod<Object?, Object?>('status');
      return m == null ? const ServiceStatus() : ServiceStatus.fromMap(m);
    } on MissingPluginException {
      return const ServiceStatus();
    }
  }

  @override
  Stream<ServiceStatus> watch() async* {
    yield await status();
    yield* _events
        .receiveBroadcastStream()
        .where((e) => e is Map)
        .map((e) => ServiceStatus.fromMap(e as Map<Object?, Object?>))
        .handleError((Object _) {});
  }

  Future<void> _call(String method, [Object? args]) async {
    try {
      await _methods.invokeMethod<void>(method, args);
    } on MissingPluginException {
      return;
    }
  }

  @override
  Future<void> openAccessibilitySettings() => _call('openAccessibilitySettings');

  @override
  Future<void> requestOverlayPermission() => _call('requestOverlayPermission');

  @override
  Future<void> requestMicrophone() => _call('requestMicrophone');

  @override
  Future<void> requestNotifications() => _call('requestNotifications');

  @override
  Future<void> requestIgnoreBatteryOptimizations() =>
      _call('requestIgnoreBatteryOptimizations');

  @override
  Future<void> setServiceEnabled(bool enabled) =>
      _call('setServiceEnabled', enabled);

  @override
  Future<void> testDictation() => _call('testDictation');
}
