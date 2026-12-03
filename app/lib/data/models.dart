import 'package:flutter/foundation.dart';

enum StartMode { hold, toggle }

enum InsertMode { auto, review }

enum CaptionPlacement { bottom, top, corner }

enum Side { left, right }

enum TextAlignment { left, center, right }

enum LoadPolicy { onTalk, keepReady }

/// Days to keep history. [forever] and [none] are sentinel values.
abstract final class Retention {
  static const days7 = 7;
  static const days30 = 30;
  static const forever = -1;
  static const none = 0;
}

@immutable
class HarkSettings {
  const HarkSettings({
    this.shortcut = const ['fn'],
    this.startMode = StartMode.hold,
    this.insertMode = InsertMode.auto,
    this.openAtLogin = true,
    this.startSound = false,
    this.language = 'en',
    this.placement = CaptionPlacement.bottom,
    this.cornerSide = Side.left,
    this.alignment = TextAlignment.center,
    this.captionSize = 20,
    this.captionLines = 2,
    this.captionBackground = 0.8,
    this.speechModelId = 'moonshine-base',
    this.cleanupEnabled = true,
    this.cleanupModelId = 'qwen3-4b',
    this.vocabulary = const [
      'Dewansh',
      'Storm',
      'Hark',
      'Moonshine',
      'Wispr Flow',
    ],
    this.replacements = const {
      'Divange': 'Dewansh',
      'Devansh': 'Dewansh',
      'Mool Shah': 'Moonshine',
    },
    this.retentionDays = Retention.days30,
    this.loadPolicy = LoadPolicy.onTalk,
    this.unloadAfterSeconds = 120,
    this.keepRecordings = true,
  });

  final List<String> shortcut;
  final StartMode startMode;
  final InsertMode insertMode;
  final bool openAtLogin;
  final bool startSound;
  final String language;
  final CaptionPlacement placement;
  final Side cornerSide;
  final TextAlignment alignment;
  final int captionSize;
  final int captionLines;
  final double captionBackground;
  final String speechModelId;
  final bool cleanupEnabled;
  final String cleanupModelId;
  final List<String> vocabulary;
  final Map<String, String> replacements;
  final int retentionDays;
  final LoadPolicy loadPolicy;
  final int unloadAfterSeconds;
  final bool keepRecordings;

  HarkSettings copyWith({
    List<String>? shortcut,
    StartMode? startMode,
    InsertMode? insertMode,
    bool? openAtLogin,
    bool? startSound,
    String? language,
    CaptionPlacement? placement,
    Side? cornerSide,
    TextAlignment? alignment,
    int? captionSize,
    int? captionLines,
    double? captionBackground,
    String? speechModelId,
    bool? cleanupEnabled,
    String? cleanupModelId,
    List<String>? vocabulary,
    Map<String, String>? replacements,
    int? retentionDays,
    LoadPolicy? loadPolicy,
    int? unloadAfterSeconds,
    bool? keepRecordings,
  }) => HarkSettings(
    shortcut: shortcut ?? this.shortcut,
    startMode: startMode ?? this.startMode,
    insertMode: insertMode ?? this.insertMode,
    openAtLogin: openAtLogin ?? this.openAtLogin,
    startSound: startSound ?? this.startSound,
    language: language ?? this.language,
    placement: placement ?? this.placement,
    cornerSide: cornerSide ?? this.cornerSide,
    alignment: alignment ?? this.alignment,
    captionSize: captionSize ?? this.captionSize,
    captionLines: captionLines ?? this.captionLines,
    captionBackground: captionBackground ?? this.captionBackground,
    speechModelId: speechModelId ?? this.speechModelId,
    cleanupEnabled: cleanupEnabled ?? this.cleanupEnabled,
    cleanupModelId: cleanupModelId ?? this.cleanupModelId,
    vocabulary: vocabulary ?? this.vocabulary,
    replacements: replacements ?? this.replacements,
    retentionDays: retentionDays ?? this.retentionDays,
    loadPolicy: loadPolicy ?? this.loadPolicy,
    unloadAfterSeconds: unloadAfterSeconds ?? this.unloadAfterSeconds,
    keepRecordings: keepRecordings ?? this.keepRecordings,
  );
}

