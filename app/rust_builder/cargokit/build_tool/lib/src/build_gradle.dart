/// This is copied from Cargokit (which is the official way to use it currently)
/// Details: https://fzyzcjy.github.io/flutter_rust_bridge/manual/integrate/builtin

import 'dart:io';

import 'package:logging/logging.dart';
import 'package:path/path.dart' as path;

import 'artifacts_provider.dart';
import 'builder.dart';
import 'environment.dart';
import 'options.dart';
import 'target.dart';

final log = Logger('build_gradle');

class BuildGradle {
  BuildGradle({required this.userOptions});

  final CargokitUserOptions userOptions;

  Future<void> build() async {
    final targets = Environment.targetPlatforms
        .map((arch) {
          final target = Target.forFlutterName(arch);
          if (target == null) {
            throw Exception(
              "Unknown darwin target or platform: $arch, ${Environment.darwinPlatformName}",
            );
          }
          return target;
        })
        .toSet()
        .toList();

    final environment = BuildEnvironment.fromEnvironment(isAndroid: true);
    final provider = ArtifactProvider(
      environment: environment,
      userOptions: userOptions,
    );
    final artifacts = await provider.getArtifacts(targets);

    for (final target in targets) {
      final libs = artifacts[target]!;
      final outputDir = path.join(Environment.outputDir, target.android!);
      Directory(outputDir).createSync(recursive: true);

      for (final lib in libs) {
        if (lib.type == AritifactType.dylib) {
          File(lib.path).copySync(path.join(outputDir, lib.finalFileName));
        }
      }
      _copySherpaLibs(target.android!, outputDir);
    }
  }

  // sherpa-onnx-sys links the Android build shared, so its libraries must ship in the APK
  // next to libhark_ffi.so. Its build script leaves them under the target dir.
  void _copySherpaLibs(String abi, String outputDir) {
    final marker = '${path.separator}sherpa-onnx-prebuilt${path.separator}';
    final wanted = path.join('jniLibs', abi);
    final dirs = Directory(Environment.targetTempDir)
        .listSync(recursive: true, followLinks: false)
        .whereType<Directory>()
        .where((d) => d.path.contains(marker) && d.path.endsWith(wanted));
    for (final dir in dirs) {
      for (final file in dir.listSync().whereType<File>()) {
        final name = path.basename(file.path);
        if (name == 'libonnxruntime.so' || name == 'libsherpa-onnx-c-api.so') {
          file.copySync(path.join(outputDir, name));
        }
      }
    }
  }
}
