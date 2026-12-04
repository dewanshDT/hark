import 'dart:async';

import 'ffi/generated/api/agent.dart';
import 'ffi/generated/api/models.dart';
import 'models.dart';
import 'repositories.dart';

/// [AgentRepository] over the agent's socket through the native library.
///
/// One subscription feeds everything; a disconnected agent shows as [AgentPhase.needsYou] with
/// "Hark is not running".
class FfiAgentRepository implements AgentRepository {
  FfiAgentRepository() {
    _sub = agentWatch().listen(_onEvent, onError: (Object _) => _disconnect());
  }

  late final StreamSubscription<FfiAgentEvent> _sub;
  final _states = StreamController<AgentState>.broadcast();
  final _permissions =
      StreamController<Map<HarkPermission, PermissionStatus>>.broadcast();
  final _navigation = StreamController<AppPage>.broadcast();
  final _historyChanged = StreamController<void>.broadcast();
  final _firstStatus = Completer<void>();
  Completer<ShortcutRecording>? _recording;
  FfiAgentStatus? _status;
  AgentState _state = const AgentState(
    AgentPhase.needsYou,
    'Hark is not running',
  );

  void dispose() {
    _sub.cancel();
  }

  void _endRecording(ShortcutRecording result) {
    final pending = _recording;
    _recording = null;
    if (pending != null && !pending.isCompleted) pending.complete(result);
  }

  void _disconnect() {
    _endRecording(
      const ShortcutRecording(
        ShortcutRecordingKind.unavailable,
        'Hark is not running.',
      ),
    );
    _status = null;
    _emit(const AgentState(AgentPhase.needsYou, 'Hark is not running'));
    _permissions.add(_noPermissions);
  }

  void _onEvent(FfiAgentEvent e) {
    switch (e.kind) {
      case 'disconnected':
        _disconnect();
      case 'status':
        final s = e.status!;
        _status = s;
        if (!_firstStatus.isCompleted) _firstStatus.complete();
        _permissions.add(_permissionsOf(s));
        _emit(_stateOf(s.state, s));
      case 'state':
        _emit(_stateOf(e.state!, _status));
      case 'caption':
        _emit(AgentState(AgentPhase.listening, 'Listening', caption: e.text!));
      case 'inserted':
        _emit(
          AgentState(
            AgentPhase.ready,
            'Inserted',
            inserted: InsertedEvent(e.text!, e.app ?? ''),
          ),
        );
      case 'error':
        _emit(
          AgentState(AgentPhase.needsYou, e.text ?? 'Something went wrong'),
        );
      case 'history_changed':
        _historyChanged.add(null);
      case 'shortcut_recorded':
        _endRecording(
          ShortcutRecording(switch (e.outcome) {
            'recorded' => ShortcutRecordingKind.recorded,
            'rejected' => ShortcutRecordingKind.rejected,
            'timed_out' => ShortcutRecordingKind.timedOut,
            'unavailable' => ShortcutRecordingKind.unavailable,
            _ => ShortcutRecordingKind.cancelled,
          }, e.text),
        );
      case 'navigate':
        final page = AppPage.values.where((p) => p.name == e.page);
        if (page.isNotEmpty) _navigation.add(page.first);
    }
  }

  void _emit(AgentState s) {
    _state = s;
    _states.add(s);
  }

  AgentState _stateOf(String state, FfiAgentStatus? status) {
    final mb = status?.agentMb;
    return switch (state) {
      'listening' => const AgentState(AgentPhase.listening, 'Listening'),
      'finishing' => const AgentState(AgentPhase.working, 'Finishing'),
      'cleaning' => const AgentState(AgentPhase.working, 'Tidying up'),
      'error' => const AgentState(AgentPhase.needsYou, 'Something went wrong'),
      _ => AgentState(
        AgentPhase.ready,
        mb == null ? 'Ready' : 'Ready · using $mb MB',
      ),
    };
  }

