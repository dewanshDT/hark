import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'app/router.dart';
import 'data/ffi_native.dart';
import 'data/providers.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  final native = await initNative();
  runApp(
    ProviderScope(
      overrides: [nativeReadyProvider.overrideWithValue(native)],
      child: const HarkApp(),
    ),
  );
}
