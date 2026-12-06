import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../data/history_list.dart';
import '../data/models.dart';
import '../data/platform.dart';
import '../data/providers.dart';
import 'section_page.dart';
import '../data/toast.dart';
import '../ui/ui.dart';
import 'settings/history_settings.dart';

enum _When { any, today, week, month }

String _grouped(int n) => n.toString().replaceAllMapped(
  RegExp(r'(\d)(?=(\d{3})+$)'),
  (m) => '${m[1]},',
);

const _months = [
  'Jan',
  'Feb',
  'Mar',
  'Apr',
  'May',
  'Jun',
  'Jul',
  'Aug',
  'Sep',
  'Oct',
  'Nov',
  'Dec',
];
const _weekdays = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];

String dayLabel(DateTime day, DateTime now) {
  final today = DateTime(now.year, now.month, now.day);
  final diff = today.difference(DateTime(day.year, day.month, day.day)).inDays;
  if (diff == 0) return 'Today';
  if (diff == 1) return 'Yesterday';
  final base =
      '${_weekdays[day.weekday - 1]} ${day.day} ${_months[day.month - 1]}';
  return day.year == now.year ? base : '$base ${day.year}';
}

String _time(DateTime t) =>
    '${t.hour.toString().padLeft(2, '0')}:${t.minute.toString().padLeft(2, '0')}';

class HistoryScreen extends ConsumerStatefulWidget {
  const HistoryScreen({super.key});

  @override
  ConsumerState<HistoryScreen> createState() => _HistoryScreenState();
}

class _HistoryScreenState extends ConsumerState<HistoryScreen> {
  final _search = TextEditingController();
  final _scroll = ScrollController();
  var _when = _When.any;
  var _showSettings = false;
  int? _expanded;
  int _typing = 0;
  bool _insertPending = false;

  @override
  void initState() {
    super.initState();
    _scroll.addListener(_maybeLoadMore);
  }

  @override
  void dispose() {
    _typing++;
    _scroll.dispose();
    _search.dispose();
    super.dispose();
  }

  void _maybeLoadMore() {
    if (!_scroll.hasClients) return;
    if (_scroll.position.extentAfter < 600) {
      ref.read(historyListProvider.notifier).loadMore();
    }
  }

  void _onSearch(String value) {
    final mine = ++_typing;
    Future<void>.delayed(const Duration(milliseconds: 250), () {
      if (!mounted || mine != _typing) return;
      _setQuery(ref.read(historyQueryProvider).copyWith(search: value));
    });
  }

  void _setQuery(HistoryQuery q) {
    setState(() => _expanded = null);
    ref.read(historyQueryProvider.notifier).set(q);
    if (_scroll.hasClients) _scroll.jumpTo(0);
  }

  void _setWhen(_When w) {
    final now = ref.read(historyNowProvider)();
    final today = DateTime(now.year, now.month, now.day);
    final q = ref.read(historyQueryProvider);
    setState(() => _when = w);
    final next = switch (w) {
      _When.any => q.copyWith(clearDates: true),
      _When.today => q.copyWith(
        from: today,
        to: today.add(const Duration(days: 1)),
      ),
      _When.week => q.copyWith(
        from: today.subtract(Duration(days: today.weekday - 1)),
        to: today.add(const Duration(days: 1)),
      ),
      _When.month => q.copyWith(
        from: DateTime(today.year, today.month),
        to: today.add(const Duration(days: 1)),
      ),
    };
    _setQuery(next);
  }

  void _toast(String text, {String? actionLabel, VoidCallback? onAction}) => ref
      .read(toastProvider.notifier)
      .show(text, actionLabel: actionLabel, onAction: onAction);

  Future<void> _copy(String text, String done) async {
    await Clipboard.setData(ClipboardData(text: text));
    if (mounted) _toast(done);
  }

  Future<void> _insertAgain(int id) async {
    final phase = ref.read(agentStateProvider).value?.phase;
    if (phase == AgentPhase.listening || phase == AgentPhase.working) {
      _toast('Finish dictating first, then insert again.');
      return;
    }
    try {
      await ref.read(historyRepositoryProvider).insertAgain(id);
      _insertPending = true;
    } on AgentUnavailable {
      _toast("Hark isn't running, so nothing was inserted. Start it first.");
    } catch (_) {
      _toast("Couldn't insert that. Try again.");
    }
  }

  void _delete(HistoryListController notifier, int id) {
    notifier.delete(id);
    _toast(
      'Deleted',
      actionLabel: 'Undo',
      onAction: () => notifier.undoDelete(id),
    );
  }

  Future<void> _addReplacement(String heard, String meant) => ref
      .read(settingsProvider.notifier)
      .change(
        (s) => s.copyWith(replacements: {...s.replacements, heard: meant}),
      );

