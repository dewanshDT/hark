import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'app/native_unavailable.dart';
import 'app/router.dart';
import 'data/android_paths.dart';
import 'data/ffi_native.dart';
import 'data/providers.dart';

Future<void> main(List<String> args) async {
  WidgetsFlutterBinding.ensureInitialized();
  final native = await initNative(paths: await androidPaths());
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
