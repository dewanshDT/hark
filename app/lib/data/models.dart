import 'package:flutter/foundation.dart';

enum StartMode { hold, toggle }

enum InsertMode { auto, review }

enum CaptionPlacement { bottom, top, corner, compact }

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
    this.autoStopSeconds = 4,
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
    this.captionLineGap = 0,
    this.captionTextColor = '#FFFFFF',
    this.captionBackgroundColor = '#080808',
    this.speechModelId = 'moonshine-base',
    this.cleanupEnabled = false,
    this.removeFillers = true,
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
    this.firstRunDone = false,
    this.firstRunStep = 0,
    this.autoCheckUpdates = true,
  });

  final List<String> shortcut;
  final StartMode startMode;

  /// Tap mode: seconds of silence after speech that finish the dictation; 0 is off.
  final int autoStopSeconds;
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
  final int captionLineGap;
  final String captionTextColor;
  final String captionBackgroundColor;
  final String speechModelId;
  final bool cleanupEnabled;

  /// Drops "um" and "uh" before anything else; works with clean-up off.
  final bool removeFillers;
  final String cleanupModelId;
  final List<String> vocabulary;
  final Map<String, String> replacements;
  final int retentionDays;
  final LoadPolicy loadPolicy;
  final int unloadAfterSeconds;
  final bool keepRecordings;

  /// First run finished; until then the app opens on the welcome steps.
  final bool firstRunDone;

  /// Index of the first-run step to resume at.
  final int firstRunStep;

  /// Look for a new Hark release at startup and daily; never downloads by itself.
  final bool autoCheckUpdates;

  HarkSettings copyWith({
    List<String>? shortcut,
    StartMode? startMode,
    int? autoStopSeconds,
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
    int? captionLineGap,
    String? captionTextColor,
    String? captionBackgroundColor,
    String? speechModelId,
    bool? cleanupEnabled,
    bool? removeFillers,
    String? cleanupModelId,
    List<String>? vocabulary,
    Map<String, String>? replacements,
    int? retentionDays,
    LoadPolicy? loadPolicy,
    int? unloadAfterSeconds,
    bool? keepRecordings,
    bool? firstRunDone,
    int? firstRunStep,
    bool? autoCheckUpdates,
  }) => HarkSettings(
    shortcut: shortcut ?? this.shortcut,
    startMode: startMode ?? this.startMode,
    autoStopSeconds: autoStopSeconds ?? this.autoStopSeconds,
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
    captionLineGap: captionLineGap ?? this.captionLineGap,
    captionTextColor: captionTextColor ?? this.captionTextColor,
    captionBackgroundColor:
        captionBackgroundColor ?? this.captionBackgroundColor,
    speechModelId: speechModelId ?? this.speechModelId,
    cleanupEnabled: cleanupEnabled ?? this.cleanupEnabled,
    removeFillers: removeFillers ?? this.removeFillers,
    cleanupModelId: cleanupModelId ?? this.cleanupModelId,
    vocabulary: vocabulary ?? this.vocabulary,
    replacements: replacements ?? this.replacements,
    retentionDays: retentionDays ?? this.retentionDays,
    loadPolicy: loadPolicy ?? this.loadPolicy,
    unloadAfterSeconds: unloadAfterSeconds ?? this.unloadAfterSeconds,
    keepRecordings: keepRecordings ?? this.keepRecordings,
    firstRunDone: firstRunDone ?? this.firstRunDone,
    firstRunStep: firstRunStep ?? this.firstRunStep,
    autoCheckUpdates: autoCheckUpdates ?? this.autoCheckUpdates,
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
    this.secondsPerSegment,
    this.memoryMb = 0,
    this.diskMb = 0,
    this.recommended = false,
    this.languages = const ['en'],
    this.autoLanguage = false,
    this.vocabulary = false,
    this.license,
    this.tier = ModelTier.option,
    this.unavailable,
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

  /// Clean-up models: seconds per sentence from the last check; null until checked.
  final double? secondsPerSegment;
  final int memoryMb;
  final int diskMb;
  final bool recommended;

  /// Language codes it can transcribe, or `*` for every language it knows.
  final List<String> languages;

  /// Can work out the language itself.
  final bool autoLanguage;

  /// Honours the vocabulary list.
  final bool vocabulary;
  final String? license;
  final ModelTier tier;

  /// Why this machine cannot run it, e.g. not enough memory; null when it can.
  final String? unavailable;

  bool supportsLanguage(String code) => code == autoLanguageCode
      ? autoLanguage
      : languages.contains('*') || languages.contains(code);

  ModelInfo copyWith({
    ModelStatus? status,
    double? speed,
    double? secondsPerSegment,
    bool? recommended,
  }) => ModelInfo(
    id: id,
    kind: kind,
    name: name,
    description: description,
    status: status ?? this.status,
    accuracy: accuracy,
    speed: speed ?? this.speed,
    secondsPerSegment: secondsPerSegment ?? this.secondsPerSegment,
    memoryMb: memoryMb,
    diskMb: diskMb,
    recommended: recommended ?? this.recommended,
    languages: languages,
    autoLanguage: autoLanguage,
    vocabulary: vocabulary,
    license: license,
    tier: tier,
    unavailable: unavailable,
  );
}

enum ModelTier { recommended, option, experimental }

/// Speech models that can run a language on this machine, best first.
@immutable
class Recommendation {
  const Recommendation(this.ids, {this.experimental = false});
  final List<String> ids;

  /// Every model does badly in this language, so the picker says so.
  final bool experimental;
}

/// The language setting that lets a model detect the language itself.
const autoLanguageCode = 'auto';

@immutable
class DownloadProgress {
  const DownloadProgress(
    this.modelId,
    this.fraction, {
    this.done = false,
    this.error,
  });
  final String modelId;
  final double fraction;
  final bool done;

