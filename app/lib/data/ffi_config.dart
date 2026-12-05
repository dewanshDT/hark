import 'dart:async';

import 'ffi/generated/api/config.dart';
import 'models.dart';
import 'repositories.dart';

/// [ConfigRepository] over `config.toml` through the native library.
class FfiConfigRepository implements ConfigRepository {
  Stream<HarkSettings>? _watch;

  @override
  Future<HarkSettings> get() async => _fromFfi(await configGet());

  @override
  Future<void> set(HarkSettings settings) =>
      configSet(settings: _toFfi(settings));

  @override
  Stream<HarkSettings> watch() =>
      _watch ??= configWatch().map(_fromFfi).asBroadcastStream();
}

T _byName<T extends Enum>(List<T> values, String name, Map<T, String> wire) {
  for (final e in wire.entries) {
    if (e.value == name) return e.key;
  }
  return values.first;
}

const _startMode = {StartMode.hold: 'hold', StartMode.toggle: 'toggle'};
const _insertMode = {InsertMode.auto: 'insert', InsertMode.review: 'review'};
const _placement = {
  CaptionPlacement.bottom: 'bottom',
  CaptionPlacement.top: 'top',
  CaptionPlacement.corner: 'corner',
  CaptionPlacement.compact: 'compact',
};
const _side = {Side.left: 'left', Side.right: 'right'};
const _alignment = {
  TextAlignment.left: 'left',
  TextAlignment.center: 'center',
  TextAlignment.right: 'right',
};
const _loadPolicy = {
  LoadPolicy.onTalk: 'on_talk',
  LoadPolicy.keepReady: 'always',
};

HarkSettings _fromFfi(FfiSettings s) => HarkSettings(
  shortcut: s.shortcut,
  startMode: _byName(StartMode.values, s.startMode, _startMode),
  autoStopSeconds: s.autoStopS,
  insertMode: _byName(InsertMode.values, s.insertMode, _insertMode),
  openAtLogin: s.openAtLogin,
  startSound: s.startSound,
  language: s.language,
  placement: _byName(CaptionPlacement.values, s.placement, _placement),
  cornerSide: _byName(Side.values, s.cornerSide, _side),
  alignment: _byName(TextAlignment.values, s.alignment, _alignment),
  captionSize: s.captionSize,
  captionLines: s.captionLines,
  captionBackground: s.captionBackground,
  captionLineGap: s.captionLineGap,
  captionTextColor: s.captionTextColor,
  captionBackgroundColor: s.captionBackgroundColor,
  speechModelId: s.speechModelId,
  cleanupEnabled: s.cleanupEnabled,
  removeFillers: s.removeFillers,
  cleanupModelId: s.cleanupModelId,
  vocabulary: s.vocabulary,
  replacements: {for (final r in s.replacements) r.heard: r.meant},
  retentionDays: s.retentionDays,
  loadPolicy: _byName(LoadPolicy.values, s.loadPolicy, _loadPolicy),
  unloadAfterSeconds: s.unloadAfterSeconds,
  keepRecordings: s.keepRecordings,
  firstRunDone: s.firstRunDone,
  firstRunStep: s.firstRunStep,
  autoCheckUpdates: s.autoCheckUpdates,
);

FfiSettings _toFfi(HarkSettings s) => FfiSettings(
  shortcut: s.shortcut,
  startMode: _startMode[s.startMode]!,
  autoStopS: s.autoStopSeconds,
  insertMode: _insertMode[s.insertMode]!,
  openAtLogin: s.openAtLogin,
  startSound: s.startSound,
  language: s.language,
  placement: _placement[s.placement]!,
  cornerSide: _side[s.cornerSide]!,
  alignment: _alignment[s.alignment]!,
  captionSize: s.captionSize,
  captionLines: s.captionLines,
  captionBackground: s.captionBackground,
  captionLineGap: s.captionLineGap,
  captionTextColor: s.captionTextColor,
  captionBackgroundColor: s.captionBackgroundColor,
  speechModelId: s.speechModelId,
  cleanupEnabled: s.cleanupEnabled,
  removeFillers: s.removeFillers,
  cleanupModelId: s.cleanupModelId,
  vocabulary: s.vocabulary,
  replacements: [
    for (final e in s.replacements.entries)
      FfiReplacement(heard: e.key, meant: e.value),
  ],
  retentionDays: s.retentionDays,
  loadPolicy: _loadPolicy[s.loadPolicy]!,
  unloadAfterSeconds: s.unloadAfterSeconds,
  keepRecordings: s.keepRecordings,
  firstRunDone: s.firstRunDone,
  firstRunStep: s.firstRunStep,
  autoCheckUpdates: s.autoCheckUpdates,
);
