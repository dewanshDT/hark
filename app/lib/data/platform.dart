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
    this.windows = false,
  });

  static const desktop = PlatformCapabilities(
    android: false,
    compact: false,
    hasShortcut: true,
    hasFolders: true,
    deviceName: 'Mac',
  );

  static const windowsDesktop = PlatformCapabilities(
    android: false,
    compact: false,
    hasShortcut: true,
    hasFolders: true,
    deviceName: 'PC',
    windows: true,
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

  /// Windows desktop: no Accessibility or fn key, a taskbar tray instead of a menu bar.
  final bool windows;

  /// What the file manager is called.
  String get fileManager => windows ? 'File Explorer' : 'Finder';

  /// Where the Hark icon lives.
  String get trayName => windows ? 'system tray' : 'menu bar';

  /// The OS settings app and the verb for opening it.
  String get systemSettings => windows ? 'Settings' : 'System Settings';

  /// The label of the start-at-login row.
  String get loginLabel => windows ? 'Start with Windows' : 'Open at login';

  /// The shortcut a fresh install dictates with, as config tokens.
  List<String> get defaultShortcut => [windows ? 'right_ctrl' : 'fn'];
}

final platformCapabilitiesProvider = Provider<PlatformCapabilities>(
  (_) => switch (kIsWeb ? null : defaultTargetPlatform) {
    TargetPlatform.android => PlatformCapabilities.phone,
    TargetPlatform.windows => PlatformCapabilities.windowsDesktop,
    _ => PlatformCapabilities.desktop,
  },
);

extension PlatformText on PlatformCapabilities {
  /// Copy written for the Mac, said for this device.
  String say(String text) => text.replaceAll('this Mac', 'this $deviceName');
}
