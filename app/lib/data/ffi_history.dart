import 'ffi/generated/api/agent.dart';
import 'ffi/generated/api/history.dart';
import 'models.dart';
import 'repositories.dart';

/// [HistoryRepository] over `history.db` through the native library.
///
/// For v1 deletes go straight to the same WAL database the agent writes.
class FfiHistoryRepository implements HistoryRepository {
  FfiHistoryFilter _filter(HistoryQuery q) => FfiHistoryFilter(
    text: q.search.trim().isEmpty ? null : q.search,
    app: q.app,
    fromMs: q.from?.millisecondsSinceEpoch,
    toMs: q.to?.millisecondsSinceEpoch,
  );

  int _offset() => DateTime.now().timeZoneOffset.inSeconds;

  @override
  Future<HistoryPage> page(
    HistoryQuery query, {
    HistoryCursor? after,
    int limit = 50,
  }) async {
    final p = await historyPage(
      filter: _filter(query),
      after: after == null
          ? null
          : FfiCursor(atMs: after.at.millisecondsSinceEpoch, id: after.id),
      limit: limit,
    );
    final next = p.next;
    return HistoryPage(
      [
        for (final e in p.entries)
          HistoryEntry(
            id: e.id,
            at: DateTime.fromMillisecondsSinceEpoch(e.atMs),
            app: e.app,
            text: e.text,
            raw: e.raw,
            durationMs: e.durationMs,
          ),
      ],
      next == null
          ? null
          : HistoryCursor(
              DateTime.fromMillisecondsSinceEpoch(next.atMs),
              next.id,
            ),
    );
  }

  @override
  Future<int> count(HistoryQuery query) => historyCount(filter: _filter(query));

  @override
  Future<List<String>> apps() => historyApps();

  @override
  Future<List<DayGroup>> dayGroups(HistoryQuery query) async {
    final groups = await historyDayGroups(
      filter: _filter(query),
      utcOffsetS: _offset(),
    );
    return [
      for (final g in groups)
        DayGroup(DateTime(g.year, g.month, g.day), g.count),
    ];
  }

  @override
  Future<void> insertAgain(int id) async {
    try {
      await agentInsertAgain(id: id);
    } catch (e) {
      throw '$e'.contains('not connected') ? const AgentUnavailable() : e;
    }
  }

  @override
  Future<void> delete(int id) async {
    await historyDelete(id: id);
  }

  @override
  Future<void> clearDay(DateTime day) async {
    await historyClearDay(
      year: day.year,
      month: day.month,
      day: day.day,
      utcOffsetS: day.timeZoneOffset.inSeconds,
    );
  }

  @override
  Future<void> clearAll() async {
    await historyClearAll();
  }
}
