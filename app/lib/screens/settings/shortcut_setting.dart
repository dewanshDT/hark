import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../data/models.dart';
import '../../data/providers.dart';
import '../../data/shortcut.dart';
import '../../ui/ui.dart';

final _functionKeys = <LogicalKeyboardKey, String>{
  LogicalKeyboardKey.f1: 'f1',
  LogicalKeyboardKey.f2: 'f2',
  LogicalKeyboardKey.f3: 'f3',
  LogicalKeyboardKey.f4: 'f4',
  LogicalKeyboardKey.f5: 'f5',
  LogicalKeyboardKey.f6: 'f6',
  LogicalKeyboardKey.f7: 'f7',
  LogicalKeyboardKey.f8: 'f8',
  LogicalKeyboardKey.f9: 'f9',
  LogicalKeyboardKey.f10: 'f10',
  LogicalKeyboardKey.f11: 'f11',
  LogicalKeyboardKey.f12: 'f12',
  LogicalKeyboardKey.f13: 'f13',
  LogicalKeyboardKey.f14: 'f14',
  LogicalKeyboardKey.f15: 'f15',
  LogicalKeyboardKey.f16: 'f16',
  LogicalKeyboardKey.f17: 'f17',
  LogicalKeyboardKey.f18: 'f18',
  LogicalKeyboardKey.f19: 'f19',
  LogicalKeyboardKey.space: 'space',
  LogicalKeyboardKey.tab: 'tab',
  LogicalKeyboardKey.enter: 'return',
  LogicalKeyboardKey.arrowLeft: 'left',
  LogicalKeyboardKey.arrowRight: 'right',
  LogicalKeyboardKey.arrowUp: 'up',
  LogicalKeyboardKey.arrowDown: 'down',
};

final _modifierKeys = <LogicalKeyboardKey, String>{
  LogicalKeyboardKey.controlLeft: 'ctrl',
  LogicalKeyboardKey.controlRight: 'right_ctrl',
  LogicalKeyboardKey.altLeft: 'option',
  LogicalKeyboardKey.altRight: 'right_option',
  LogicalKeyboardKey.metaLeft: 'cmd',
  LogicalKeyboardKey.metaRight: 'right_cmd',
  LogicalKeyboardKey.shiftLeft: 'shift',
  LogicalKeyboardKey.shiftRight: 'shift',
};

String? _nameOf(LogicalKeyboardKey key) {
  final named = _functionKeys[key];
  if (named != null) return named;
  final label = key.keyLabel.toLowerCase();
  return RegExp(r'^[a-z0-9]$').hasMatch(label) ? label : null;
}

/// The General page's shortcut row: shows the key, and records a new one on Change.
class ShortcutSetting extends ConsumerStatefulWidget {
  const ShortcutSetting({super.key});

  @override
  ConsumerState<ShortcutSetting> createState() => _ShortcutSettingState();
}

class _ShortcutSettingState extends ConsumerState<ShortcutSetting> {
  bool _recording = false;
  String? _warning;
  LogicalKeyboardKey? _lone;

  void _stop() => setState(() {
    _recording = false;
    _warning = null;
    _lone = null;
  });

  void _commit(List<String> tokens) {
    final warning = shortcutWarning(tokens);
    if (warning != null) {
      setState(() => _warning = warning);
      return;
    }
    ref
        .read(settingsProvider.notifier)
        .change((s) => s.copyWith(shortcut: tokens));
    _stop();
  }

  KeyEventResult _onKey(FocusNode node, KeyEvent event) {
    final key = event.logicalKey;
    if (event is KeyDownEvent) {
      if (key == LogicalKeyboardKey.escape) {
        _stop();
      } else if (key == LogicalKeyboardKey.fn) {
        _commit(const ['fn']);
      } else if (_modifierKeys.containsKey(key)) {
        _lone = _lone == null ? key : null;
      } else {
        _lone = null;
        final name = _nameOf(key);
        if (name == null) {
          setState(() => _warning = "Hark can't use that key.");
        } else {
          final kb = HardwareKeyboard.instance;
          _commit(
            shortcutTokens({
              if (kb.isControlPressed) 'ctrl',
              if (kb.isAltPressed) 'option',
              if (kb.isMetaPressed) 'cmd',
              if (kb.isShiftPressed) 'shift',
            }, name),
          );
        }
      }
      return KeyEventResult.handled;
    }
    if (event is KeyUpEvent && _lone == key) {
      _lone = null;
      _commit([_modifierKeys[key]!]);
      return KeyEventResult.handled;
    }
    return _recording ? KeyEventResult.handled : KeyEventResult.ignored;
  }

  @override
  Widget build(BuildContext context) {
    final s = ref.watch(settingsProvider).value;
    if (s == null) return const SizedBox.shrink();
    final field = ShortcutField(
      keys: shortcutCaps(s.shortcut),
      prefix: s.startMode == StartMode.hold ? 'Hold' : 'Tap',
      recording: _recording,
      warning: _warning,
      onChange: () => setState(() => _recording = true),
      onCancel: _stop,
      onUseFn: () => _commit(const ['fn']),
    );
    if (!_recording) return field;
    return ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: 380),
      child: Focus(autofocus: true, onKeyEvent: _onKey, child: field),
    );
  }
}
