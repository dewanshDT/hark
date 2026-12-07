import 'dart:async';

import 'android_agent.dart';
import 'models.dart';
import 'repositories.dart';

class FakeConfigRepository implements ConfigRepository {
  FakeConfigRepository([HarkSettings? initial])
    : _value = initial ?? const HarkSettings();

  HarkSettings _value;
  final _controller = StreamController<HarkSettings>.broadcast();

  @override
  Future<HarkSettings> get() async => _value;

  @override
  Future<void> set(HarkSettings settings) async {
    _value = settings;
    _controller.add(settings);
  }

  @override
  Stream<HarkSettings> watch() => _controller.stream;
}

class FakeHistoryRepository implements HistoryRepository {
  FakeHistoryRepository({DateTime? now, int count = 420})
    : _entries = _generate(now ?? DateTime.now(), count);

  final List<HistoryEntry> _entries;

  /// Instrumentation for tests: how the list was read.
  int pageCalls = 0;
  int entriesServed = 0;
  int largestLimit = 0;
  final List<int> inserted = [];

  static const _apps = [
    'Notes',
    'Slack',
    'Mail',
    'Safari',
    'Xcode',
    'Messages',
  ];
  static const _lines = [
    (
      'can you send the report by friday thanks',
      'Can you send the report by Friday? Thanks.',
    ),
    (
      'um so the plan is we ship on monday',
      'So the plan is, we ship on Monday.',
    ),
    (
      'remind me to email Mool Shah about the benchmark',
      'Remind me to email Moonshine about the benchmark.',
    ),
    (
      'i think we should uh move the release to friday',
      'I think we should move the release to Friday.',
    ),
    ('thanks for the quick turnaround', 'Thanks for the quick turnaround.'),
    (
      'hey Divange are you free at three',
      'Hey Dewansh, are you free at three?',
    ),
    (
      'the build is green and the tests pass',
      'The build is green and the tests pass.',
    ),
  ];

  static List<HistoryEntry> _generate(DateTime now, int count) {
    final out = <HistoryEntry>[];
    var t = now.subtract(const Duration(minutes: 3));
    for (var i = 0; i < count; i++) {
      final line = _lines[(i * 5 + i ~/ 3) % _lines.length];
      out.add(
        HistoryEntry(
          id: count - i,
          at: t,
          app: _apps[(i * 7) % _apps.length],
          text: line.$2,
          raw: line.$1,
          durationMs: 2000 + (i * 397) % 9000,
        ),
      );
      t = t.subtract(Duration(minutes: 11 + (i * 13) % 97));
    }
    return out;
  }

  /// Binary search: entries are sorted newest first by (at, id).
  int _firstAfter(HistoryCursor c) {
    var lo = 0;
    var hi = _entries.length;
    while (lo < hi) {
      final mid = (lo + hi) >> 1;
      final e = _entries[mid];
      final after =
          e.at.isBefore(c.at) || (e.at.isAtSameMomentAs(c.at) && e.id < c.id);
      if (after) {
        hi = mid;
      } else {
        lo = mid + 1;
      }
    }
    return lo;
  }

  Iterable<HistoryEntry> _match(HistoryQuery q, [int start = 0]) {
    final s = q.search.trim().toLowerCase();
    return _entries.skip(start).where((e) {
      if (q.app != null && e.app != q.app) return false;
      if (q.from != null && e.at.isBefore(q.from!)) return false;
      if (q.to != null && !e.at.isBefore(q.to!)) return false;
      if (s.isEmpty) return true;
      return e.text.toLowerCase().contains(s) ||
          e.raw.toLowerCase().contains(s);
    });
  }

