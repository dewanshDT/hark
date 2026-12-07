import 'models.dart';

abstract interface class ConfigRepository {
  Future<HarkSettings> get();
  Future<void> set(HarkSettings settings);
  Stream<HarkSettings> watch();
}

abstract interface class HistoryRepository {
  /// Newest first, keyset-paged: pass [HistoryPage.next] to get older entries.
  Future<HistoryPage> page(
    HistoryQuery query, {
    HistoryCursor? after,
    int limit = 50,
  });
  Future<int> count(HistoryQuery query);
  Future<List<String>> apps();

  /// Counts per local day for the query, newest day first.
  Future<List<DayGroup>> dayGroups(HistoryQuery query);

  /// Asks the agent to type this dictation's cleaned text into the focused app.
  Future<void> insertAgain(int id);
  Future<void> delete(int id);
  Future<void> clearDay(DateTime day);
  Future<void> clearAll();
}

abstract interface class ModelsRepository {
  Future<List<ModelInfo>> list(ModelKind kind);

  /// Language codes some model here handles (`*` for every Whisper language, `auto` when a
  /// model detects the language).
  Future<List<String>> languages();

  /// Speech model ids that can run [language] here, best first.
  Future<Recommendation> recommend(String language);
  Future<void> download(String id);
  Future<void> cancelDownload(String id);

  /// Progress for every model currently downloading.
  Stream<DownloadProgress> downloads();

  /// Frees the disk space of an installed model.
  Future<void> delete(String id);

  /// Runs the speed benchmark on this device and returns the updated model.
  Future<ModelInfo> measure(String id);

  /// Times a clean-up model on this device against the D24 thresholds.
  Future<CleanupCheck> checkCleanup(String id);

  /// Why the last download of [id] failed, if it did.
  String? downloadError(String id);
}

abstract interface class AgentRepository {
  Stream<AgentState> watchState();
  Future<Map<HarkPermission, PermissionStatus>> permissions();
  Stream<Map<HarkPermission, PermissionStatus>> watchPermissions();
  Future<void> requestPermission(HarkPermission permission);
  Future<void> openSettingsPane(HarkPermission permission);

  /// Asks the agent for a fresh status; the answer arrives on [watchState].
  Future<void> refresh();

  /// Has the agent capture the next shortcut pressed, which sees fn and right-hand modifiers
  /// that the window never gets. Completes when the user pressed something, cancelled or it
  /// timed out; [ShortcutRecordingKind.unavailable] when no agent can do it.
  Future<ShortcutRecording> recordShortcut();

  /// Stops a pending [recordShortcut].
  Future<void> cancelRecordShortcut();
  Future<MemoryFigures> memory();
  Future<StorageFigures> storage();

  /// Opens the system keyboard settings, to free fn from the emoji picker.
  Future<void> openKeyboardSettings();

  /// Pages the agent asks the app to show (a menu bar click, a second launch).
  Stream<AppPage> navigation();

  /// Fires when the agent stored a new dictation.
  Stream<void> historyChanged();

  /// Whether the agent is reachable; yields the current value first.
  Stream<AgentLink> watchLink();

  /// Opens the Hark app that holds this one, which starts the agent.
  Future<void> startHark();

  /// Quits the agent and opens Hark again.
  Future<void> restartHark();

  /// Quits the agent.
  Future<void> quitHark();

  /// The agent's update status, current value first; idle while no agent is connected.
  Stream<UpdateStatus> watchUpdate();

  /// Asks the agent to look for a newer release; the answer arrives on [watchUpdate].
  Future<void> checkForUpdates();

  /// Asks the agent to download the available update.
  Future<void> downloadUpdate();

  /// Asks the agent to install the downloaded update; Hark quits and reopens by itself.
  Future<void> installUpdate();

  /// Stops an update download.
  Future<void> cancelUpdate();
}

/// Things the About page reaches outside the app for.
abstract interface class SystemRepository {
  Future<AboutPaths> aboutPaths();

  /// Whether macOS leaves the fn key alone.
  Future<FnKeyState> fnKeyState();

  /// Sets fn to "Do Nothing" and confirms it; throws when it did not stick.
  Future<FnKeyState> freeFnKey();

  /// Shows a folder in Finder.
  Future<void> reveal(String path);

  /// Opens a web page in the default browser.
  Future<void> openUrl(String url);

  /// Whether updates keep Hark's permissions: the signing identity exists and the
  /// running app is signed with it rather than ad-hoc.
  Future<bool> updateSigningReady();
}
