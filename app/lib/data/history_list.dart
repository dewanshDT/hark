import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'models.dart';
import 'providers.dart';

const historyPageSize = 50;

/// How long a deleted entry can still be brought back.
const undoWindow = Duration(seconds: 5);

/// The clock the history screen groups days by; tests override it.
final historyNowProvider = Provider<DateTime Function()>((_) => DateTime.now);

final historyAppsProvider = FutureProvider<List<String>>(
  (ref) => ref.watch(historyRepositoryProvider).apps(),
);

final historyDayGroupsProvider = FutureProvider<List<DayGroup>>((ref) {
  return ref
      .watch(historyRepositoryProvider)
      .dayGroups(ref.watch(historyQueryProvider));
});

@immutable
class HistoryListState {
  const HistoryListState({
    this.entries = const [],
    this.next,
    this.loading = true,
    this.loaded = false,
  });

  final List<HistoryEntry> entries;
  final HistoryCursor? next;
  final bool loading;

  /// True once the first page of the current query has arrived.
  final bool loaded;

  bool get hasMore => next != null;
}

/// Holds only the pages fetched so far; older ones load on demand.
class HistoryListController extends Notifier<HistoryListState> {
  int _generation = 0;
  final Map<int, Timer> _pending = {};

  @override
  HistoryListState build() {
    final repo = ref.read(historyRepositoryProvider);
    ref.onDispose(() {
      final ids = _pending.keys.toList();
      for (final t in _pending.values) {
        t.cancel();
      }
      _pending.clear();
      for (final id in ids) {
        unawaited(repo.delete(id));
      }
    });
    final query = ref.watch(historyQueryProvider);
    ref.watch(historyRepositoryProvider);
    ref.listen(historyChangedProvider, (_, _) => _refresh());
    final gen = ++_generation;
    Future.microtask(() => _load(gen, query, null));
    return const HistoryListState();
  }

  Future<void> _load(int gen, HistoryQuery query, HistoryCursor? after) async {
    final page = await ref
        .read(historyRepositoryProvider)
        .page(query, after: after, limit: historyPageSize);
    if (gen != _generation) return;
    state = HistoryListState(
      entries: [...state.entries, ..._visible(page.entries)],
      next: page.next,
      loading: false,
      loaded: true,
    );
  }

  /// Re-reads what is loaded after the agent stored a dictation; the list keeps its length.
  Future<void> _refresh() async {
    if (!state.loaded) return;
    final gen = _generation;
    final limit = state.entries.length < historyPageSize
        ? historyPageSize
        : state.entries.length;
    final page = await ref
        .read(historyRepositoryProvider)
        .page(ref.read(historyQueryProvider), limit: limit);
    if (!ref.mounted || gen != _generation) return;
    state = HistoryListState(
      entries: _visible(page.entries).toList(),
      next: page.next,
      loading: false,
      loaded: true,
    );
    _refreshTotals();
    ref.invalidate(historyAppsProvider);
  }

  Future<void> loadMore() async {
    final next = state.next;
    if (state.loading || next == null) return;
    state = HistoryListState(
      entries: state.entries,
      next: next,
      loading: true,
      loaded: true,
    );
    await _load(_generation, ref.read(historyQueryProvider), next);
  }

  void _refreshTotals() {
    ref.invalidate(historyCountProvider);
    ref.invalidate(historyDayGroupsProvider);
  }

  void _removeLocally(bool Function(HistoryEntry) test) {
    state = HistoryListState(
      entries: state.entries.where((e) => !test(e)).toList(),
      next: state.next,
      loading: state.loading,
      loaded: state.loaded,
    );
    _refreshTotals();
    ref.invalidate(storageProvider);
  }

  Iterable<HistoryEntry> _visible(List<HistoryEntry> entries) =>
      entries.where((e) => !_pending.containsKey(e.id));

  /// Hides the entry now and deletes it for real once [undoWindow] passes, unless
  /// [undoDelete] comes first.
  void delete(int id) {
    final repo = ref.read(historyRepositoryProvider);
    _pending[id]?.cancel();
    _pending[id] = Timer(undoWindow, () async {
      _pending.remove(id);
      await repo.delete(id);
      if (ref.mounted) _refreshTotals();
    });
    _removeLocally((e) => e.id == id);
  }

  Future<void> undoDelete(int id) async {
    final timer = _pending.remove(id);
    if (timer == null) return;
    timer.cancel();
    await _refresh();
    _refreshTotals();
    ref.invalidate(storageProvider);
  }

  Future<void> clearDay(DateTime day) async {
    await ref.read(historyRepositoryProvider).clearDay(day);
    _removeLocally(
      (e) =>
          e.at.year == day.year &&
          e.at.month == day.month &&
          e.at.day == day.day,
    );
  }
}

final historyListProvider =
    NotifierProvider<HistoryListController, HistoryListState>(
      HistoryListController.new,
    );