  @override
  Future<HistoryPage> page(
    HistoryQuery query, {
    HistoryCursor? after,
    int limit = 50,
  }) async {
    pageCalls++;
    if (limit > largestLimit) largestLimit = limit;
    final start = after == null ? 0 : _firstAfter(after);
    final list = _match(query, start).take(limit + 1).toList();
    final more = list.length > limit;
    final page = more ? list.sublist(0, limit) : list;
    entriesServed += page.length;
    return HistoryPage(
      page,
      more ? HistoryCursor(page.last.at, page.last.id) : null,
    );
  }

  /// Adds a dictation newer than all others, as the agent storing one would.
  void addNewest(String text) {
    final newest = _entries.isEmpty ? DateTime.now() : _entries.first.at;
    final id = (_entries.isEmpty ? 0 : _entries.first.id) + 1;
    _entries.insert(
      0,
      HistoryEntry(
        id: id,
        at: newest.add(const Duration(minutes: 1)),
        app: 'Notes',
        text: text,
        raw: text,
      ),
    );
  }

  @override
  Future<int> count(HistoryQuery query) async => _match(query).length;

  @override
  Future<List<String>> apps() async => _apps.toList()..sort();

  @override
  Future<List<DayGroup>> dayGroups(HistoryQuery query) async {
    final out = <DayGroup>[];
    for (final e in _match(query)) {
      final day = DateTime(e.at.year, e.at.month, e.at.day);
      if (out.isNotEmpty && out.last.day == day) {
        out[out.length - 1] = DayGroup(day, out.last.count + 1);
      } else {
        out.add(DayGroup(day, 1));
      }
    }
    return out;
  }

  @override
  Future<void> insertAgain(int id) async {
    if (insertError != null) throw insertError!;
    inserted.add(id);
  }

  /// Thrown by [insertAgain] when set.
  Object? insertError;

  /// Ids passed to [delete], in order.
  final List<int> deleted = [];

  @override
  Future<void> delete(int id) async {
    deleted.add(id);
    _entries.removeWhere((e) => e.id == id);
  }

  @override
  Future<void> clearDay(DateTime day) async {
    _entries.removeWhere(
      (e) =>
          e.at.year == day.year &&
          e.at.month == day.month &&
          e.at.day == day.day,
    );
  }

  @override
  Future<void> clearAll() async => _entries.clear();
}

class FakeModelsRepository implements ModelsRepository {
  FakeModelsRepository({
    this.tick = const Duration(milliseconds: 300),
    Set<String> notDownloaded = const {},
    this.checks = const {},
  }) {
    for (final id in notDownloaded) {
      _replace(id, (m) => m.copyWith(status: ModelStatus.notDownloaded));
    }
  }

  final Map<String, CleanupCheck> checks;

  /// Every id passed to [download], in order.
  final List<String> downloadedIds = [];

