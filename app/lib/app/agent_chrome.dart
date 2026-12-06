import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../data/models.dart';
import '../data/providers.dart';
import '../data/toast.dart';
import '../ui/ui.dart';

/// Wraps a page with the banner for an agent that is gone or out of date, and the toast.
class AgentChrome extends ConsumerWidget {
  const AgentChrome({super.key, required this.child});

  final Widget child;

  Future<void> _run(
    WidgetRef ref,
    Future<void> Function() action,
    String failure,
  ) async {
    try {
      await action();
    } catch (_) {
      ref.read(toastProvider.notifier).show(failure);
    }
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final link = ref.watch(agentLinkProvider).value;
    final toast = ref.watch(toastProvider);
    final repo = ref.read(agentRepositoryProvider);
    final banner = switch (link) {
      AgentLink.notRunning => HarkBanner(
        message: "Hark isn't running. Dictation is off until it starts.",
        actions: [
          HarkButton(
            label: 'Start Hark',
            variant: HarkButtonVariant.primary,
            onPressed: () => _run(
              ref,
              repo.startHark,
              defaultTargetPlatform == TargetPlatform.windows
                  ? "Couldn't start Hark. Open it from the Start menu."
                  : "Couldn't start Hark. Open it from Applications.",
            ),
          ),
        ],
      ),
      AgentLink.versionMismatch => HarkBanner(
        message: 'Hark needs restarting after an update.',
        actions: [
          HarkButton(
            label: 'Restart Hark',
            variant: HarkButtonVariant.primary,
            onPressed: () => _run(
              ref,
              repo.restartHark,
              defaultTargetPlatform == TargetPlatform.windows
                  ? "Couldn't restart Hark. Quit it from the system tray and open it again."
                  : "Couldn't restart Hark. Quit it from the menu bar and open it again.",
            ),
          ),
        ],
      ),
      _ => null,
    };
    return Stack(
      children: [
        Column(
          children: [
            if (banner != null)
              Padding(
                padding: const EdgeInsets.fromLTRB(24, 14, 24, 0),
                child: banner,
              ),
            Expanded(child: child),
          ],
        ),
        if (toast != null)
          Positioned(
            left: 0,
            right: 0,
            bottom: 24,
            child: Center(
              child: HarkToast(
                message: toast.text,
                actionLabel: toast.actionLabel,
                onAction: () {
                  toast.onAction?.call();
                  ref.read(toastProvider.notifier).dismiss(toast.id);
                },
              ),
            ),
          ),
      ],
    );
  }
}
