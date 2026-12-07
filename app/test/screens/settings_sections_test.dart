import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hark_settings/data/fakes.dart';
import 'package:hark_settings/data/models.dart';
import 'package:hark_settings/data/platform.dart';
import 'package:hark_settings/data/providers.dart';
import 'package:hark_settings/screens/settings/history_settings.dart';
import 'package:hark_settings/ui/ui.dart';

import '../support.dart';

const _done = HarkSettings(firstRunDone: true);

Finder _segment(String label, String option) => find.descendant(
  of: find.byWidgetPredicate((w) => w is Segmented && w.semanticLabel == label),
  matching: find.text(option),
);

Finder _switch(String label) =>
    find.byWidgetPredicate((w) => w is HarkSwitch && w.semanticLabel == label);

Finder _slider(String label) => find.descendant(
  of: find.byWidgetPredicate((w) => w is HarkSlider && w.label == label),
  matching: find.byType(Slider),
);

Future<void> _slide(WidgetTester t, String label, double v) async {
  t.widget<Slider>(_slider(label)).onChanged!(v);
  await t.pumpAndSettle();
}

void main() {
  group('General', () {
    testWidgets('every control writes through the config repository', (
      t,
    ) async {
      final rig = Rig(settings: _done);
      await rig.pump(t, '/settings/general');
      await t.tap(_segment('Start and stop', 'Press to toggle'));
      await t.tap(_segment('When you finish', 'Let me review'));
      await t.tap(_switch('Open at login'));
      await t.tap(_switch('Sound when listening starts'));
      await t.pumpAndSettle();
      final s = await rig.settings;
      expect(s.startMode, StartMode.toggle);
      expect(s.insertMode, InsertMode.review);
      expect(s.openAtLogin, isFalse);
      expect(s.startSound, isTrue);
    });

    testWidgets('stop after silence shows only in tap mode', (t) async {
      final rig = Rig(settings: _done);
      await rig.pump(t, '/settings/general');
      expect(find.text('Stop after silence'), findsNothing);
      await t.tap(_segment('Start and stop', 'Press to toggle'));
      await t.pumpAndSettle();
      expect(find.text('Stop after silence'), findsOneWidget);
      await t.tap(_segment('Stop after silence', '8 s'));
      await t.pumpAndSettle();
      expect((await rig.settings).autoStopSeconds, 8);
    });

    testWidgets('the shortcut prefix follows the start mode', (t) async {
      await Rig(settings: _done).pump(t, '/settings/general');
      expect(
        t.widget<ShortcutField>(find.byType(ShortcutField)).prefix,
        'Hold',
      );
      await t.tap(_segment('Start and stop', 'Press to toggle'));
      await t.pumpAndSettle();
      expect(t.widget<ShortcutField>(find.byType(ShortcutField)).prefix, 'Tap');
    });
  });

  group('Memory actions', () {
    testWidgets('Manage opens Speech model, Show in Finder reveals data', (
      t,
    ) async {
      final rig = Rig(settings: _done);
      await rig.pump(t, '/settings/memory');
      await t.tap(find.text('Show in Finder'));
      await t.pumpAndSettle();
      expect(rig.system.revealed, [rig.system.paths.dataDir]);
      await t.tap(find.text('Manage'));
      await t.pumpAndSettle();
      expect(find.text('Speech model'), findsWidgets);
      expect(find.text('Show in Finder'), findsNothing);
    });
  });

  group('Vocabulary tip', () {
    testWidgets('points to Always replace in History', (t) async {
      await Rig(settings: _done).pump(t, '/settings/vocabulary');
      expect(find.textContaining('select a word'), findsOneWidget);
    });
  });

  group('Captions', () {
    testWidgets('the preview follows every setting', (t) async {
      final rig = Rig(settings: _done);
      await rig.pump(t, '/settings/captions');
      CaptionStage stage() => t.widget<CaptionStage>(find.byType(CaptionStage));
      expect(stage().placement, CaptionAnchor.bottom);
      await t.tap(_segment('Position', 'Top'));
      await t.pumpAndSettle();
      expect(stage().placement, CaptionAnchor.top);
      await t.tap(_segment('Text alignment', 'Right'));
      await _slide(t, 'Text size', 32);
      await t.tap(_segment('Lines on screen', '3'));
      await _slide(t, 'Background', 60);
      await t.pumpAndSettle();
      expect(stage().textAlign, TextAlign.right);
      expect(stage().size, 32);
      expect(stage().lines, 3);
      expect(stage().background, closeTo(0.6, 1e-9));
      final s = await rig.settings;
      expect(s.placement, CaptionPlacement.top);
      expect(s.alignment, TextAlignment.right);
      expect(s.captionSize, 32);
      expect(s.captionLines, 3);
      expect(s.captionBackground, closeTo(0.6, 1e-9));
    });

    testWidgets(
      'Compact shows the one-line preview and hides multi-line rows',
      (t) async {
        final rig = Rig(settings: _done);
        await rig.pump(t, '/settings/captions');
        await t.tap(_segment('Position', 'Compact'));
        await t.pumpAndSettle();
        expect(
          t.widget<CaptionStage>(find.byType(CaptionStage)).placement,
          CaptionAnchor.compact,
        );
        expect(find.byType(CaptionTicker), findsOneWidget);
        expect(find.byType(CaptionBand), findsNothing);
        expect(find.text('Lines on screen'), findsNothing);
        expect((await rig.settings).placement, CaptionPlacement.compact);
      },
    );

    testWidgets('spacing and colours reach the preview and the config', (
      t,
    ) async {
      final rig = Rig(settings: _done);
      await rig.pump(t, '/settings/captions');
      CaptionStage stage() => t.widget<CaptionStage>(find.byType(CaptionStage));
      expect(find.text('Text may be hard to read'), findsNothing);
      await _slide(t, 'Line spacing', 8);
      await t.tap(find.bySemanticsLabel('Yellow'));
      await t.tap(find.bySemanticsLabel('Navy'));
      await t.pumpAndSettle();
      expect(stage().lineGap, 8);
      expect(stage().textColor, const Color(0xFFFFD60A));
      expect(stage().bandColor, const Color(0xFF0A1F44));
      final s = await rig.settings;
      expect(s.captionLineGap, 8);
      expect(s.captionTextColor, '#FFD60A');
      expect(s.captionBackgroundColor, '#0A1F44');
    });

    testWidgets('a custom hex is validated and low contrast is flagged', (
      t,
    ) async {
      final rig = Rig(settings: _done);
      await rig.pump(t, '/settings/captions');
      await t.tap(find.bySemanticsLabel('Text colour: Custom'));
      await t.pumpAndSettle();
      final field = find.byType(TextFormField);
      await t.enterText(field, '#12');
      await t.pumpAndSettle();
      expect(find.textContaining('six hex digits'), findsOneWidget);
      expect((await rig.settings).captionTextColor, '#FFFFFF');
      await t.enterText(field, '#111111');
      await t.pumpAndSettle();
      expect((await rig.settings).captionTextColor, '#111111');
      expect(find.text('Text may be hard to read'), findsOneWidget);
    });

    testWidgets('the corner side shows only for Corner', (t) async {
      final rig = Rig(settings: _done);
      await rig.pump(t, '/settings/captions');
      expect(find.text('Left'), findsOneWidget);
      expect(
        find.byWidgetPredicate(
          (w) => w is Segmented && w.semanticLabel == 'Corner',
        ),
        findsNothing,
      );
      expect(find.text('Text alignment'), findsOneWidget);
      await t.tap(_segment('Position', 'Corner'));
      await t.pumpAndSettle();
      expect(_segment('Corner', 'Right'), findsOneWidget);
      expect(find.text('Text alignment'), findsNothing);
      await t.tap(_segment('Corner', 'Right'));
      await t.pumpAndSettle();
      expect((await rig.settings).cornerSide, Side.right);
      expect(
        t.widget<CaptionStage>(find.byType(CaptionStage)).cornerRight,
        isTrue,
      );
    });

    testWidgets('size and background stay in their ranges', (t) async {
      await Rig(settings: _done).pump(t, '/settings/captions');
      final size = t.widget<Slider>(_slider('Text size'));
      expect((size.min, size.max), (14, 40));
      final bg = t.widget<Slider>(_slider('Background'));
      expect((bg.min, bg.max), (40, 100));
      final gap = t.widget<Slider>(_slider('Line spacing'));
      expect((gap.min, gap.max), (0, 16));
    });
  });

  group('CaptionBand', () {
    testWidgets('keeps only the newest lines and dims the newest words', (
      t,
    ) async {
      t.view.physicalSize = const Size(600, 400);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      const text =
          'one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen';
      Future<void> pump(int lines) => t.pumpWidget(
        MaterialApp(
          theme: buildHarkTheme(Brightness.dark),
          home: Scaffold(
            body: SizedBox(
              width: 200,
              child: CaptionBand(text: text, lines: lines, size: 16),
            ),
          ),
        ),
      );
      await pump(1);
      final one = t.widgetList(find.byType(Text)).length;
      await pump(3);
      final three = t.widgetList(find.byType(Text)).length;
      expect(one, 1);
      expect(three, 3);
      expect(find.textContaining('one two', findRichText: true), findsNothing);
      expect(
        find.textContaining('fifteen', findRichText: true),
        findsOneWidget,
      );
    });
  });

  group('Speech model', () {
    testWidgets('select, download and measure go through the repositories', (
      t,
    ) async {
      final rig = Rig(settings: _done);
      await rig.pump(t, '/settings/speech-model');
      await t.ensureVisible(find.text('Moonshine Tiny'));
      await t.tap(find.text('Moonshine Tiny'));
      await t.pumpAndSettle();
      expect((await rig.settings).speechModelId, 'moonshine-tiny');

      expect(find.text('Not measured'), findsNWidgets(7));
      await t.ensureVisible(find.text('Measure on this Mac'));
      await t.tap(find.text('Measure on this Mac'));
      await t.settle();
      expect(find.text('Not measured'), findsNWidgets(6));

      await t.ensureVisible(find.text('Download').first);
      await t.tap(find.text('Download').first);
      await t.pump(const Duration(milliseconds: 650));
      expect(find.text('Cancel'), findsOneWidget);
      await t.settle();
      expect(find.text('Cancel'), findsNothing);
    });

    testWidgets('lists the English models in groups, with accuracy', (t) async {
      await Rig(settings: _done).pump(t, '/settings/speech-model');
      expect(find.text('Recommended for English'), findsOneWidget);
      expect(find.text('Other models'), findsOneWidget);
      expect(find.text('Experimental'), findsNothing);
      expect(find.byType(ModelTile, skipOffstage: false), findsNWidgets(9));
      expect(find.textContaining('91.8', skipOffstage: false), findsWidgets);
    });

    testWidgets('the first recommendation is badged, vocabulary support too', (
      t,
    ) async {
      await Rig(settings: _done).pump(t, '/settings/speech-model');
      final top = find.widgetWithText(ModelTile, 'Parakeet TDT');
      expect(
        find.descendant(of: top, matching: find.text('Recommended')),
        findsOneWidget,
      );
      expect(
        find.descendant(of: top, matching: find.text('Vocabulary')),
        findsOneWidget,
      );
      expect(
        find.descendant(
          of: top,
          matching: find.textContaining('640 MB download · 900 MB of memory'),
        ),
        findsOneWidget,
      );
    });

    testWidgets('a model this machine cannot run is disabled with the reason', (
      t,
    ) async {
      final rig = Rig(settings: _done);
      await rig.pump(t, '/settings/speech-model');
      final tile = find.widgetWithText(ModelTile, 'Cohere Transcribe');
      await t.ensureVisible(tile);
      expect(find.textContaining('this machine has 4.0 GB'), findsOneWidget);
      await t.tap(tile, warnIfMissed: false);
      await t.pumpAndSettle();
      expect((await rig.settings).speechModelId, 'moonshine-base');
      expect(rig.models.downloadedIds, isEmpty);
    });

    testWidgets('a language filters the list and swaps in an installed model', (
      t,
    ) async {
      final rig = Rig(settings: _done);
      await rig.pump(t, '/settings/speech-model');
      await t.tap(find.bySemanticsLabel('Language: English'));
      await t.pumpAndSettle();
      await t.ensureVisible(find.text('Deutsch · German'));
      await t.tap(find.text('Deutsch · German'));
      await t.pumpAndSettle();
      final s = await rig.settings;
      expect(s.language, 'de');
      expect(find.text('Recommended for German'), findsOneWidget);
      expect(find.widgetWithText(ModelTile, 'Moonshine Base'), findsNothing);
      expect(find.widgetWithText(ModelTile, 'Parakeet TDT v3'), findsOneWidget);
      expect(s.speechModelId, 'moonshine-base');
      expect(
        find.textContaining('is the best model for German'),
        findsOneWidget,
      );
    });

    testWidgets('accepting the offer downloads the model and switches to it', (
      t,
    ) async {
      final rig = Rig(
        settings: _done,
        models: FakeModelsRepository(tick: const Duration(milliseconds: 20)),
      );
      await rig.pump(t, '/settings/speech-model');
      await t.tap(find.bySemanticsLabel('Language: English'));
      await t.pumpAndSettle();
      await t.ensureVisible(find.text('Deutsch · German'));
      await t.tap(find.text('Deutsch · German'));
      await t.pumpAndSettle();
      await t.tap(find.text('Download and use it'));
      await t.settle();
      expect(rig.models.downloadedIds, ['parakeet-tdt-v3']);
      expect((await rig.settings).speechModelId, 'parakeet-tdt-v3');
    });

    testWidgets('an installed model that handles the language is switched to', (
      t,
    ) async {
      final rig = Rig(settings: _done, models: FakeModelsRepository());
      await rig.models.download('whisper-turbo');
      await rig.pump(t, '/settings/speech-model');
      await t.settle();
      await t.tap(find.bySemanticsLabel('Language: English'));
      await t.pumpAndSettle();
      await t.ensureVisible(find.text('Detect automatically'));
      await t.tap(find.text('Detect automatically'));
      await t.pumpAndSettle();
      expect((await rig.settings).language, 'auto');
      expect((await rig.settings).speechModelId, 'whisper-turbo');
      expect(find.text('Recommended for automatic detection'), findsOneWidget);
      expect(find.byType(ModelTile), findsOneWidget);
    });

    testWidgets('a language every model struggles with is flagged', (t) async {
      final rig = Rig(settings: _done.copyWith(language: 'hi'));
      await rig.pump(t, '/settings/speech-model');
      expect(
        find.widgetWithText(ModelGroupHeader, 'Experimental'),
        findsOneWidget,
      );
      expect(find.text('Recommended for Hindi'), findsNothing);
      expect(find.textContaining('Accuracy is poor in Hindi'), findsOneWidget);
    });
  });

  group('Clean-up', () {
    testWidgets('off hides the model choice; on shows it', (t) async {
      final rig = Rig(settings: _done);
      await rig.pump(t, '/settings/clean-up');
      expect(find.byType(ModelTile), findsNothing);
      await t.tap(_switch('Clean up text'));
      await t.settle();
      expect((await rig.settings).cleanupEnabled, isTrue);
      expect(find.byType(ModelTile), findsNWidgets(2));
      expect(find.byType(BeforeAfter), findsOneWidget);
    });

    testWidgets('the filler switch writes the setting and the list shows', (
      t,
    ) async {
      final rig = Rig(settings: _done);
      await rig.pump(t, '/settings/clean-up');
      expect((await rig.settings).removeFillers, isTrue);
      expect(find.byType(FixChips), findsOneWidget);
      await t.tap(_switch('Remove filler words'));
      await t.settle();
      expect((await rig.settings).removeFillers, isFalse);
    });

    testWidgets('models show their measured time or Not measured', (t) async {
      final rig = Rig(
        settings: const HarkSettings(firstRunDone: true, cleanupEnabled: true),
      );
      await rig.pump(t, '/settings/clean-up');
      expect(find.textContaining('per sentence here'), findsOneWidget);
      expect(find.text('Not measured'), findsOneWidget);
    });

    testWidgets('a slow model shows the banner with both ways out', (t) async {
      final rig = Rig(
        settings: _done,
        models: FakeModelsRepository(
          checks: const {
            'qwen3-4b': CleanupCheck(
              modelId: 'qwen3-4b',
              secondsPerSegment: 2.4,
              keepChangedPct: 0,
            ),
          },
        ),
      );
      await rig.pump(t, '/settings/clean-up');
      expect(find.byType(HarkBanner), findsOneWidget);
      expect((await rig.settings).cleanupEnabled, isFalse);
      await t.tap(find.text('Turn on anyway'));
      await t.settle();
      expect((await rig.settings).cleanupEnabled, isTrue);
      expect(find.byType(HarkBanner), findsNothing);
      expect(find.textContaining('On anyway'), findsOneWidget);
    });

    testWidgets('Try the lighter model switches the selection', (t) async {
      final rig = Rig(
        settings: _done,
        models: FakeModelsRepository(
          checks: const {
            'qwen3-4b': CleanupCheck(
              modelId: 'qwen3-4b',
              secondsPerSegment: 2.4,
              keepChangedPct: 0,
            ),
          },
        ),
      );
      await rig.pump(t, '/settings/clean-up');
      await t.tap(find.text('Try the lighter model'));
      await t.settle();
      expect((await rig.settings).cleanupModelId, 'gemma3-1b');
    });

    testWidgets('a fast model shows the measured result, no banner', (t) async {
      await Rig(settings: _done).pump(t, '/settings/clean-up');
      expect(find.byType(HarkBanner), findsNothing);
      expect(find.textContaining('1.05 s per sentence'), findsOneWidget);
    });
  });

  group('Vocabulary', () {
    testWidgets('adds and removes words and replacements', (t) async {
      final rig = Rig(settings: _done);
      await rig.pump(t, '/settings/vocabulary');
      await t.enterText(
        find.bySemanticsLabel('Add a word, e.g. Kubernetes'),
        'Kubernetes',
      );
      await t.testTextInput.receiveAction(TextInputAction.done);
      await t.pumpAndSettle();
      expect((await rig.settings).vocabulary, contains('Kubernetes'));
      expect(find.widgetWithText(WordChip, 'Kubernetes'), findsOneWidget);

      await t.tap(find.bySemanticsLabel('Remove Storm'));
      await t.pumpAndSettle();
      expect((await rig.settings).vocabulary, isNot(contains('Storm')));

      await t.tap(find.text('Add replacement'));
      await t.pumpAndSettle();
      await t.enterText(find.bySemanticsLabel('Hark hears'), 'cube control');
      await t.enterText(find.bySemanticsLabel('You meant'), 'kubectl');
      await t.tap(find.widgetWithText(HarkButton, 'Add'));
      await t.pumpAndSettle();
      expect((await rig.settings).replacements['cube control'], 'kubectl');
      expect(find.byType(ReplaceRow), findsNWidgets(4));

      await t.tap(find.bySemanticsLabel('Remove replacement').first);
      await t.pumpAndSettle();
      expect((await rig.settings).replacements.length, 3);
    });

    testWidgets('empty entries are ignored', (t) async {
      final rig = Rig(settings: _done);
      await rig.pump(t, '/settings/vocabulary');
      final before = (await rig.settings).vocabulary.length;
      await t.enterText(
        find.bySemanticsLabel('Add a word, e.g. Kubernetes'),
        '  ',
      );
      await t.testTextInput.receiveAction(TextInputAction.done);
      await t.pumpAndSettle();
      expect((await rig.settings).vocabulary.length, before);
    });
  });

  group('History settings', () {
    testWidgets('retention writes 7 / 30 / forever / none', (t) async {
      final rig = Rig(settings: _done);
      await _pumpPanel(t, rig);
      for (final (label, days) in [
        ('7 days', Retention.days7),
        ('Forever', Retention.forever),
        ("Don't keep", Retention.none),
        ('30 days', Retention.days30),
      ]) {
        await t.tap(_segment('Keep history', label));
        await t.pumpAndSettle();
        expect((await rig.settings).retentionDays, days, reason: label);
      }
    });

    testWidgets('Keep recordings hides when nothing is kept', (t) async {
      final rig = Rig(settings: _done);
      await _pumpPanel(t, rig);
      expect(_switch('Keep recordings'), findsOneWidget);
      await t.tap(_switch('Keep recordings'));
      await t.pumpAndSettle();
      expect((await rig.settings).keepRecordings, isFalse);
      await t.tap(_segment('Keep history', "Don't keep"));
      await t.pumpAndSettle();
      expect(_switch('Keep recordings'), findsNothing);
    });

    testWidgets('Clear all confirms inline and is never red', (t) async {
      final rig = Rig(settings: _done);
      await _pumpPanel(t, rig);
      final before = await rig.history.count(const HistoryQuery());
      expect(before, greaterThan(0));
      await t.tap(find.text('Clear all history…'));
      await t.pumpAndSettle();
      expect(await rig.history.count(const HistoryQuery()), before);
      expect(
        find.textContaining('Delete all $before dictations'),
        findsOneWidget,
      );
      await t.tap(find.text('Keep it'));
      await t.pumpAndSettle();
      expect(await rig.history.count(const HistoryQuery()), before);
      await t.tap(find.text('Clear all history…'));
      await t.pumpAndSettle();
      await t.tap(find.text('Delete everything'));
      await t.pumpAndSettle();
      expect(await rig.history.count(const HistoryQuery()), 0);
    });
  });

  group('Memory and storage', () {
    testWidgets('shows both meters and disk use', (t) async {
      await Rig(settings: _done).pump(t, '/settings/memory');
      expect(find.byType(MemoryMeter), findsNWidgets(2));
      expect(find.text('14 MB'), findsWidgets);
      expect(find.text('474 MB'), findsOneWidget);
      expect(find.textContaining('2.8 GB'), findsOneWidget);
      expect(find.textContaining('1287 recordings'), findsOneWidget);
    });

    testWidgets('unload-after shows only when loading on demand', (t) async {
      final rig = Rig(settings: _done);
      await rig.pump(t, '/settings/memory');
      await t.tap(_segment('Unload models after', '10 min'));
      await t.pumpAndSettle();
      expect((await rig.settings).unloadAfterSeconds, 600);
      await t.tap(_segment('Load the speech model', 'Keep it ready'));
      await t.pumpAndSettle();
      expect((await rig.settings).loadPolicy, LoadPolicy.keepReady);
      expect(find.text('Unload models after'), findsNothing);
      await t.tap(_segment('Load the speech model', 'When I start talking'));
      await t.pumpAndSettle();
      expect(find.text('Unload models after'), findsOneWidget);
    });

    testWidgets('keep recordings writes and updates the disk row', (t) async {
      final rig = Rig(settings: _done);
      await rig.pump(t, '/settings/memory');
      await t.tap(_switch('Keep recordings'));
      await t.pumpAndSettle();
      expect((await rig.settings).keepRecordings, isFalse);
      expect(find.text('Recordings are off'), findsOneWidget);
    });

    testWidgets('the clean-up meter row follows the setting', (t) async {
      await Rig(settings: _done).pump(t, '/settings/memory');
      expect(find.text('Clean-up model'), findsNothing);
      await Rig(
        settings: const HarkSettings(firstRunDone: true, cleanupEnabled: true),
      ).pump(t, '/settings/memory');
      expect(find.text('Clean-up model'), findsNWidgets(2));
    });
  });
}

Future<void> _pumpPanel(WidgetTester t, Rig rig) async {
  await t.pumpWidget(
    ProviderScope(
      overrides: [
        platformCapabilitiesProvider.overrideWithValue(
          PlatformCapabilities.desktop,
        ),
        configRepositoryProvider.overrideWithValue(rig.config),
        historyRepositoryProvider.overrideWithValue(rig.history),
      ],
      child: MaterialApp(
        theme: buildHarkTheme(Brightness.dark),
        home: const Scaffold(
          body: SingleChildScrollView(child: HistorySettingsPanel()),
        ),
      ),
    ),
  );
  await t.pumpAndSettle();
}