  final Duration tick;
  final _progress = StreamController<DownloadProgress>.broadcast();
  final _timers = <String, Timer>{};
  final _models = <ModelInfo>[
    const ModelInfo(
      id: 'moonshine-base',
      kind: ModelKind.speech,
      name: 'Moonshine Base',
      description: 'Best all-rounder for English · ~460 MB while talking',
      status: ModelStatus.ready,
      accuracy: 91.8,
      speed: 35,
      memoryMb: 460,
      diskMb: 270,
      license: 'MIT',
    ),
    const ModelInfo(
      id: 'moonshine-tiny',
      kind: ModelKind.speech,
      name: 'Moonshine Tiny',
      description: 'A little less accurate · ~230 MB',
      status: ModelStatus.ready,
      accuracy: 87.7,
      memoryMb: 230,
      diskMb: 110,
      license: 'MIT',
    ),
    const ModelInfo(
      id: 'whisper-base',
      kind: ModelKind.speech,
      name: 'Whisper Base',
      description: 'Small and steady · ~320 MB',
      status: ModelStatus.notDownloaded,
      accuracy: 90.9,
      memoryMb: 320,
      diskMb: 150,
      license: 'MIT',
    ),
    const ModelInfo(
      id: 'whisper-tiny',
      kind: ModelKind.speech,
      name: 'Whisper Tiny',
      description: 'Small · ~200 MB',
      status: ModelStatus.notDownloaded,
      accuracy: 90.3,
      memoryMb: 200,
      diskMb: 75,
      license: 'MIT',
    ),
    const ModelInfo(
      id: 'parakeet-tdt',
      kind: ModelKind.speech,
      name: 'Parakeet TDT',
      description: 'Most accurate · larger download',
      status: ModelStatus.notDownloaded,
      accuracy: 94.1,
      memoryMb: 900,
      diskMb: 640,
      vocabulary: true,
      license: 'CC-BY-4.0',
      tier: ModelTier.recommended,
    ),
    const ModelInfo(
      id: 'parakeet-tdt-v3',
      kind: ModelKind.speech,
      name: 'Parakeet TDT v3',
      description: '25 European languages',
      status: ModelStatus.notDownloaded,
      accuracy: 96.2,
      memoryMb: 1450,
      diskMb: 465,
      languages: ['en', 'de', 'fr', 'es', 'ru'],
      license: 'CC-BY-4.0',
      tier: ModelTier.recommended,
    ),
    const ModelInfo(
      id: 'whisper-turbo',
      kind: ModelKind.speech,
      name: 'Whisper Turbo',
      description: 'Any of 99 languages, and detects which one you speak',
      status: ModelStatus.notDownloaded,
      accuracy: 95.5,
      memoryMb: 2450,
      diskMb: 538,
      languages: ['*'],
      autoLanguage: true,
      license: 'MIT',
      tier: ModelTier.recommended,
    ),
    const ModelInfo(
      id: 'sensevoice-small',
      kind: ModelKind.speech,
      name: 'SenseVoice Small',
      description: 'Chinese, Cantonese, Japanese and Korean',
      status: ModelStatus.notDownloaded,
      memoryMb: 500,
      diskMb: 155,
      languages: ['zh', 'yue', 'en', 'ja', 'ko'],
      license: 'FunASR',
      tier: ModelTier.recommended,
    ),
    const ModelInfo(
      id: 'cohere-transcribe',
      kind: ModelKind.speech,
      name: 'Cohere Transcribe',
      description: 'The most accurate for 14 languages, needs a strong machine',
      status: ModelStatus.notDownloaded,
      memoryMb: 3500,
      diskMb: 1621,
      languages: ['en', 'de', 'fr', 'es', 'ja', 'zh'],
      license: 'Apache-2.0',
      tier: ModelTier.recommended,
      unavailable:
          'Needs about 6.8 GB of memory to run well; this machine has 4.0 GB.',
    ),
    const ModelInfo(
      id: 'qwen3-4b',
      kind: ModelKind.cleanup,
      name: 'Qwen3 4B',
      description:
          'Gets 99% of words right after clean-up and leaves text that was already fine untouched · 2.4 GB on disk, ~4 GB while working',
      status: ModelStatus.ready,
      accuracy: 99,
      speed: 1,
      memoryMb: 3900,
      diskMb: 2400,
      recommended: true,
      license: 'Apache-2.0',
    ),
    const ModelInfo(
      id: 'gemma3-1b',
      kind: ModelKind.cleanup,
      name: 'Gemma 3 1B',
      description:
          'Faster, but changed 11% of words in text that was already fine · ~1.2 GB while working',
      status: ModelStatus.notDownloaded,
      accuracy: 87,
      memoryMb: 1200,
      diskMb: 800,
    ),
  ];

  /// Makes [list] throw this.
  Object? listError;

  static const _priority = [
    'parakeet-tdt',
    'cohere-transcribe',
    'sensevoice-small',
    'parakeet-tdt-v3',
    'whisper-turbo',
    'moonshine-base',
  ];

  @override
  Future<List<String>> languages() async => {
    for (final m in _models.where(
      (m) => m.kind == ModelKind.speech && m.unavailable == null,
    ))
      ...m.languages,
    if (_models.any((m) => m.autoLanguage)) autoLanguageCode,
  }.toList();

