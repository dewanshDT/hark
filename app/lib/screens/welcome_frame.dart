import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import '../app/sections.dart';
import '../data/providers.dart';
import '../ui/ui.dart';

/// Frame for the six first-run steps. Step content is passed as [child];
/// [footerSlot] shows download progress by default.
class WelcomeFrame extends ConsumerWidget {
  const WelcomeFrame({
    super.key,
    required this.step,
    this.child,
    this.footerSlot,
    this.canContinue = true,
  });

  final WelcomeStep step;
  final Widget? child;
  final Widget? footerSlot;
  final bool canContinue;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = HarkColors.of(context);
    final index = step.index;
    final last = index == WelcomeStep.values.length - 1;
    return Scaffold(
      backgroundColor: c.surface,
      body: Column(
        children: [
          SizedBox(
            height: defaultTargetPlatform == TargetPlatform.macOS ? 40 : 16,
          ),
          Expanded(
            child: SingleChildScrollView(
              padding: const EdgeInsets.fromLTRB(64, 24, 64, 0),
              child: Align(
                alignment: Alignment.topLeft,
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 640),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Semantics(
                        header: true,
                        child: Text(
                          step.title,
                          style: HarkType.title.copyWith(color: c.text),
                        ),
                      ),
                      const SizedBox(height: 20),
                      child ??
                          Text(
                            'Step content comes with first run.',
                            style: HarkType.body.copyWith(color: c.muted),
                          ),
                    ],
                  ),
                ),
              ),
            ),
          ),
          Container(
            padding: const EdgeInsets.symmetric(horizontal: 32, vertical: 16),
            decoration: BoxDecoration(
              border: Border(top: BorderSide(color: c.line)),
            ),
            child: Row(
              children: [
                StepDots(count: WelcomeStep.values.length, current: index),
                const SizedBox(width: 24),
                Expanded(child: footerSlot ?? const _DownloadFooter()),
                if (index > 0) ...[
                  HarkButton(
                    label: 'Back',
                    variant: HarkButtonVariant.ghost,
                    onPressed: () =>
                        context.go(WelcomeStep.values[index - 1].path),
                  ),
                  const SizedBox(width: 8),
                ],
                HarkButton(
                  label: last ? 'Finish' : 'Continue',
                  variant: HarkButtonVariant.primary,
                  onPressed: canContinue
                      ? () => context.go(
                          last
                              ? SettingsSection.general.path
                              : WelcomeStep.values[index + 1].path,
                        )
                      : null,
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

class _DownloadFooter extends ConsumerWidget {
  const _DownloadFooter();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = HarkColors.of(context);
    final p = ref.watch(downloadProgressProvider).value;
    if (p == null || p.done) return const SizedBox.shrink();
    return Align(
      alignment: Alignment.centerLeft,
      child: Text(
        'Downloading speech model · ${(p.fraction * 100).round()}%',
        style: HarkType.tabularOf(HarkType.small).copyWith(color: c.muted),
      ),
    );
  }
}
