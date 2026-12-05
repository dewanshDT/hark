import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../data/models.dart';
import '../data/platform.dart';
import '../data/providers.dart';
import '../ui/ui.dart';

String _gb(int mb) =>
    mb >= 1000 ? '${(mb / 1000).toStringAsFixed(1)} GB' : '$mb MB';

String formatSeconds(double s) => '${s.toStringAsFixed(2)} s';

/// Shows how the selected clean-up model measured on this machine (D24). With
/// [autoEnable], the first result for a model decides whether clean-up turns
/// on: only a model that is fast enough starts enabled.
class CleanupCheckPanel extends ConsumerWidget {
  const CleanupCheckPanel({super.key, this.autoEnable = false});

  final bool autoEnable;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final caps = ref.watch(platformCapabilitiesProvider);
    final s = ref.watch(settingsProvider).value;
    if (s == null) return const SizedBox.shrink();
    final c = HarkColors.of(context);
    final id = s.cleanupModelId;
    final setup = ref.watch(cleanupSetupProvider(id));
    final notifier = ref.read(cleanupSetupProvider(id).notifier);
    final ctl = ref.read(settingsProvider.notifier);

    if (autoEnable) {
      ref.listen(cleanupSetupProvider(id), (_, next) {
        final result = next.check;
        if (result == null) return;
        final applied = ref.read(cleanupAutoAppliedProvider);
        if (applied.contains(id)) return;
        ref.read(cleanupAutoAppliedProvider.notifier).mark(id);
        ctl.change((s) => s.copyWith(cleanupEnabled: result.passed));
      });
      final cached = setup.check;
      if (cached != null &&
          !ref.read(cleanupAutoAppliedProvider).contains(id)) {
        Future.microtask(() {
          ref.read(cleanupAutoAppliedProvider.notifier).mark(id);
          ctl.change((s) => s.copyWith(cleanupEnabled: cached.passed));
        });
      }
    }

    final models = ref.watch(modelsProvider(ModelKind.cleanup)).value ?? [];
    final current = models.where((m) => m.id == id).firstOrNull;
    final result = setup.check;
    switch (setup.stage) {
      case CleanupStage.loading:
        return Text(
          'Looking for the clean-up model…',
          style: HarkType.small.copyWith(color: c.muted),
        );
      case CleanupStage.needsDownload:
        final size = current == null ? '' : ' (${_gb(current.diskMb)})';
        return Row(
          children: [
            Expanded(
              child: Text(
                s.cleanupEnabled
                    ? caps.say(
                        'The clean-up model$size is not on this Mac yet.',
                      )
                    : 'Needs a one-time download$size. Turning clean-up on starts it.',
                style: HarkType.small.copyWith(color: c.muted),
              ),
            ),
            HarkButton(
              label: 'Download',
              onPressed: () => notifier.start(decide: s.cleanupEnabled),
            ),
          ],
        );
      case CleanupStage.downloading:
        return DownloadBar(
          value: setup.progress,
          label: 'Downloading the clean-up model',
        );
      case CleanupStage.checking:
        return Text(
          caps.say('Checking it is fast enough on this Mac…'),
          style: HarkType.small.copyWith(color: c.muted),
        );
      case CleanupStage.failed:
        return Row(
          children: [
            Expanded(
              child: Text(
                setup.error == null
                    ? caps.say("Couldn't time this model on this Mac.")
                    : "Couldn't get the clean-up model: ${setup.error}",
                style: HarkType.small.copyWith(color: c.muted),
              ),
            ),
            HarkButton(label: 'Try again', onPressed: notifier.start),
          ],
        );
      case CleanupStage.checked:
        break;
    }
    if (result == null) return const SizedBox.shrink();
    final measured = '${formatSeconds(result.secondsPerSegment)} per sentence';
    if (result.passed) {
      return Row(
        children: [
          HarkIcon(HarkIcons.check, size: 14, color: c.done),
          const SizedBox(width: 8),
          Expanded(
            child: Text(
              caps.say('Measured $measured on this Mac. Fast enough.'),
              style: HarkType.small.copyWith(color: c.muted),
            ),
          ),
        ],
      );
    }
    if (s.cleanupEnabled) {
      return Text(
        'On anyway. It measured $measured here, so inserting may feel slow.',
        style: HarkType.small.copyWith(color: c.muted),
      );
    }
    final lighter = models
        .where(
          (m) => m.id != id && current != null && m.memoryMb < current.memoryMb,
        )
        .fold<ModelInfo?>(
          null,
          (best, m) => best == null || m.memoryMb < best.memoryMb ? m : best,
        );
    return HarkBanner(
      message: caps.say(
        "Clean-up is too slow on this Mac: $measured, and a quick insert should take about a second. It's off for now.",
      ),
      actions: [
        HarkButton(
          label: 'Turn on anyway',
          onPressed: () => ctl.change((s) => s.copyWith(cleanupEnabled: true)),
        ),
        if (lighter != null)
          HarkButton(
            label: 'Try the lighter model',
            onPressed: () async {
              await ctl.change((s) => s.copyWith(cleanupModelId: lighter.id));
              ref.read(cleanupSetupProvider(lighter.id).notifier).start();
            },
          ),
      ],
    );
  }
}
