const _symbols = {
  'ctrl': '⌃',
  'option': '⌥',
  'cmd': '⌘',
  'shift': '⇧',
  'right_option': 'right ⌥',
  'right_cmd': 'right ⌘',
  'right_ctrl': 'right ⌃',
  'space': 'Space',
  'return': '↵',
  'tab': '⇥',
  'left': '←',
  'right': '→',
  'up': '↑',
  'down': '↓',
};

const _windowsSymbols = {
  'ctrl': 'Ctrl',
  'option': 'Alt',
  'cmd': 'Win',
  'shift': 'Shift',
  'fn': 'Right Ctrl',
  'right_option': 'Right Alt',
  'right_cmd': 'Right Win',
  'right_ctrl': 'Right Ctrl',
  'space': 'Space',
  'return': 'Enter',
  'tab': 'Tab',
  'left': 'Left',
  'right': 'Right',
  'up': 'Up',
  'down': 'Down',
};

const _modifiers = ['ctrl', 'option', 'cmd', 'shift'];
const _rightModifiers = ['right_option', 'right_cmd', 'right_ctrl'];
const _standaloneKeys = ['f13', 'f14', 'f15', 'f16', 'f17', 'f18', 'f19'];
const _arrows = ['left', 'right', 'up', 'down'];

/// Keycap labels for config tokens; unknown tokens pass through. [windows] names keys the way
/// Windows keyboards print them.
List<String> shortcutCaps(List<String> tokens, {bool windows = false}) => [
  for (final t in tokens)
    (windows ? _windowsSymbols : _symbols)[t.toLowerCase()] ??
        (RegExp(r'^f\d{1,2}$').hasMatch(t.toLowerCase()) || t.length == 1
            ? t.toUpperCase()
            : t),
];

/// Text for sentences, e.g. "right ⌥" or "⌃ ⌥ Space"; "Ctrl + Alt + V" on Windows.
String shortcutLabel(List<String> tokens, {bool windows = false}) =>
    shortcutCaps(tokens, windows: windows).join(windows ? ' + ' : ' ');

/// Why [tokens] cannot be the shortcut, or null when it can. Mirrors hark-core's rules, and
/// also refuses F1-F12 and arrows, which macOS reserves for media, brightness and Spaces.
String? shortcutWarning(List<String> tokens, {bool windows = false}) {
  if (tokens.isEmpty) return 'Press a key first.';
  if (tokens.contains('esc')) {
    return "esc cancels dictation, so it can't be the shortcut.";
  }
  if (tokens.length == 1) {
    final t = tokens.single;
    if (t == 'fn' ||
        _rightModifiers.contains(t) ||
        _standaloneKeys.contains(t)) {
      return null;
    }
    if (_modifiers.contains(t)) {
      return windows
          ? 'Use Right Ctrl, Right Alt or Right Win on its own, or add a key.'
          : 'Use the right-hand ⌥, ⌘ or ⌃ on its own, or add a key.';
    }
    return windows
        ? 'A single letter or digit would stop you typing. Add Ctrl, Alt or Win, or pick F13–F19.'
        : 'A single letter or digit would stop you typing. Add ⌃, ⌥ or ⌘, or pick F13–F19.';
  }
  final mods = tokens.where(_modifiers.contains).toList();
  final keys = tokens.where((t) => !_modifiers.contains(t)).toList();
  if (keys.length != 1 || mods.toSet().length != mods.length) {
    return 'Use one key with any modifiers.';
  }
  if (mods.every((m) => m == 'shift')) {
    return windows
        ? 'Shift alone is not enough. Add Ctrl, Alt or Win.'
        : 'Shift alone is not enough. Add ⌃, ⌥ or ⌘.';
  }
  final key = keys.single;
  if (!windows &&
      (_arrows.contains(key) || RegExp(r'^f([1-9]|1[0-2])$').hasMatch(key))) {
    return 'macOS uses arrows and F1–F12 for system controls. Pick another key, or F13–F19.';
  }
  return null;
}

/// Canonical config tokens: modifiers in ctrl, option, cmd, shift order, then the key.
List<String> shortcutTokens(Set<String> mods, String key) => [
  for (final m in _modifiers)
    if (mods.contains(m)) m,
  key,
];
