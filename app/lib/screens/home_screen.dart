import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import '../app/agent_chrome.dart';
import '../app/sections.dart';
import '../data/models.dart';
import '../data/providers.dart';
import '../ui/ui.dart';

/// The phone's front page: the bubble switch and the same sections as the Mac's sidebar.
class HomeScreen extends ConsumerWidget {
  const HomeScreen({super.key});

  String _describe(
    SettingsSection s,
    HarkSettings? cfg,
    WidgetRef ref,
    bool missingPermission,
  ) {
    if (cfg == null) return '';
    final models = ref.watch(modelsProvider(ModelKind.speech)).value;
    final cleanups = ref.watch(modelsProvider(ModelKind.cleanup)).value;
    String nameOf(List<ModelInfo>? list, String id) =>
        list?.where((m) => m.id == id).firstOrNull?.name ?? id;
    return switch (s) {
      SettingsSection.general =>
        missingPermission
            ? 'A permission is missing'
            : cfg.startMode == StartMode.hold
            ? 'Hold to talk'
            : 'Tap to start and stop',
      SettingsSection.captions => 'Above the keyboard · ${cfg.captionSize} px',
      SettingsSection.speechModel => nameOf(models, cfg.speechModelId),
      SettingsSection.cleanup =>
        cfg.cleanupEnabled
            ? 'On · ${nameOf(cleanups, cfg.cleanupModelId)}'
            : 'Off',
      SettingsSection.vocabulary =>
        '${cfg.vocabulary.length} words · ${cfg.replacements.length} replacements',
      SettingsSection.history => switch (ref
          .watch(historyCountProvider)
          .value) {
        null => '',
        final n => '$n dictations',
      },
      SettingsSection.memory =>
        'Models unload after ${_duration(cfg.unloadAfterSeconds)}',
      SettingsSection.about => ref.watch(appVersionProvider) ?? '',
    };
  }

  static String _duration(int s) =>
      s % 60 == 0 && s >= 60 ? '${s ~/ 60} min' : '$s s';

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = HarkColors.of(context);
    final cfg = ref.watch(settingsProvider).value;
    final status = ref.watch(serviceStatusProvider).value;
    final state = ref.watch(agentStateProvider).value;
    final update = ref.watch(updateStatusProvider).value;
    final updateWaiting =
        update != null &&
        const {
          UpdatePhase.available,
          UpdatePhase.downloading,
          UpdatePhase.ready,
        }.contains(update.phase);
    final missing = status != null && !status.ready;
    final dot = switch (state?.phase) {
      AgentPhase.needsYou => c.attention,
      AgentPhase.listening => c.live,
      _ => c.done,
    };
    return Scaffold(
      backgroundColor: c.surface,
      body: SafeArea(
        child: AgentChrome(
          child: ListView(
            padding: const EdgeInsets.fromLTRB(16, 20, 16, 24),
            children: [
              Row(
                children: [
                  const HarkMark(size: 28),
                  const SizedBox(width: 10),
                  Semantics(
                    header: true,
                    child: Text(
                      'Hark',
                      style: HarkType.heading.copyWith(color: c.text),
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 18),
              SettingGroup(
                children: [
                  SettingRow(
                    title: 'Bubble with keyboard',
                    description: null,
                    trailing: HarkSwitch(
                      semanticLabel: 'Bubble with keyboard',
                      value: status?.running ?? false,
                      onChanged: status == null
                          ? null
                          : (v) => ref
                                .read(harkServiceProvider)
                                .setServiceEnabled(v),
                    ),
                  ),
                  Padding(
                    padding: const EdgeInsets.fromLTRB(16, 10, 16, 12),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      spacing: 8,
                      children: [
                        Row(
                          children: [
                            Container(
                              width: 7,
                              height: 7,
                              decoration: BoxDecoration(
                                color: dot,
                                shape: BoxShape.circle,
                              ),
                            ),
                            const SizedBox(width: 6),
                            Expanded(
                              child: Text(
                                state?.message ?? 'Starting…',
                                style: HarkType.small.copyWith(color: c.muted),
                              ),
                            ),
                          ],
                        ),
                        Text(
                          'Open any app, tap a text box, then tap the bubble.',
                          style: HarkType.small.copyWith(color: c.muted),
                        ),
                      ],
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 16),
              SettingGroup(
                children: [
                  for (final s in phoneSections)
                    NavRow(
                      title: s.label,
                      description: _describe(s, cfg, ref, missing),
                      attention:
                          (missing && s == SettingsSection.general) ||
                          (updateWaiting && s == SettingsSection.about),
                      onTap: () => context.go(s.path),
                    ),
                ],
              ),
              const SizedBox(height: 16),
              Text(
                'Everything runs on this phone.',
                textAlign: TextAlign.center,
                style: HarkType.small.copyWith(color: c.muted),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
