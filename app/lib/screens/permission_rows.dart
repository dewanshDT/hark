import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../data/models.dart';
import '../data/providers.dart';
import '../ui/ui.dart';

PermissionState permissionStateOf(PermissionStatus? s) => switch (s) {
  PermissionStatus.granted => PermissionState.granted,
  PermissionStatus.denied => PermissionState.denied,
  _ => PermissionState.needed,
};

/// One [PermissionRow] for [permission], wired to the agent: Allow while macOS can still ask,
/// Open System Settings once it can't.
class HarkPermissionRow extends ConsumerWidget {
  const HarkPermissionRow(this.permission, {super.key});

  final HarkPermission permission;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final status = ref.watch(permissionsProvider).value?[permission];
    final reachable = ref.watch(agentReachableProvider);
    final ctl = ref.read(permissionsProvider.notifier);
    final state = permissionStateOf(status);
    final asks = permission == HarkPermission.microphone;
    final canAsk = asks && state == PermissionState.needed;
    final (icon, title, why) = switch (permission) {
      HarkPermission.microphone => (
        HarkIcons.mic,
        'Microphone',
        'Hears you while you hold the shortcut.',
      ),
      HarkPermission.inputMonitoring => (
        HarkIcons.keyboard,
        'Input Monitoring',
        'Lets Hark notice the shortcut key in every app.',
      ),
      HarkPermission.accessibility => (
        HarkIcons.keyboard,
        'Accessibility',
        'Lets Hark type your words into the app you are using.',
      ),
    };
    return PermissionRow(
      icon: icon,
      title: title,
      description: !reachable
          ? "Hark isn't running."
          : state == PermissionState.granted
          ? 'Allowed.'
          : why,
      state: state,
      disabled: !reachable,
      actionLabel: canAsk ? 'Allow microphone' : 'Open System Settings',
      onAction: () =>
          canAsk ? ctl.request(permission) : ctl.openPane(permission),
    );
  }
}
