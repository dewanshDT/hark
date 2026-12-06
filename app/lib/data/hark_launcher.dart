import 'dart:io';

const _bundleId = 'dev.dewansh.hark';
const _agentProcess = 'hark-agent';

/// Starts and stops the Hark app that this helper is bundled in.
class HarkLauncher {
  const HarkLauncher({this.executable});

  /// Path of this helper's executable; defaults to the running one.
  final String? executable;

  /// `Hark.app` when this helper sits in `Hark.app/Contents/Helpers`, else null.
  String? get bundlePath {
    final exe = executable ?? Platform.resolvedExecutable;
    if (!exe.contains('.app/Contents/Helpers/')) return null;
    var dir = File(exe).parent;
    for (var i = 0; i < 5; i++) {
      dir = dir.parent;
    }
    return dir.path.endsWith('.app') ? dir.path : null;
  }

  /// `hark-agent.exe` one folder above the settings folder (`settings\\hark_settings.exe`), or
  /// next to this executable in a dev build; null when neither exists.
  String? get windowsAgent {
    final exe = executable ?? Platform.resolvedExecutable;
    final dir = File(exe).parent;
    for (final candidate in [
      File('${dir.parent.path}\\hark-agent.exe'),
      File('${dir.path}\\hark-agent.exe'),
    ]) {
      if (candidate.existsSync()) return candidate.path;
    }
    return null;
  }

  Future<void> start() async {
    if (Platform.isWindows) {
      final agent = windowsAgent;
      if (agent == null) {
        throw const ProcessException('hark-agent.exe', [], 'not found');
      }
      await Process.start(agent, const [], mode: ProcessStartMode.detached);
      return;
    }
    final path = bundlePath;
    final result = await Process.run('/usr/bin/open', [
      if (path != null) path else ...['-b', _bundleId],
    ]);
    if (result.exitCode != 0) {
      throw ProcessException('open', [], '${result.stderr}');
    }
  }

  Future<void> quit() async {
    if (Platform.isWindows) {
      await Process.run('taskkill', ['/IM', '$_agentProcess.exe', '/F']);
      return;
    }
    await Process.run('/usr/bin/pkill', ['-x', _agentProcess]);
  }

  Future<void> restart() async {
    await quit();
    await Future<void>.delayed(const Duration(milliseconds: 800));
    await start();
  }
}
