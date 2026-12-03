import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../data/models.dart';
import '../data/providers.dart';
import '../ui/ui.dart';

String formatSeconds(double s) => '${s.toStringAsFixed(2)} s';

/// Shows how the selected clean-up model measured on this machine (D24). With
/// [autoEnable], the first result for a model decides whether clean-up turns
/// on: only a model that is fast enough starts enabled.
class CleanupCheckPanel extends ConsumerWidget {
  const CleanupCheckPanel({super.key, this.autoEnable = false});

  final bool autoEnable;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final s = ref.watch(settingsProvider).value;
    if (s == null) return const SizedBox.shrink();
    final c = HarkColors.of(context);
    final id = s.cleanupModelId;
    final check = ref.watch(cleanupCheckProvider(id));
    final ctl = ref.read(settingsProvider.notifier);

    if (autoEnable) {
      ref.listen(cleanupCheckProvider(id), (_, next) {
        final result = next.value;
        if (result == null) return;
        final applied = ref.read(cleanupAutoAppliedProvider);
        if (applied.contains(id)) return;
        ref.read(cleanupAutoAppliedProvider.notifier).mark(id);
        ctl.change((s) => s.copyWith(cleanupEnabled: result.passed));
      });
      final cached = check.value;
      if (cached != null &&
          !ref.read(cleanupAutoAppliedProvider).contains(id)) {
        Future.microtask(() {
          ref.read(cleanupAutoAppliedProvider.notifier).mark(id);
          ctl.change((s) => s.copyWith(cleanupEnabled: cached.passed));
        });
      }
    }

    final result = check.value;
    if (result == null) {
      return Text(
        check.hasError
            ? "Couldn't time this model on this Mac."
            : 'Checking it is fast enough on this Mac…',
        style: HarkType.small.copyWith(color: c.muted),
      );
    }
    final measured = '${formatSeconds(result.secondsPerSegment)} per sentence';
    if (result.passed) {
      return Row(
        children: [
          HarkIcon(HarkIcons.check, size: 14, color: c.done),
          const SizedBox(width: 8),
          Expanded(
            child: Text(
              'Measured $measured on this Mac. Fast enough.',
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
    final models = ref.watch(modelsProvider(ModelKind.cleanup)).value ?? [];
    final current = models.where((m) => m.id == id).firstOrNull;
    final lighter = models
        .where(
          (m) => m.id != id && current != null && m.memoryMb < current.memoryMb,
        )
        .fold<ModelInfo?>(
          null,
          (best, m) => best == null || m.memoryMb < best.memoryMb ? m : best,
        );
    return HarkBanner(
      message:
          "Clean-up is too slow on this Mac: $measured, and a quick insert should take about a second. It's off for now.",
      actions: [
        HarkButton(
          label: 'Turn on anyway',
          onPressed: () => ctl.change((s) => s.copyWith(cleanupEnabled: true)),
        ),
        if (lighter != null)
          HarkButton(
            label: 'Try the lighter model',
            onPressed: () =>
                ctl.change((s) => s.copyWith(cleanupModelId: lighter.id)),
          ),
      ],
    );
  }
}
