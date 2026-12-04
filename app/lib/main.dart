import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'app/router.dart';
import 'data/ffi_native.dart';
import 'data/providers.dart';

Future<void> main(List<String> args) async {
  WidgetsFlutterBinding.ensureInitialized();
  final native = await initNative();
  final page = pageFromArgs(args);
  runApp(
    ProviderScope(
      overrides: [nativeReadyProvider.overrideWithValue(native)],
      child: HarkApp(initialLocation: page == null ? null : pageLocation(page)),
    ),
  );
}
