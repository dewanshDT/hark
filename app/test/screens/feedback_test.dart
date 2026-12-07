import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hark_settings/data/fakes.dart';
import 'package:hark_settings/data/hark_launcher.dart';
import 'package:hark_settings/data/history_list.dart';
import 'package:hark_settings/data/models.dart';
import 'package:hark_settings/ui/ui.dart';

import '../support.dart';

const _granted = {
  HarkPermission.microphone: PermissionStatus.granted,
  HarkPermission.accessibility: PermissionStatus.granted,
};

void main() {
  group('speech model failure', () {
    testWidgets('a failed download says so with Retry, not "ready"', (t) async {
      final models = FakeModelsRepository(notDownloaded: {'moonshine-base'})
        ..failing.add('moonshine-base');
      await Rig(models: models).pump(t, '/welcome/microphone');
      expect(find.text('Speech model ready'), findsNothing);
      expect(find.textContaining("Couldn't download"), findsOneWidget);
      expect(find.text('Retry'), findsOneWidget);

      models.failing.clear();
      await t.tap(find.text('Retry'));
      await t.settle();
      expect(find.text('Speech model ready'), findsOneWidget);
      expect(find.text('Retry'), findsNothing);
    });

    testWidgets('a bootstrap that throws is a failure with Retry', (t) async {
      final models = FakeModelsRepository()..listError = StateError('disk');
      await Rig(models: models).pump(t, '/welcome/microphone');
      expect(find.text('Preparing the speech model…'), findsNothing);
      expect(find.textContaining('disk'), findsOneWidget);
      expect(find.text('Retry'), findsOneWidget);
    });

    testWidgets('Finish waits for the model and the try-it step says why', (
      t,
    ) async {
      final models = FakeModelsRepository(notDownloaded: {'moonshine-base'})
        ..failing.add('moonshine-base');
      final agent = FakeAgentRepository(permissions: _granted);
      await Rig(agent: agent, models: models).pump(t, '/welcome/try-it');
      expect(enabled(t, 'Done'), isFalse);
      expect(find.textContaining("didn't download"), findsOneWidget);
      expect(find.text('Finish anyway'), findsOneWidget);
      await t.tap(find.text('Finish anyway'));
      await t.pumpAndSettle();
      expect(find.byType(NavItem), findsNWidgets(8));
    });

    testWidgets('Finish is on once the model is there', (t) async {
      await Rig().pump(t, '/welcome/try-it');
      expect(enabled(t, 'Done'), isTrue);
    });
  });

  group('agent goes away', () {
    testWidgets('a banner offers Start Hark and rows are disabled', (t) async {
      final agent = FakeAgentRepository(permissions: _granted)
        ..setLink(AgentLink.notRunning);
      await Rig(
        agent: agent,
        settings: const HarkSettings(firstRunDone: true),
      ).pump(t, '/settings/general');
      expect(find.textContaining("Hark isn't running"), findsWidgets);
      await t.tap(find.text('Start Hark'));
      await t.pumpAndSettle();
      expect(agent.started, 1);
    });

    testWidgets('permission actions are off while it is gone', (t) async {
      final agent = FakeAgentRepository(
        permissions: {
          ..._granted,
          HarkPermission.microphone: PermissionStatus.notDetermined,
        },
      )..setLink(AgentLink.notRunning);
      await Rig(agent: agent).pump(t, '/welcome/microphone');
      expect(enabled(t, 'Allow microphone'), isFalse);
      expect(enabled(t, 'Continue'), isFalse);
      agent.setLink(AgentLink.running);
      await t.pumpAndSettle();
      expect(enabled(t, 'Allow microphone'), isTrue);
      expect(find.text('Start Hark'), findsNothing);
    });

    testWidgets('a protocol mismatch asks for a restart', (t) async {
      final agent = FakeAgentRepository()..setLink(AgentLink.versionMismatch);
      await Rig(agent: agent).pump(t, '/settings/general');
      expect(find.text('Hark needs restarting after an update.'), findsOne);
      await t.tap(find.text('Restart Hark'));
      await t.pumpAndSettle();
      expect(agent.restarted, 1);
    });

    testWidgets('permission requests that fail are caught', (t) async {
      final agent = _GoneAgent();
      await Rig(agent: agent).pump(t, '/welcome/accessibility');
      await t.tap(find.text('Open System Settings').first);
      await t.pumpAndSettle();
      expect(t.takeException(), isNull);
    });
  });

  group('first run copy and gates', () {
    testWidgets('says two permissions', (t) async {
      await Rig().pump(t, '/welcome/welcome');
      expect(find.textContaining('two permissions'), findsOneWidget);
    });

    testWidgets('Accessibility cannot be skipped', (t) async {
      final agent = FakeAgentRepository(
        permissions: {
          ..._granted,
          HarkPermission.accessibility: PermissionStatus.notDetermined,
        },
      );
      await Rig(agent: agent).pump(t, '/welcome/accessibility');
      expect(enabled(t, 'Continue'), isFalse);
      expect(find.text("I'll paste myself"), findsNothing);
      agent.setPermission(
        HarkPermission.accessibility,
        PermissionStatus.granted,
      );
      await t.pumpAndSettle();
      expect(enabled(t, 'Continue'), isTrue);
    });

    testWidgets('the last step says where Hark lives', (t) async {
      await Rig().pump(t, '/welcome/try-it');
      expect(
        find.text(
          'Hark lives in the menu bar. Closing this window keeps it running.',
        ),
        findsOneWidget,
      );
      expect(find.byType(MenuBarHint), findsOneWidget);
    });

    testWidgets('try-it says when the shortcut cannot be seen', (t) async {
      final agent = FakeAgentRepository(permissions: _granted);
      await Rig(agent: agent).pump(t, '/welcome/try-it');
      expect(find.text('Your captions appear here while you talk.'), findsOne);
      agent.emit(const AgentState(AgentPhase.ready, 'Ready', hotkeyOk: false));
      await t.pumpAndSettle();
      expect(find.textContaining("can't see your shortcut"), findsWidgets);
      expect(
        find.text('Your captions appear here while you talk.'),
        findsNothing,
      );
      await t.tap(find.text('Open Accessibility'));
      await t.pumpAndSettle();
      expect(agent.openedPanes, [HarkPermission.accessibility]);
    });
  });

  group('history toasts', () {
    Future<(FakeHistoryRepository, HistoryEntry)> open(
      WidgetTester t, {
      FakeAgentRepository? agent,
    }) async {
      final repo = FakeHistoryRepository(now: DateTime.now(), count: 30);
      await Rig(
        history: repo,
        agent: agent,
        settings: const HarkSettings(firstRunDone: true),
      ).pump(t, '/history');
      final entry = (await repo.page(const HistoryQuery())).entries.first;
      await t.tap(find.byType(HistoryRow).first);
      await t.pumpAndSettle();
      return (repo, entry);
    }

    testWidgets('Copy confirms in a toast', (t) async {
      t.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        SystemChannels.platform,
        (_) async => null,
      );
      await open(t);
      await t.tap(find.text('Copy what I said'));
      await t.pump();
      await t.pump();
      expect(find.byType(HarkToast), findsOneWidget);
      expect(
        find.descendant(
          of: find.byType(HarkToast),
          matching: find.text('Copied what you said'),
        ),
        findsOneWidget,
      );
      await t.pump(const Duration(seconds: 6));
      expect(find.byType(HarkToast), findsNothing);
    });

    testWidgets('Delete can be undone within 5 s', (t) async {
      final (repo, entry) = await open(t);
      await t.tap(find.text('Delete').last);
      await t.pump();
      expect(find.text('Undo'), findsOneWidget);
      await t.pump(const Duration(seconds: 2));
      await t.tap(find.text('Undo'));
      await t.pumpAndSettle();
      await t.pump(undoWindow + const Duration(seconds: 1));
      expect(repo.deleted, isEmpty);
      expect(
        (await repo.page(const HistoryQuery())).entries.first.id,
        entry.id,
      );
    });

    testWidgets('Delete happens for real after 5 s', (t) async {
      final (repo, entry) = await open(t);
      await t.tap(find.text('Delete').last);
      await t.pump(undoWindow + const Duration(seconds: 1));
      await t.pumpAndSettle();
      expect(repo.deleted, [entry.id]);
    });

    testWidgets('Insert again says so when Hark is not running', (t) async {
      final repo = FakeHistoryRepository(now: DateTime.now(), count: 30)
        ..insertError = const AgentUnavailable();
      await Rig(
        history: repo,
        settings: const HarkSettings(firstRunDone: true),
      ).pump(t, '/history');
      await t.tap(find.byType(HistoryRow).first);
      await t.pumpAndSettle();
      await t.tap(find.text('Insert again'));
      await t.pump();
      await t.pump();
      expect(find.textContaining("Hark isn't running, so nothing"), findsOne);
    });

    testWidgets('Insert again reports the agent result', (t) async {
      final agent = FakeAgentRepository();
      await open(t, agent: agent);
      await t.tap(find.text('Insert again'));
      await t.pump();
      await t.pump();
      agent.emit(
        const AgentState(
          AgentPhase.ready,
          'Inserted',
          inserted: InsertedEvent('hi', 'Notes'),
        ),
      );
      await t.pump();
      await t.pump();
      expect(find.text('Inserted into Notes'), findsOneWidget);
    });

    testWidgets('Insert again during a dictation is refused', (t) async {
      final agent = FakeAgentRepository(
        state: const AgentState(AgentPhase.listening, 'Listening'),
      );
      final (repo, _) = await open(t, agent: agent);
      await t.tap(find.text('Insert again'));
      await t.pump();
      expect(find.textContaining('Finish dictating first'), findsOneWidget);
      expect(repo.inserted, isEmpty);
    });
  });

  group('model tiles', () {
    testWidgets('a failed download shows the error and Retry', (t) async {
      final models = FakeModelsRepository()..failing.add('whisper-base');
      await Rig(models: models).pump(t, '/settings/speech-model');
      final download = find.descendant(
        of: find.widgetWithText(ModelTile, 'Whisper Base'),
        matching: find.text('Download'),
      );
      await t.ensureVisible(download);
      await t.tap(download);
      await t.pumpAndSettle();
      expect(find.textContaining('Download failed: No network'), findsOne);
      models.failing.clear();
      await t.tap(find.text('Retry'));
      await t.settle();
      expect(find.textContaining('Download failed'), findsNothing);
    });

    testWidgets('a speed test that throws does not stick on Measuring', (
      t,
    ) async {
      final models = FakeModelsRepository()..measureError = StateError('boom');
      await Rig(models: models).pump(t, '/settings/speech-model');
      await t.tap(find.text('Measure on this Mac'));
      await t.settle();
      expect(find.text('Measuring…'), findsNothing);
      expect(find.textContaining('Speed test failed'), findsWidgets);
      expect(enabled(t, 'Measure on this Mac'), isTrue);
    });

    testWidgets('an installed model can be deleted after confirming', (
      t,
    ) async {
      final models = FakeModelsRepository();
      await Rig(models: models).pump(t, '/settings/speech-model');
      await t.ensureVisible(find.text('Delete').first);
      await t.tap(find.text('Delete').first);
      await t.pumpAndSettle();
      expect(models.deletedIds, isEmpty);
      await t.tap(find.text('Delete').last);
      await t.pumpAndSettle();
      expect(models.deletedIds, ['moonshine-tiny']);
    });
  });

  group('shell', () {
    testWidgets('the sidebar shows the version', (t) async {
      await Rig().pumpWith(t, '/settings/general', version: '0.2.1');
      expect(find.text('Hark 0.2.1'), findsOneWidget);
    });

    testWidgets('Preferences from the menu opens General', (t) async {
      await Rig().pump(t, '/settings/captions');
      expect(find.text('Corner'), findsOneWidget);
      await t.binding.defaultBinaryMessenger.handlePlatformMessage(
        'dev.dewansh.hark/menu',
        const StandardMethodCodec().encodeMethodCall(
          const MethodCall('preferences'),
        ),
        (_) {},
      );
      await t.pumpAndSettle();
      expect(find.text('How you start and finish dictating.'), findsOneWidget);
    });
  });

  group('launcher', () {
    test('finds Hark.app from the helper path', () {
      const exe =
          '/Applications/Hark.app/Contents/Helpers/Hark Settings.app/Contents/MacOS/Hark Settings';
      expect(
        const HarkLauncher(executable: exe).bundlePath,
        '/Applications/Hark.app',
      );
    });

    test('is null outside a bundle', () {
      expect(
        const HarkLauncher(executable: '/tmp/build/hark_settings').bundlePath,
        isNull,
      );
    });
  });
}

class _GoneAgent extends FakeAgentRepository {
  _GoneAgent()
    : super(
        permissions: {
          ..._granted,
          HarkPermission.accessibility: PermissionStatus.notDetermined,
        },
      );

  @override
  Future<void> openSettingsPane(HarkPermission permission) async =>
      throw const AgentUnavailable();
}
