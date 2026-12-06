import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// What the running platform can do, so screens show the right rows without forking.
@immutable
class PlatformCapabilities {
  const PlatformCapabilities({
    required this.android,
    required this.compact,
    required this.hasShortcut,
    required this.hasFolders,
    required this.deviceName,
  });

  static const desktop = PlatformCapabilities(
    android: false,
    compact: false,
    hasShortcut: true,
    hasFolders: true,
    deviceName: 'Mac',
  );

  static const phone = PlatformCapabilities(
    android: true,
    compact: true,
    hasShortcut: false,
    hasFolders: false,
    deviceName: 'phone',
  );

  final bool android;

  /// Phone layout: a home list and pages with a back row instead of a sidebar.
  final bool compact;

  /// A global keyboard shortcut starts dictation.
  final bool hasShortcut;

  /// Data and log folders can be shown to the user.
  final bool hasFolders;

  /// "Everything stays on this Mac".
  final String deviceName;
}

final platformCapabilitiesProvider = Provider<PlatformCapabilities>(
  (_) => !kIsWeb && defaultTargetPlatform == TargetPlatform.android
      ? PlatformCapabilities.phone
      : PlatformCapabilities.desktop,
);

extension PlatformText on PlatformCapabilities {
  /// Copy written for the Mac, said for this device.
  String say(String text) => text.replaceAll('this Mac', 'this $deviceName');
}
