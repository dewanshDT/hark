import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hark_settings/app/sections.dart';
import 'package:hark_settings/data/fakes.dart';
import 'package:hark_settings/data/models.dart';
import 'package:hark_settings/data/platform.dart';
import 'package:hark_settings/data/shortcut.dart';

import '../support.dart';

const _outDir = 'build/screens-windows';

Future<void> _loadInter() async {
  final loader = FontLoader('Inter');
  for (final f in ['Regular', 'Medium', 'SemiBold']) {
    final bytes = File('assets/fonts/Inter-$f.ttf').readAsBytesSync();
    loader.addFont(Future.value(ByteData.sublistView(bytes)));
  }
  await loader.load();
}

Future<void> _shot(WidgetTester t, String name, GlobalKey key) async {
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

  const settings = HarkSettings(shortcut: ['right_ctrl']);

  test('Windows walks six steps and has no Accessibility step', () {
    final steps = WelcomeStep.of(PlatformCapabilities.windowsDesktop);
    expect(steps, [
      WelcomeStep.welcome,
      WelcomeStep.language,
      WelcomeStep.microphone,
      WelcomeStep.startMode,
      WelcomeStep.cleanup,
      WelcomeStep.tryIt,
    ]);
  });

  test('Windows key names', () {
    expect(shortcutCaps(['right_ctrl'], windows: true), ['Right Ctrl']);
    expect(shortcutCaps(['fn'], windows: true), ['Right Ctrl']);
    expect(
      shortcutLabel(['ctrl', 'option', 'v'], windows: true),
      'Ctrl + Alt + V',
    );
    expect(shortcutWarning(['ctrl', 'f5'], windows: true), isNull);
    expect(shortcutWarning(['v'], windows: true), contains('Ctrl'));
  });

  for (final step in WelcomeStep.of(PlatformCapabilities.windowsDesktop)) {
    testWidgets('first run ${step.slug}', (t) async {
      final key = GlobalKey();
      final rig = Rig(
        settings: settings,
        agent: step == WelcomeStep.microphone
            ? FakeAgentRepository(
                permissions: {
                  HarkPermission.microphone: PermissionStatus.denied,
                  HarkPermission.accessibility: PermissionStatus.granted,
                },
              )
            : null,
        caps: PlatformCapabilities.windowsDesktop,
      );
      await rig.pump(t, step.path, boundary: key, size: const Size(1100, 760));
      expect(find.textContaining('Accessibility'), findsNothing);
      expect(find.textContaining('Finder'), findsNothing);
      expect(find.textContaining('menu bar'), findsNothing);
      expect(find.textContaining('macOS'), findsNothing);
      await _shot(
        t,
        'first-run-${WelcomeStep.values.indexOf(step) + 1}-${step.slug}',
        key,
      );
    });
  }

  for (final (name, route) in [
    ('settings-1-general', '/settings/general'),
    ('settings-6-about', '/settings/about'),
  ]) {
    testWidgets(name, (t) async {
      final key = GlobalKey();
      final rig = Rig(
        settings: settings.copyWith(firstRunDone: true),
        caps: PlatformCapabilities.windowsDesktop,
      );
      await rig.pump(t, route, boundary: key, size: const Size(1100, 820));
      if (name.contains('general')) {
        expect(find.text('Start with Windows'), findsWidgets);
      } else {
        expect(find.text('Reveal in File Explorer'), findsWidgets);
      }
      expect(find.textContaining('Accessibility'), findsNothing);
      expect(find.text('Use fn for Hark'), findsNothing);
      expect(find.textContaining('Finder'), findsNothing);
      await _shot(t, name, key);
    });
  }
}