@immutable
class HistoryEntry {
  const HistoryEntry({
    required this.id,
    required this.at,
    required this.app,
    required this.text,
    required this.raw,
    this.durationMs = 0,
  });

  final int id;
  final DateTime at;
  final String app;
  final String text;
  final String raw;
  final int durationMs;
}

@immutable
class HistoryQuery {
  const HistoryQuery({this.search = '', this.app, this.from, this.to});

  final String search;
  final String? app;

  /// Inclusive start of day, exclusive end of day.
  final DateTime? from;
  final DateTime? to;

  HistoryQuery copyWith({
    String? search,
    String? app,
    bool clearApp = false,
    DateTime? from,
    DateTime? to,
    bool clearDates = false,
  }) => HistoryQuery(
    search: search ?? this.search,
    app: clearApp ? null : (app ?? this.app),
    from: clearDates ? null : (from ?? this.from),
    to: clearDates ? null : (to ?? this.to),
  );

  @override
  bool operator ==(Object other) =>
      other is HistoryQuery &&
      other.search == search &&
      other.app == app &&
      other.from == from &&
      other.to == to;

  @override
  int get hashCode => Object.hash(search, app, from, to);
}

/// Keyset position: entries are ordered by (at, id) descending.
@immutable
class HistoryCursor {
  const HistoryCursor(this.at, this.id);
  final DateTime at;
  final int id;
}

@immutable
class HistoryPage {
  const HistoryPage(this.entries, this.next);
  final List<HistoryEntry> entries;

  /// Null when there are no older entries.
  final HistoryCursor? next;
}

/// How many dictations fall on one local day (mirrors the store's day groups).
@immutable
class DayGroup {
  const DayGroup(this.day, this.count);

  /// Local midnight of the day.
  final DateTime day;
  final int count;
}

enum ModelKind { speech, cleanup }

enum ModelStatus { notDownloaded, downloading, ready }

@immutable
class ModelInfo {
  const ModelInfo({
    required this.id,
    required this.kind,
    required this.name,
    required this.description,
    required this.status,
    this.accuracy,
    this.speed,
    this.memoryMb = 0,
    this.diskMb = 0,
    this.recommended = false,
  });

  final String id;
  final ModelKind kind;
  final String name;
  final String description;
  final ModelStatus status;

  /// Percent of words right on LibriSpeech.
  final double? accuracy;

  /// Times real time on this device; null until measured.
  final double? speed;
  final int memoryMb;
  final int diskMb;
  final bool recommended;

  ModelInfo copyWith({ModelStatus? status, double? speed}) => ModelInfo(
    id: id,
    kind: kind,
    name: name,
    description: description,
    status: status ?? this.status,
    accuracy: accuracy,
    speed: speed ?? this.speed,
    memoryMb: memoryMb,
    diskMb: diskMb,
    recommended: recommended,
  );
}

@immutable
class DownloadProgress {
  const DownloadProgress(this.modelId, this.fraction, {this.done = false});
  final String modelId;
  final double fraction;
  final bool done;
}

enum AgentPhase { ready, listening, working, needsYou }

@immutable
class AgentState {
  const AgentState(this.phase, this.message);
  final AgentPhase phase;
  final String message;
}

enum HarkPermission { microphone, accessibility, inputMonitoring }

enum PermissionStatus { granted, notDetermined, denied }

@immutable
class MemoryFigures {
  const MemoryFigures({
    required this.rightNowMb,
    required this.whileTalkingMb,
    this.speechLoaded = false,
    this.cleanupLoaded = false,
    this.agentMb = 14,
    this.speechMb = 460,
    this.cleanupMb = 3900,
  });

  final double rightNowMb;
  final double whileTalkingMb;
  final bool speechLoaded;
  final bool cleanupLoaded;
  final double agentMb;
  final double speechMb;
  final double cleanupMb;
}
