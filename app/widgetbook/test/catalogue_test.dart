import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hark_settings/ui/ui.dart';
import 'package:hark_widgetbook/directories.dart';
import 'package:hark_widgetbook/main.dart';
import 'package:widgetbook/widgetbook.dart';

Iterable<WidgetbookUseCase> _useCases(List<WidgetbookNode> nodes) sync* {
  for (final n in nodes) {
    if (n is WidgetbookUseCase) {
      yield n;
    } else if (n.children != null) {
      yield* _useCases(n.children!);
    }
  }
}

void main() {
  test('every component in the gallery has a use case', () {
    final names = _useCases(buildDirectories()).map((u) => u.name).toSet();
    for (final e in galleryEntries) {
      expect(names, contains(e.title));
    }
  });

  for (final brightness in Brightness.values) {
    testWidgets('every use case builds in ${brightness.name}', (t) async {
      t.view.physicalSize = const Size(1400, 1000);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      for (final u in _useCases(buildDirectories())) {
        await t.pumpWidget(
          MaterialApp(
            theme: buildHarkTheme(brightness),
            home: Scaffold(body: Builder(builder: u.builder)),
          ),
        );
        expect(t.takeException(), isNull, reason: u.name);
      }
    });
  }

  testWidgets('the catalogue app starts', (t) async {
    t.view.physicalSize = const Size(1400, 1000);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(const HarkWidgetbook());
    await t.pump();
    expect(find.byType(Widgetbook), findsOneWidget);
  });
}
