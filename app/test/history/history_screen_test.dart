import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hark_settings/app/agent_chrome.dart';
import 'package:hark_settings/data/fakes.dart';
import 'package:hark_settings/data/history_list.dart';
import 'package:hark_settings/data/models.dart';
import 'package:hark_settings/data/platform.dart';
import 'package:hark_settings/data/providers.dart';
import 'package:hark_settings/screens/history_screen.dart';
import 'package:hark_settings/ui/ui.dart';

final _now = DateTime(2026, 12, 4, 12);

Future<void> _pump(
  WidgetTester t, {
  required FakeHistoryRepository history,
  FakeConfigRepository? config,
  Brightness brightness = Brightness.dark,
}) async {
  t.view.physicalSize = const Size(1100, 800);
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
  await t.pumpWidget(
    ProviderScope(
      overrides: [
        platformCapabilitiesProvider.overrideWithValue(
          PlatformCapabilities.desktop,
        ),
        historyRepositoryProvider.overrideWithValue(history),
        configRepositoryProvider.overrideWithValue(
          config ?? FakeConfigRepository(),
        ),
        historyNowProvider.overrideWithValue(() => _now),
      ],
      child: MaterialApp(
        theme: buildHarkTheme(brightness),
        home: const Scaffold(body: AgentChrome(child: HistoryScreen())),
      ),
    ),
  );
  await t.pumpAndSettle();
}

void main() {
  testWidgets('50,000 entries: only pages are fetched, scrolling loads more', (
    t,
  ) async {
    final repo = FakeHistoryRepository(now: _now, count: 50000);
    await _pump(t, history: repo);

    expect(repo.pageCalls, 1);
    expect(repo.entriesServed, historyPageSize);
    expect(find.text('50,000 dictations, only on this Mac.'), findsOneWidget);
    expect(find.byType(HistoryRow).evaluate().length, lessThan(60));

    final scrollable = find.descendant(
      of: find.byType(CustomScrollView),
      matching: find.byType(Scrollable),
    );
    for (var i = 0; i < 6; i++) {
      final position = t.state<ScrollableState>(scrollable).position;
      position.jumpTo(position.maxScrollExtent);
      await t.pumpAndSettle();
    }
    expect(repo.pageCalls, greaterThan(3));
    expect(repo.largestLimit, historyPageSize);
    expect(repo.entriesServed, repo.pageCalls * historyPageSize);
    expect(repo.entriesServed, lessThan(1000));
    expect(find.byType(HistoryRow).evaluate().length, lessThan(60));
  });

  testWidgets('rows expand in place, actions work, one open at a time', (
    t,
  ) async {
    final repo = FakeHistoryRepository(now: _now, count: 120);
    final config = FakeConfigRepository();
    final clip = <String>[];
    t.binding.defaultBinaryMessenger.setMockMethodCallHandler(
      SystemChannels.platform,
      (call) async {
        if (call.method == 'Clipboard.setData') {
          clip.add((call.arguments as Map)['text'] as String);
        }
        return null;
      },
    );
    addTearDown(
      () => t.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        SystemChannels.platform,
        null,
      ),
    );
    await _pump(t, history: repo, config: config);

    expect(find.textContaining('You said:'), findsNothing);
    final first = repo.page(const HistoryQuery(), limit: 1);
    final entry = (await first).entries.single;
    await t.tap(find.text(entry.text).first);
    await t.pumpAndSettle();
    expect(find.textContaining('You said:'), findsOneWidget);

    await t.tap(find.text('Copy'));
    await t.pump();
    expect(clip.last, entry.text);
    expect(find.text('Copied'), findsWidgets);

    await t.tap(find.text('Copy what I said'));
    await t.pump();
    expect(clip.last, entry.raw);

    await t.tap(find.text('Insert again'));
    await t.pump();
    expect(repo.inserted, [entry.id]);

    await t.tap(find.text('Always replace a word…'));
    await t.pumpAndSettle();
    await t.enterText(find.bySemanticsLabel('Hark heard'), 'thanks');
    await t.enterText(find.bySemanticsLabel('You meant'), 'cheers');
    await t.pump();
    await t.tap(find.text('Add'));
    await t.pumpAndSettle();
    expect((await config.get()).replacements['thanks'], 'cheers');

    await t.tap(find.text('Delete').last);
    await t.pump();
    expect(find.text('Undo'), findsOneWidget);
    await t.pump(undoWindow + const Duration(seconds: 1));
    await t.pumpAndSettle();
    expect(repo.deleted, [entry.id]);
    expect(await repo.count(const HistoryQuery()), 119);
    expect(find.text('119 dictations, only on this Mac.'), findsOneWidget);
    expect(find.textContaining('You said:'), findsNothing);
  });

  testWidgets('clear day confirms inline, then removes just that day', (
    t,
  ) async {
    final repo = FakeHistoryRepository(now: _now, count: 120);
    await _pump(t, history: repo);
    final before = await repo.count(const HistoryQuery());
    final today = (await repo.dayGroups(const HistoryQuery())).first.count;

    await t.tap(find.text('Clear day').first);
    await t.pump();
    expect(find.text('Delete $today dictations?'), findsOneWidget);
    await t.tap(find.text('Keep'));
    await t.pump();
    expect(await repo.count(const HistoryQuery()), before);

    await t.tap(find.text('Clear day').first);
    await t.pump();
    await t.tap(find.text('Delete').first);
    await t.pumpAndSettle();
    expect(await repo.count(const HistoryQuery()), before - today);
    expect(find.text('Today'), findsNothing);
  });

  testWidgets(
    'search matches raw text, debounced; empty and retention states',
    (t) async {
      final repo = FakeHistoryRepository(now: _now, count: 120);
      await _pump(t, history: repo);
      final calls = repo.pageCalls;

      await t.enterText(find.bySemanticsLabel('Search history'), 'mool');
      await t.pump(const Duration(milliseconds: 100));
      expect(repo.pageCalls, calls);
      await t.enterText(find.bySemanticsLabel('Search history'), 'mool shah');
      await t.pump(const Duration(milliseconds: 300));
      await t.pumpAndSettle();
      expect(repo.pageCalls, calls + 1);
      expect(find.textContaining('dictations match'), findsOneWidget);
      expect(find.textContaining('Moonshine'), findsWidgets);

      await t.enterText(find.bySemanticsLabel('Search history'), 'zzzzqq');
      await t.pump(const Duration(milliseconds: 300));
      await t.pumpAndSettle();
      expect(find.text('Nothing matches "zzzzqq"'), findsOneWidget);
    },
  );

  testWidgets('empty history and "don\'t keep" have their own states', (
    t,
  ) async {
    await _pump(t, history: FakeHistoryRepository(now: _now, count: 0));
    expect(find.text('Nothing yet'), findsOneWidget);

    await _pump(
      t,
      history: FakeHistoryRepository(now: _now, count: 5),
      config: FakeConfigRepository(
        const HarkSettings(retentionDays: Retention.none),
      ),
    );
    await t.pumpAndSettle();
    expect(find.text('History is off'), findsOneWidget);
  });

  test('rawDiff strikes removed and changed words only', () {
    final d = rawDiff(
      'um so the plan is we ship on monday',
      'So the plan is, we ship on Monday.',
    );
    expect(d.where((w) => w.$2).map((w) => w.$1), ['um']);
    final changed = rawDiff(
      'email Mool Shah about it',
      'Email Moonshine about it.',
    );
    expect(changed.where((w) => w.$2).map((w) => w.$1), ['Mool', 'Shah']);
  });
}
