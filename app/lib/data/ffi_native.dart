import 'package:flutter/foundation.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';

import 'ffi/generated/api/setup.dart';
import 'ffi/generated/frb_generated.dart';

/// Why the last [initNative] failed, for the error screen.
String? nativeLoadError;

/// Loads the native library. Returns false when it is not there (plain `flutter test`,
/// Widgetbook, a platform without the Rust build), so debug builds and tests fall back to the fakes (release builds show an error instead).
///
/// [libraryPath] loads that file instead of the one bundled with the app.
Future<bool> initNative({String? libraryPath, FfiPaths? paths}) async {
  try {
    await HarkNative.init(
      externalLibrary: libraryPath == null
          ? null
          : ExternalLibrary.open(libraryPath),
    );
    if (paths != null) await initPaths(paths: paths);
    return true;
  } catch (e) {
    nativeLoadError = '$e';
    debugPrint('Native library unavailable, using fakes: $e');
    return false;
  }
}
