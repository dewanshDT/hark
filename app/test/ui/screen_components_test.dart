import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hark_settings/ui/ui.dart';

import '../support.dart';

void main() {
  testWidgets('ChoiceCard selects and shows its badge', (t) async {
    var picked = 0;
    await t.pumpHark(
      ChoiceCard(
        title: 'Hold fn',
        badge: 'Recommended',
        description: 'Hold while you talk.',
        selected: false,
        onSelect: () => picked++,
      ),
    );
    expect(find.text('Recommended'), findsOneWidget);
    await t.tap(find.text('Hold fn'));
    expect(picked, 1);
  });

  testWidgets('InlineConfirm asks first, and can back out', (t) async {
    var done = 0;
    await t.pumpHark(
      InlineConfirm(
        label: 'Clear all…',
        question: 'Delete everything?',
        confirmLabel: 'Delete',
        onConfirm: () => done++,
      ),
    );
    expect(find.text('Delete everything?'), findsNothing);
    await t.tap(find.text('Clear all…'));
    await t.pump();
    expect(find.text('Delete everything?'), findsOneWidget);
    await t.tap(find.text('Keep it'));
    await t.pump();
    expect(done, 0);
    expect(find.text('Clear all…'), findsOneWidget);
    await t.tap(find.text('Clear all…'));
    await t.pump();
    await t.tap(find.text('Delete'));
    await t.pump();
    expect(done, 1);
    expect(find.text('Clear all…'), findsOneWidget);
  });

  testWidgets('BeforeAfter shows both texts', (t) async {
    await t.pumpHark(const BeforeAfter(said: 'um hi', wrote: 'Hi.'));
    expect(find.text('um hi'), findsOneWidget);
    expect(find.text('Hi.'), findsOneWidget);
  });

  test('wrapCaptionWords wraps greedily by measured width', () {
    final style = captionTextStyle(16);
    final words = 'one two three four five six seven eight'.split(' ');
    final wide = wrapCaptionWords(words, style, 2000);
    expect(wide, hasLength(1));
    final narrow = wrapCaptionWords(words, style, 120);
    expect(narrow.length, greaterThan(2));
    expect(narrow.expand((l) => l).toList(), words);
  });

  testWidgets('CaptionStage places the band by position', (t) async {
    Future<double> bandTop(CaptionAnchor a) async {
      await t.pumpHark(
        SizedBox(
          width: 600,
          child: CaptionStage(text: 'hello there', placement: a, size: 16),
        ),
      );
      return t.getTopLeft(find.byType(CaptionBand)).dy -
          t.getTopLeft(find.byType(CaptionStage)).dy;
    }

    final top = await bandTop(CaptionAnchor.top);
    final bottom = await bandTop(CaptionAnchor.bottom);
    expect(top, lessThan(bottom));
  });
}
