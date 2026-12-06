import 'dart:io';

import 'ffi/generated/api/setup.dart' as native;
import 'models.dart';
import 'repositories.dart';

/// [SystemRepository] over Finder and the default browser.
class FfiSystemRepository implements SystemRepository {
  const FfiSystemRepository();

  @override
  Future<AboutPaths> aboutPaths() async {
    final p = await native.aboutPaths();
    return AboutPaths(dataDir: p.dataDir, logDir: p.logDir);
  }

  static FnKeyState _fn(native.FfiFnKey k) => switch (k) {
    native.FfiFnKey.doNothing => FnKeyState.free,
    native.FfiFnKey.other => FnKeyState.taken,
    native.FfiFnKey.unsupported => FnKeyState.unsupported,
  };

  @override
  Future<FnKeyState> fnKeyState() async => _fn(await native.fnKeyState());

  @override
  Future<FnKeyState> freeFnKey() async => _fn(await native.fnKeySetDoNothing());

  @override
  Future<void> reveal(String path) => _open([path]);

  @override
  Future<void> openUrl(String url) => _open([url]);

  @override
  Future<bool> updateSigningReady() async {
    final home = Platform.environment['HOME'];
    if (home != null &&
        File('$home/Library/Caches/Hark/signing-adhoc').existsSync()) {
      return false;
    }
    final exe = Platform.resolvedExecutable;
    final end = exe.indexOf('.app/');
    if (end < 0) return true;
    final bundle = exe.substring(0, end + 4);
    try {
      final dv = await Process.run('/usr/bin/codesign', ['-dv', bundle]);
      if ('${dv.stderr}'.contains('Signature=adhoc')) return false;
      final ids = await Process.run('/usr/bin/security', [
        'find-identity',
        '-p',
        'codesigning',
      ]);
      return '${ids.stdout}'.contains('"Hark Local Signing"');
    } on ProcessException {
      return true;
    }
  }

  Future<void> _open(List<String> args) async {
    if (Platform.isWindows) {
      final target = args.single;
      final result = target.contains('://')
          ? await Process.run('rundll32', [
              'url.dll,FileProtocolHandler',
              target,
            ])
          : await Process.run('explorer.exe', [target]);
      // explorer.exe reports 1 even when it opened the folder.
      if (result.exitCode != 0 && result.exitCode != 1) {
        throw ProcessException('explorer.exe', args, '${result.stderr}');
      }
      return;
    }
    final result = await Process.run('/usr/bin/open', args);
    if (result.exitCode != 0) {
      throw ProcessException('open', args, '${result.stderr}');
    }
  }
}
