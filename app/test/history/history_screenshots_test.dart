import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hark_settings/data/fakes.dart';
import 'package:hark_settings/data/history_list.dart';
import 'package:hark_settings/data/platform.dart';
import 'package:hark_settings/data/providers.dart';
import 'package:hark_settings/screens/history_screen.dart';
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
    await Future<void>.delayed(const Duration(milliseconds: 200));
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
  final now = DateTime(2026, 12, 4, 12);

  for (final brightness in Brightness.values) {
    final tag = brightness.name;
    testWidgets('history screens ($tag)', (t) async {
      final key = GlobalKey();
      t.view.physicalSize = const Size(1100, 720);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      await t.pumpWidget(
        RepaintBoundary(
          key: key,
          child: ProviderScope(
            overrides: [
              platformCapabilitiesProvider.overrideWithValue(
                PlatformCapabilities.desktop,
              ),
              historyRepositoryProvider.overrideWithValue(
                FakeHistoryRepository(now: now, count: 50000),
              ),
              historyNowProvider.overrideWithValue(() => now),
            ],
            child: MaterialApp(
              debugShowCheckedModeBanner: false,
              theme: buildHarkTheme(brightness),
              home: const Scaffold(body: HistoryScreen()),
            ),
          ),
        ),
      );
      await t.pumpAndSettle();
      await _shot(t, key, 'history-collapsed-$tag');

      await t.tap(find.textContaining('Remind me to email').first);
      await t.pumpAndSettle();
      await _shot(t, key, 'history-expanded-$tag');

      await t.enterText(find.bySemanticsLabel('Search history'), 'moonshine');
      await t.pump(const Duration(milliseconds: 300));
      await t.pumpAndSettle();
      await _shot(t, key, 'history-search-$tag');
    });
  }
}
