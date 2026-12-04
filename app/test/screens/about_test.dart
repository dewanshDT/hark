import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hark_settings/app/sections.dart';
import 'package:hark_settings/data/fakes.dart';
import 'package:hark_settings/data/models.dart';
import 'package:hark_settings/screens/settings/about.dart';
import 'package:hark_settings/ui/ui.dart';

import '../support.dart';

const _done = HarkSettings(firstRunDone: true);

Finder _switch(String label) =>
    find.byWidgetPredicate((w) => w is HarkSwitch && w.semanticLabel == label);

Finder _button(String label) => find.widgetWithText(HarkButton, label);

Future<void> _frames(WidgetTester t) async {
  await t.pump();
  await t.pump(const Duration(milliseconds: 300));
}

Future<Rig> _open(
  WidgetTester t, {
  UpdateStatus update = const UpdateStatus(current: '0.2.1'),
  HarkSettings settings = _done,
}) async {
  final rig = Rig(settings: settings);
  await rig.pump(t, '/settings/about', version: '0.2.1');
  rig.agent.emitUpdate(update);
  await _frames(t);
  return rig;
}

void main() {
  test('time ago reads naturally', () {
    final now = DateTime(2026, 12, 5, 12);
    expect(timeAgo(now.subtract(const Duration(seconds: 20)), now), 'just now');
    expect(timeAgo(now.subtract(const Duration(minutes: 2)), now), '2 min ago');
    expect(timeAgo(now.subtract(const Duration(hours: 3)), now), '3 h ago');
    expect(timeAgo(now.subtract(const Duration(days: 1)), now), 'yesterday');
    expect(timeAgo(now.subtract(const Duration(days: 4)), now), '4 days ago');
  });

  testWidgets('About warns when update signing is missing', (t) async {
    final rig = Rig(
      settings: _done,
      system: FakeSystemRepository(signingReady: false),
    );
    await rig.pump(t, '/settings/about', version: '0.2.1');
    expect(find.text(signingNotice), findsOneWidget);
  });

  testWidgets('About is quiet when update signing is set up', (t) async {
    await _open(t);
    expect(find.text(signingNotice), findsNothing);
  });

  testWidgets('About is the last section in the sidebar', (t) async {
    expect(SettingsSection.values.last, SettingsSection.about);
    final rig = Rig(settings: _done);
    await rig.pump(t, '/settings/general');
    await t.tap(find.text('About').first);
    await t.pumpAndSettle();
    expect(
      find.text('Hark runs on this Mac. Nothing you say leaves it.'),
      findsOneWidget,
    );
  });

  testWidgets('the sidebar version links to About', (t) async {
    final rig = Rig(settings: _done);
    await rig.pump(t, '/settings/general', version: '0.2.1');
    await t.tap(find.text('Hark 0.2.1'));
    await t.pumpAndSettle();
    expect(find.text('Hark version'), findsOneWidget);
  });

  testWidgets('shows versions, engine, folders and reveals them', (t) async {
    final rig = await _open(t);
    expect(find.text('Hark version'), findsOneWidget);
    expect(find.text('Settings app version'), findsOneWidget);
    expect(find.text('0.2.1'), findsWidgets);
    expect(find.text('Moonshine Base'), findsOneWidget);
    await t.tap(_button('Reveal in Finder').first);
    await t.tap(_button('Reveal in Finder').last);
    expect(rig.system.revealed, [
      rig.system.paths.dataDir,
      rig.system.paths.logDir,
    ]);
  });

  testWidgets('idle and up to date offer a check', (t) async {
    final rig = await _open(t);
    await t.tap(_button('Check for updates'));
    expect(rig.agent.updateCalls, ['check']);
    rig.agent.emitUpdate(
      UpdateStatus(
        phase: UpdatePhase.upToDate,
        current: '0.2.1',
        lastChecked: DateTime(2026, 12, 5, 11, 58),
      ),
    );
    await t.pumpAndSettle();
    expect(find.text('Hark is up to date · checked 2 min ago'), findsOneWidget);
    expect(_button('Check for updates'), findsOneWidget);
  });

  testWidgets('checking disables the button', (t) async {
    await _open(
      t,
      update: const UpdateStatus(phase: UpdatePhase.checking, current: '0.2.1'),
    );
    expect(find.text('Checking for updates…'), findsOneWidget);
    expect(enabled(t, 'Checking…'), isFalse);
  });

  testWidgets('available shows notes and the Update button', (t) async {
    final rig = await _open(
      t,
      update: const UpdateStatus(
        phase: UpdatePhase.available,
        current: '0.2.1',
        version: '0.4.0',
        notes: "## What's new\n- Faster start",
        url: 'https://github.com/dewanshDT/hark/releases/tag/v0.4.0',
      ),
    );
    expect(find.text('Hark 0.4.0 is available'), findsOneWidget);
    expect(find.text("What's new"), findsOneWidget);
    expect(find.text('Faster start'), findsOneWidget);
    await t.tap(_button('Update'));
    expect(rig.agent.updateCalls, ['download']);
    await t.tap(_button('Release notes on GitHub'));
    expect(
      rig.system.opened.last,
      'https://github.com/dewanshDT/hark/releases/tag/v0.4.0',
    );
  });

  testWidgets('downloading shows progress and can be cancelled', (t) async {
    final rig = await _open(
      t,
      update: const UpdateStatus(
        phase: UpdatePhase.downloading,
        current: '0.2.1',
        version: '0.4.0',
        percent: 42,
      ),
    );
    expect(find.byType(DownloadBar), findsOneWidget);
    expect(find.text('Downloading · 42%'), findsOneWidget);
    await t.tap(_button('Cancel'));
    expect(rig.agent.updateCalls, ['cancel']);
  });

  testWidgets('ready offers Restart and update', (t) async {
    final rig = await _open(
      t,
      update: const UpdateStatus(
        phase: UpdatePhase.ready,
        current: '0.2.1',
        version: '0.4.0',
      ),
    );
    expect(find.text('Hark 0.4.0 is ready to install'), findsOneWidget);
    await t.tap(_button('Restart and update'));
    expect(rig.agent.updateCalls, ['install']);
  });

  testWidgets('installing shows the spinner and no action', (t) async {
    await _open(
      t,
      update: const UpdateStatus(
        phase: UpdatePhase.installing,
        current: '0.2.1',
        version: '0.4.0',
      ),
    );
    expect(find.byType(HarkSpinner), findsOneWidget);
    expect(find.text('Updating… Hark will reopen'), findsOneWidget);
    expect(_button('Check for updates'), findsNothing);
    expect(_button('Restart and update'), findsNothing);
  });

  testWidgets('failure shows the reason with Retry', (t) async {
    final rig = await _open(
      t,
      update: const UpdateStatus(
        phase: UpdatePhase.failed,
        current: '0.2.1',
        reason: "Couldn't reach GitHub",
      ),
    );
    expect(find.byType(InlineError), findsOneWidget);
    expect(find.text("Couldn't reach GitHub"), findsOneWidget);
    await t.tap(_button('Retry'));
    expect(rig.agent.updateCalls, ['check']);
  });

  testWidgets('the automatic check toggle writes updates.auto_check', (
    t,
  ) async {
    final rig = await _open(t);
    await t.tap(_switch('Check automatically'));
    await t.pumpAndSettle();
    expect((await rig.settings).autoCheckUpdates, isFalse);
  });

  testWidgets('the GitHub links open in the browser', (t) async {
    final rig = await _open(t);
    await t.tap(_button('Source on GitHub'));
    expect(rig.system.opened.last, repoUrl);
    await t.tap(_button('Release notes on GitHub'));
    expect(rig.system.opened.last, releasesUrl);
  });

  testWidgets('an update waiting puts a dot on About in the sidebar', (
    t,
  ) async {
    final rig = Rig(settings: _done);
    await rig.pump(t, '/settings/general');
    rig.agent.emitUpdate(
      const UpdateStatus(
        phase: UpdatePhase.available,
        current: '0.2.1',
        version: '0.4.0',
      ),
    );
    await _frames(t);
    final about = find.widgetWithText(NavItem, 'About');
    expect(t.widget<NavItem>(about).attention, isTrue);
  });

  testWidgets('every state builds in light and dark', (t) async {
    for (final b in Brightness.values) {
      for (final phase in UpdatePhase.values) {
        final rig = Rig(settings: _done);
        await rig.pump(
          t,
          '/settings/about',
          themeMode: b == Brightness.dark ? ThemeMode.dark : ThemeMode.light,
        );
        rig.agent.emitUpdate(
          UpdateStatus(
            phase: phase,
            current: '0.2.1',
            version: '0.4.0',
            notes: '- a',
            reason: 'nope',
            percent: 10,
          ),
        );
        await _frames(t);
        expect(t.takeException(), isNull, reason: '${b.name} ${phase.name}');
      }
    }
  });
}
