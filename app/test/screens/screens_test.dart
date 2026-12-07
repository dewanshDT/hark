import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hark_settings/app/sections.dart';
import 'package:hark_settings/data/fakes.dart';
import 'package:hark_settings/data/models.dart';
import 'package:hark_settings/data/platform.dart';
import 'package:hark_settings/data/providers.dart';
import 'package:hark_settings/screens/settings/history_settings.dart';
import 'package:hark_settings/ui/ui.dart';

import '../support.dart';

const _outDir = 'build/screens';

Future<void> _loadInter() async {
  final loader = FontLoader('Inter');
  for (final f in ['Regular', 'Medium', 'SemiBold']) {
    final bytes = File('assets/fonts/Inter-$f.ttf').readAsBytesSync();
    loader.addFont(Future.value(ByteData.sublistView(bytes)));
  }
  await loader.load();
}

Future<void> _shot(WidgetTester t, GlobalKey key, String name) async {
  await t.runAsync(() async {
    await Future<void>.delayed(const Duration(milliseconds: 300));
  });
  await t.pump(const Duration(milliseconds: 50));
  await t.runAsync(() async {
    final boundary =
        key.currentContext!.findRenderObject() as RenderRepaintBoundary;
    final image = await boundary.toImage(pixelRatio: 1);
    final data = await image.toByteData(format: ui.ImageByteFormat.png);
    Directory(_outDir).createSync(recursive: true);
    File('$_outDir/$name.png').writeAsBytesSync(data!.buffer.asUint8List());
  });
}

void main() {
  setUpAll(_loadInter);

  for (final brightness in Brightness.values) {
    final tag = brightness.name;

    testWidgets('component sheet ($tag)', (t) async {
      final key = GlobalKey();
      t.view.physicalSize = const Size(1440, 2200);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      await t.pumpWidget(
        MaterialApp(
          debugShowCheckedModeBanner: false,
          theme: buildHarkTheme(brightness),
          home: Scaffold(
            body: SingleChildScrollView(
              child: RepaintBoundary(key: key, child: const ComponentSheet()),
            ),
          ),
        ),
      );
      await t.pump();
      await _shot(t, key, 'component-sheet-$tag');
    });

    final theme = brightness == Brightness.dark
        ? ThemeMode.dark
        : ThemeMode.light;

    Future<void> shoot(
      WidgetTester t,
      String name,
      String route, {
      Rig? rig,
      Size size = const Size(1100, 760),
      Duration? midway,
    }) async {
      final key = GlobalKey();
      await (rig ?? Rig(settings: const HarkSettings(firstRunDone: true))).pump(
        t,
        route,
        boundary: key,
        themeMode: theme,
        size: size,
        settle: midway == null,
      );
      if (midway != null) await t.pump(midway);
      await _shot(t, key, '$name-$tag');
      if (midway != null) await t.settle();
    }

    Rig firstRun({
      FakeAgentRepository? agent,
      FakeModelsRepository? models,
      int step = 0,
    }) => Rig(
      settings: HarkSettings(firstRunStep: step),
      agent: agent,
      models: models,
    );

    for (final step in WelcomeStep.values) {
      testWidgets('first run ${step.slug} ($tag)', (t) async {
        final agent = switch (step) {
          WelcomeStep.microphone ||
          WelcomeStep.accessibility => FakeAgentRepository(
            permissions: {
              HarkPermission.microphone: PermissionStatus.notDetermined,
              HarkPermission.accessibility: PermissionStatus.notDetermined,
            },
          ),
          WelcomeStep.tryIt => FakeAgentRepository(
            state: const AgentState(
              AgentPhase.listening,
              'Listening',
              caption:
                  'Can you send the report by Friday? I think we should move the release',
            ),
          ),
          _ => FakeAgentRepository(),
        };
        await shoot(
          t,
          'first-run-${WelcomeStep.values.indexOf(step) + 1}-${step.slug}',
          step.path,
          midway: step == WelcomeStep.welcome
              ? const Duration(milliseconds: 4500)
              : null,
          rig: firstRun(
            agent: agent,
            models: step == WelcomeStep.welcome
                ? FakeModelsRepository(
                    tick: const Duration(seconds: 1),
                    notDownloaded: {'moonshine-base'},
                  )
                : null,
          ),
        );
      });
    }

    for (final (name, route) in [
      ('settings-1-general', '/settings/general'),
      ('settings-2-captions', '/settings/captions'),
      ('settings-3-speech-model', '/settings/speech-model'),
      ('settings-4-clean-up', '/settings/clean-up'),
      ('settings-5-vocabulary', '/settings/vocabulary'),
      ('settings-7-memory', '/settings/memory'),
    ]) {
      testWidgets('$name ($tag)', (t) async {
        final rig = name.endsWith('clean-up')
            ? Rig(
                settings: const HarkSettings(
                  firstRunDone: true,
                  cleanupEnabled: true,
                ),
              )
            : null;
        await shoot(t, name, route, rig: rig, size: const Size(1100, 820));
      });
    }

    testWidgets('settings speech model german ($tag)', (t) async {
      await shoot(
        t,
        'settings-3-speech-model-german',
        '/settings/speech-model',
        rig: Rig(
          settings: const HarkSettings(firstRunDone: true, language: 'de'),
        ),
        size: const Size(1100, 900),
      );
    });

    testWidgets('settings captions corner ($tag)', (t) async {
      await shoot(
        t,
        'settings-2-captions-corner',
        '/settings/captions',
        rig: Rig(
          settings: const HarkSettings(
            firstRunDone: true,
            placement: CaptionPlacement.corner,
            cornerSide: Side.right,
            captionSize: 24,
          ),
        ),
        size: const Size(1100, 820),
      );
    });

    testWidgets('settings clean-up too slow ($tag)', (t) async {
      await shoot(
        t,
        'settings-4-clean-up-too-slow',
        '/settings/clean-up',
        rig: Rig(
          settings: const HarkSettings(firstRunDone: true),
          models: FakeModelsRepository(
            checks: const {
              'qwen3-4b': CleanupCheck(
                modelId: 'qwen3-4b',
                secondsPerSegment: 2.1,
                keepChangedPct: 0,
              ),
            },
          ),
        ),
      );
    });

    testWidgets('settings history ($tag)', (t) async {
      final key = GlobalKey();
      t.view.physicalSize = const Size(1100, 560);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      final rig = Rig(settings: const HarkSettings(firstRunDone: true));
      await t.pumpWidget(
        ProviderScope(
          overrides: [
            platformCapabilitiesProvider.overrideWithValue(
              PlatformCapabilities.desktop,
            ),
            configRepositoryProvider.overrideWithValue(rig.config),
            historyRepositoryProvider.overrideWithValue(rig.history),
          ],
          child: RepaintBoundary(
            key: key,
            child: MaterialApp(
              debugShowCheckedModeBanner: false,
              theme: buildHarkTheme(brightness),
              home: const Scaffold(body: HistorySettingsSection()),
            ),
          ),
        ),
      );
      await t.pumpAndSettle();
      await _shot(t, key, 'settings-6-history-$tag');
    });
  }
}
