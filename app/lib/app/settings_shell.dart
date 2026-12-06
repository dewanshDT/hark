import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import '../data/models.dart';
import '../data/platform.dart';
import '../data/providers.dart';
import '../ui/ui.dart';
import 'agent_chrome.dart';
import 'sections.dart';

class SettingsShell extends ConsumerWidget {
  const SettingsShell({super.key, required this.location, required this.child});

  final String location;
  final Widget child;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = HarkColors.of(context);
    if (ref.watch(platformCapabilitiesProvider).compact) {
      return Scaffold(
        backgroundColor: c.surface,
        body: SafeArea(child: AgentChrome(child: child)),
      );
    }
    final current = SettingsSection.fromLocation(location);
    final perms = ref.watch(permissionsProvider).value;
    final needsAttention =
        perms != null && perms.values.any((s) => s != PermissionStatus.granted);
    final state = ref.watch(agentStateProvider).value;
    final memory = ref.watch(memoryProvider).value;
    final version = ref.watch(appVersionProvider);
    final update = ref.watch(updateStatusProvider).value;
    final updateWaiting =
        update != null &&
        const {
          UpdatePhase.available,
          UpdatePhase.downloading,
          UpdatePhase.ready,
        }.contains(update.phase);
    final dotColor = switch (state?.phase) {
      AgentPhase.needsYou => c.attention,
      AgentPhase.listening => c.live,
      _ => c.done,
    };

    return Scaffold(
      backgroundColor: c.surface,
      body: Row(
        children: [
          Container(
            width: 232,
            decoration: BoxDecoration(
              color: c.sidebar,
              border: Border(right: BorderSide(color: c.line)),
            ),
            padding: EdgeInsets.fromLTRB(
              12,
              defaultTargetPlatform == TargetPlatform.macOS ? 46 : 14,
              12,
              14,
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Expanded(
                  child: Semantics(
                    container: true,
                    label: 'Settings sections',
                    child: ListView(
                      children: [
                        for (final s in SettingsSection.values)
                          Padding(
                            padding: const EdgeInsets.only(bottom: 2),
                            child: NavItem(
                              icon: s.icon,
                              label: s.label,
                              selected: s == current,
                              attention:
                                  (needsAttention &&
                                      s == SettingsSection.general) ||
                                  (updateWaiting && s == SettingsSection.about),
                              onTap: () => context.go(s.path),
                            ),
                          ),
                      ],
                    ),
                  ),
                ),
                Container(
                  padding: const EdgeInsets.fromLTRB(10, 12, 10, 0),
                  decoration: BoxDecoration(
                    border: Border(top: BorderSide(color: c.line)),
                  ),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Row(
                        children: [
                          Container(
                            width: 6,
                            height: 6,
                            decoration: BoxDecoration(
                              color: dotColor,
                              shape: BoxShape.circle,
                            ),
                          ),
                          const SizedBox(width: 6),
                          Expanded(
                            child: Text(
                              state == null
                                  ? 'Starting…'
                                  : (state.phase == AgentPhase.ready &&
                                            memory != null
                                        ? 'Ready · using ${memory.rightNowMb.round()} MB'
                                        : state.message),
                              style: HarkType.small.copyWith(color: c.muted),
                            ),
                          ),
                        ],
                      ),
                      const SizedBox(height: 4),
                      Text(
                        ref
                            .watch(platformCapabilitiesProvider)
                            .say('Everything stays on this Mac'),
                        style: HarkType.small.copyWith(color: c.muted),
                      ),
                      if (version != null) ...[
                        const SizedBox(height: 4),
                        InkWell(
                          onTap: () => context.go(SettingsSection.about.path),
                          child: Semantics(
                            link: true,
                            label: 'Hark $version, open About',
                            child: Text(
                              'Hark $version',
                              style: HarkType.small.copyWith(color: c.muted),
                            ),
                          ),
                        ),
                      ],
                    ],
                  ),
                ),
              ],
            ),
          ),
          Expanded(child: AgentChrome(child: child)),
        ],
      ),
    );
  }
}