  @override
  Widget build(BuildContext context) {
    ref.listen(agentStateProvider, (_, next) {
      final state = next.value;
      if (!_insertPending || state == null) return;
      if (state.inserted != null) {
        _insertPending = false;
        _toast(
          state.inserted!.app.isEmpty
              ? 'Inserted'
              : 'Inserted into ${state.inserted!.app}',
        );
      } else if (state.phase == AgentPhase.needsYou) {
        _insertPending = false;
        _toast(state.message);
      }
    });
    final c = HarkColors.of(context);
    final caps = ref.watch(platformCapabilitiesProvider);
    final compact = caps.compact;
    final query = ref.watch(historyQueryProvider);
    final total = ref.watch(historyCountProvider).value;
    final list = ref.watch(historyListProvider);
    final apps = ref.watch(historyAppsProvider).value ?? const <String>[];
    final retention = ref.watch(
      settingsProvider.select((s) => s.value?.retentionDays),
    );
    final filtered =
        query.search.trim().isNotEmpty ||
        query.app != null ||
        query.from != null;
    final keepsNothing = retention == Retention.none;

    final subtitle = keepsNothing
        ? 'History is off, so nothing is kept.'
        : total == null
        ? 'What you said, only on this ${caps.deviceName}.'
        : '${_grouped(total)} ${total == 1 ? 'dictation' : 'dictations'}'
              '${filtered ? ' match' : ''}, only on this ${caps.deviceName}.';

    return Container(
      color: c.surface,
      padding: compact
          ? const EdgeInsets.fromLTRB(16, 8, 16, 16)
          : const EdgeInsets.fromLTRB(40, 32, 40, 24),
      child: Align(
        alignment: Alignment.topCenter,
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 1120),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (compact)
                const PhoneBackRow(title: 'History')
              else
                Semantics(
                  header: true,
                  child: Text(
                    'History',
                    style: HarkType.heading.copyWith(color: c.text),
                  ),
                ),
              const SizedBox(height: 6),
              Text(
                subtitle,
                style: HarkType.label.copyWith(
                  color: c.muted,
                  fontWeight: FontWeight.w400,
                  height: 1.5,
                ),
              ),
              const SizedBox(height: 16),
              if (compact) ...[
                Padding(
                  padding: const EdgeInsets.only(bottom: 8),
                  child: HarkTextField(
                    controller: _search,
                    hint: 'Search everything you\'ve said',
                    semanticLabel: 'Search history',
                    icon: HarkIcons.search,
                    onChanged: _onSearch,
                    enabled: !keepsNothing,
                  ),
                ),
                Wrap(
                  spacing: 8,
                  runSpacing: 8,
                  children: [
                    HarkSelect<String?>(
                      semanticLabel: 'App',
                      value: query.app,
                      onChanged: keepsNothing
                          ? null
                          : (a) => _setQuery(
                              a == null
                                  ? query.copyWith(clearApp: true)
                                  : query.copyWith(app: a),
                            ),
                      options: [
                        const SelectOption(null, 'All apps'),
                        for (final a in apps) SelectOption(a, a),
                      ],
                    ),
                    HarkSelect<_When>(
                      semanticLabel: 'When',
                      value: _when,
                      onChanged: keepsNothing ? null : _setWhen,
                      options: const [
                        SelectOption(_When.any, 'Any time'),
                        SelectOption(_When.today, 'Today'),
                        SelectOption(_When.week, 'This week'),
                        SelectOption(_When.month, 'This month'),
                      ],
                    ),
                    HarkButton(
                      label: _showSettings ? 'Done' : 'Settings',
                      variant: HarkButtonVariant.ghost,
                      onPressed: () =>
                          setState(() => _showSettings = !_showSettings),
                    ),
                  ],
                ),
              ] else
                Row(
                  spacing: 8,
                  children: [
                    Expanded(
                      child: HarkTextField(
                        controller: _search,
                        hint: 'Search everything you\'ve said',
                        semanticLabel: 'Search history',
                        icon: HarkIcons.search,
                        onChanged: _onSearch,
                        enabled: !keepsNothing,
                      ),
                    ),
                    HarkSelect<String?>(
                      semanticLabel: 'App',
                      value: query.app,
                      onChanged: keepsNothing
                          ? null
                          : (a) => _setQuery(
                              a == null
                                  ? query.copyWith(clearApp: true)
                                  : query.copyWith(app: a),
                            ),
                      options: [
                        const SelectOption(null, 'All apps'),
                        for (final a in apps) SelectOption(a, a),
                      ],
                    ),
                    HarkSelect<_When>(
                      semanticLabel: 'When',
                      value: _when,
                      onChanged: keepsNothing ? null : _setWhen,
                      options: const [
                        SelectOption(_When.any, 'Any time'),
                        SelectOption(_When.today, 'Today'),
                        SelectOption(_When.week, 'This week'),
                        SelectOption(_When.month, 'This month'),
                      ],
                    ),
                    HarkButton(
                      label: _showSettings ? 'Done' : 'Settings',
                      variant: HarkButtonVariant.ghost,
                      onPressed: () =>
                          setState(() => _showSettings = !_showSettings),
                    ),
                  ],
                ),
              if (_showSettings) ...[
                const SizedBox(height: 14),
                const HistorySettingsPanel(),
              ],
              const SizedBox(height: 14),
              Expanded(
                child: Container(
                  clipBehavior: Clip.antiAlias,
                  decoration: BoxDecoration(
                    color: c.raised,
                    borderRadius: BorderRadius.circular(12),
                    border: Border.all(color: c.line),
                  ),
                  child: _body(context, list, query, filtered, keepsNothing),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _body(
    BuildContext context,
    HistoryListState list,
    HistoryQuery query,
    bool filtered,
    bool keepsNothing,
  ) {
    if (keepsNothing) {
      return const Center(
        child: EmptyState(
          icon: HarkIcons.history,
          title: 'History is off',
          body: Text(
            'You chose not to keep history. Change it with Settings above.',
          ),
        ),
      );
    }
    if (!list.loaded) return const SizedBox.shrink();
    final caps = ref.read(platformCapabilitiesProvider);
    if (list.entries.isEmpty) {
      final searching = query.search.trim().isNotEmpty;
      return Center(
        child: EmptyState(
          icon: filtered ? HarkIcons.search : HarkIcons.history,
          title: searching
              ? 'Nothing matches "${query.search.trim()}"'
              : filtered
              ? 'Nothing here with these filters'
              : 'Nothing yet',
          body: Text(
            filtered
                ? 'Search looks through cleaned text and what you actually said.'
                : caps.say(
                    'What you say will show up here, kept only on this Mac.',
                  ),
          ),
        ),
      );
    }

    final now = ref.watch(historyNowProvider)();
    final counts = {
      for (final g in ref.watch(historyDayGroupsProvider).value ?? const [])
        g.day: g.count,
    };
    final groups = <(DateTime, List<HistoryEntry>)>[];
    for (final e in list.entries) {
      final day = DateTime(e.at.year, e.at.month, e.at.day);
      if (groups.isNotEmpty && groups.last.$1 == day) {
        groups.last.$2.add(e);
      } else {
        groups.add((day, [e]));
      }
    }

    WidgetsBinding.instance.addPostFrameCallback((_) => _maybeLoadMore());
    final notifier = ref.read(historyListProvider.notifier);
    return CustomScrollView(
      controller: _scroll,
      slivers: [
        for (final (day, entries) in groups)
          SliverMainAxisGroup(
            slivers: [
              SliverPersistentHeader(
                pinned: true,
                delegate: _StickyHeader(
                  child: DayHeader(
                    label: dayLabel(day, now),
                    count: counts[day] ?? entries.length,
                    onClear: () => notifier.clearDay(day),
                  ),
                ),
              ),
              SliverList.builder(
                itemCount: entries.length,
                itemBuilder: (context, i) {
                  final e = entries[i];
                  return HistoryRow(
                    key: ValueKey(e.id),
                    time: _time(e.at),
                    app: e.app,
                    text: e.text,
                    raw: e.raw,
                    expanded: _expanded == e.id,
                    onToggle: () => setState(
                      () => _expanded = _expanded == e.id ? null : e.id,
                    ),
                    onCopy: () => _copy(e.text, 'Copied'),
                    onCopyRaw: () => _copy(e.raw, 'Copied what you said'),
                    onInsertAgain: () => _insertAgain(e.id),
                    onAddReplacement: _addReplacement,
                    onDelete: () => _delete(notifier, e.id),
                  );
                },
              ),
            ],
          ),
        SliverToBoxAdapter(child: _Footer(list: list)),
      ],
    );
  }
}

class _Footer extends ConsumerWidget {
  const _Footer({required this.list});

  final HistoryListState list;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = HarkColors.of(context);
    final total = ref.watch(historyCountProvider).value;
    final more = total == null ? null : total - list.entries.length;
    final text = list.hasMore
        ? (more == null || more <= 0
              ? 'Older dictations load as you scroll'
              : 'Older dictations load as you scroll · ${_grouped(more)} more')
        : 'That\'s everything';
    return Padding(
      padding: const EdgeInsets.all(14),
      child: Center(
        child: Text(text, style: HarkType.small.copyWith(color: c.muted)),
      ),
    );
  }
}

class _StickyHeader extends SliverPersistentHeaderDelegate {
  const _StickyHeader({required this.child});

  final Widget child;

  @override
  double get minExtent => 34;

  @override
  double get maxExtent => 34;

  @override
  Widget build(BuildContext context, double shrinkOffset, bool overlaps) =>
      SizedBox(height: 34, child: child);

  @override
  bool shouldRebuild(_StickyHeader old) => true;
}
