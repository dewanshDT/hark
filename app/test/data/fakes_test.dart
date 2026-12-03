import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hark_settings/data/fakes.dart';
import 'package:hark_settings/data/models.dart';
import 'package:hark_settings/data/providers.dart';

void main() {
  test('history pages by keyset with no gaps or repeats', () async {
    final repo = FakeHistoryRepository(
      now: DateTime(2026, 12, 4, 12),
      count: 130,
    );
    const q = HistoryQuery();
    final seen = <int>[];
    HistoryCursor? cursor;
    do {
      final page = await repo.page(q, after: cursor, limit: 50);
      seen.addAll(page.entries.map((e) => e.id));
      cursor = page.next;
    } while (cursor != null);
    expect(seen.length, 130);
    expect(seen.toSet().length, 130);
    expect(await repo.count(q), 130);
  });

  test('history filters by search (raw and cleaned), app and date', () async {
    final repo = FakeHistoryRepository(now: DateTime(2026, 12, 4, 12));
    final byRaw = await repo.page(const HistoryQuery(search: 'mool shah'));
    expect(byRaw.entries, isNotEmpty);
    final byApp = await repo.page(const HistoryQuery(app: 'Slack'));
    expect(byApp.entries.every((e) => e.app == 'Slack'), isTrue);
    final day = DateTime(2026, 12, 3);
    final q = HistoryQuery(from: day, to: day.add(const Duration(days: 1)));
    final d = await repo.page(q, limit: 500);
    expect(d.entries.every((e) => e.at.day == 3), isTrue);
  });

  test('history delete, clear day, clear all', () async {
    final repo = FakeHistoryRepository(
      now: DateTime(2026, 12, 4, 12),
      count: 60,
    );
    final first = (await repo.page(
      const HistoryQuery(),
      limit: 1,
    )).entries.single;
    await repo.delete(first.id);
    expect(await repo.count(const HistoryQuery()), 59);
    await repo.clearDay(first.at);
    expect(await repo.count(const HistoryQuery()), lessThan(59));
    await repo.clearAll();
    expect(await repo.count(const HistoryQuery()), 0);
  });

  test('history day groups add up to the count', () async {
    final repo = FakeHistoryRepository(
      now: DateTime(2026, 12, 4, 12),
      count: 200,
    );
    final groups = await repo.dayGroups(const HistoryQuery());
    expect(groups.fold<int>(0, (a, g) => a + g.count), 200);
    expect(groups.first.day, DateTime(2026, 12, 4));
  });

  test('config round trips and streams', () async {
    final repo = FakeConfigRepository();
    final next = (await repo.get()).copyWith(captionSize: 28);
    final seen = repo.watch().first;
    await repo.set(next);
    expect((await seen).captionSize, 28);
    expect((await repo.get()).captionSize, 28);
  });

  test(
    'models list by kind, download progresses to ready, measure fills speed',
    () async {
      final repo = FakeModelsRepository(tick: const Duration(milliseconds: 1));
      expect((await repo.list(ModelKind.speech)).length, greaterThan(3));
      final events = <DownloadProgress>[];
      final sub = repo.downloads().listen(events.add);
      await repo.download('whisper-base');
      await Future<void>.delayed(const Duration(milliseconds: 100));
      await sub.cancel();
      expect(events.last.done, isTrue);
      expect(
        (await repo.list(
          ModelKind.speech,
        )).firstWhere((m) => m.id == 'whisper-base').status,
        ModelStatus.ready,
      );
      final m = await repo.measure('moonshine-tiny');
      expect(m.speed, isNotNull);
    },
  );

  test('cancelling a download returns the model to not downloaded', () async {
    final repo = FakeModelsRepository(tick: const Duration(seconds: 5));
    await repo.download('whisper-tiny');
    await repo.cancelDownload('whisper-tiny');
    final m = (await repo.list(
      ModelKind.speech,
    )).firstWhere((m) => m.id == 'whisper-tiny');
    expect(m.status, ModelStatus.notDownloaded);
  });

  test('agent permissions update after request', () async {
    final repo = FakeAgentRepository();
    expect(
      (await repo.permissions())[HarkPermission.accessibility],
      PermissionStatus.notDetermined,
    );
    final next = repo.watchPermissions().first;
    await repo.requestPermission(HarkPermission.accessibility);
    expect(
      (await next)[HarkPermission.accessibility],
      PermissionStatus.granted,
    );
    await repo.openSettingsPane(HarkPermission.microphone);
    expect(repo.openedPanes, [HarkPermission.microphone]);
    expect((await repo.memory()).rightNowMb, 14);
  });

  test(
    'settings provider loads and persists changes through the repository',
    () async {
      final repo = FakeConfigRepository();
      final c = ProviderContainer(
        overrides: [configRepositoryProvider.overrideWithValue(repo)],
      );
      addTearDown(c.dispose);
      await c.read(settingsProvider.future);
      await c
          .read(settingsProvider.notifier)
          .change((s) => s.copyWith(startMode: StartMode.toggle));
      expect(c.read(settingsProvider).requireValue.startMode, StartMode.toggle);
      expect((await repo.get()).startMode, StartMode.toggle);
    },
  );
}
