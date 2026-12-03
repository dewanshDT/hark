import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hark_settings/app/router.dart';
import 'package:hark_settings/ui/ui.dart';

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

    for (final (name, route) in [
      ('settings-general', '/settings/general'),
      ('settings-speech-model', '/settings/speech-model'),
      ('welcome-microphone', '/welcome/microphone'),
    ]) {
      testWidgets('$name ($tag)', (t) async {
        final key = GlobalKey();
        t.view.physicalSize = const Size(1100, 720);
        t.view.devicePixelRatio = 1;
        addTearDown(t.view.reset);
        await t.pumpWidget(
          RepaintBoundary(
            key: key,
            child: ProviderScope(
              child: HarkApp(
                initialLocation: route,
                themeMode: brightness == Brightness.dark
                    ? ThemeMode.dark
                    : ThemeMode.light,
              ),
            ),
          ),
        );
        await t.pumpAndSettle();
        await _shot(t, key, '$name-$tag');
      });
    }
  }
}
