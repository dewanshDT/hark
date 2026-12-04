import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:hark_settings/data/fakes.dart';
import 'package:hark_settings/data/models.dart';
import 'package:hark_settings/data/shortcut.dart';
import 'package:hark_settings/ui/ui.dart';

import '../support.dart';

const _done = HarkSettings(firstRunDone: true);

Future<Rig> _open(WidgetTester t) async {
  final rig = Rig(settings: _done);
  await rig.pump(t, '/settings/general');
  await t.tap(find.text('Change'));
  await t.pumpAndSettle();
  return rig;
}

Future<Rig> _openWithAgent(WidgetTester t, {ShortcutRecording? answer}) async {
  final agent = FakeAgentRepository()..recordAnswer = answer;
  final rig = Rig(settings: _done, agent: agent);
  await rig.pump(t, '/settings/general');
  await t.tap(find.text('Change'));
  await t.pumpAndSettle();
  return rig;
}

void main() {
  group('recorded by the agent', () {
    testWidgets('a right control the window never sees is saved', (t) async {
      final rig = await _openWithAgent(
        t,
        answer: const ShortcutRecording(
          ShortcutRecordingKind.recorded,
          'right_ctrl',
        ),
      );
      expect(rig.agent.recordings, 1);
      expect((await rig.settings).shortcut, ['right_ctrl']);
      expect(find.text('right ⌃'), findsOneWidget);
    });

    testWidgets('a chord comes back as tokens', (t) async {
      final rig = await _openWithAgent(
        t,
        answer: const ShortcutRecording(
          ShortcutRecordingKind.recorded,
          'ctrl+option+space',
        ),
      );
      expect((await rig.settings).shortcut, ['ctrl', 'option', 'space']);
    });

    testWidgets('a rejection shows its reason and records again', (t) async {
      final rig = await _openWithAgent(t);
      rig.agent.recordAnswer = null;
      await t.tap(find.text('Cancel'));
      await t.pumpAndSettle();
      await t.tap(find.text('Change'));
      await t.pumpAndSettle();
      rig.agent.finishRecording(
        const ShortcutRecording(
          ShortcutRecordingKind.rejected,
          'Left ctrl is no good.',
        ),
      );
      await t.pumpAndSettle();
      expect(find.text('Left ctrl is no good.'), findsOneWidget);
      expect(rig.agent.recordings, 3);
      expect((await rig.settings).shortcut, ['fn']);
    });

    testWidgets('Cancel tells the agent to stop', (t) async {
      final rig = await _openWithAgent(t);
      rig.agent.recordAnswer = null;
      await t.tap(find.text('Cancel'));
      await t.pumpAndSettle();
      await t.tap(find.text('Change'));
      await t.pumpAndSettle();
      await t.tap(find.text('Cancel'));
      await t.pumpAndSettle();
      expect(rig.agent.recordingCancels, 1);
      expect(find.text('Change'), findsOneWidget);
    });

    testWidgets('esc reported by the agent leaves recording', (t) async {
      final rig = await _openWithAgent(
        t,
        answer: const ShortcutRecording(ShortcutRecordingKind.cancelled),
      );
      expect(find.text('Change'), findsOneWidget);
      expect((await rig.settings).shortcut, ['fn']);
    });

    testWidgets('an unavailable agent falls back to the window keys', (
      t,
    ) async {
      final rig = await _openWithAgent(
        t,
        answer: const ShortcutRecording(ShortcutRecordingKind.unavailable),
      );
      await t.sendKeyDownEvent(LogicalKeyboardKey.altRight);
      await t.sendKeyUpEvent(LogicalKeyboardKey.altRight);
      await t.pumpAndSettle();
      expect((await rig.settings).shortcut, ['right_option']);
    });

    testWidgets('an arrow chord the app refuses keeps recording', (t) async {
      final rig = await _openWithAgent(
        t,
        answer: const ShortcutRecording(
          ShortcutRecordingKind.recorded,
          'ctrl+left',
        ),
      );
      expect(find.textContaining('macOS uses arrows'), findsOneWidget);
      expect((await rig.settings).shortcut, ['fn']);
    });
  });

  testWidgets('Change starts recording with the prompt and Cancel leaves it', (
    t,
  ) async {
    final rig = await _open(t);
    expect(find.text('Press the key or keys you want to use…'), findsOneWidget);
    await t.tap(find.text('Cancel'));
    await t.pumpAndSettle();
    expect(find.text('Change'), findsOneWidget);
    expect((await rig.settings).shortcut, ['fn']);
  });

  testWidgets('esc leaves recording without saving', (t) async {
    final rig = await _open(t);
    await t.sendKeyEvent(LogicalKeyboardKey.escape);
    await t.pumpAndSettle();
    expect(find.text('Change'), findsOneWidget);
    expect((await rig.settings).shortcut, ['fn']);
  });

  testWidgets('a lone right option is saved', (t) async {
    final rig = await _open(t);
    await t.sendKeyDownEvent(LogicalKeyboardKey.altRight);
    await t.sendKeyUpEvent(LogicalKeyboardKey.altRight);
    await t.pumpAndSettle();
    expect((await rig.settings).shortcut, ['right_option']);
    expect(find.text('right ⌥'), findsOneWidget);
  });

  testWidgets('a modifier chord is saved in canonical order', (t) async {
    final rig = await _open(t);
    await t.sendKeyDownEvent(LogicalKeyboardKey.altLeft);
    await t.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await t.sendKeyDownEvent(LogicalKeyboardKey.space);
    await t.sendKeyUpEvent(LogicalKeyboardKey.space);
    await t.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await t.sendKeyUpEvent(LogicalKeyboardKey.altLeft);
    await t.pumpAndSettle();
    expect((await rig.settings).shortcut, ['ctrl', 'option', 'space']);
  });

  testWidgets('F13 alone is saved', (t) async {
    final rig = await _open(t);
    await t.sendKeyEvent(LogicalKeyboardKey.f13, platform: 'macos');
    await t.pumpAndSettle();
    expect((await rig.settings).shortcut, ['f13']);
  });

  testWidgets('a plain letter is refused with a warning and keeps recording', (
    t,
  ) async {
    final rig = await _open(t);
    await t.sendKeyEvent(LogicalKeyboardKey.keyA);
    await t.pumpAndSettle();
    expect(find.textContaining('stop you typing'), findsOneWidget);
    expect(find.text('Cancel'), findsOneWidget);
    expect((await rig.settings).shortcut, ['fn']);
  });

  testWidgets('a left modifier alone is refused', (t) async {
    await _open(t);
    await t.sendKeyDownEvent(LogicalKeyboardKey.metaLeft);
    await t.sendKeyUpEvent(LogicalKeyboardKey.metaLeft);
    await t.pumpAndSettle();
    expect(find.textContaining('right-hand'), findsOneWidget);
  });

  testWidgets('Use fn picks fn', (t) async {
    final rig = Rig(settings: const HarkSettings(shortcut: ['f13']));
    await rig.pump(t, '/settings/general');
    await t.tap(find.text('Change'));
    await t.pumpAndSettle();
    await t.tap(find.text('Use fn'));
    await t.pumpAndSettle();
    expect((await rig.settings).shortcut, ['fn']);
    expect(find.byType(ShortcutField), findsOneWidget);
  });

  test('warnings and caps', () {
    expect(shortcutWarning(['fn']), isNull);
    expect(shortcutWarning(['esc']), isNotNull);
    expect(shortcutWarning(['ctrl', 'f5']), isNotNull);
    expect(shortcutWarning(['shift', 'a']), isNotNull);
    expect(shortcutWarning(['cmd', 'shift', 'd']), isNull);
    expect(shortcutCaps(['ctrl', 'option', 'space']), ['⌃', '⌥', 'Space']);
    expect(shortcutCaps(['f13']), ['F13']);
  });
}
