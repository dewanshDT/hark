import 'package:flutter/foundation.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart';

import 'ffi/generated/api/setup.dart';
import 'ffi/generated/frb_generated.dart';

/// Loads the native library. Returns false when it is not there (plain `flutter test`,
/// Widgetbook, a platform without the Rust build), so callers fall back to the fakes.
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
    debugPrint('Native library unavailable, using fakes: $e');
    return false;
  }
}
