import 'package:flutter_test/flutter_test.dart';
import 'package:hark_settings/data/fakes.dart';
import 'package:hark_settings/data/models.dart';
import 'package:hark_settings/ui/ui.dart';

import '../support.dart';

const _micOff = {
  HarkPermission.microphone: PermissionStatus.notDetermined,
  HarkPermission.accessibility: PermissionStatus.notDetermined,
};

void main() {
  group('routing and resume', () {
    testWidgets('opens on the welcome step on a fresh install', (t) async {
      await Rig().pump(t, '/');
      expect(find.text('Talk anywhere. Hark writes it down.'), findsOneWidget);
    });

    testWidgets('resumes at the saved step', (t) async {
      await Rig(settings: const HarkSettings(firstRunStep: 4)).pump(t, '/');
      expect(find.text('How do you want to start?'), findsOneWidget);
    });

    testWidgets('goes straight to settings once first run is done', (t) async {
      await Rig(settings: const HarkSettings(firstRunDone: true)).pump(t, '/');
      expect(find.byType(NavItem), findsNWidgets(8));
    });

    testWidgets('moving between steps is saved', (t) async {
      final rig = Rig();
      await rig.pump(t, '/welcome/welcome');
      await t.tap(find.text('Continue'));
      await t.pumpAndSettle();
      expect((await rig.settings).firstRunStep, 1);
      await t.tap(find.text('Back'));
      await t.pumpAndSettle();
      expect((await rig.settings).firstRunStep, 0);
    });

    testWidgets('Set up later leaves first run unfinished', (t) async {
      final rig = Rig();
      await rig.pump(t, '/welcome/welcome');
      await t.tap(find.text('Set up later'));
      await t.pumpAndSettle();
      expect(find.byType(NavItem), findsNWidgets(8));
      expect((await rig.settings).firstRunDone, isFalse);
    });
  });

  group('language', () {
    testWidgets('names the model it will get and holds the download', (
      t,
    ) async {
      final models = FakeModelsRepository();
      await Rig(models: models).pump(t, '/welcome/language');
      expect(find.text('What language do you speak?'), findsOneWidget);
      expect(
        find.text('Hark will download Parakeet TDT (640 MB) for this.'),
        findsOneWidget,
      );
      expect(
        find.text('The speech model downloads after you pick a language'),
        findsOneWidget,
      );
      expect(models.downloadedIds, isEmpty);
    });

    testWidgets('Continue saves the language and starts its model', (t) async {
      final models = FakeModelsRepository(
        tick: const Duration(milliseconds: 20),
      );
      final rig = Rig(models: models);
      await rig.pump(t, '/welcome/language');
      await t.tap(find.bySemanticsLabel('Language: English'));
      await t.pumpAndSettle();
      await t.ensureVisible(find.text('Deutsch · German'));
      await t.tap(find.text('Deutsch · German'));
      await t.pumpAndSettle();
      expect(
        find.text('Hark will download Parakeet TDT v3 (465 MB) for this.'),
        findsOneWidget,
      );
      expect(models.downloadedIds, isEmpty);
      await t.tap(find.text('Continue'));
      await t.settle();
      final s = await rig.settings;
      expect(s.language, 'de');
      expect(s.speechModelId, 'parakeet-tdt-v3');
      expect(s.firstRunStep, 2);
      expect(models.downloadedIds, ['parakeet-tdt-v3']);
      expect(find.text('Let Hark hear you'), findsOneWidget);
      expect(find.text('Speech model ready'), findsOneWidget);
    });

    testWidgets(
      'Continue on the default language picks the recommended model',
      (t) async {
        final rig = Rig(
          models: FakeModelsRepository(tick: const Duration(milliseconds: 20)),
        );
        await rig.pump(t, '/welcome/language');
        await t.tap(find.text('Continue'));
        await t.settle();
        expect((await rig.settings).speechModelId, 'parakeet-tdt');
      },
    );

    testWidgets('a poorly served language says so', (t) async {
      await Rig(
        settings: const HarkSettings(language: 'hi'),
      ).pump(t, '/welcome/language');
      expect(
        find.textContaining('Every model struggles with Hindi'),
        findsOneWidget,
      );
    });
  });

  group('speech model download', () {
    testWidgets(
      'starts once the language is chosen, with progress in the footer',
      (t) async {
        final rig = Rig(
          models: FakeModelsRepository(notDownloaded: {'moonshine-base'}),
        );
        await rig.pump(t, '/welcome/microphone', settle: false);
        await t.pump(const Duration(milliseconds: 650));
        expect(find.text('Downloading speech model · 20%'), findsOneWidget);
        await t.settle();
        expect(find.text('Speech model ready'), findsOneWidget);
      },
    );

    testWidgets('does not download a model that is already there', (t) async {
      await Rig().pump(t, '/welcome/microphone');
      expect(find.text('Speech model ready'), findsOneWidget);
    });
  });

  group('microphone', () {
    testWidgets('Continue is blocked until it is allowed', (t) async {
      final agent = FakeAgentRepository(permissions: {..._micOff});
      await Rig(agent: agent).pump(t, '/welcome/microphone');
      expect(enabled(t, 'Continue'), isFalse);
      await t.tap(find.text('Allow microphone'));
      await t.pumpAndSettle();
      expect(agent.requested, [HarkPermission.microphone]);
      expect(enabled(t, 'Continue'), isTrue);
      await t.tap(find.text('Continue'));
      await t.pumpAndSettle();
      expect(find.text('Let Hark type for you'), findsOneWidget);
    });

    testWidgets('denied offers Open System Settings', (t) async {
      final agent = FakeAgentRepository(
        permissions: {..._micOff},
        grantOnRequest: false,
      );
      await Rig(agent: agent).pump(t, '/welcome/microphone');
      await t.tap(find.text('Allow microphone'));
      await t.pumpAndSettle();
      expect(find.text('Allow microphone'), findsNothing);
      expect(enabled(t, 'Continue'), isFalse);
      await t.tap(find.text('Open System Settings'));
      await t.pumpAndSettle();
      expect(agent.openedPanes, [HarkPermission.microphone]);
    });

    testWidgets('notices a grant made in System Settings', (t) async {
      final agent = FakeAgentRepository(
        permissions: {..._micOff},
        grantOnRequest: false,
      );
      await Rig(agent: agent).pump(t, '/welcome/microphone');
      agent.setPermission(HarkPermission.microphone, PermissionStatus.granted);
      await t.pumpAndSettle();
      expect(enabled(t, 'Continue'), isTrue);
    });
  });

  group('accessibility', () {
    testWidgets('can be skipped, and Open System Settings works', (t) async {
      final agent = FakeAgentRepository();
      final rig = Rig(agent: agent);
      await rig.pump(t, '/welcome/accessibility');
      expect(enabled(t, 'Continue'), isFalse);
      expect(find.text("Skip, I'll paste myself"), findsOneWidget);
      await t.tap(find.text("Skip, I'll paste myself"));
      await t.pumpAndSettle();
      expect(find.text('Hold fn'), findsOneWidget);
      expect((await rig.settings).firstRunStep, 4);
    });

    testWidgets('Open System Settings opens the pane', (t) async {
      final agent = FakeAgentRepository();
      await Rig(agent: agent).pump(t, '/welcome/accessibility');
      await t.tap(find.text('Open System Settings').first);
      await t.pumpAndSettle();
      expect(agent.openedPanes, [HarkPermission.accessibility]);
    });

    testWidgets('granted hides the skip and enables Continue', (t) async {
      final agent = FakeAgentRepository();
      await Rig(agent: agent).pump(t, '/welcome/accessibility');
      agent.setPermission(
        HarkPermission.accessibility,
        PermissionStatus.granted,
      );
      await t.pumpAndSettle();
      expect(find.text("Skip, I'll paste myself"), findsNothing);
      expect(find.text('Turn on Hark.'), findsNothing);
      expect(enabled(t, 'Continue'), isTrue);
    });
  });

  group('start mode', () {
    testWidgets('writes the choice to config', (t) async {
      final rig = Rig();
      await rig.pump(t, '/welcome/start-mode');
      expect((await rig.settings).startMode, StartMode.hold);
      await t.tap(find.text('Tap fn to start and stop'));
      await t.pumpAndSettle();
      expect((await rig.settings).startMode, StartMode.toggle);
      await t.tap(find.text('Hold fn'));
      await t.pumpAndSettle();
      expect((await rig.settings).startMode, StartMode.hold);
    });

    testWidgets('offers to free fn from the emoji picker', (t) async {
      final agent = FakeAgentRepository();
      await Rig(agent: agent).pump(t, '/welcome/start-mode');
      await t.ensureVisible(find.text('Open Keyboard Settings'));
      await t.tap(find.text('Open Keyboard Settings'));
      await t.pumpAndSettle();
      expect(agent.keyboardSettingsOpened, 1);
    });

    testWidgets('Use fn for Hark frees fn and shows done', (t) async {
      final rig = Rig();
      await rig.pump(t, '/welcome/start-mode');
      expect(find.text('Done'), findsNothing);
      await t.ensureVisible(find.text('Use fn for Hark'));
      await t.tap(find.text('Use fn for Hark'));
      await t.pumpAndSettle();
      expect(rig.system.fnKeyFreed, 1);
      expect(find.text('fn is free for Hark'), findsOneWidget);
      expect(find.text('Use fn for Hark'), findsNothing);
    });

    testWidgets('shows done at once when fn is already free', (t) async {
      final rig = Rig(system: FakeSystemRepository(fnKey: FnKeyState.free));
      await rig.pump(t, '/welcome/start-mode');
      expect(find.text('fn is free for Hark'), findsOneWidget);
      expect(find.text('Open Keyboard Settings'), findsNothing);
    });

    testWidgets('a failed change keeps the Keyboard Settings fallback', (
      t,
    ) async {
      final rig = Rig(system: FakeSystemRepository(fnKeyFails: true));
      await rig.pump(t, '/welcome/start-mode');
      await t.ensureVisible(find.text('Use fn for Hark'));
      await t.tap(find.text('Use fn for Hark'));
      await t.pumpAndSettle();
      expect(find.textContaining("couldn't change it"), findsOneWidget);
      expect(find.text('Open Keyboard Settings'), findsOneWidget);
    });

    testWidgets('does not mention fn for another shortcut', (t) async {
      await Rig(
        settings: const HarkSettings(shortcut: ['⌃', 'Space']),
      ).pump(t, '/welcome/start-mode');
      expect(find.text('Open Keyboard Settings'), findsNothing);
    });

    testWidgets('names the configured shortcut', (t) async {
      await Rig(
        settings: const HarkSettings(shortcut: ['right_option']),
      ).pump(t, '/welcome/start-mode');
      expect(find.text('Hold right ⌥'), findsOneWidget);
      expect(find.text('Tap right ⌥ to start and stop'), findsOneWidget);
    });
  });

  group('clean-up', () {
    testWidgets('turns on when the measured result is fast enough', (t) async {
      final rig = Rig();
      await rig.pump(t, '/welcome/clean-up');
      expect(find.textContaining('1.05 s per sentence'), findsOneWidget);
      expect((await rig.settings).cleanupEnabled, isTrue);
      expect(find.text('Tidy what you say'), findsOneWidget);
      expect(find.byType(BeforeAfter), findsOneWidget);
    });

    testWidgets('stays off and offers choices when too slow', (t) async {
      final rig = Rig(
        models: FakeModelsRepository(
          checks: const {
            'qwen3-4b': CleanupCheck(
              modelId: 'qwen3-4b',
              secondsPerSegment: 2.1,
              keepChangedPct: 0,
            ),
          },
        ),
      );
      await rig.pump(t, '/welcome/clean-up');
      expect((await rig.settings).cleanupEnabled, isFalse);
      expect(find.byType(HarkBanner), findsOneWidget);
      expect(find.textContaining('2.10 s per sentence'), findsOneWidget);

      await t.tap(find.text('Turn on anyway'));
      await t.settle();
      expect((await rig.settings).cleanupEnabled, isTrue);
      expect(find.byType(HarkBanner), findsNothing);
    });

    testWidgets('the lighter model is tried and measured', (t) async {
      final rig = Rig(
        models: FakeModelsRepository(
          checks: const {
            'qwen3-4b': CleanupCheck(
              modelId: 'qwen3-4b',
              secondsPerSegment: 2.1,
              keepChangedPct: 0,
            ),
            'gemma3-1b': CleanupCheck(
              modelId: 'gemma3-1b',
              secondsPerSegment: 0.4,
              keepChangedPct: 1,
            ),
          },
        ),
      );
      await rig.pump(t, '/welcome/clean-up');
      await t.tap(find.text('Try the lighter model'));
      await t.settle();
      final s = await rig.settings;
      expect(s.cleanupModelId, 'gemma3-1b');
      expect(s.cleanupEnabled, isTrue);
      expect(find.byType(HarkBanner), findsNothing);
    });

    testWidgets('a result that changes clean text is not fast and careful', (
      t,
    ) async {
      final rig = Rig(
        settings: const HarkSettings(cleanupModelId: 'gemma3-1b'),
      );
      await rig.pump(t, '/welcome/clean-up');
      await t.tap(find.bySemanticsLabel('Clean up text'));
      await t.settle();
      expect((await rig.settings).cleanupEnabled, isFalse);
      expect(find.byType(HarkBanner), findsOneWidget);
      expect(find.text('Try the lighter model'), findsNothing);
    });
  });

  group('clean-up download', () {
    testWidgets('a missing model is offered, not an error', (t) async {
      final rig = Rig(
        models: FakeModelsRepository(notDownloaded: {'qwen3-4b'}),
      );
      await rig.pump(t, '/welcome/clean-up');
      expect(find.textContaining('one-time download'), findsOneWidget);
      expect(find.textContaining("Couldn't time"), findsNothing);
      expect(enabled(t, 'Download'), isTrue);
    });

    testWidgets('turning it on downloads with progress, then times it', (
      t,
    ) async {
      final models = FakeModelsRepository(notDownloaded: {'qwen3-4b'});
      final rig = Rig(models: models);
      await rig.pump(t, '/welcome/clean-up');
      await t.tap(find.bySemanticsLabel('Clean up text'));
      await t.pump(const Duration(milliseconds: 700));
      expect(models.downloadedIds, ['qwen3-4b']);
      expect(find.byType(DownloadBar), findsOneWidget);
      await t.settle();
      expect(find.textContaining('1.05 s per sentence'), findsOneWidget);
      expect((await rig.settings).cleanupEnabled, isTrue);
    });

    testWidgets('a slow result after the download turns it back off', (
      t,
    ) async {
      final models = FakeModelsRepository(
        notDownloaded: {'qwen3-4b'},
        checks: const {
          'qwen3-4b': CleanupCheck(
            modelId: 'qwen3-4b',
            secondsPerSegment: 2.1,
            keepChangedPct: 0,
          ),
        },
      );
      final rig = Rig(models: models);
      await rig.pump(t, '/welcome/clean-up');
      await t.tap(find.bySemanticsLabel('Clean up text'));
      await t.settle();
      expect((await rig.settings).cleanupEnabled, isFalse);
      expect(find.textContaining('too slow'), findsOneWidget);
    });

    testWidgets('a failed download says so and can retry', (t) async {
      final models = FakeModelsRepository(notDownloaded: {'qwen3-4b'})
        ..failing.add('qwen3-4b');
      final rig = Rig(models: models);
      await rig.pump(t, '/welcome/clean-up');
      await t.tap(find.bySemanticsLabel('Clean up text'));
      await t.settle();
      expect(find.textContaining('No network'), findsOneWidget);
      expect(find.text('Try again'), findsOneWidget);
    });
  });

  group('first dictation', () {
    testWidgets('shows live captions then success on an inserted event', (
      t,
    ) async {
      final agent = FakeAgentRepository();
      final rig = Rig(agent: agent);
      await rig.pump(t, '/welcome/try-it');
      expect(find.byType(CaptionBand), findsNothing);
      expect(find.text("Inserted. You've got it."), findsNothing);
      agent.simulateDictation(step: const Duration(milliseconds: 50));
      await t.pump(const Duration(milliseconds: 120));
      await t.pump(const Duration(milliseconds: 10));
      expect(find.byType(CaptionBand), findsOneWidget);
      expect(find.byType(CaptionStatus), findsOneWidget);
      await t.pump(const Duration(seconds: 1));
      await t.pumpAndSettle();
      expect(find.text("Inserted. You've got it."), findsOneWidget);
    });

    testWidgets('Finish marks first run done and opens settings', (t) async {
      final rig = Rig(settings: const HarkSettings(firstRunStep: 6));
      await rig.pump(t, '/');
      await t.tap(find.text('Done'));
      await t.pumpAndSettle();
      final s = await rig.settings;
      expect(s.firstRunDone, isTrue);
      expect(s.firstRunStep, 0);
      expect(find.byType(NavItem), findsNWidgets(8));
    });
  });
}