  /// Set on the last event when the download failed.
  final String? error;

  bool get failed => done && error != null;
  bool get finished => done && fraction >= 1;
}

/// Result of timing a clean-up model on this machine (D24).
@immutable
class CleanupCheck {
  const CleanupCheck({
    required this.modelId,
    required this.secondsPerSegment,
    required this.keepChangedPct,
  });

  static const maxSeconds = 1.25;
  static const maxKeepChangedPct = 3.0;

  final String modelId;
  final double secondsPerSegment;

  /// Percent of words changed in text that was already fine.
  final double keepChangedPct;

  bool get passed =>
      secondsPerSegment <= maxSeconds && keepChangedPct <= maxKeepChangedPct;
}

@immutable
class StorageFigures {
  const StorageFigures({
    required this.modelsMb,
    required this.modelCount,
    required this.recordingsMb,
    required this.recordingCount,
  });
  final double modelsMb;
  final int modelCount;
  final double recordingsMb;
  final int recordingCount;
}

/// A page the agent can ask the app to show.
enum AppPage { settings, history, welcome, about }

enum AgentPhase { ready, listening, working, needsYou }

/// How Settings reaches the agent.
enum AgentLink { connecting, running, notRunning, versionMismatch }

/// An action needed the agent and it was not there.
class AgentUnavailable implements Exception {
  const AgentUnavailable();

  @override
  String toString() => "Hark isn't running";
}

/// Text the agent typed into the focused app after a dictation.
@immutable
class InsertedEvent {
  const InsertedEvent(this.text, this.app);
  final String text;
  final String app;
}

@immutable
class AgentState {
  const AgentState(
    this.phase,
    this.message, {
    this.caption = '',
    this.inserted,
    this.hotkeyOk = true,
  });
  final AgentPhase phase;

  /// False when the agent cannot see the shortcut key.
  final bool hotkeyOk;

  AgentState withHotkey(bool ok) => AgentState(
    phase,
    message,
    caption: caption,
    inserted: inserted,
    hotkeyOk: ok,
  );
  final String message;

  /// Live caption text while listening; empty otherwise.
  final String caption;

  /// Set on the state that follows a completed insertion.
  final InsertedEvent? inserted;
}

/// Overlay, notifications and battery exist on Android only.
enum HarkPermission {
  microphone,
  accessibility,
  overlay,
  notifications,
  battery,
}

enum PermissionStatus { granted, notDetermined, denied }

enum ShortcutRecordingKind {
  recorded,
  rejected,
  cancelled,
  timedOut,
  unavailable,
}

/// How the agent's shortcut recording ended. [text] is the config key for
/// [ShortcutRecordingKind.recorded] and the reason for rejected and unavailable.
@immutable
class ShortcutRecording {
  const ShortcutRecording(this.kind, [this.text]);

  final ShortcutRecordingKind kind;
  final String? text;
}

@immutable
class MemoryFigures {
  const MemoryFigures({
    required this.rightNowMb,
    required this.whileTalkingMb,
    this.speechLoaded = false,
    this.cleanupLoaded = false,
    this.agentMb = 0,
    this.speechMb = 0,
    this.cleanupMb = 0,
  });

  MemoryFigures copyWith({
    bool? cleanupLoaded,
    double? speechMb,
    double? cleanupMb,
  }) => MemoryFigures(
    rightNowMb: rightNowMb,
    whileTalkingMb: whileTalkingMb,
    speechLoaded: speechLoaded,
    cleanupLoaded: cleanupLoaded ?? this.cleanupLoaded,
    agentMb: agentMb,
    speechMb: speechMb ?? this.speechMb,
    cleanupMb: cleanupMb ?? this.cleanupMb,
  );

  final double rightNowMb;
  final double whileTalkingMb;
  final bool speechLoaded;
  final bool cleanupLoaded;
  final double agentMb;
  final double speechMb;
  final double cleanupMb;
}

enum UpdatePhase {
  idle,
  checking,
  upToDate,
  available,
  downloading,
  ready,
  installing,
  failed,
}

/// Where updating Hark stands, as the agent reports it.
@immutable
class UpdateStatus {
  const UpdateStatus({
    this.phase = UpdatePhase.idle,
    this.current = '',
    this.version,
    this.notes,
    this.url,
    this.percent = 0,
    this.reason,
    this.lastChecked,
  });

  final UpdatePhase phase;

  /// The running Hark's version.
  final String current;

  /// The new version, once one is available.
  final String? version;

  /// Release notes as Markdown.
  final String? notes;

  /// The release page.
  final String? url;
  final int percent;

  /// Why the last check, download or install failed.
  final String? reason;
  final DateTime? lastChecked;

  UpdateStatus copyWith({
    UpdatePhase? phase,
    String? current,
    String? version,
    String? notes,
    String? url,
    int? percent,
    String? reason,
    DateTime? lastChecked,
  }) => UpdateStatus(
    phase: phase ?? this.phase,
    current: current ?? this.current,
    version: version ?? this.version,
    notes: notes ?? this.notes,
    url: url ?? this.url,
    percent: percent ?? this.percent,
    reason: reason ?? this.reason,
    lastChecked: lastChecked ?? this.lastChecked,
  );
}

/// What the fn key does on its own in macOS.
enum FnKeyState {
  /// "Do Nothing": fn is free for Hark.
  free,

  /// Something else, such as the emoji picker.
  taken,

  /// This system has no such setting.
  unsupported,
}

/// Folders the About page can show in Finder.
@immutable
class AboutPaths {
  const AboutPaths({required this.dataDir, required this.logDir});

  final String dataDir;
  final String logDir;
}