  @override
  Future<Recommendation> recommend(String language) async {
    final fits = _models
        .where(
          (m) =>
              m.kind == ModelKind.speech &&
              m.unavailable == null &&
              m.supportsLanguage(language),
        )
        .toList();
    int rank(ModelInfo m) {
      final i = _priority.indexOf(m.id);
      return i < 0 ? _priority.length : i;
    }

    fits.sort((a, b) => rank(a).compareTo(rank(b)));
    return Recommendation([
      for (final m in fits) m.id,
    ], experimental: language == 'hi');
  }

  @override
  Future<List<ModelInfo>> list(ModelKind kind) async {
    if (listError != null) throw listError!;
    return _models.where((m) => m.kind == kind).toList();
  }

  void _replace(String id, ModelInfo Function(ModelInfo) f) {
    final i = _models.indexWhere((m) => m.id == id);
    if (i >= 0) _models[i] = f(_models[i]);
  }

  @override
  Future<void> download(String id) async {
    downloadedIds.add(id);
    if (failing.contains(id)) {
      downloadErrors[id] = 'No network';
      _progress.add(DownloadProgress(id, 0, done: true, error: 'No network'));
      return;
    }
    _replace(id, (m) => m.copyWith(status: ModelStatus.downloading));
    var f = 0.0;
    _timers[id]?.cancel();
    _timers[id] = Timer.periodic(tick, (t) {
      f += 0.1;
      final done = f >= 1;
      if (done) {
        t.cancel();
        _timers.remove(id);
        _replace(id, (m) => m.copyWith(status: ModelStatus.ready));
      }
      _progress.add(DownloadProgress(id, done ? 1 : f, done: done));
    });
  }

  @override
  Future<void> cancelDownload(String id) async {
    _timers.remove(id)?.cancel();
    _replace(id, (m) => m.copyWith(status: ModelStatus.notDownloaded));
    _progress.add(DownloadProgress(id, 0, done: true));
  }

  @override
  Stream<DownloadProgress> downloads() => _progress.stream;

  /// Ids removed through [delete].
  final List<String> deletedIds = [];

  @override
  Future<void> delete(String id) async {
    deletedIds.add(id);
    _replace(id, (m) => m.copyWith(status: ModelStatus.notDownloaded));
  }

  /// Makes [measure] throw this.
  Object? measureError;

  @override
  Future<ModelInfo> measure(String id) async {
    await Future<void>.delayed(tick);
    if (measureError != null) throw measureError!;
    _replace(id, (m) => m.copyWith(speed: 18));
    return _models.firstWhere((m) => m.id == id);
  }

  @override
  String? downloadError(String id) => downloadErrors[id];

  /// Ids whose downloads end in an error.
  final Set<String> failing = {};
  final Map<String, String> downloadErrors = {};

  @override
  Future<CleanupCheck> checkCleanup(String id) async {
    await Future<void>.delayed(tick);
    final check = _check(id);
    _replace(id, (m) => m.copyWith(secondsPerSegment: check.secondsPerSegment));
    return check;
  }

  CleanupCheck _check(String id) =>
      checks[id] ??
      switch (id) {
        'gemma3-1b' => const CleanupCheck(
          modelId: 'gemma3-1b',
          secondsPerSegment: 0.38,
          keepChangedPct: 11.3,
        ),
        _ => CleanupCheck(
          modelId: id,
          secondsPerSegment: 1.05,
          keepChangedPct: 0,
        ),
      };
}

class FakeAgentRepository implements AgentRepository {
  FakeAgentRepository({
    Map<HarkPermission, PermissionStatus>? permissions,
    this.state = const AgentState(AgentPhase.ready, 'Ready · using 14 MB'),
    this.grantOnRequest = true,
  }) : _permissions =
           permissions ??
           {
             HarkPermission.microphone: PermissionStatus.granted,
             HarkPermission.accessibility: PermissionStatus.notDetermined,
           },
       _state = state;

