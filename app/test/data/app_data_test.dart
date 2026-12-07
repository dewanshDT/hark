import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hark_settings/app/native_unavailable.dart';
import 'package:hark_settings/data/fakes.dart';
import 'package:hark_settings/data/history_list.dart';
import 'package:hark_settings/data/models.dart';
import 'package:hark_settings/data/platform.dart';
import 'package:hark_settings/data/providers.dart';
import 'package:hark_settings/screens/history_screen.dart';
import 'package:hark_settings/ui/ui.dart';

import '../support.dart';

const _done = HarkSettings(firstRunDone: true);

Finder _switch(String label) =>
    find.byWidgetPredicate((w) => w is HarkSwitch && w.semanticLabel == label);

void main() {
  group('sidebar footer', () {
    testWidgets('says the agent is not running instead of a memory figure', (
      t,
    ) async {
      final agent = FakeAgentRepository(
        state: const AgentState(AgentPhase.needsYou, 'Hark is not running'),
      );
      await Rig(settings: _done, agent: agent).pump(t, '/settings/general');
      expect(find.text('Hark is not running'), findsOneWidget);
      expect(find.textContaining('Ready · using'), findsNothing);
    });

    testWidgets('shows the error text, not memory, when something broke', (
      t,
    ) async {
      final agent = FakeAgentRepository();
      await Rig(settings: _done, agent: agent).pump(t, '/settings/general');
      expect(find.text('Ready · using 14 MB'), findsOneWidget);
      agent.emit(const AgentState(AgentPhase.needsYou, 'Something went wrong'));
      await t.pumpAndSettle();
      expect(find.text('Something went wrong'), findsOneWidget);
      expect(find.textContaining('Ready · using'), findsNothing);
    });

    testWidgets('memory follows the agent once it comes back', (t) async {
      final agent = FakeAgentRepository(
        state: const AgentState(AgentPhase.needsYou, 'Hark is not running'),
      );
      await Rig(settings: _done, agent: agent).pump(t, '/settings/general');
      agent.figures = const MemoryFigures(rightNowMb: 52, whileTalkingMb: 0);
      agent.emit(const AgentState(AgentPhase.ready, 'Ready'));
      await t.pumpAndSettle();
      expect(find.text('Ready · using 52 MB'), findsOneWidget);
    });
  });

  group('refreshing', () {
    testWidgets('memory asks the agent for fresh status on a timer', (t) async {
      final agent = FakeAgentRepository();
      await t.pumpWidget(
        ProviderScope(
          overrides: [
            platformCapabilitiesProvider.overrideWithValue(
              PlatformCapabilities.desktop,
            ),
            agentRepositoryProvider.overrideWithValue(agent),
            configRepositoryProvider.overrideWithValue(FakeConfigRepository()),
            modelsRepositoryProvider.overrideWithValue(FakeModelsRepository()),
            memoryRefreshProvider.overrideWithValue(const Duration(seconds: 1)),
          ],
          child: Consumer(
            builder: (_, ref, _) {
              final m = ref.watch(memoryProvider).value;
              return Directionality(
                textDirection: TextDirection.ltr,
                child: Text('${m?.rightNowMb.round()}'),
              );
            },
          ),
        ),
      );
      await t.pump();
      expect(agent.refreshes, 0);
      await t.pump(const Duration(seconds: 3));
      expect(agent.refreshes, 3);
    });

    testWidgets('storage is read again when a download finishes', (t) async {
      final agent = FakeAgentRepository();
      final models = FakeModelsRepository(
        tick: const Duration(milliseconds: 10),
      );
      await Rig(
        settings: _done,
        agent: agent,
        models: models,
      ).pump(t, '/settings/memory');
      final before = agent.storageReads;
      await models.download('whisper-base');
      await t.settle();
      expect(agent.storageReads, greaterThan(before));
    });

    testWidgets('the history list picks up a new dictation', (t) async {
      final agent = FakeAgentRepository();
      final history = FakeHistoryRepository(count: 3);
      t.view.physicalSize = const Size(1100, 800);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      await t.pumpWidget(
        ProviderScope(
          overrides: [
            platformCapabilitiesProvider.overrideWithValue(
              PlatformCapabilities.desktop,
            ),
            agentRepositoryProvider.overrideWithValue(agent),
            historyRepositoryProvider.overrideWithValue(history),
            configRepositoryProvider.overrideWithValue(FakeConfigRepository()),
          ],
          child: MaterialApp(
            theme: buildHarkTheme(Brightness.dark),
            home: const Scaffold(body: HistoryScreen()),
          ),
        ),
      );
      await t.pumpAndSettle();
      expect(find.textContaining('brand new words'), findsNothing);
      history.addNewest('brand new words');
      agent.announceHistoryChanged();
      await t.pumpAndSettle();
      expect(find.textContaining('brand new words'), findsOneWidget);
    });
  });

  group('memory figures', () {
    test('no invented defaults', () {
      const m = MemoryFigures(rightNowMb: 1, whileTalkingMb: 1);
      expect(m.speechMb, 0);
      expect(m.cleanupMb, 0);
      expect(m.cleanupLoaded, isFalse);
    });

    testWidgets('segments use the selected models catalogue sizes', (t) async {
      final agent = FakeAgentRepository()
        ..figures = const MemoryFigures(
          rightNowMb: 600,
          whileTalkingMb: 600,
          speechLoaded: true,
          agentMb: 40,
        );
      await Rig(
        settings: const HarkSettings(firstRunDone: true, cleanupEnabled: true),
        agent: agent,
      ).pump(t, '/settings/memory');
      expect(find.text('40 MB'), findsWidgets);
      expect(find.text('460 MB'), findsWidgets);
      expect(find.text('3900 MB'), findsWidgets);
    });
  });

  group('permissions in settings', () {
    testWidgets('General lists both and wires their actions', (t) async {
      final agent = FakeAgentRepository(
        permissions: {
          HarkPermission.microphone: PermissionStatus.notDetermined,
          HarkPermission.accessibility: PermissionStatus.denied,
        },
      );
      await Rig(settings: _done, agent: agent).pump(t, '/settings/general');
      expect(find.byType(PermissionRow), findsNWidgets(2));
      await t.ensureVisible(find.text('Allow microphone'));
      await t.tap(find.text('Allow microphone'));
      await t.pumpAndSettle();
      expect(agent.requested, [HarkPermission.microphone]);
      final open = find.text('Open System Settings');
      expect(open, findsNWidgets(1));
      await t.ensureVisible(open.first);
      await t.tap(open.first);
      await t.pumpAndSettle();
      expect(agent.openedPanes, [HarkPermission.accessibility]);
    });
  });

  group('model selection', () {
    testWidgets('picking a model that is not downloaded downloads it first', (
      t,
    ) async {
      final models = FakeModelsRepository(
        tick: const Duration(milliseconds: 20),
      );
      final rig = Rig(settings: _done, models: models);
      await rig.pump(t, '/settings/speech-model', settle: false);
      await t.ensureVisible(find.text('Whisper Base'));
      await t.tap(find.text('Whisper Base'));
      await t.pump(const Duration(milliseconds: 30));
      expect(models.downloadedIds, ['whisper-base']);
      expect((await rig.settings).speechModelId, 'moonshine-base');
      await t.settle();
      expect((await rig.settings).speechModelId, 'whisper-base');
    });

    testWidgets('a failed download never switches', (t) async {
      final models = FakeModelsRepository()..failing.add('whisper-base');
      final rig = Rig(settings: _done, models: models);
      await rig.pump(t, '/settings/speech-model');
      await t.tap(find.text('Whisper Base'));
      await t.settle();
      expect((await rig.settings).speechModelId, 'moonshine-base');
    });
  });

  group('clean-up in settings', () {
    testWidgets('turning it on without the model downloads, then measures', (
      t,
    ) async {
      final models = FakeModelsRepository(
        tick: const Duration(milliseconds: 20),
        notDownloaded: {'qwen3-4b'},
      );
      final rig = Rig(settings: _done, models: models);
      await rig.pump(t, '/settings/clean-up');
      expect(find.textContaining('one-time download'), findsOneWidget);
      await t.tap(_switch('Clean up text'));
      await t.pump(const Duration(milliseconds: 50));
      expect(find.byType(DownloadBar), findsWidgets);
      await t.settle();
      expect(models.downloadedIds, ['qwen3-4b']);
      expect(find.textContaining('1.05 s per sentence'), findsOneWidget);
      expect((await rig.settings).cleanupEnabled, isTrue);
    });

    testWidgets('a model over the D24 budget is said to be too slow', (
      t,
    ) async {
      final models = FakeModelsRepository(
        tick: const Duration(milliseconds: 20),
        notDownloaded: {'qwen3-4b'},
        checks: const {
          'qwen3-4b': CleanupCheck(
            modelId: 'qwen3-4b',
            secondsPerSegment: 3.2,
            keepChangedPct: 0,
          ),
        },
      );
      final rig = Rig(settings: _done, models: models);
      await rig.pump(t, '/settings/clean-up');
      await t.tap(_switch('Clean up text'));
      await t.settle();
      expect(find.textContaining('too slow'), findsOneWidget);
      expect(find.textContaining('3.20 s'), findsOneWidget);
      expect((await rig.settings).cleanupEnabled, isFalse);
    });
  });

  group('without the native library', () {
    testWidgets('the error screen replaces the app', (t) async {
      await t.pumpWidget(const NativeUnavailableApp(error: 'dlopen failed'));
      expect(find.text("Hark Settings can't start"), findsOneWidget);
      expect(find.text('dlopen failed'), findsOneWidget);
      expect(find.byType(NavItem), findsNothing);
    });
  });

  group('content width', () {
    testWidgets('settings pages are centred and capped', (t) async {
      await Rig(
        settings: _done,
      ).pump(t, '/settings/general', size: const Size(1400, 900));
      final content = 232 + (1400 - 232) / 2;
      final rows = t.getRect(find.byType(SettingGroup).first);
      expect(rows.width, 760);
      expect((rows.center.dx - content).abs(), lessThan(1));
    });

    testWidgets('history uses the width up to the cap', (t) async {
      Future<double> fieldWidth(Size size) async {
        await Rig(settings: _done).pump(t, '/history', size: size);
        return t.getRect(find.byType(HarkTextField).first).width;
      }

      final narrow = await fieldWidth(const Size(1100, 900));
      final wide = await fieldWidth(const Size(1700, 900));
      expect(wide, greaterThan(narrow));
      expect(await fieldWidth(const Size(2600, 900)), wide);
    });
  });

  test('the list state exposes its page size', () {
    expect(historyPageSize, 50);
  });
}
