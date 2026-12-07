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

import '../support.dart';

Future<void> pumpApp(
  WidgetTester t,
  String location, {
  HarkSettings? settings,
}) async {
  t.view.physicalSize = const Size(1100, 760);
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
  await t.pumpWidget(
    ProviderScope(
      overrides: [
        platformCapabilitiesProvider.overrideWithValue(
          PlatformCapabilities.desktop,
        ),
        if (settings != null)
          configRepositoryProvider.overrideWithValue(
            FakeConfigRepository(settings),
          ),
      ],
      child: HarkApp(initialLocation: location),
    ),
  );
  await t.pumpAndSettle();
}

void main() {
  test('sections are in D34 order, with About after them', () {
    expect(SettingsSection.values.map((s) => s.label), [
      'General',
      'Captions',
      'Speech model',
      'Clean-up',
      'Vocabulary',
      'History',
      'Memory and storage',
      'About',
    ]);
  });

  testWidgets('sidebar lists all eight sections and navigates', (t) async {
    await pumpApp(t, '/settings/general');
    expect(find.byType(NavItem), findsNWidgets(8));
    await t.tap(find.widgetWithText(NavItem, 'Speech model'));
    await t.pumpAndSettle();
    expect(
      find.text(
        'The model that turns your voice into words. It loads when you start talking and unloads after you stop.',
      ),
      findsOneWidget,
    );
    expect(find.text('Moonshine Base'), findsOneWidget);
    await t.tap(find.widgetWithText(NavItem, 'History'));
    await t.pumpAndSettle();
    expect(find.text('Search everything you\'ve said'), findsOneWidget);
  });

  testWidgets('settings change through the fake repository', (t) async {
    await pumpApp(t, '/settings/general');
    await t.tap(find.text('Press to toggle'));
    await t.pumpAndSettle();
    final seg = t.widget<Segmented<dynamic>>(
      find.byWidgetPredicate(
        (w) => w is Segmented && w.semanticLabel == 'Start and stop',
      ),
    );
    expect(seg.value.toString(), contains('toggle'));
  });

  testWidgets('corner side only shows for Corner placement', (t) async {
    await pumpApp(t, '/settings/captions');
    expect(find.text('Corner'), findsNWidgets(1)); // segment label only
    await t.tap(find.text('Corner'));
    await t.pumpAndSettle();
    expect(find.text('Left'), findsOneWidget);
  });

  testWidgets('unknown settings section falls back to General', (t) async {
    await pumpApp(t, '/settings/nope');
    expect(find.text('How you start and finish dictating.'), findsOneWidget);
  });

  testWidgets('welcome steps show dots and move forward and back', (t) async {
    await pumpApp(t, '/welcome/welcome');
    expect(find.bySemanticsLabel('Step 1 of 7'), findsOneWidget);
    expect(find.text('Back'), findsNothing);
    await t.tap(find.text('Continue'));
    await t.pumpAndSettle();
    expect(find.text('What language do you speak?'), findsOneWidget);
    expect(find.bySemanticsLabel('Step 2 of 7'), findsOneWidget);
    await t.tap(find.text('Continue'));
    await t.pumpAndSettle();
    expect(find.text('Let Hark hear you'), findsOneWidget);
    await t.tap(find.text('Back'));
    await t.pumpAndSettle();
    await t.tap(find.text('Back'));
    await t.pumpAndSettle();
    expect(find.text('Talk anywhere. Hark writes it down.'), findsOneWidget);
    await t.settle();
  });

  testWidgets('last welcome step finishes into settings', (t) async {
    await pumpApp(
      t,
      '/welcome/try-it',
      settings: const HarkSettings(firstRunStep: 6),
    );
    await t.tap(find.text('Done'));
    await t.pumpAndSettle();
    expect(find.byType(NavItem), findsNWidgets(8));
  });

  testWidgets('bad welcome step redirects to the first', (t) async {
    await pumpApp(t, '/welcome/zzz');
    expect(find.text('Talk anywhere. Hark writes it down.'), findsOneWidget);
  });
}