  static const _noPermissions = {
    HarkPermission.microphone: PermissionStatus.notDetermined,
    HarkPermission.accessibility: PermissionStatus.notDetermined,
    HarkPermission.inputMonitoring: PermissionStatus.notDetermined,
  };

  static PermissionStatus _status1(String s) => switch (s) {
    'granted' => PermissionStatus.granted,
    'denied' => PermissionStatus.denied,
    _ => PermissionStatus.notDetermined,
  };

  static Map<HarkPermission, PermissionStatus> _permissionsOf(
    FfiAgentStatus s,
  ) => {
    HarkPermission.microphone: _status1(s.microphone),
    HarkPermission.accessibility: _status1(s.accessibility),
    HarkPermission.inputMonitoring: _status1(s.inputMonitoring),
  };

  static String _wire(HarkPermission p) => switch (p) {
    HarkPermission.microphone => 'microphone',
    HarkPermission.accessibility => 'accessibility',
    HarkPermission.inputMonitoring => 'input_monitoring',
  };

  @override
  Stream<AgentState> watchState() async* {
    yield _state;
    yield* _states.stream;
  }

  Future<FfiAgentStatus?> _waitForStatus() async {
    if (_status == null) {
      await _firstStatus.future.timeout(
        const Duration(milliseconds: 1500),
        onTimeout: () {},
      );
    }
    return _status;
  }

  @override
  Future<Map<HarkPermission, PermissionStatus>> permissions() async {
    final s = await _waitForStatus();
    return s == null ? _noPermissions : _permissionsOf(s);
  }

  @override
  Stream<Map<HarkPermission, PermissionStatus>> watchPermissions() =>
      _permissions.stream;

  @override
  Future<void> requestPermission(HarkPermission permission) =>
      agentRequestPermission(kind: _wire(permission));

  @override
  Future<void> openSettingsPane(HarkPermission permission) =>
      agentOpenSettings(pane: _wire(permission));

  @override
  Future<void> openKeyboardSettings() => agentOpenSettings(pane: 'keyboard');

  @override
  Future<MemoryFigures> memory() async {
    final s = await _waitForStatus();
    final agent = (s?.agentMb?.toInt() ?? 0).toDouble();
    final worker = (s?.workerMb?.toInt() ?? 0).toDouble();
    final talking = (s?.whileTalkingMb?.toInt() ?? 0).toDouble();
    return MemoryFigures(
      rightNowMb: agent + worker,
      whileTalkingMb: talking + agent,
      speechLoaded: s?.workerMb != null,
      agentMb: agent,
    );
  }

  @override
  Future<StorageFigures> storage() async {
    final s = await storageFigures();
    return StorageFigures(
      modelsMb: s.modelsMb,
      modelCount: s.modelCount,
      recordingsMb: s.recordingsMb,
      recordingCount: s.recordingCount,
    );
  }

  @override
  Stream<AppPage> navigation() => _navigation.stream;

  @override
  Stream<void> historyChanged() => _historyChanged.stream;

  @override
  Future<ShortcutRecording> recordShortcut() async {
    _endRecording(const ShortcutRecording(ShortcutRecordingKind.cancelled));
    final pending = _recording = Completer<ShortcutRecording>();
    try {
      await agentRecordShortcut();
    } catch (_) {
      _endRecording(
        const ShortcutRecording(
          ShortcutRecordingKind.unavailable,
          'Hark is not running.',
        ),
      );
    }
    return pending.future.timeout(
      const Duration(seconds: 20),
      onTimeout: () => const ShortcutRecording(ShortcutRecordingKind.timedOut),
    );
  }

  @override
  Future<void> cancelRecordShortcut() async {
    _endRecording(const ShortcutRecording(ShortcutRecordingKind.cancelled));
    try {
      await agentCancelRecordShortcut();
    } catch (_) {}
  }

  @override
  Future<void> refresh() async {
    try {
      await agentGetStatus();
    } catch (_) {}
  }
}
