import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'app/native_unavailable.dart';
import 'app/router.dart';
import 'data/ffi/generated/api/setup.dart' show FfiPaths;
import 'data/ffi_native.dart';
import 'data/providers.dart';

Future<void> main(List<String> args) async {
  WidgetsFlutterBinding.ensureInitialized();
  final native = await initNative(paths: androidPaths());
  if (!native && kReleaseMode) {
    runApp(NativeUnavailableApp(error: nativeLoadError));
    return;
  }
  final page = pageFromArgs(args);
  runApp(
    ProviderScope(
      overrides: [nativeReadyProvider.overrideWithValue(native)],
      child: HarkApp(initialLocation: page == null ? null : pageLocation(page)),
    ),
  );
}

/// Android has no HOME: keep config, history and models in the app's files folder, the same
/// place the dictation service reads (the cache folder's sibling).
FfiPaths? androidPaths() {
  if (kIsWeb || defaultTargetPlatform != TargetPlatform.android) return null;
  final files = '${Directory.systemTemp.parent.path}/files';
  return FfiPaths(
    configPath: '$files/config.toml',
    dataDir: '$files/data',
    modelsDir: '$files/models',
  );
}
