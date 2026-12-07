import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hark_settings/app/router.dart';
import 'package:hark_settings/app/sections.dart';
import 'package:hark_settings/data/fakes.dart';
import 'package:hark_settings/data/models.dart';
import 'package:hark_settings/data/platform.dart';
import 'package:hark_settings/data/providers.dart';
import 'package:hark_settings/ui/ui.dart';

extension PumpHark on WidgetTester {
  Future<void> pumpHark(
    Widget child, {
    Brightness brightness = Brightness.dark,
    List overrides = const [],
  }) async {
    view.physicalSize = const Size(1000, 800);
    view.devicePixelRatio = 1;
    addTearDown(view.reset);
    await pumpWidget(
      ProviderScope(
        // ignore: argument_type_not_assignable
        overrides: [
          platformCapabilitiesProvider.overrideWithValue(
            PlatformCapabilities.desktop,
          ),
          ...overrides.cast(),
        ],
        child: MaterialApp(
          theme: buildHarkTheme(brightness),
          home: Scaffold(body: Center(child: child)),
        ),
      ),
    );
    await pump();
  }
}

class Rig {
  Rig({
    HarkSettings? settings,
    FakeAgentRepository? agent,
    FakeModelsRepository? models,
    FakeHistoryRepository? history,
    FakeSystemRepository? system,
    this.caps = PlatformCapabilities.desktop,
  }) : config = FakeConfigRepository(settings ?? const HarkSettings()),
       agent = agent ?? FakeAgentRepository(),
       models = models ?? FakeModelsRepository(),
       history = history ?? FakeHistoryRepository(),
       system = system ?? FakeSystemRepository();

  final FakeConfigRepository config;
  final FakeAgentRepository agent;
  final FakeModelsRepository models;
  final FakeHistoryRepository history;
  final FakeSystemRepository system;
  final PlatformCapabilities caps;

  Future<HarkSettings> get settings => config.get();

  /// [settle] also runs the fakes' timers (checks, downloads) to completion.
  Future<void> pumpWith(WidgetTester t, String route, {String? version}) =>
      pump(t, route, version: version);

  Future<void> pump(
    WidgetTester t,
    String route, {
    bool settle = true,
    GlobalKey? boundary,
    ThemeMode? themeMode,
    Size size = const Size(1100, 900),
    String? version,
    List extraOverrides = const [],
  }) async {
    t.view.physicalSize = size;
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    final slug = RegExp(r'^/welcome/(.+)$').firstMatch(route)?.group(1);
    final step = slug == null ? null : WelcomeStep.fromSlug(slug);
    if (step != null) {
      final at = WelcomeStep.of(caps).indexOf(step);
      final saved = await config.get();
      if (at > saved.firstRunStep && !saved.firstRunDone) {
        await config.set(saved.copyWith(firstRunStep: at));
      }
    }
    await t.pumpWidget(
      ProviderScope(
        overrides: [
          platformCapabilitiesProvider.overrideWithValue(caps),
          ...extraOverrides.cast(),
          configRepositoryProvider.overrideWithValue(config),
          agentRepositoryProvider.overrideWithValue(agent),
          modelsRepositoryProvider.overrideWithValue(models),
          historyRepositoryProvider.overrideWithValue(history),
          systemRepositoryProvider.overrideWithValue(system),
          nowProvider.overrideWithValue(() => DateTime(2026, 12, 5, 12)),
          memoryRefreshProvider.overrideWithValue(null),
          if (version != null) appVersionProvider.overrideWithValue(version),
        ],
        child: RepaintBoundary(
          key: boundary,
          child: HarkApp(initialLocation: route, themeMode: themeMode),
        ),
      ),
    );
    await t.pumpAndSettle();
    if (settle) await t.settle();
  }
}

extension Settle on WidgetTester {
  Future<void> settle() async {
    for (var i = 0; i < 3; i++) {
      await pumpAndSettle();
      await pump(const Duration(seconds: 5));
    }
    await pumpAndSettle();
  }
}

bool enabled(WidgetTester t, String label) =>
    t.widget<HarkButton>(find.widgetWithText(HarkButton, label)).onPressed !=
    null;
