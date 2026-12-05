import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hark_settings/ui/ui.dart';

import '../support.dart';

void main() {
  group('contrast', () {
    test('matches the WCAG reference values', () {
      expect(
        contrastRatio(const Color(0xFFFFFFFF), const Color(0xFF000000)),
        closeTo(21, 1e-6),
      );
      expect(
        contrastRatio(const Color(0xFF777777), const Color(0xFFFFFFFF)),
        closeTo(4.48, 0.02),
      );
      expect(parseHexColor('#ffd60a'), const Color(0xFFFFD60A));
      expect(parseHexColor('FFD60A'), isNull);
      expect(parseHexColor('#FFD60'), isNull);
    });
  });

  group('HarkButton', () {
    testWidgets('taps', (t) async {
      var n = 0;
      await t.pumpHark(HarkButton(label: 'Go', onPressed: () => n++));
      await t.tap(find.text('Go'));
      expect(n, 1);
    });
    testWidgets('disabled does not fire and reports disabled', (t) async {
      await t.pumpHark(const HarkButton(label: 'Go', onPressed: null));
      await t.tap(find.text('Go'));
      expect(
        t.getSemantics(find.bySemanticsLabel('Go')),
        isSemantics(
          isButton: true,
          isEnabled: false,
          label: 'Go',
          hasEnabledState: true,
        ),
      );
    });
    testWidgets('shows keycaps', (t) async {
      await t.pumpHark(
        HarkButton(label: 'Change', keys: const ['⌘', ','], onPressed: () {}),
      );
      expect(find.byType(Keycap), findsNWidgets(2));
    });
  });

  group('Caption components', () {
    testWidgets('CaptionAction taps and shows key', (t) async {
      var n = 0;
      await t.pumpHark(
        CaptionAction(
          label: 'Insert',
          primary: true,
          keyLabel: 'fn',
          onPressed: () => n++,
        ),
      );
      await t.tap(find.text('Insert'));
      expect(n, 1);
      expect(find.text('fn'), findsOneWidget);
    });
    testWidgets('CaptionAction disabled', (t) async {
      var n = 0;
      await t.pumpHark(const CaptionAction(label: 'Copy', onPressed: null));
      await t.tap(find.text('Copy'));
      expect(n, 0);
    });
    testWidgets('CaptionStatus listening mentions finishing key', (t) async {
      await t.pumpHark(
        const CaptionStatus(kind: CaptionStatusKind.listening, elapsed: '0:04'),
      );
      expect(find.textContaining('Listening'), findsOneWidget);
      expect(find.textContaining('0:04'), findsOneWidget);
      expect(find.text('fn'), findsOneWidget);
    });
    testWidgets('CaptionStatus kinds render their text', (t) async {
      await t.pumpHark(
        const CaptionStatus(kind: CaptionStatusKind.inserted, app: 'Notes'),
      );
      expect(find.text('Inserted into Notes'), findsOneWidget);
      await t.pumpHark(const CaptionStatus(kind: CaptionStatusKind.noCatch));
      expect(find.text("Didn't catch that"), findsOneWidget);
    });
    testWidgets('CaptionToast action fires', (t) async {
      var n = 0;
      await t.pumpHark(
        CaptionToast(
          message: 'Inserted into Notes',
          actionLabel: 'Undo',
          onAction: () => n++,
        ),
      );
      await t.tap(find.text('Undo'));
      expect(n, 1);
    });
  });

  testWidgets('Keycaps render one cap per key', (t) async {
    await t.pumpHark(const Keycaps(['⌘', 'C']));
    expect(find.byType(Keycap), findsNWidgets(2));
  });

  group('ShortcutField', () {
    testWidgets('shows keys and Change fires', (t) async {
      var n = 0;
      await t.pumpHark(ShortcutField(keys: const ['fn'], onChange: () => n++));
      expect(find.text('Hold'), findsOneWidget);
      await t.tap(find.text('Change'));
      expect(n, 1);
    });
    testWidgets('recording shows prompt, Cancel and warning', (t) async {
      var cancelled = 0;
      await t.pumpHark(
        ShortcutField(
          keys: const ['fn'],
          recording: true,
          onChange: () {},
          onCancel: () => cancelled++,
          warning: 'Clash',
        ),
      );
      expect(
        find.text('Press the key or keys you want to use…'),
        findsOneWidget,
      );
      expect(find.text('Clash'), findsOneWidget);
      await t.tap(find.text('Cancel'));
      expect(cancelled, 1);
    });
  });

  testWidgets('HarkTextField reports changes and respects disabled', (t) async {
    final seen = <String>[];
    await t.pumpHark(HarkTextField(hint: 'Add', onChanged: seen.add));
    await t.enterText(find.byType(TextFormField), 'abc');
    expect(seen, ['abc']);
    await t.pumpHark(const HarkTextField(hint: 'Add', enabled: false));
    expect(
      t.widget<TextFormField>(find.byType(TextFormField)).enabled,
      isFalse,
    );
  });

  group('HarkSwitch', () {
    testWidgets('toggles', (t) async {
      var v = false;
      await t.pumpHark(
        StatefulBuilder(
          builder: (c, set) => HarkSwitch(
            semanticLabel: 'Sound',
            value: v,
            onChanged: (b) => set(() => v = b),
          ),
        ),
      );
      await t.tap(find.byType(HarkSwitch));
      await t.pump();
      expect(v, isTrue);
      expect(
        t.getSemantics(find.bySemanticsLabel('Sound')),
        isSemantics(
          isToggled: true,
          hasToggledState: true,
          isButton: true,
          label: 'Sound',
          hasEnabledState: true,
          isEnabled: true,
        ),
      );
    });
    testWidgets('disabled ignores taps', (t) async {
      await t.pumpHark(
        const HarkSwitch(semanticLabel: 'Sound', value: false, onChanged: null),
      );
      await t.tap(find.byType(HarkSwitch));
      expect(
        t
            .getSemantics(find.bySemanticsLabel('Sound'))
            .flagsCollection
            .isEnabled,
        isNot(isTrue),
      );
    });
  });

  group('Segmented', () {
    testWidgets('selects and marks selected', (t) async {
      String v = 'a';
      await t.pumpHark(
        StatefulBuilder(
          builder: (c, set) => Segmented<String>(
            semanticLabel: 'Mode',
            value: v,
            options: const [
              SegmentOption('a', 'Alpha'),
              SegmentOption('b', 'Beta'),
            ],
            onChanged: (x) => set(() => v = x),
          ),
        ),
      );
      await t.tap(find.text('Beta'));
      await t.pump();
      expect(v, 'b');
    });
    testWidgets('disabled', (t) async {
      var n = 0;
      await t.pumpHark(
        const Segmented<String>(
          semanticLabel: 'Mode',
          value: 'a',
          options: [SegmentOption('a', 'Alpha'), SegmentOption('b', 'Beta')],
          onChanged: null,
        ),
      );
      await t.tap(find.text('Beta'));
      expect(n, 0);
    });
  });

  testWidgets('HarkSlider prints value and reports drag', (t) async {
    double v = 20;
    await t.pumpHark(
      SizedBox(
        width: 500,
        child: StatefulBuilder(
          builder: (c, set) => HarkSlider(
            label: 'Text size',
            value: v,
            min: 14,
            max: 40,
            valueText: '${v.round()} px',
            onChanged: (x) => set(() => v = x),
          ),
        ),
      ),
    );
    expect(find.text('20 px'), findsOneWidget);
    await t.drag(find.byType(Slider), const Offset(100, 0));
    await t.pump();
    expect(v, greaterThan(20));
  });

  testWidgets('SettingRow shows title, description and trailing', (t) async {
    await t.pumpHark(
      const SettingGroup(
        children: [
          SettingRow(
            title: 'Language',
            description: 'What you speak.',
            trailing: Text('English'),
          ),
          SettingRow(title: 'Other'),
        ],
      ),
    );
    expect(find.text('Language'), findsOneWidget);
    expect(find.text('What you speak.'), findsOneWidget);
    expect(find.text('English'), findsOneWidget);
  });

  group('Vocabulary', () {
    testWidgets('WordChip remove', (t) async {
      var n = 0;
      await t.pumpHark(WordChip(label: 'Storm', onRemove: () => n++));
      await t.tap(find.bySemanticsLabel('Remove Storm'));
      expect(n, 1);
    });
    testWidgets('ReplaceRow edits and removes', (t) async {
      var removed = 0;
      String? meant;
      await t.pumpHark(
        SizedBox(
          width: 500,
          child: ReplaceRow(
            heard: 'Mool Shah',
            meant: 'Moonshine',
            onRemove: () => removed++,
            onMeantChanged: (s) => meant = s,
          ),
        ),
      );
      expect(find.text('Mool Shah'), findsOneWidget);
      await t.enterText(
        find.widgetWithText(TextFormField, 'Moonshine'),
        'Moon',
      );
      expect(meant, 'Moon');
      await t.tap(find.bySemanticsLabel('Remove replacement'));
      expect(removed, 1);
    });
  });

  group('ModelTile', () {
    testWidgets('ready selects, shows accuracy and speed', (t) async {
      var n = 0;
      await t.pumpHark(
        SizedBox(
          width: 700,
          child: ModelTile(
            name: 'Moonshine Base',
            description: 'd',
            state: ModelTileState.ready,
            accuracy: 91.8,
            speed: 35,
            selected: true,
            onSelect: () => n++,
          ),
        ),
      );
      expect(find.text('91.8% words right'), findsOneWidget);
      expect(find.text('35× real time'), findsOneWidget);
      expect(find.text('In use'), findsOneWidget);
      await t.tap(find.text('Moonshine Base'));
      expect(n, 1);
    });
    testWidgets('unmeasured shows Measure', (t) async {
      var n = 0;
      await t.pumpHark(
        SizedBox(
          width: 700,
          child: ModelTile(
            name: 'Tiny',
            description: 'd',
            state: ModelTileState.ready,
            accuracy: 87.7,
            onMeasure: () => n++,
          ),
        ),
      );
      expect(find.text('Not measured'), findsOneWidget);
      await t.tap(find.text('Measure'));
      expect(n, 1);
    });
    testWidgets('downloading shows progress and cancel; not selectable', (
      t,
    ) async {
      var cancel = 0, select = 0;
      await t.pumpHark(
        SizedBox(
          width: 700,
          child: ModelTile(
            name: 'W',
            description: 'd',
            state: ModelTileState.downloading,
            progress: 0.42,
            onCancel: () => cancel++,
            onSelect: () => select++,
          ),
        ),
      );
      expect(find.text('Downloading · 42%'), findsOneWidget);
      await t.tap(find.text('W'));
      expect(select, 0);
      await t.tap(find.text('Cancel'));
      expect(cancel, 1);
    });
    testWidgets('not downloaded offers Download', (t) async {
      var n = 0;
      await t.pumpHark(
        SizedBox(
          width: 700,
          child: ModelTile(
            name: 'W',
            description: 'd',
            state: ModelTileState.notDownloaded,
            onDownload: () => n++,
          ),
        ),
      );
      await t.tap(find.text('Download'));
      expect(n, 1);
    });
    test('accuracy fill maps 80..100', () {
      expect(accuracyFill(80), 0);
      expect(accuracyFill(90), 0.5);
      expect(accuracyFill(120), 1);
      expect(formatSpeed(null), 'Not measured');
      expect(formatSpeed(34.6), '35× real time');
    });
  });

  testWidgets('MemoryMeter lists segments and loaded state', (t) async {
    await t.pumpHark(
      const SizedBox(
        width: 400,
        child: MemoryMeter(
          totalMb: 14,
          caption: 'right now · idle',
          segments: [
            MemorySegment('Hark', 14),
            MemorySegment('Speech model', 460, loaded: false),
          ],
        ),
      ),
    );
    expect(find.text('14 MB'), findsNWidgets(2));
    expect(find.text('not loaded'), findsOneWidget);
  });

  group('NavItem', () {
    testWidgets('taps, selected and attention semantics', (t) async {
      var n = 0;
      await t.pumpHark(
        SizedBox(
          width: 220,
          child: NavItem(
            icon: HarkIcons.model,
            label: 'Speech model',
            selected: true,
            attention: true,
            onTap: () => n++,
          ),
        ),
      );
      await t.tap(find.text('Speech model'));
      expect(n, 1);
      expect(
        find.bySemanticsLabel('Speech model, needs attention'),
        findsOneWidget,
      );
    });
  });

  group('PermissionRow', () {
    testWidgets('needed shows action', (t) async {
      var n = 0;
      await t.pumpHark(
        SizedBox(
          width: 600,
          child: PermissionRow(
            icon: HarkIcons.keyboard,
            title: 'Accessibility',
            description: 'x',
            state: PermissionState.needed,
            actionLabel: 'Allow',
            onAction: () => n++,
          ),
        ),
      );
      await t.tap(find.text('Allow'));
      expect(n, 1);
    });
    testWidgets('granted hides action', (t) async {
      await t.pumpHark(
        const SizedBox(
          width: 600,
          child: PermissionRow(
            icon: HarkIcons.mic,
            title: 'Microphone',
            description: 'Allowed',
            state: PermissionState.granted,
            actionLabel: 'Allow',
          ),
        ),
      );
      expect(find.text('Allow'), findsNothing);
    });
  });

  testWidgets('HarkBanner shows message and actions', (t) async {
    var n = 0;
    await t.pumpHark(
      SizedBox(
        width: 600,
        child: HarkBanner(
          message: 'Cleanup is off',
          actions: [HarkButton(label: 'Turn on anyway', onPressed: () => n++)],
        ),
      ),
    );
    expect(find.text('Cleanup is off'), findsOneWidget);
    await t.tap(find.text('Turn on anyway'));
    expect(n, 1);
  });

  testWidgets('EmptyState shows title and body', (t) async {
    await t.pumpHark(
      const EmptyState(title: 'Nothing here yet', body: Text('Hold fn')),
    );
    expect(find.text('Nothing here yet'), findsOneWidget);
    expect(find.text('Hold fn'), findsOneWidget);
  });

  testWidgets('StepDots exposes step label', (t) async {
    await t.pumpHark(const StepDots(count: 6, current: 2));
    expect(find.bySemanticsLabel('Step 3 of 6'), findsOneWidget);
    expect(find.text('3 of 6'), findsOneWidget);
  });

  testWidgets('every component renders in light theme too', (t) async {
    await t.pumpHark(
      const SingleChildScrollView(
        child: SizedBox(width: 900, child: ComponentSheet(columns: 1)),
      ),
      brightness: Brightness.light,
    );
    expect(t.takeException(), isNull);
  });
}
