import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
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
        overrides: overrides.cast(),
        child: MaterialApp(
          theme: buildHarkTheme(brightness),
          home: Scaffold(body: Center(child: child)),
        ),
      ),
    );
    await pump();
  }
}
