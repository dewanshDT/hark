import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../data/models.dart';
import '../data/platform.dart';
import '../data/providers.dart';
import '../ui/ui.dart';

PermissionState permissionStateOf(PermissionStatus? s) => switch (s) {
  PermissionStatus.granted => PermissionState.granted,
  PermissionStatus.denied => PermissionState.denied,
  _ => PermissionState.needed,
};

/// One [PermissionRow] for [permission], wired to the agent. On the Mac: Allow while macOS can
/// still ask, Open System Settings once it can't. On Android: one Allow that opens whichever
/// system screen grants it.
class HarkPermissionRow extends ConsumerWidget {
  const HarkPermissionRow(this.permission, {super.key});

  final HarkPermission permission;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final status = ref.watch(permissionsProvider).value?[permission];
    final reachable = ref.watch(agentReachableProvider);
    final android = ref.watch(platformCapabilitiesProvider).android;
    final ctl = ref.read(permissionsProvider.notifier);
    final state = permissionStateOf(status);
    final granted = state == PermissionState.granted;
    if (android) {
      final (icon, title, why) = switch (permission) {
        HarkPermission.microphone => (
          HarkIcons.mic,
          'Microphone',
          'Only used while you talk.',
        ),
        HarkPermission.overlay => (
          HarkIcons.captions,
          'Show over other apps',
          'For the bubble and the captions.',
        ),
        HarkPermission.accessibility => (
          HarkIcons.keyboard,
          'Accessibility',
          "To put text into the box you're typing in, and to know when a keyboard is open.",
        ),
        HarkPermission.notifications => (
          HarkIcons.info,
          'Notifications',
          'Shows that Hark is ready while the bubble is on.',
        ),
        HarkPermission.battery => (
          HarkIcons.memory,
          'Unrestricted battery',
          'Keeps the bubble from being stopped in the background.',
        ),
      };
      return PermissionRow(
        icon: icon,
        title: title,
        description: granted ? 'Allowed.' : why,
        state: state,
        actionLabel: 'Allow',
        onAction: () => switch (permission) {
          HarkPermission.accessibility => ctl.openPane(permission),
          _ => ctl.request(permission),
        },
      );
    }
    final windows = ref.watch(platformCapabilitiesProvider).windows;
    final asks = permission == HarkPermission.microphone && !windows;
    final canAsk = asks && state == PermissionState.needed;
    final (icon, title, why) = switch (permission) {
      HarkPermission.microphone => (
        HarkIcons.mic,
        'Microphone',
        'Hears you while you hold the shortcut.',
      ),
      _ => (
        HarkIcons.keyboard,
        'Accessibility',
        'Lets Hark notice your shortcut in every app and type your words into the one you are using.',
      ),
    };
    return PermissionRow(
      icon: icon,
      title: title,
      description: !reachable
          ? "Hark isn't running."
          : granted
          ? 'Allowed.'
          : why,
      state: state,
      disabled: !reachable,
      actionLabel: canAsk
          ? 'Allow microphone'
          : windows
          ? 'Open Windows Settings'
          : 'Open System Settings',
      onAction: () =>
          canAsk ? ctl.request(permission) : ctl.openPane(permission),
    );
  }
}