  final AgentState state;

  /// When false, a permission request ends in [PermissionStatus.denied].
  final bool grantOnRequest;
  final Map<HarkPermission, PermissionStatus> _permissions;
  AgentState _state;
  final _states = StreamController<AgentState>.broadcast();
  final _controller =
      StreamController<Map<HarkPermission, PermissionStatus>>.broadcast();
  final List<HarkPermission> openedPanes = [];
  final List<HarkPermission> requested = [];
  int keyboardSettingsOpened = 0;
  int started = 0;
  int restarted = 0;
  int quit = 0;
  AgentLink _link = AgentLink.running;
  final _links = StreamController<AgentLink>.broadcast();

  @override
  Stream<AgentLink> watchLink() async* {
    yield _link;
    yield* _links.stream;
  }

  void setLink(AgentLink l) {
    _link = l;
    _links.add(l);
  }

  @override
  Future<void> startHark() async => started++;

  @override
  Future<void> restartHark() async => restarted++;

  @override
  Future<void> quitHark() async => quit++;

  @override
  Stream<AgentState> watchState() async* {
    yield _state;
    yield* _states.stream;
  }

  void emit(AgentState next) {
    _state = next;
    _states.add(next);
  }

  /// Plays one dictation through the state stream, as the agent would.
  Future<void> simulateDictation({
    String text = 'Can you send the report by Friday? Thanks.',
    String app = 'Hark Settings',
    Duration step = const Duration(milliseconds: 200),
  }) async {
    final words = text.split(' ');
    for (var i = 1; i <= words.length; i++) {
      emit(
        AgentState(
          AgentPhase.listening,
          'Listening',
          caption: words.take(i).join(' '),
        ),
      );
      await Future<void>.delayed(step);
    }
    emit(const AgentState(AgentPhase.working, 'Tidying up'));
    await Future<void>.delayed(step);
    emit(
      AgentState(
        AgentPhase.ready,
        'Inserted',
        inserted: InsertedEvent(text, app),
      ),
    );
  }

  void setPermission(HarkPermission p, PermissionStatus status) {
    _permissions[p] = status;
    _controller.add(Map.of(_permissions));
  }

  @override
  Future<Map<HarkPermission, PermissionStatus>> permissions() async =>
      Map.of(_permissions);

  @override
  Stream<Map<HarkPermission, PermissionStatus>> watchPermissions() =>
      _controller.stream;

  @override
  Future<void> requestPermission(HarkPermission permission) async {
    requested.add(permission);
    setPermission(
      permission,
      grantOnRequest ? PermissionStatus.granted : PermissionStatus.denied,
    );
  }

  @override
  Future<void> openSettingsPane(HarkPermission permission) async {
    openedPanes.add(permission);
  }

  @override
  Future<void> openKeyboardSettings() async {
    keyboardSettingsOpened++;
  }

  UpdateStatus _update = const UpdateStatus(current: '0.2.1');
  final _updates = StreamController<UpdateStatus>.broadcast();
  final List<String> updateCalls = [];

  @override
  Stream<UpdateStatus> watchUpdate() async* {
    yield _update;
    yield* _updates.stream;
  }

  void emitUpdate(UpdateStatus next) {
    _update = next;
    _updates.add(next);
  }

  @override
  Future<void> checkForUpdates() async => updateCalls.add('check');

  @override
  Future<void> downloadUpdate() async => updateCalls.add('download');

  @override
  Future<void> installUpdate() async => updateCalls.add('install');

  @override
  Future<void> cancelUpdate() async => updateCalls.add('cancel');

  int refreshes = 0;

  @override
  Future<void> refresh() async => refreshes++;

