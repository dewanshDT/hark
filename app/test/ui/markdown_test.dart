import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hark_settings/ui/ui.dart';

import '../support.dart';

void main() {
  testWidgets('renders headings, bullets, paragraphs and links', (t) async {
    String? opened;
    await t.pumpHark(
      SizedBox(
        width: 420,
        child: ReleaseNotes(
          markdown:
              '## What\'s new\n- **Fast** start\n- see [the docs](https://example.com/d)\n\nOne line\ncontinues here.',
          onLink: (u) => opened = u,
        ),
      ),
    );
    expect(find.text("What's new"), findsOneWidget);
    expect(find.textContaining('Fast', findRichText: true), findsOneWidget);
    expect(find.text('•'), findsNWidgets(2));
    expect(
      find.textContaining('One line continues here.', findRichText: true),
      findsOneWidget,
    );
    final link = find.byWidgetPredicate(
      (w) =>
          w is RichText &&
          w.text.toPlainText().contains('the docs') &&
          w.text.toPlainText().startsWith('see'),
    );
    final rich = t.widget<RichText>(link);
    TextSpan? target;
    rich.text.visitChildren((s) {
      if (s is TextSpan && s.text == 'the docs') target = s;
      return true;
    });
    (target!.recognizer! as dynamic).onTap();
    expect(opened, 'https://example.com/d');
  });

  testWidgets('the mark and spinner build', (t) async {
    await t.pumpHark(const Row(children: [HarkMark(), HarkSpinner()]));
    expect(find.byType(HarkMark), findsOneWidget);
    expect(find.byType(HarkSpinner), findsOneWidget);
  });
}
