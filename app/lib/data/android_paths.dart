import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

import 'ffi/generated/api/setup.dart' show FfiPaths;

/// Where config, history and models live on Android, shared with the dictation service:
/// `<filesDir>/hark/{config.toml,data,models}`.
FfiPaths androidPathsFor(String filesDir) => FfiPaths(
  configPath: '$filesDir/hark/config.toml',
  dataDir: '$filesDir/hark/data',
  modelsDir: '$filesDir/hark/models',
);

/// The paths for this device, from the activity's `filesDir`; null off Android.
Future<FfiPaths?> androidPaths() async {
  if (kIsWeb || defaultTargetPlatform != TargetPlatform.android) return null;
  final dir = await const MethodChannel(
    'dev.dewansh.hark/update',
  ).invokeMethod<String>('filesDir');
  return dir == null ? null : androidPathsFor(dir);
}