  /// What [recordShortcut] answers once [recordQueue] is empty; null leaves it pending until
  /// [finishRecording].
  final List<ShortcutRecording> recordQueue = [];
  ShortcutRecording? recordAnswer = const ShortcutRecording(
    ShortcutRecordingKind.unavailable,
    'Hark is not running.',
  );
  int recordings = 0;
  int recordingCancels = 0;
  Completer<ShortcutRecording>? _recording;

  @override
  Future<ShortcutRecording> recordShortcut() {
    recordings++;
    final answer = recordQueue.isNotEmpty
        ? recordQueue.removeAt(0)
        : recordAnswer;
    if (answer != null) return Future.value(answer);
    return (_recording = Completer<ShortcutRecording>()).future;
  }

  void finishRecording(ShortcutRecording result) =>
      _recording?.complete(result);

  @override
  Future<void> cancelRecordShortcut() async {
    recordingCancels++;
    _recording?.complete(
      const ShortcutRecording(ShortcutRecordingKind.cancelled),
    );
  }

  MemoryFigures figures = const MemoryFigures(
    rightNowMb: 14,
    whileTalkingMb: 474,
    agentMb: 14,
  );

  @override
  Future<MemoryFigures> memory() async => figures;

  final _historyChanged = StreamController<void>.broadcast();

  void announceHistoryChanged() => _historyChanged.add(null);

  @override
  Stream<void> historyChanged() => _historyChanged.stream;

  final _navigation = StreamController<AppPage>.broadcast();

  void navigate(AppPage page) => _navigation.add(page);

  @override
  Stream<AppPage> navigation() => _navigation.stream;

  int storageReads = 0;

  @override
  Future<StorageFigures> storage() async {
    storageReads++;
    return _storage;
  }

  static const _storage = StorageFigures(
    modelsMb: 2800,
    modelCount: 2,
    recordingsMb: 412,
    recordingCount: 1287,
  );
}

class FakeSystemRepository implements SystemRepository {
  FakeSystemRepository({
    this.fnKey = FnKeyState.taken,
    this.fnKeyFails = false,
    this.signingReady = true,
    this.paths = const AboutPaths(
      dataDir: '/Users/me/Library/Application Support/Hark',
      logDir: '/Users/me/Library/Logs/Hark',
    ),
  });

  final AboutPaths paths;
  final bool signingReady;
  final List<String> revealed = [];
  final List<String> opened = [];
  FnKeyState fnKey;
  final bool fnKeyFails;
  int fnKeyFreed = 0;

  @override
  Future<FnKeyState> fnKeyState() async => fnKey;

  @override
  Future<FnKeyState> freeFnKey() async {
    fnKeyFreed++;
    if (fnKeyFails) throw StateError('fn key setting did not change');
    return fnKey = FnKeyState.free;
  }

  @override
  Future<AboutPaths> aboutPaths() async => paths;

  @override
  Future<bool> updateSigningReady() async => signingReady;

  @override
  Future<void> reveal(String path) async => revealed.add(path);

  @override
  Future<void> openUrl(String url) async => opened.add(url);
}

/// [AndroidUpdater] with a scripted release, for tests and Widgetbook.
class FakeAndroidUpdater implements AndroidUpdater {
  FakeAndroidUpdater({this.release, this.canInstallApk = true});

  AndroidRelease? release;
  bool canInstallApk;
  final installed = <String>[];
  final opened = <String>[];
  int installSettingsOpened = 0;

  @override
  String get current => '0.4.0';

  @override
  Future<AndroidRelease?> check() async => release;

  @override
  Stream<AndroidDownload> download() async* {
    yield const AndroidDownload(fraction: 0.5);
    yield const AndroidDownload(path: '/data/updates/Hark.apk');
  }

  @override
  Future<void> cancel() async {}

  @override
  Future<bool> canInstall() async => canInstallApk;

  @override
  Future<void> openInstallSettings() async => installSettingsOpened++;

  @override
  Future<void> install(String path) async => installed.add(path);

  @override
  Future<void> openUrl(String url) async => opened.add(url);
}
