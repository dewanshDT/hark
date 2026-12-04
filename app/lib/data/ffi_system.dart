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

  @override
  Future<void> reveal(String path) => _open([path]);

  @override
  Future<void> openUrl(String url) => _open([url]);

  Future<void> _open(List<String> args) async {
    final result = await Process.run('/usr/bin/open', args);
    if (result.exitCode != 0) {
      throw ProcessException('open', args, '${result.stderr}');
    }
  }
}
