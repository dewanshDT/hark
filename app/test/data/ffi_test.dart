import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:hark_settings/data/ffi/generated/api/setup.dart';
import 'package:hark_settings/data/ffi/generated/api/agent.dart';
import 'package:hark_settings/data/ffi_agent.dart';
import 'package:hark_settings/data/ffi_config.dart';
import 'package:hark_settings/data/ffi_history.dart';
import 'package:hark_settings/data/ffi_models.dart';
import 'package:hark_settings/data/ffi_native.dart';
import 'package:hark_settings/data/models.dart';

/// Needs the host library: `cargo build -p hark-ffi --examples` from the repo root.
void main() {
  final lib = File(
    Platform.environment['HARK_FFI_LIB'] ?? '../target/debug/libhark_ffi.so',
  );
  final seed = File('../target/debug/examples/seed_history');
  final present = lib.existsSync() && seed.existsSync();
  late Directory dir;

  setUpAll(() async {
    if (!present) return;
    dir = Directory.systemTemp.createTempSync('hark-ffi-test');
    final ok = await initNative(
      libraryPath: lib.path,
      paths: FfiPaths(
        configPath: '${dir.path}/config.toml',
        dataDir: '${dir.path}/data',
        modelsDir: '${dir.path}/models',
      ),
    );
    expect(ok, isTrue);
  });

  tearDownAll(() {
    if (present) dir.deleteSync(recursive: true);
  });

  final skip = present ? null : 'native library not built';

  test('config round-trips and keeps comments', () async {
    File(
      '${dir.path}/config.toml',
    ).writeAsStringSync('# mine\n[captions]\nsize = 20 # big\n');
    final repo = FfiConfigRepository();
    final s = await repo.get();
    expect(s.captionSize, 20);
    expect(s.startMode, StartMode.hold);
    await repo.set(
      s.copyWith(
        captionSize: 32,
        startMode: StartMode.toggle,
        placement: CaptionPlacement.corner,
        retentionDays: Retention.forever,
        replacements: {'foo': 'bar'},
        cleanupEnabled: true,
        cleanupModelId: 'gemma3-1b',
        firstRunDone: true,
        firstRunStep: 3,
      ),
    );
    final text = File('${dir.path}/config.toml').readAsStringSync();
    expect(text, startsWith('# mine\n'));
    expect(text, contains('size = 32 # big'));
    final back = await repo.get();
    expect(back.startMode, StartMode.toggle);
    expect(back.placement, CaptionPlacement.corner);
    expect(back.retentionDays, Retention.forever);
    expect(back.replacements, {'foo': 'bar'});
    expect(back.cleanupModelId, 'gemma3-1b');
    expect(back.firstRunDone, isTrue);
    expect(back.firstRunStep, 3);
    expect(text, contains('first_run_done = true'));
  }, skip: skip);

  test('history pages, filters, groups and deletes', () async {
    final r = await Process.run(seed.path, ['${dir.path}/data', '120']);
    expect(r.exitCode, 0, reason: '${r.stderr}');
    final repo = FfiHistoryRepository();
    const all = HistoryQuery();
    expect(await repo.count(all), 120);
    final seen = <int>[];
    HistoryCursor? cursor;
    do {
      final p = await repo.page(all, after: cursor, limit: 50);
      seen.addAll(p.entries.map((e) => e.id));
      cursor = p.next;
    } while (cursor != null);
    expect(seen.toSet().length, 120);
    expect(await repo.apps(), ['Mail', 'Notes']);
    expect(await repo.count(const HistoryQuery(app: 'Mail')), 60);
    expect(await repo.count(const HistoryQuery(search: 'number 7')), 11);
    final groups = await repo.dayGroups(all);
    expect(groups.fold<int>(0, (a, g) => a + g.count), 120);
    await repo.delete(seen.first);
    expect(await repo.count(all), 119);
    await repo.clearDay(groups.first.day);
    expect(await repo.count(all), 119 - (groups.first.count - 1));
    await repo.clearAll();
    expect(await repo.count(all), 0);
  }, skip: skip);

  test('models list reports install state', () async {
    final repo = FfiModelsRepository();
    final speech = await repo.list(ModelKind.speech);
    expect(speech.map((m) => m.id), contains('moonshine-base'));
    expect(speech.first.accuracy, closeTo(92.9, 0.01));
    expect(speech.every((m) => m.status == ModelStatus.notDownloaded), isTrue);
    expect((await repo.list(ModelKind.cleanup)).length, 2);
    await expectLater(repo.measure('moonshine-base'), throwsA(anything));
  }, skip: skip);

  test('agent repository reports a missing agent and storage', () async {
    if (await agentIsRunning()) return;
    final repo = FfiAgentRepository();
    expect((await repo.watchState().first).message, 'Hark is not running');
    expect(
      (await repo.permissions()).values,
      everyElement(PermissionStatus.notDetermined),
    );
    expect((await repo.memory()).rightNowMb, 0);
    expect((await repo.storage()).modelCount, 0);
    expect(
      () => repo.requestPermission(HarkPermission.microphone),
      throwsA(anything),
    );
    repo.dispose();
  }, skip: skip);

  test(
    'download streams progress and cancel ends it',
    () async {
      final repo = FfiModelsRepository();
      final events = <DownloadProgress>[];
      final sub = repo.downloads().listen(events.add);
      await repo.download('whisper-tiny');
      while (events.isEmpty) {
        await Future<void>.delayed(const Duration(milliseconds: 100));
      }
      expect(
        (await repo.list(
          ModelKind.speech,
        )).firstWhere((m) => m.id == 'whisper-tiny').status,
        ModelStatus.downloading,
      );
      await repo.cancelDownload('whisper-tiny');
      while (!events.last.done) {
        await Future<void>.delayed(const Duration(milliseconds: 100));
      }
      expect(events.last.fraction, 0);
      expect(repo.downloadError('whisper-tiny'), isNull);
      await sub.cancel();
    },
    skip: present && Platform.environment['HARK_FFI_NET'] == '1'
        ? null
        : 'set HARK_FFI_NET=1 to download from the network',
  );
}
